use crate::index::{Changes, Error, Index};
use crate::{hidden, pins};
use crate::vault::{Fingerprint, NoteFile, Vault};
use notify::{RecommendedWatcher, RecursiveMode};
use notify_debouncer_mini::{DebounceEventResult, Debouncer, new_debouncer};
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Notes the app wrote itself, by title. The path is part of the match: a
/// rename by another process keeps mtime and size, so the fingerprint alone
/// would hide an external move.
#[derive(Default)]
pub struct SelfWrites(HashMap<String, (PathBuf, Fingerprint)>);

impl SelfWrites {
    pub fn record(&mut self, note: &NoteFile) {
        self.0.insert(note.title.clone(), (note.path.clone(), note.fingerprint));
    }

    fn matches(&mut self, note: &NoteFile) -> bool {
        if self.0.get(&note.title) == Some(&(note.path.clone(), note.fingerprint)) {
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

/// The backend watches the canonical vault root. A directory event can also
/// indicate a replacement or removal of the whole metadata directory.
pub fn pins_changed(vault: &Vault, paths: &[PathBuf]) -> bool {
    let folder = hidden::folder(vault);
    let ledger = folder.join(pins::FILE);
    paths.iter().any(|path| path == &ledger || path == &folder)
}

/// A visible path inside the vault that is (or was) a directory.
fn maybe_folder(root: &Path, path: &Path) -> bool {
    let Ok(rel) = path.strip_prefix(root) else { return false };
    let visible = rel.components().all(|part| part.as_os_str().to_str().is_some_and(|name| !name.starts_with('.')));
    visible && !rel.as_os_str().is_empty() && (path.is_dir() || rel.extension().is_none())
}

fn external_changes(vault: &Vault, titles: &BTreeSet<String>, folders: &[String]) -> Result<Changes, Error> {
    let notes = vault.list()?;
    let inside = |folder: &str| folders.iter().any(|f| folder == f || folder.starts_with(&format!("{f}/")));
    let mut changes = Changes::default();
    for note in &notes {
        if titles.contains(&note.title) || inside(&note.folder()) {
            changes.changed.push(note.title.clone());
        }
    }
    for title in titles {
        if !notes.iter().any(|note| &note.title == title) {
            changes.removed.push(title.clone());
        }
    }
    Ok(changes)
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
    let mut folders = Vec::new();
    for path in paths.iter().filter_map(rebase) {
        if let Some(title) = vault.event_title(&path) {
            titles.insert(title);
        } else if maybe_folder(vault.path(), &path)
            && let Ok(rel) = path.strip_prefix(vault.path())
        {
            folders.push(rel.components().filter_map(|part| part.as_os_str().to_str()).collect::<Vec<_>>().join("/"));
        }
    }
    if !folders.is_empty() {
        // A folder rename or delete may report only directory paths: rescan.
        let changes = index.sync_with_vault(vault)?;
        if !changes.changed.is_empty() || !changes.removed.is_empty() {
            return Ok(changes);
        }
        // Another process (the CLI) may have updated the shared index already;
        // still report what the event touched so the app refreshes.
        return external_changes(vault, &titles, &folders);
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
