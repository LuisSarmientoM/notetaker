use notetaker_lib::daily::parse_iso_date;
use notetaker_lib::index::Index;
use notetaker_lib::tasks;
use notetaker_lib::vault::Vault;
use std::fs;
use tempfile::tempdir;

fn put(vault: &Vault, rel: &str, content: &str) {
    let path = vault.path().join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, content).unwrap();
}

fn dues(markdown: &str) -> Vec<Option<String>> {
    tasks::extract(markdown).into_iter().map(|task| task.due).collect()
}

#[test]
fn a_trailing_at_date_dates_a_task_and_keeps_its_exact_text() {
    let md = "- [ ] Llamar a Ana @2026-12-05\n- [x] Pagar @2026-01-31  \n";
    let found = tasks::extract(md);
    assert_eq!(found[0].text, "Llamar a Ana @2026-12-05");
    assert_eq!(found[0].due.as_deref(), Some("2026-12-05"));
    assert_eq!(found[1].text, "Pagar @2026-01-31  ");
    assert_eq!(found[1].due.as_deref(), Some("2026-01-31"));
}

#[test]
fn only_an_explicit_valid_date_at_the_end_counts() {
    let md = "- [ ] sin fecha\n- [ ] @2026-12-05 al principio\n- [ ] pegado@2026-12-05\n- [ ] inválida @2026-02-30\n- [ ] corta @2026-1-5\n- [ ] @2026-12-05\n";
    assert_eq!(dues(md), vec![None, None, None, None, None, Some("2026-12-05".into())]);
}

#[test]
fn tasks_in_a_daily_note_without_a_date_are_not_dated() {
    assert_eq!(dues("- [ ] lavar ropa\n"), vec![None]);
}

#[test]
fn dated_tasks_lists_a_range_including_completed_ordered_by_date_and_skips_templates() {
    let dir = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "Casa.md", "- [ ] Pagar luz @2026-12-20\n- [x] Llamar a Ana @2026-12-05\n- [ ] sin fecha\n- [ ] enero @2027-01-01\n");
    put(&vault, "Diario/2026/12/05-12-2026.md", "- [ ] lavar ropa\n- [ ] Comprar pan @2026-12-05\n");
    put(&vault, "Plantillas/Diario.md", "- [ ] plantilla @2026-12-05\n");
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    index.sync_with_vault(&vault).unwrap();
    let rows: Vec<String> = index.dated_tasks("2026-12-01", "2026-12-31").unwrap().into_iter()
        .map(|t| format!("{}|{}|{}|{}|{}", t.due.unwrap_or_default(), t.title, t.line, t.done, t.text))
        .collect();
    assert_eq!(rows, vec![
        "2026-12-05|05-12-2026|2|false|Comprar pan @2026-12-05",
        "2026-12-05|Casa|2|true|Llamar a Ana @2026-12-05",
        "2026-12-20|Casa|1|false|Pagar luz @2026-12-20",
    ]);
}

#[test]
fn an_index_from_the_previous_schema_is_rebuilt_with_due_dates() {
    let dir = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    put(&vault, "Casa.md", "- [ ] Pagar luz @2026-12-20\n");
    drop(Index::open(data.path(), vault.path()).unwrap());
    let file = fs::read_dir(data.path()).unwrap().map(|e| e.unwrap().path())
        .find(|p| p.extension().is_some_and(|e| e == "sqlite")).unwrap();
    rusqlite::Connection::open(&file).unwrap().execute_batch("PRAGMA user_version = 6;").unwrap();
    let index = Index::open(data.path(), vault.path()).unwrap();
    assert_eq!(index.dated_tasks("2026-12-01", "2026-12-31").unwrap().len(), 1);
}

#[test]
fn parses_only_iso_calendar_dates() {
    assert_eq!(parse_iso_date("2026-12-05").map(|d| d.to_string()), Some("2026-12-05".into()));
    assert!(parse_iso_date("05-12-2026").is_none());
    assert!(parse_iso_date("2026-02-30").is_none());
    assert!(parse_iso_date("").is_none());
}
