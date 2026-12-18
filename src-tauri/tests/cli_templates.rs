//! CLI tests for `create --template`, `daily` and `daily append`.

use assert_cmd::Command;
use chrono::Local;
use notetaker_lib::daily::daily_location;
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
        cmd.env("HOME", self.home.path()).env_remove("NOTES_VAULT")
            .arg("--vault").arg(self.vault.path()).args(args);
        cmd
    }

    fn put(&self, rel: &str, content: &str) {
        let path = self.vault.path().join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    fn path(&self, rel: &str) -> PathBuf {
        self.vault.path().join(rel)
    }
}

fn body(path: &PathBuf) -> String {
    let content = fs::read_to_string(path).unwrap();
    content.splitn(3, "---\n").nth(2).unwrap().to_owned()
}

fn today() -> (String, String) {
    daily_location(Local::now().date_naive())
}

#[test]
fn create_with_template_renders_it_and_appends_stdin() {
    let env = Env::new();
    env.put("Plantillas/Reunión.md", "---\nsource: app\n---\n# {{title}}\n");
    env.cmd(&["create", "Sync", "--template", "Reunión"]).write_stdin("Notas").assert()
        .success().stdout("created: Sync\n").stderr("");
    let content = fs::read_to_string(env.path("Sync.md")).unwrap();
    assert!(content.starts_with("---\nsource: agent\n"), "{content}");
    assert_eq!(body(&env.path("Sync.md")), "# Sync\n\nNotas");
}

#[test]
fn create_with_template_accepts_empty_stdin() {
    let env = Env::new();
    env.put("Plantillas/Vacía.md", "Hola {{title}}\n");
    env.cmd(&["create", "Nota", "--template", "Vacía"]).write_stdin("").assert().success();
    assert_eq!(body(&env.path("Nota.md")), "Hola Nota\n");
}

#[test]
fn create_with_missing_template_fails_without_writing() {
    let env = Env::new();
    env.cmd(&["create", "Nota", "--template", "Nada"]).write_stdin("x").assert()
        .code(1).stdout("").stderr("error: template \"Nada\" not found in Plantillas/\n");
    assert!(!env.path("Nota.md").exists());
}

#[test]
fn create_without_template_still_rejects_empty_stdin() {
    let env = Env::new();
    env.cmd(&["create", "Nota"]).write_stdin("").assert()
        .code(1).stderr("error: empty content\n");
    assert!(!env.path("Nota.md").exists());
}

#[test]
fn daily_prints_todays_title_without_creating_it() {
    let env = Env::new();
    let (folder, title) = today();
    env.cmd(&["daily"]).assert().success().stdout(format!("{title}\n")).stderr("");
    assert!(!env.path(&format!("{folder}/{title}.md")).exists());
}

#[test]
fn daily_append_creates_from_the_diario_template_then_appends() {
    let env = Env::new();
    env.put("Plantillas/Diario.md", "# {{title}}\n");
    let (folder, title) = today();
    let file = env.path(&format!("{folder}/{title}.md"));
    env.cmd(&["daily", "append"]).write_stdin("- uno").assert()
        .success().stdout(format!("created: {title}\n")).stderr("");
    assert_eq!(body(&file), format!("# {title}\n\n- uno"));
    env.cmd(&["daily", "append"]).write_stdin("- dos").assert()
        .success().stdout(format!("appended: {title}\n"));
    assert_eq!(body(&file), format!("# {title}\n\n- uno\n\n- dos"));
}

#[test]
fn daily_append_without_template_creates_with_stdin_only() {
    let env = Env::new();
    let (folder, title) = today();
    env.cmd(&["daily", "append"]).write_stdin("hola").assert().success();
    assert_eq!(body(&env.path(&format!("{folder}/{title}.md"))), "hola");
}

#[test]
fn daily_append_rejects_empty_stdin() {
    let env = Env::new();
    let (folder, title) = today();
    env.cmd(&["daily", "append"]).write_stdin("").assert().code(1).stderr("error: empty content\n");
    assert!(!env.path(&format!("{folder}/{title}.md")).exists());
}
