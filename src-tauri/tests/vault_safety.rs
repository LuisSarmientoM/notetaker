//! Data-safety regressions for rename and atomic create (risk: user note files).

use notetaker_lib::vault::Vault;
use std::fs;
use tempfile::tempdir;

#[test]
fn rename_rewrites_exact_links_rejects_duplicates_and_handles_case_only() {
    let d = tempdir().unwrap();
    let v = Vault::new(d.path());
    v.create("note", "self [[note]]").unwrap();
    v.create("Other", "[[note]] [[NOTE]] [[notebook]] xnote [[pre note]]").unwrap();
    assert!(v.rename("note", "other").is_err());
    assert_eq!(v.read("note").unwrap(), "self [[note]]");
    assert_eq!(v.read("Other").unwrap(), "[[note]] [[NOTE]] [[notebook]] xnote [[pre note]]");
    v.rename("note", "Note").unwrap();
    assert_eq!(v.read("Note").unwrap(), "self [[Note]]");
    assert_eq!(v.read("Other").unwrap(), "[[Note]] [[Note]] [[notebook]] xnote [[pre note]]");
    assert_eq!(v.list().unwrap().iter().map(|n| n.title.as_str()).collect::<Vec<_>>(), ["Note", "Other"]);
    assert!(v.create("NOTE", "destroy").is_err());
    assert_eq!(v.read("Note").unwrap(), "self [[Note]]");
}

#[test]
fn failed_atomic_create_leaves_no_temp_file() {
    let d = tempdir().unwrap();
    let v = Vault::new(d.path());
    fs::create_dir(d.path().join("blocked.md")).unwrap();
    assert!(v.create("blocked", "content").is_err());
    assert!(d.path().join("blocked.md").is_dir());
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 1);
}
