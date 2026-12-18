//! A note moved by another process (the `sarmu-notes` CLI) must reach the app,
//! even though the CLI already updated the shared index and a rename keeps
//! the file's mtime and size.

use notetaker_lib::index::Index;
use notetaker_lib::vault::Vault;
use notetaker_lib::watcher::{self, SelfWrites};
use tempfile::tempdir;

#[test]
fn a_move_of_a_note_last_saved_by_the_app_is_reported() {
    let dir = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(dir.path().canonicalize().unwrap());
    std::fs::create_dir(vault.path().join("Real")).unwrap();
    let mut app_index = Index::open(data.path(), vault.path()).unwrap();
    let saved = vault.create("Nota", "hola").unwrap();
    app_index.sync_with_vault(&vault).unwrap();
    let mut writes = SelfWrites::default();
    writes.record(&saved);

    // The CLI moves the note into an existing folder and reindexes it itself.
    let moved = vault.move_to("Nota", "Real").unwrap();
    assert_eq!(moved.fingerprint, saved.fingerprint, "a rename keeps mtime and size");
    Index::open(data.path(), vault.path()).unwrap().reindex_note(&vault, "Nota").unwrap();

    let paths = [vault.path().join("Nota.md"), vault.path().join("Real/Nota.md")];
    let changes = watcher::reindex_paths(&vault, &mut app_index, &mut writes, &paths).unwrap();
    assert_eq!(changes.changed, vec!["Nota"]);
}

#[test]
fn a_move_into_a_new_folder_already_indexed_by_the_cli_is_reported() {
    let dir = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(dir.path().canonicalize().unwrap());
    let mut app_index = Index::open(data.path(), vault.path()).unwrap();
    vault.create("Nota", "hola").unwrap();
    app_index.sync_with_vault(&vault).unwrap();

    vault.move_to("Nota", "Nueva").unwrap();
    Index::open(data.path(), vault.path()).unwrap().reindex_note(&vault, "Nota").unwrap();

    // Some backends report only the created directory and the old file path.
    let paths = [vault.path().join("Nota.md"), vault.path().join("Nueva")];
    let changes = watcher::reindex_paths(&vault, &mut app_index, &mut SelfWrites::default(), &paths).unwrap();
    assert!(!changes.changed.is_empty() || !changes.removed.is_empty(), "no change reported: {changes:?}");
}
