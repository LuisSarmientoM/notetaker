//! CLI tests for `sarmu-notes tasks` and `sarmu-notes done`.

use assert_cmd::Command;
use std::fs;
use tempfile::{TempDir, tempdir};

struct Env {
    home: TempDir,
    vault: TempDir,
}

impl Env {
    fn new() -> Self {
        let env = Self { home: tempdir().unwrap(), vault: tempdir().unwrap() };
        env.put("Proyectos/Atlas.md", "---\nsource: agent\n---\n#trabajo\n- [ ] Llamar a Ana\n- [x] Enviar informe\n");
        env.put("Casa.md", "- [ ] Comprar pan\n");
        env.put("Plantillas/Diario.md", "- [ ] plantilla\n");
        env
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

    fn read(&self, rel: &str) -> String {
        fs::read_to_string(self.vault.path().join(rel)).unwrap()
    }
}

#[test]
fn tasks_lists_pending_tasks_by_default() {
    let env = Env::new();
    env.cmd(&["tasks"]).assert().success().stderr("")
        .stdout("Atlas\t5\t[ ]\tLlamar a Ana\nCasa\t1\t[ ]\tComprar pan\n");
}

#[test]
fn tasks_accepts_filters_and_hechas() {
    let env = Env::new();
    env.cmd(&["tasks", "hechas t:trabajo"]).assert().success()
        .stdout("Atlas\t5\t[ ]\tLlamar a Ana\nAtlas\t6\t[x]\tEnviar informe\n");
    env.cmd(&["tasks", "pan"]).assert().success().stdout("Casa\t1\t[ ]\tComprar pan\n");
}

#[test]
fn done_marks_the_line_and_the_task_leaves_the_pending_list() {
    let env = Env::new();
    env.cmd(&["done", "atlas", "5"]).assert().success().stderr("").stdout("done: Atlas:5\n");
    let content = env.read("Proyectos/Atlas.md");
    assert!(content.contains("\n- [x] Llamar a Ana\n"), "{content}");
    assert!(content.contains("updated_by: agent\n"), "{content}");
    env.cmd(&["tasks"]).assert().success().stdout("Casa\t1\t[ ]\tComprar pan\n");
}

#[test]
fn done_on_a_line_that_is_not_a_task_fails_without_writing() {
    let env = Env::new();
    let before = env.read("Proyectos/Atlas.md");
    env.cmd(&["done", "Atlas", "4"]).assert().code(1).stdout("")
        .stderr("error: line 4 of \"Atlas\" is not a task\n");
    env.cmd(&["done", "Nada", "1"]).assert().code(1).stderr("error: note \"Nada\" not found\n");
    env.cmd(&["done", "Atlas", "0"]).assert().code(1).stderr("error: line 0 of \"Atlas\" is not a task\n");
    assert_eq!(env.read("Proyectos/Atlas.md"), before);
}
