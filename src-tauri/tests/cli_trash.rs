//! CLI tests for recoverable deletion and startup purge.

use assert_cmd::Command;
use chrono::Local;
use notetaker_lib::vault::Vault;
use std::fs;
use std::path::PathBuf;
use tempfile::{TempDir, tempdir};

struct Env {
    home: TempDir,
    vault: TempDir,
}

impl Env {
    fn new() -> Self {
        Self { home: tempdir().unwrap(), vault: tempdir().unwrap() }
    }

    fn cmd(&self, args: &[&str]) -> Command {
        let mut cmd = Command::cargo_bin("sarmu-notes").unwrap();
        cmd.env("HOME", self.home.path()).env("XDG_DATA_HOME", self.home.path())
            .env_remove("NOTES_VAULT").arg("--vault").arg(self.vault.path()).args(args);
        cmd
    }

    fn put(&self, rel: &str, content: &str) {
        let path = self.path(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.vault.path().join(rel)
    }
}

#[test]
fn delete_prints_the_trash_path_and_the_note_can_no_longer_be_read() {
    let env = Env::new();
    let content = "Original body #original\n";
    env.put("Real/Nota.md", content);
    env.cmd(&["read", "Nota"]).assert().success().stdout(content).stderr("");
    env.cmd(&["tags"]).assert().success().stdout("original\t1\n").stderr("");

    let month = Local::now().format("%Y-%m").to_string();
    let dest = format!(".papelera/{month}/Real/Nota.md");
    env.cmd(&["delete", "Nota"]).assert()
        .success().stdout(format!("deleted: Nota (moved to {dest})\n")).stderr("");
    assert_eq!(fs::read_to_string(env.path(&dest)).unwrap(), content);
    assert!(!env.path("Real/Nota.md").exists());
    env.cmd(&["read", "Nota"]).assert()
        .code(1).stdout("").stderr("error: note \"Nota\" not found\n");
    env.cmd(&["tags"]).assert().success().stdout("").stderr("");
}

#[test]
fn deleting_a_missing_note_leaves_the_vault_unchanged() {
    let env = Env::new();
    env.put("Otra.md", "#other\n");
    let vault = Vault::new(env.vault.path());
    let before = vault.list().unwrap();
    env.cmd(&["tags"]).assert().success().stdout("other\t1\n").stderr("");
    env.cmd(&["delete", "Nada"]).assert()
        .code(1).stdout("").stderr("error: note \"Nada\" not found\n");
    assert_eq!(vault.list().unwrap(), before);
    assert_eq!(fs::read_to_string(env.path("Otra.md")).unwrap(), "#other\n");
    assert!(!env.path(".papelera").exists());
    env.cmd(&["tags"]).assert().success().stdout("other\t1\n").stderr("");
}

#[test]
fn tags_purges_old_months_without_indexing_current_trash() {
    let env = Env::new();
    let month = Local::now().format("%Y-%m").to_string();
    let current = format!(".papelera/{month}/Current.md");
    env.put(&current, "#hidden");
    env.put(".papelera/2000-01/Old.md", "#old");
    env.put("Active.md", "#active");
    env.cmd(&["tags"]).assert().success().stdout("active\t1\n").stderr("");
    assert!(!env.path(".papelera/2000-01").exists());
    assert_eq!(fs::read_to_string(env.path(&current)).unwrap(), "#hidden");
}

#[test]
fn an_invalid_trash_root_warns_without_failing_read() {
    let env = Env::new();
    env.put(".papelera", "not a directory");
    env.put("Nota.md", "still readable");
    env.cmd(&["read", "Nota"]).assert().success().stdout("still readable")
        .stderr("warning: could not purge trash: .papelera must be a directory, not a symlink or other file\n");
    assert_eq!(fs::read_to_string(env.path(".papelera")).unwrap(), "not a directory");
}
