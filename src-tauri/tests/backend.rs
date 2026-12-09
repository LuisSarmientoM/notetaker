use notetaker_lib::{config, index::Index, vault::Vault, watcher};
use std::fs;
use std::sync::mpsc;
use std::time::Duration;
use tempfile::tempdir;

#[test]
fn config_round_trips_from_explicit_base() {
    let base = tempdir().unwrap();
    let vault = base.path().join("vault");
    let path = config::config_path(Some(base.path())).unwrap();
    assert_eq!(path, base.path().join(config::APP_IDENTIFIER).join("config.json"));
    assert_eq!(config::index_dir(Some(base.path())).unwrap(), path.parent().unwrap());
    assert_eq!(config::load_vault(Some(base.path())).unwrap(), None);
    config::save_vault(Some(base.path()), &vault).unwrap();
    assert_eq!(config::load_vault(Some(base.path())).unwrap(), Some(vault));
}

#[test]
fn vault_crud_validates_titles_and_preserves_existing_content() {
    let root = tempdir().unwrap();
    let vault = Vault::new(root.path());
    assert_eq!(vault.create("  ", "bad").unwrap_err().to_string(), "title cannot be empty");
    for forbidden in ['/', '\\', ':', '*', '?', '"', '<', '>', '|'] {
        let title = format!("x{forbidden}");
        assert_eq!(vault.create(&title, "bad").unwrap_err().to_string(),
            format!("invalid title {title:?}: contains forbidden character '{forbidden}'"));
    }
    assert_eq!(vault.create(".hidden", "bad").unwrap_err().to_string(),
        "invalid title \".hidden\": cannot start with '.'");
    assert!(vault.list().unwrap().is_empty());
    vault.create("X", "original\n").unwrap();
    assert_eq!(vault.create("x", "bad").unwrap_err().to_string(), "a note titled \"x\" already exists");
    assert_eq!(vault.read("x").unwrap(), "original\n");
    vault.write("x", "replacement").unwrap();
    assert_eq!(vault.read("X").unwrap(), "replacement");
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 1);
    vault.delete("x").unwrap();
    assert_eq!(vault.read("X").unwrap_err().to_string(), "note \"X\" not found");
    assert!(vault.list().unwrap().is_empty());
}

#[test]
fn rename_rewrites_references_across_the_vault() {
    let root = tempdir().unwrap();
    let vault = Vault::new(root.path());
    vault.create("Old", "self [[OLD]]").unwrap();
    vault.create("First", "[[old]] [[Older]] [[Old]]").unwrap();
    vault.create("Second", "`[[oLd]]` [[Other]]").unwrap();
    vault.rename("old", "New").unwrap();
    assert!(vault.read("Old").is_err());
    assert_eq!(vault.read("New").unwrap(), "self [[New]]");
    assert_eq!(vault.read("First").unwrap(), "[[New]] [[Older]] [[New]]");
    assert_eq!(vault.read("Second").unwrap(), "`[[New]]` [[Other]]");
}

#[test]
fn index_searches_and_updates_relationships() {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(root.path());
    vault.create("One", "A CAFÉ and a jalapeño #shared #solo [[Two]] [[TWO]]").unwrap();
    vault.create("Two", "ordinary #Shared").unwrap();
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    for query in ["cafe", "café", "CAF", "cafÉ", "jalapeno", "jalapeñ"] {
        assert_eq!(index.search(query).unwrap()[0].title, "One", "{query}");
    }
    assert!(index.search("cafe").unwrap()[0].snippet.contains("CAFÉ"));
    assert_eq!(index.search("\"* (-").unwrap().len(), 0);
    assert_eq!(index.backlinks("tWo").unwrap(), ["One"]);
    assert_eq!(index.notes_by_tag("sHaReD").unwrap(), ["One", "Two"]);
    let tags = index.list_tags().unwrap();
    assert_eq!((tags[0].tag.as_str(), tags[0].count), ("shared", 2));
    assert_eq!((tags[1].tag.as_str(), tags[1].count), ("solo", 1));

    vault.write("One", "changed #new [[Missing]]").unwrap();
    vault.delete("Two").unwrap();
    let changes = index.sync_with_vault(&vault).unwrap();
    assert_eq!(changes.changed, ["One"]);
    assert_eq!(changes.removed, ["Two"]);
    assert!(index.search("cafe").unwrap().is_empty());
    assert!(index.backlinks("Two").unwrap().is_empty());
    assert_eq!(index.backlinks("MISSING").unwrap(), ["One"]);
    assert_eq!(index.list_notes().unwrap()[0].title, "One");
}

#[test]
fn section_links_and_embeds_index_the_note_and_keep_fragments_on_rename() {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(root.path());
    vault.create("Nota", "## Local\n[[#Local]]").unwrap();
    vault.create("Link", "[[ nota # Sección ]] [[Nota#Other]] [[#Local]]").unwrap();
    vault.create("Embed", "![[Nota#Sección]] [[Notebook#Other]]").unwrap();
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    assert_eq!(index.backlinks("Nota").unwrap(), ["Embed", "Link", "Nota"]);
    assert!(index.backlinks("Nota#Sección").unwrap().is_empty());

    vault.rename("Nota", "New").unwrap();
    assert!(vault.read("Nota").is_err());
    assert_eq!(vault.read("Link").unwrap(), "[[New# Sección ]] [[New#Other]] [[#Local]]");
    assert_eq!(vault.read("Embed").unwrap(), "![[New#Sección]] [[Notebook#Other]]");
    assert_eq!(vault.read("New").unwrap(), "## Local\n[[#Local]]");
    index.sync_with_vault(&vault).unwrap();
    assert!(index.backlinks("Nota").unwrap().is_empty());
    assert_eq!(index.backlinks("New").unwrap(), ["Embed", "Link", "New"]);
}

#[test]
fn missing_and_corrupt_index_are_rebuilt_on_open() {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(root.path());
    vault.create("Note", "original content").unwrap();
    let index = Index::open(data.path(), vault.path()).unwrap();
    let path = index.path().to_owned();
    drop(index);
    fs::remove_file(&path).unwrap();
    vault.create("From outside", "rebuild proof").unwrap();
    let index = Index::open(data.path(), vault.path()).unwrap();
    assert_eq!(index.search("proof").unwrap()[0].title, "From outside");
    drop(index);
    fs::write(&path, "not a SQLite database").unwrap();
    let index = Index::open(data.path(), vault.path()).unwrap();
    assert_eq!(index.list_notes().unwrap().len(), 2);
}

#[test]
fn watcher_reports_both_paths_after_a_case_only_rename() {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(root.path());
    vault.create("Note", "body #tag").unwrap();
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    let old = root.path().join("Note.md");
    let new = root.path().join("NOTE.md");
    vault.rename("Note", "NOTE").unwrap();

    let changes = watcher::reindex_paths(
        &vault,
        &mut index,
        &mut watcher::SelfWrites::default(),
        &[old, new],
    ).unwrap();
    assert_eq!(changes.changed, ["NOTE"]);
    assert_eq!(changes.removed, ["Note"]);
    assert_eq!(index.notes_by_tag("tag").unwrap(), ["NOTE"]);
}

#[test]
fn watcher_detects_external_edits_and_suppresses_app_saves() {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(root.path());
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    let (tx, rx) = mpsc::channel();
    let _watch = watcher::watch(vault.path(), move |paths| { let _ = tx.send(paths); }).unwrap();
    fs::write(vault.path().join("Note.md"), "external content").unwrap();
    let mut writes = watcher::SelfWrites::default();
    let paths = rx.recv_timeout(Duration::from_secs(1)).unwrap();
    let changes = watcher::reindex_paths(&vault, &mut index, &mut writes, &paths).unwrap();
    assert_eq!(changes.changed, ["Note"], "watcher paths: {paths:?}");
    assert_eq!(index.search("external").unwrap()[0].title, "Note");
    let note = vault.write("Note", "self save").unwrap();
    writes.record(&note);
    index.reindex_note(&vault, &note.title).unwrap();
    let paths = rx.recv_timeout(Duration::from_secs(1)).unwrap();
    let changes = watcher::reindex_paths(&vault, &mut index, &mut writes, &paths).unwrap();
    assert!(changes.changed.is_empty() && changes.removed.is_empty());
    assert_eq!(index.search("self").unwrap()[0].title, "Note");
}
