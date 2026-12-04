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
    watcher.watcher().watch(root, RecursiveMode::NonRecursive)?;
    Ok(watcher)
}

pub fn reindex_paths(
    vault: &Vault,
    index: &mut Index,
    self_writes: &mut SelfWrites,
    paths: &[PathBuf],
) -> Result<Changes, Error> {
    let root = vault.path().canonicalize()?;
    let mut titles: BTreeSet<_> = paths.iter().filter_map(|path| {
        vault.event_title(path).or_else(|| {
            // Some backends emit a canonical root even when the caller used an alias.
            if path.parent()?.canonicalize().ok()? == root {
                vault.event_title(&vault.path().join(path.file_name()?))
            } else {
                None
            }
        })
    }).collect();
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
