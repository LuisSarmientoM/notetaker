use crate::index::{Changes, Error, Index};
use crate::vault::{Fingerprint, NoteFile, Vault};
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, Debouncer, new_debouncer};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Default)]
pub struct SelfWrites(HashMap<String, Fingerprint>);

impl SelfWrites {
    pub fn record(&mut self, note: &NoteFile) {
        self.0.insert(note.title.clone(), note.fingerprint);
    }

    fn matches(&mut self, note: &NoteFile) -> bool {
        if self.0.get(&note.title) == Some(&note.fingerprint) {
            return true;
        }
        self.0.remove(&note.title);
        false
    }
}

pub fn watch(
    root: &Path,
    mut on_paths: impl FnMut(Vec<PathBuf>) + Send + 'static,
) -> notify::Result<Debouncer<RecommendedWatcher>> {
    let mut watcher = new_debouncer(Duration::from_millis(300), move |event: DebounceEventResult| {
        match event {
            Ok(events) => on_paths(events.into_iter().map(|event| event.path).collect()),
            Err(err) => eprintln!("vault watcher error: {err}"),
        }
    })?;
    watcher.watcher().watch(root, RecursiveMode::Recursive)?;
    Ok(watcher)
}

/// A visible path inside the vault that is (or was) a directory.
fn maybe_folder(root: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(root) else { return false };
    let visible = rel.components().all(|part| part.as_os_str().to_str().is_some_and(|name| !name.starts_with('.')));
    visible && !rel.as_os_str().is_empty() && (path.is_dir() || rel.extension().is_none())
}

pub fn reindex_paths(
    vault: &Vault,
    index: &mut Index,
    self_writes: &mut SelfWrites,
    paths: &[PathBuf],
) -> Result<Changes, Error> {
    let root = vault.path().canonicalize()?;
    // Some backends emit a canonical root even when the caller used an alias.
    let rebase = |path: &PathBuf| -> Option<PathBuf> {
        if path.starts_with(vault.path()) {
            Some(path.clone())
        } else {
            Some(vault.path().join(path.strip_prefix(&root).ok()?))
        }
    };
    let mut titles = BTreeSet::new();
    let mut folder_event = false;
    for path in paths.iter().filter_map(rebase) {
        if let Some(title) = vault.event_title(&path) {
            titles.insert(title);
        } else if maybe_folder(vault.path(), &path) {
            folder_event = true;
        }
    }
    if folder_event {
        // A folder rename or delete may report only directory paths: rescan.
        return index.sync_with_vault(vault);
    }
    let mut changes = Changes::default();
    if titles.is_empty() {
        return Ok(changes);
    }
    // List actual filenames instead of stat'ing the event paths: after a case-only
    // rename a case-insensitive filesystem can resolve both paths to the new file.
    let modified = vault.list()?.into_iter()
        .filter(|note| titles.remove(&note.title) && !self_writes.matches(note))
        .collect::<Vec<_>>();
    // Remove the old title before upserting the new spelling into a NOCASE row.
    for title in titles {
        self_writes.0.remove(&title);
        if index.remove_note(&title)? {
            changes.removed.push(title);
        }
    }
    for note in modified {
        index.reindex_file(vault, &note)?;
        changes.changed.push(note.title);
    }
    Ok(changes)
}
