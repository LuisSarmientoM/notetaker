use chrono::{NaiveDate, NaiveDateTime};
use notetaker_lib::{template, vault::{Error, Vault}};
use std::fs;
use tempfile::tempdir;

fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
    NaiveDate::from_ymd_opt(2026, 12, d).unwrap().and_hms_opt(h, m, 0).unwrap()
}

fn put(vault: &Vault, rel: &str, content: &str) {
    let path = vault.path().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

#[test]
fn lists_templates_from_the_templates_folder_only() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "Plantillas/Reunión.md", "x");
    put(&vault, "Plantillas/Diario.md", "x");
    put(&vault, "Otra.md", "x");
    assert_eq!(template::list(&vault).unwrap(), vec!["Diario", "Reunión"]);
}

#[test]
fn renders_a_named_template_case_insensitively() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "Plantillas/Reunión.md", "---\nsource: app\n---\n# {{title}} {{date}} {{time}}\n");
    let body = template::note_body(&vault, "reunión", "Sync", at(4, 9, 30)).unwrap();
    assert_eq!(body, "# Sync 04-12-2026 09:30\n");
}

#[test]
fn a_note_outside_plantillas_is_not_a_template() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "Reunión.md", "x");
    let err = template::note_body(&vault, "Reunión", "Sync", at(4, 9, 30)).unwrap_err();
    assert!(matches!(err, Error::TemplateNotFound(ref name) if name == "Reunión"), "{err}");
    assert_eq!(err.to_string(), "template \"Reunión\" not found in Plantillas/");
}

#[test]
fn daily_body_uses_the_diario_template_and_links_the_previous_daily_note() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "Plantillas/Diario.md", "# {{title}}\nAnterior: {{yesterday}}\n");
    put(&vault, "Diario/2026/11/28-11-2026.md", "x");
    put(&vault, "Diario/2026/12/01-12-2026.md", "x");
    put(&vault, "Diario/2026/12/05-12-2026.md", "future");
    let body = template::daily_body(&vault, at(4, 8, 0)).unwrap();
    assert_eq!(body, "# 04-12-2026\nAnterior: [[01-12-2026]]\n");
}

#[test]
fn daily_body_is_empty_without_a_diario_template() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    assert_eq!(template::daily_body(&vault, at(4, 8, 0)).unwrap(), "");
}

#[test]
fn previous_daily_is_none_when_there_is_no_earlier_daily_note() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "Diario/2026/12/04-12-2026.md", "x");
    assert_eq!(template::previous_daily(&vault, at(4, 0, 0).date()).unwrap(), None);
}

#[test]
fn templates_are_excluded_from_search_and_tags_but_still_listed() {
    use notetaker_lib::index::Index;
    let dir = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "Plantillas/Reunión.md", "#plantilla agenda {{title}}\n");
    put(&vault, "Plantillas/Sub/Otra.md", "#plantilla agenda\n");
    put(&vault, "Nota.md", "#real agenda\n");
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    index.sync_with_vault(&vault).unwrap();
    let titles = |q: &str| index.search(q).unwrap().into_iter().map(|hit| hit.title).collect::<Vec<_>>();
    assert_eq!(titles("agenda"), vec!["Nota"]);
    assert_eq!(titles("f:Plantillas"), Vec::<String>::new());
    assert_eq!(titles("t:plantilla"), Vec::<String>::new());
    let tags: Vec<_> = index.list_tags().unwrap().into_iter().map(|t| t.tag).collect();
    assert_eq!(tags, vec!["real"]);
    assert!(index.notes_by_tag("plantilla").unwrap().is_empty());
    let listed: Vec<_> = index.list_notes().unwrap().into_iter().map(|n| n.title).collect();
    assert!(listed.contains(&"Reunión".to_owned()) && listed.contains(&"Otra".to_owned()));
}
