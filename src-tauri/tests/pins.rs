use assert_cmd::Command;
use notetaker_lib::{pins, vault::Vault, watcher};
use std::fs;
use tempfile::tempdir;

#[test]
fn pin_and_unpin_use_canonical_titles_without_touching_notes() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let note = vault.create_in("Folder", "Álbum", "original body").unwrap();
    vault.create("First", "first body").unwrap();
    assert!(pins::list(&vault).unwrap().is_empty());
    pins::unpin(&vault, "missing").unwrap();
    assert!(!dir.path().join(".notetaker").exists());

    pins::pin(&vault, " First ").unwrap();
    pins::pin(&vault, "álbum").unwrap();
    pins::pin(&vault, "ÁLBUM").unwrap();
    assert_eq!(pins::list(&vault).unwrap(), ["First", "Álbum"]);
    let ledger = dir.path().join(".notetaker/fijadas.md");
    assert_eq!(fs::read_to_string(&ledger).unwrap(), "- [[First]]\n- [[Álbum]]\n");
    assert_eq!(pins::pin(&vault, "missing").unwrap_err().to_string(), "note \"missing\" not found");
    assert_eq!(pins::list(&vault).unwrap(), ["First", "Álbum"]);
    assert_eq!(fs::read_to_string(&ledger).unwrap(), "- [[First]]\n- [[Álbum]]\n");

    pins::unpin(&vault, " ÁlBuM ").unwrap();
    assert_eq!(pins::list(&vault).unwrap(), ["First"]);
    assert_eq!(vault.resolve("álbum").unwrap(), note);
    assert_eq!(vault.read("álbum").unwrap(), "original body");
}

#[test]
fn reorder_only_moves_requested_entries_and_preserves_unknown_lines() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    for title in ["One", "Two", "Three"] { vault.create(title, "").unwrap(); }
    let folder = dir.path().join(".notetaker");
    fs::create_dir(&folder).unwrap();
    let ledger = folder.join("fijadas.md");
    let original = "- [[one]]\r\n# List\r\n- [[Missing]]\r\n- [[ONE]]\r\n- [[Three]]\r\n- [[Two]]\r\n- other text";
    fs::write(&ledger, original).unwrap();
    assert_eq!(pins::list(&vault).unwrap(), ["One", "Three", "Two"]);
    assert_eq!(fs::read_to_string(&ledger).unwrap(), original);

    pins::reorder(&vault, &["two".into(), "TWO".into(), "Missing".into(), "Never pinned".into(), "ONE".into()]).unwrap();
    assert_eq!(pins::list(&vault).unwrap(), ["Two", "Three", "One"]);
    assert_eq!(fs::read_to_string(&ledger).unwrap(), "- [[Two]]\r\n# List\r\n- [[Missing]]\r\n- [[Three]]\r\n- [[one]]\r\n- other text");
    pins::unpin(&vault, "one").unwrap();
    vault.create("Missing", "").unwrap();
    assert_eq!(pins::list(&vault).unwrap(), ["Two", "Missing", "Three"]);
    assert_eq!(fs::read_to_string(&ledger).unwrap(), "- [[Two]]\r\n# List\r\n- [[Missing]]\r\n- [[Three]]\r\n- other text");
}

#[test]
fn relocating_and_trashing_notes_update_their_pins() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    vault.create("Old", "body").unwrap();
    vault.create("Other", "").unwrap();
    let folder = dir.path().join(".notetaker");
    fs::create_dir(&folder).unwrap();
    let ledger = folder.join("fijadas.md");
    let original = "- [[oLD]]\n- [[Other]]\n- [[Missing]]\n- [[OLD]]\n";
    fs::write(&ledger, original).unwrap();
    assert!(vault.rename("Old", "Other").is_err());
    assert_eq!(fs::read_to_string(&ledger).unwrap(), original);
    vault.move_to("Old", "Folder").unwrap();
    assert_eq!(fs::read_to_string(&ledger).unwrap(), original);

    vault.relocate("Old", Some("Moved"), "New").unwrap();
    assert_eq!(fs::read_to_string(&ledger).unwrap(), "- [[New]]\n- [[Other]]\n- [[Missing]]\n");
    vault.rename("new", "NEW").unwrap();
    assert_eq!(pins::list(&vault).unwrap(), ["NEW", "Other"]);
    assert_eq!(fs::read_to_string(&ledger).unwrap(), "- [[NEW]]\n- [[Other]]\n- [[Missing]]\n");
    let (file, trash) = vault.delete_at("new", chrono::NaiveDate::from_ymd_opt(2026, 7, 1).unwrap()).unwrap();
    assert_eq!(file.rel_path(), "Moved/NEW.md");
    assert_eq!(fs::read_to_string(dir.path().join(trash)).unwrap(), "body");
    assert_eq!(pins::list(&vault).unwrap(), ["Other"]);
    assert_eq!(fs::read_to_string(&ledger).unwrap(), "- [[Other]]\n- [[Missing]]\n");
}

#[test]
fn watcher_detects_ledger_and_directory_changes_but_not_other_metadata() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    assert!(watcher::pins_changed(&vault, &[dir.path().join(".notetaker/fijadas.md")]));
    assert!(watcher::pins_changed(&vault, &[dir.path().join(".notetaker")]));
    assert!(!watcher::pins_changed(&vault, &[
        dir.path().join(".notetaker/recordatorios.md"),
        dir.path().join(".notetaker/.notetaker-1-1.tmp"),
        dir.path().join("fijadas.md"),
    ]));
}

#[test]
fn cli_manages_pins_in_order_and_rejects_missing_titles() {
    let dir = tempdir().unwrap();
    let home = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    vault.create("Zeta", "z").unwrap();
    vault.create("Alfa", "a").unwrap();
    let cmd = |args: &[&str]| {
        let mut cmd = Command::cargo_bin("sarmu-notes").unwrap();
        cmd.env("HOME", home.path()).env("XDG_DATA_HOME", home.path())
            .env_remove("NOTES_VAULT").arg("--vault").arg(dir.path()).args(args);
        cmd.assert()
    };
    cmd(&["pins"]).success().stdout("").stderr("");
    cmd(&["pin", "zeta"]).success().stdout("").stderr("");
    cmd(&["pin", "Alfa"]).success().stdout("").stderr("");
    cmd(&["pin", "ZETA"]).success().stdout("").stderr("");
    let ledger = dir.path().join(".notetaker/fijadas.md");
    let before = fs::read_to_string(&ledger).unwrap();
    cmd(&["pin", "missing"]).code(1).stdout("").stderr("error: note \"missing\" not found\n");
    assert_eq!(fs::read_to_string(&ledger).unwrap(), before);
    cmd(&["pins"]).success().stdout("Zeta\nAlfa\n").stderr("");
    cmd(&["unpin", "ZETA"]).success().stdout("").stderr("");
    cmd(&["pins"]).success().stdout("Alfa\n").stderr("");
    cmd(&["read", "Zeta"]).success().stdout("z").stderr("");
}
