use chrono::NaiveDate;
use notetaker_lib::{index::Index, trash::purge_trash, vault::Vault};
use std::fs;
use std::path::Path;
use tempfile::tempdir;

fn today() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
}

fn put(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn delete_preserves_the_original_path_and_content_but_leaves_the_index() {
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(root.path());
    let content = "- [ ] needle #tag [[Destino]]\n";
    let note = vault.create_in("Real/Sub", "Nota", content).unwrap();
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    assert_eq!(index.search("needle").unwrap().len(), 1);
    assert_eq!(index.list_tags().unwrap().len(), 1);
    assert_eq!(index.tasks("").unwrap().len(), 1);
    assert_eq!(index.backlinks("Destino").unwrap(), ["Nota"]);

    let (deleted, destination) = vault.delete_at("nota", today()).unwrap();
    assert_eq!(deleted, note);
    assert_eq!(destination, ".papelera/2026-12/Real/Sub/Nota.md");
    assert_eq!(fs::read_to_string(root.path().join(destination)).unwrap(), content);
    assert!(!root.path().join(note.path).exists());
    assert!(vault.list().unwrap().is_empty());
    assert_eq!(index.sync_with_vault(&vault).unwrap().removed, ["Nota"]);
    assert!(index.search("needle").unwrap().is_empty());
    assert!(index.list_tags().unwrap().is_empty());
    assert!(index.tasks("").unwrap().is_empty());
    assert!(index.backlinks("Destino").unwrap().is_empty());
}

#[test]
fn repeated_deletions_increment_the_suffix_without_overwriting() {
    let root = tempdir().unwrap();
    let vault = Vault::new(root.path());
    for (content, filename) in [("first", "Nota.md"), ("second", "Nota (2).md"), ("third", "Nota (3).md")] {
        vault.create_in("Real", "Nota", content).unwrap();
        let (_, destination) = vault.delete_at("Nota", today()).unwrap();
        assert_eq!(destination, format!(".papelera/2026-12/Real/{filename}"));
        assert!(vault.list().unwrap().is_empty());
    }
    for (content, filename) in [("first", "Nota.md"), ("second", "Nota (2).md"), ("third", "Nota (3).md")] {
        assert_eq!(fs::read_to_string(root.path().join(".papelera/2026-12/Real").join(filename)).unwrap(), content);
    }
}

#[test]
fn rejects_file_in_place_of_trash_directory_without_moving_note() {
    for obstruction in [".papelera", ".papelera/2026-12", ".papelera/2026-12/Real"] {
        let root = tempdir().unwrap();
        let vault = Vault::new(root.path());
        let note = vault.create_in("Real", "Nota", "original").unwrap();
        put(root.path(), obstruction, "obstruction");
        assert_eq!(vault.delete_at("Nota", today()).unwrap_err().to_string(),
            format!("{obstruction} must be a directory, not a symlink or other file"));
        assert_eq!(vault.list().unwrap(), [note]);
        assert_eq!(vault.read("Nota").unwrap(), "original");
        assert_eq!(fs::read_to_string(root.path().join(obstruction)).unwrap(), "obstruction");
    }
}

#[cfg(unix)]
#[test]
fn rejects_symlink_in_place_of_trash_directory_without_moving_note() {
    for obstruction in [".papelera", ".papelera/2026-12", ".papelera/2026-12/Real"] {
        let root = tempdir().unwrap();
        let outside = tempdir().unwrap();
        let vault = Vault::new(root.path());
        let note = vault.create_in("Real", "Nota", "original").unwrap();
        let link = root.path().join(obstruction);
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(outside.path(), &link).unwrap();
        assert_eq!(vault.delete_at("Nota", today()).unwrap_err().to_string(),
            format!("{obstruction} must be a directory, not a symlink or other file"));
        assert_eq!(vault.list().unwrap(), [note]);
        assert_eq!(vault.read("Nota").unwrap(), "original");
        assert_eq!(fs::read_link(link).unwrap(), outside.path());
        assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    }
}

#[test]
fn purge_removes_only_directories_named_for_earlier_calendar_months() {
    let root = tempdir().unwrap();
    let vault = Vault::new(root.path());
    let old = ["2026-11/Real/Nota.md", "2025-12/Nota.md"];
    let keep = ["2026-12/Current.md", "2027-01/Future.md", "notes-sueltas/Loose.md",
        "2026-1/NotCanonical.md", "2025-13/InvalidMonth.md", "2024-12"];
    for entry in old.iter().chain(&keep) {
        put(root.path(), &format!(".papelera/{entry}"), entry);
    }
    assert_eq!(purge_trash(&vault, today()).unwrap(), 2);
    for month in ["2026-11", "2025-12"] {
        assert!(!root.path().join(".papelera").join(month).exists());
    }
    for entry in keep {
        assert_eq!(fs::read_to_string(root.path().join(".papelera").join(entry)).unwrap(), entry);
    }
    assert_eq!(purge_trash(&vault, today()).unwrap(), 0);
}

#[cfg(unix)]
#[test]
fn purge_leaves_symlinked_months_and_never_follows_nested_links() {
    let root = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let vault = Vault::new(root.path());
    put(outside.path(), "Keep.md", "outside");
    put(root.path(), ".papelera/2026-10/Old.md", "old");
    let month_link = root.path().join(".papelera/2026-11");
    std::os::unix::fs::symlink(outside.path(), &month_link).unwrap();
    std::os::unix::fs::symlink(outside.path(), root.path().join(".papelera/2026-10/nested")).unwrap();
    assert_eq!(purge_trash(&vault, today()).unwrap(), 1);
    assert_eq!(fs::read_link(month_link).unwrap(), outside.path());
    assert!(!root.path().join(".papelera/2026-10").exists());
    assert_eq!(fs::read_to_string(outside.path().join("Keep.md")).unwrap(), "outside");
}

#[cfg(unix)]
#[test]
fn purge_refuses_a_symlinked_trash_root() {
    let root = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let vault = Vault::new(root.path());
    put(outside.path(), "2026-11/Keep.md", "outside");
    std::os::unix::fs::symlink(outside.path(), root.path().join(".papelera")).unwrap();
    assert_eq!(purge_trash(&vault, today()).unwrap_err().to_string(),
        ".papelera must be a directory, not a symlink or other file");
    assert_eq!(fs::read_to_string(outside.path().join("2026-11/Keep.md")).unwrap(), "outside");
}

#[test]
fn purge_is_a_no_op_without_a_trash_directory() {
    let root = tempdir().unwrap();
    let vault = Vault::new(root.path());
    let note = vault.create("Nota", "original").unwrap();
    assert_eq!(purge_trash(&vault, today()).unwrap(), 0);
    assert_eq!(vault.list().unwrap(), [note]);
    assert!(!root.path().join(".papelera").exists());
}
