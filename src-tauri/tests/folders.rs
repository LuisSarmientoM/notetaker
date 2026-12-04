//! Folders (S6): notes live at any depth, titles stay unique vault-wide and
//! `[[Title]]` resolves regardless of the folder.

use notetaker_lib::{index::Index, vault::Vault, watcher};
use std::fs;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;
use tempfile::tempdir;

fn put(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn listing(vault: &Vault) -> Vec<(String, String)> {
    vault.list().unwrap().into_iter().map(|note| (note.title.clone(), note.folder())).collect()
}

#[test]
fn notes_in_subfolders_are_listed_and_hidden_folders_are_skipped() {
    let root = tempdir().unwrap();
    put(root.path(), "Root.md", "root");
    put(root.path(), "Proyectos/2026/Atlas.md", "atlas body");
    put(root.path(), ".git/Hidden.md", "no");
    put(root.path(), "a/.obsidian/Config.md", "no");
    put(root.path(), "attachments/image.png", "png");
    let vault = Vault::new(root.path());
    assert_eq!(listing(&vault), [
        ("Atlas".to_owned(), "Proyectos/2026".to_owned()),
        ("Root".to_owned(), String::new()),
    ]);
    assert_eq!(vault.read("atlas").unwrap(), "atlas body");
    assert_eq!(vault.create("ATLAS", "dup").unwrap_err().to_string(), "a note titled \"ATLAS\" already exists");
    assert!(!root.path().join("ATLAS.md").exists());
}

#[test]
fn duplicate_titles_on_disk_resolve_to_the_first_path() {
    let root = tempdir().unwrap();
    put(root.path(), "b/Same.md", "second");
    put(root.path(), "a/Same.md", "first");
    let vault = Vault::new(root.path());
    assert_eq!(listing(&vault), [("Same".to_owned(), "a".to_owned())]);
    assert_eq!(vault.read("Same").unwrap(), "first");
}

#[test]
fn create_in_folder_validates_the_folder_and_writes_nothing_on_error() {
    let root = tempdir().unwrap();
    let vault = Vault::new(root.path());
    let note = vault.create_in("/Proyectos/ 2026 /", "Plan", "x").unwrap();
    assert_eq!(note.folder(), "Proyectos/2026");
    assert_eq!(fs::read_to_string(root.path().join("Proyectos/2026/Plan.md")).unwrap(), "x");
    for (folder, reason) in [
        ("../outside", "segment \"..\" cannot start with '.'"),
        ("a/.hidden", "segment \".hidden\" cannot start with '.'"),
        ("a//b", "empty segment"),
        ("a\\b", "contains forbidden character '\\'"),
        ("a:b", "contains forbidden character ':'"),
    ] {
        assert_eq!(vault.create_in(folder, "Other", "x").unwrap_err().to_string(),
            format!("invalid folder {folder:?}: {reason}"), "{folder}");
    }
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    assert_eq!(listing(&vault), [("Plan".to_owned(), "Proyectos/2026".to_owned())]);
}

#[test]
fn rename_keeps_the_folder_and_move_changes_only_the_folder() {
    let root = tempdir().unwrap();
    let vault = Vault::new(root.path());
    vault.create_in("Proyectos", "Plan", "self [[Plan]]").unwrap();
    vault.create("Index", "see [[plan]]").unwrap();
    vault.rename("plan", "Plan v2").unwrap();
    assert_eq!(fs::read_to_string(root.path().join("Proyectos/Plan v2.md")).unwrap(), "self [[Plan v2]]");
    assert_eq!(vault.read("Index").unwrap(), "see [[Plan v2]]");

    vault.move_to("plan v2", "Archivo/2025").unwrap();
    assert!(!root.path().join("Proyectos/Plan v2.md").exists());
    assert_eq!(fs::read_to_string(root.path().join("Archivo/2025/Plan v2.md")).unwrap(), "self [[Plan v2]]");
    vault.move_to("Plan v2", "").unwrap();
    assert_eq!(listing(&vault), [
        ("Index".to_owned(), String::new()),
        ("Plan v2".to_owned(), String::new()),
    ]);
    assert_eq!(vault.move_to("Index", "../x").unwrap_err().to_string(),
        "invalid folder \"../x\": segment \"..\" cannot start with '.'");
    assert_eq!(vault.read("Index").unwrap(), "see [[Plan v2]]");
}

#[test]
fn index_reports_folders_and_follows_external_moves() {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    put(root.path(), "a/Note.md", "body [[Target]] #tag");
    put(root.path(), "Target.md", "t");
    let vault = Vault::new(root.path());
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    let folder_of = |index: &Index, title: &str| index.list_notes().unwrap().into_iter()
        .find(|note| note.title == title).unwrap().folder;
    assert_eq!(folder_of(&index, "Note"), "a");
    assert_eq!(index.backlinks("target").unwrap(), ["Note"]);

    // A move keeps mtime and size: the path alone must mark the note as changed.
    fs::create_dir(root.path().join("b")).unwrap();
    fs::rename(root.path().join("a/Note.md"), root.path().join("b/Note.md")).unwrap();
    let changes = index.sync_with_vault(&vault).unwrap();
    assert_eq!(changes.changed, ["Note"]);
    assert_eq!(folder_of(&index, "Note"), "b");
    assert_eq!(index.notes_by_tag("tag").unwrap(), ["Note"]);
}

#[test]
fn watcher_sees_subfolder_edits_and_folder_renames() {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    put(root.path(), "Old/Moved.md", "moved body");
    let vault = Vault::new(root.path());
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    let (tx, rx) = mpsc::channel();
    let _watch = watcher::watch(vault.path(), move |paths| { let _ = tx.send(paths); }).unwrap();
    let mut writes = watcher::SelfWrites::default();

    put(root.path(), "Deep/er/Fresh.md", "fresh words");
    let mut changes = Default::default();
    while let Ok(paths) = rx.recv_timeout(Duration::from_secs(2)) {
        changes = watcher::reindex_paths(&vault, &mut index, &mut writes, &paths).unwrap();
        if !changes.changed.is_empty() { break; }
    }
    assert_eq!(changes.changed, ["Fresh"]);
    assert_eq!(index.search("fresh").unwrap()[0].title, "Fresh");

    // A folder rename may only report directory paths.
    let changes = watcher::reindex_paths(&vault, &mut index, &mut writes, &[]).unwrap();
    assert!(changes.changed.is_empty());
    fs::rename(root.path().join("Old"), root.path().join("New")).unwrap();
    let changes = watcher::reindex_paths(&vault, &mut index, &mut writes,
        &[root.path().join("Old"), root.path().join("New")]).unwrap();
    assert_eq!(changes.changed, ["Moved"]);
    let moved = index.list_notes().unwrap().into_iter().find(|note| note.title == "Moved").unwrap();
    assert_eq!(moved.folder, "New");
}
