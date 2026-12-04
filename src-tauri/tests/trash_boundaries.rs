//! Independent verifier probes for the trash purge (S13): month boundaries,
//! non-canonical folder names, and a dangling symlink at the destination.

use chrono::NaiveDate;
use notetaker_lib::{trash::purge_trash, vault::Vault};
use std::fs;
#[test]
fn january_boundary_and_noncanonical_entries() {
    let d = tempfile::tempdir().unwrap();
    let v = Vault::new(d.path());
    for n in ["2025-12", "2026-01", "2026-13", "26-11", "2026-1"] {
        let p = d.path().join(".papelera").join(n);
        fs::create_dir_all(&p).unwrap();
        fs::write(p.join("note"), n).unwrap();
    }
    fs::write(d.path().join("outside"), "safe").unwrap();
    assert_eq!(
        purge_trash(&v, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()).unwrap(),
        1
    );
    assert!(!d.path().join(".papelera/2025-12").exists());
    for n in ["2026-01", "2026-13", "26-11", "2026-1"] {
        assert_eq!(
            fs::read_to_string(d.path().join(".papelera").join(n).join("note")).unwrap(),
            n
        );
    }
    assert_eq!(
        fs::read_to_string(d.path().join("outside")).unwrap(),
        "safe"
    );
}
#[cfg(unix)]
#[test]
fn dangling_collision_is_preserved() {
    use std::os::unix::fs::symlink;
    let d = tempfile::tempdir().unwrap();
    let v = Vault::new(d.path());
    v.create("N", "original").unwrap();
    let p = d.path().join(".papelera/2026-01");
    fs::create_dir_all(&p).unwrap();
    symlink("missing", p.join("N.md")).unwrap();
    let (_, dst) = v
        .delete_at("N", NaiveDate::from_ymd_opt(2026, 1, 1).unwrap())
        .unwrap();
    assert_eq!(dst, ".papelera/2026-01/N (2).md");
    assert_eq!(
        fs::read_link(p.join("N.md")).unwrap(),
        std::path::Path::new("missing")
    );
    assert_eq!(fs::read_to_string(d.path().join(dst)).unwrap(), "original");
}
