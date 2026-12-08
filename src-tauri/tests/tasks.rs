use notetaker_lib::index::Index;
use notetaker_lib::tasks::{self, TaskLine};
use notetaker_lib::vault::{Error, Vault};
use std::fs;
use tempfile::{TempDir, tempdir};

fn put(vault: &Vault, rel: &str, content: &str) {
    let path = vault.path().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn task(line: usize, body_line: usize, done: bool, text: &str) -> TaskLine {
    TaskLine { line, body_line, done, text: text.to_owned(), due: None, repeat: None }
}

#[test]
fn extracts_tasks_outside_code_and_frontmatter_with_file_and_body_lines() {
    let md = "---\nsource: app\n- [ ] not a task\n---\n# T\n- [ ] uno\n  - [x] dos anidada\n* [X] tres\n-[ ] no\n- [] no\n```\n- [ ] en código\n```\n~~~\n- [ ] tilde\n~~~\n- [ ]\n+ [ ] cuatro  \r\n";
    assert_eq!(tasks::extract(md), vec![
        task(6, 2, false, "uno"),
        task(7, 3, true, "dos anidada"),
        task(8, 4, true, "tres"),
        task(17, 13, false, ""),
        task(18, 14, false, "cuatro  "),
    ]);
}

#[test]
fn extracts_body_lines_equal_to_file_lines_without_frontmatter() {
    assert_eq!(tasks::extract("- [ ] a\n"), vec![task(1, 1, false, "a")]);
}

struct Fixture {
    _dir: TempDir,
    _data: TempDir,
    vault: Vault,
    index: Index,
}

fn fixture() -> Fixture {
    let dir = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "Proyectos/Atlas.md", "---\nsource: agent\n---\n#trabajo\n- [ ] Llamar a Ana\n- [x] Enviar informe\n");
    put(&vault, "Casa.md", "- [ ] Comprar pan\n- [ ] Llamar al plomero\n");
    put(&vault, "Plantillas/Diario.md", "- [ ] tarea de plantilla\n");
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    index.sync_with_vault(&vault).unwrap();
    Fixture { _dir: dir, _data: data, vault, index }
}

fn rows(index: &Index, query: &str) -> Vec<String> {
    index.tasks(query).unwrap().into_iter()
        .map(|t| format!("{}|{}|{}|{}|{}|{}", t.title, t.folder, t.line, t.body_line, t.done, t.text))
        .collect()
}

#[test]
fn lists_pending_tasks_grouped_by_note_and_excludes_templates() {
    let f = fixture();
    assert_eq!(rows(&f.index, ""), vec![
        "Atlas|Proyectos|5|2|false|Llamar a Ana",
        "Casa||1|1|false|Comprar pan",
        "Casa||2|2|false|Llamar al plomero",
    ]);
}

#[test]
fn hechas_includes_completed_tasks() {
    let f = fixture();
    assert_eq!(rows(&f.index, "hechas t:trab"), vec![
        "Atlas|Proyectos|5|2|false|Llamar a Ana",
        "Atlas|Proyectos|6|3|true|Enviar informe",
    ]);
}

#[test]
fn filters_by_folder_source_and_words_case_insensitively() {
    let f = fixture();
    assert_eq!(rows(&f.index, "f:proy"), vec!["Atlas|Proyectos|5|2|false|Llamar a Ana"]);
    assert_eq!(rows(&f.index, "s:agent"), vec!["Atlas|Proyectos|5|2|false|Llamar a Ana"]);
    assert_eq!(rows(&f.index, "llamar PLOM"), vec!["Casa||2|2|false|Llamar al plomero"]);
    assert!(rows(&f.index, "t:nada").is_empty());
}

#[test]
fn set_task_rewrites_only_that_line_and_stamps_the_edit() {
    let f = fixture();
    let before = fs::read_to_string(f.vault.path().join("Proyectos/Atlas.md")).unwrap();
    tasks::set_task(&f.vault, "atlas", 5, Some("Llamar a Ana"), true, "app").unwrap();
    let after = fs::read_to_string(f.vault.path().join("Proyectos/Atlas.md")).unwrap();
    let body_before: Vec<_> = before.lines().skip(3).collect();
    let body_after: Vec<_> = after.lines().skip_while(|l| *l != "#trabajo").collect();
    assert_eq!(body_after, vec!["#trabajo", "- [x] Llamar a Ana", "- [x] Enviar informe"]);
    assert_eq!(body_before[0], body_after[0]);
    assert!(after.contains("updated_by: app\n"), "{after}");
    assert!(after.starts_with("---\nsource: agent\n"), "{after}");
}

#[test]
fn set_task_unchecks_and_preserves_crlf() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "N.md", "---\r\nsource: app\r\n---\r\na\r\n- [X] hecho\r\nb\r\n");
    tasks::set_task(&vault, "N", 5, Some("hecho"), false, "app").unwrap();
    let after = fs::read_to_string(vault.path().join("N.md")).unwrap();
    assert!(after.ends_with("---\r\na\r\n- [ ] hecho\r\nb\r\n"), "{after:?}");
}

#[test]
fn set_task_rejects_a_changed_line_without_writing() {
    let f = fixture();
    let path = f.vault.path().join("Casa.md");
    let before = fs::read_to_string(&path).unwrap();
    let err = tasks::set_task(&f.vault, "Casa", 1, Some("Comprar leche"), true, "app").unwrap_err();
    assert!(matches!(err, Error::NoteChanged), "{err}");
    assert_eq!(err.to_string(), "la nota cambió");
    let err = tasks::set_task(&f.vault, "Casa", 9, Some("Comprar pan"), true, "app").unwrap_err();
    assert_eq!(err.to_string(), "la nota cambió");
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn set_task_without_expected_text_requires_a_task_line() {
    let f = fixture();
    let path = f.vault.path().join("Proyectos/Atlas.md");
    let before = fs::read_to_string(&path).unwrap();
    for line in [1, 4, 99] {
        let err = tasks::set_task(&f.vault, "Atlas", line, None, true, "agent").unwrap_err();
        assert_eq!(err.to_string(), format!("line {line} of \"Atlas\" is not a task"));
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn reopening_an_index_keeps_its_data_without_a_rebuild() {
    let f = fixture();
    let data = f._data.path().to_owned();
    drop(f.index);
    // A rebuild would rescan the vault; removing a note first proves the rows were kept.
    fs::remove_file(f.vault.path().join("Casa.md")).unwrap();
    let index = Index::open(&data, f.vault.path()).unwrap();
    assert_eq!(rows(&index, "").len(), 3);
}

#[test]
fn changed_trailing_whitespace_rejects_stale_toggle_without_writing() {
    let dir = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let path = vault.path().join("N.md");
    fs::write(&path, "- [ ] text  \n").unwrap();
    let index = Index::open(data.path(), vault.path()).unwrap();
    let hit = index.tasks("").unwrap().remove(0);
    fs::write(&path, "- [ ] text \n").unwrap();
    let before = fs::read(&path).unwrap();
    let err = tasks::set_task(&vault, "N", hit.line, Some(&hit.text), true, "app").unwrap_err();
    assert_eq!(err.to_string(), "la nota cambió");
    assert_eq!(fs::read(&path).unwrap(), before);
}
