use notetaker_lib::{index::Index, recurring, tasks, vault::Vault};
use std::fs;
use std::io::ErrorKind;
use tempfile::tempdir;

#[test]
fn parses_only_valid_trailing_rules_without_changing_task_text_or_checked_state() {
    let cases = [
        ("Hacer aseo @cada miércoles", Some("semana:3"), false),
        ("Limpiar @CADA MIÉRCOLES, sábado y DOMINGO  ", Some("semana:3,6,7"), false),
        ("lavar @cada jueves y lunes", Some("semana:1,4"), false),
        ("llamar @cada lunes, miércoles y viernes", Some("semana:1,3,5"), false),
        ("jugar @cada martes,sabado,lunes", Some("semana:1,2,6"), false),
        ("Comer @cada día", Some("dia"), false),
        ("Comer @cada dia", Some("dia"), false),
        ("Escribir @cada @cada día", Some("dia"), false),
        ("Comer @cada día", Some("dia"), false),
        ("Pagar @cada mes 15", Some("mes:15"), false),
        ("Pagar @cada mes 1", Some("mes:1"), false),
        ("Pagar @cada mes 31", Some("mes:31"), false),
        ("Terminado @cada miercoles", Some("semana:3"), true),
        ("mal @cada mes 0", None, false),
        ("mal @cada mes 32", None, false),
        ("mal @cada mes +1", None, false),
        ("mal @cada lunes jueves", None, false),
        ("mal @cada lunes y", None, false),
        ("mal @cada lunes,,jueves", None, false),
        ("mal @cada lunes ocasional", None, false),
        ("mal @cada año", None, false),
        ("mal @cada", None, false),
        ("mal@cada día", None, false),
    ];
    for (text, repeat, done) in cases {
        let found = tasks::extract(&format!("- [{}] {text}\n", if done { 'x' } else { ' ' }));
        assert_eq!(found.len(), 1, "{text}");
        let task = &found[0];
        assert_eq!((&*task.text, task.repeat.as_deref(), task.done), (text, repeat, done));
        assert_eq!((task.line, task.body_line, &task.due), (1, 1, &None));
    }
}

#[test]
fn rebuilds_schema_seven_and_lists_only_pending_recurring_tasks_and_in_range_completions() {
    let dir = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    fs::create_dir(dir.path().join("Plantillas")).unwrap();
    fs::write(dir.path().join("Casa.md"), "- [ ] Pagar @2026-12-05\n").unwrap();
    let index = Index::open(data.path(), vault.path()).unwrap();
    let path = index.path().to_owned();
    drop(index);
    rusqlite::Connection::open(&path).unwrap()
        .execute_batch("ALTER TABLE tasks DROP COLUMN repeat; PRAGMA user_version = 7;").unwrap();
    fs::write(dir.path().join("Casa.md"), "- [ ] Pagar @2026-12-05\n- [ ] Hacer aseo @cada miércoles\n- [x] Terminado @cada día\n- [ ] mal @cada mes 32\n").unwrap();
    fs::write(dir.path().join("Plantillas/Diario.md"), "- [ ] Plantilla @cada día\n").unwrap();
    let text = "Hacer aseo @cada miércoles";
    for date in ["2026-12-02", "2026-12-09", "2026-12-16", "2026-12-23"] {
        recurring::set_done(&vault, date, "Casa", text, true).unwrap();
    }

    let index = Index::open(data.path(), vault.path()).unwrap();
    let result = recurring::list(&index, &vault, "2026-12-09", "2026-12-16").unwrap();
    assert_eq!(result.tasks, vec![notetaker_lib::index::TaskHit {
        title: "Casa".into(), folder: "".into(), line: 2, body_line: 2, done: false,
        text: text.into(), due: None, repeat: Some("semana:3".into()),
    }]);
    assert_eq!(result.completed, ["2026-12-09", "2026-12-16"].map(|date| recurring::Completion {
        date: date.into(), title: "Casa".into(), text: text.into(),
    }));
    let dated = index.dated_tasks("2026-12-01", "2026-12-31").unwrap();
    assert_eq!(dated, vec![notetaker_lib::index::TaskHit {
        title: "Casa".into(), folder: "".into(), line: 1, body_line: 1, done: false,
        text: "Pagar @2026-12-05".into(), due: Some("2026-12-05".into()), repeat: None,
    }]);
    let hits = index.tasks("hechas").unwrap();
    assert_eq!(hits.iter().map(|hit| (hit.line, hit.done, hit.text.as_str())).collect::<Vec<_>>(), vec![
        (1, false, "Pagar @2026-12-05"), (2, false, text), (3, true, "Terminado @cada día"),
        (4, false, "mal @cada mes 32"),
    ]);

    let file = dir.path().join(".notetaker/recurrentes.md");
    let saved = fs::read(&file).unwrap();
    tasks::set_task(&vault, "Casa", 1, Some("Pagar @2026-12-05"), true, "app").unwrap();
    let note = tasks::extract(&vault.read("Casa").unwrap());
    assert_eq!((note[0].done, note[0].text.as_str(), note[0].due.as_deref()),
        (true, "Pagar @2026-12-05", Some("2026-12-05")));
    assert_eq!((note[1].done, note[1].text.as_str()), (false, text));
    assert_eq!(fs::read(&file).unwrap(), saved);
}

#[test]
fn per_date_completion_round_trips_exact_text_and_unsets_without_touching_the_note() {
    let dir = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let file = dir.path().join(".notetaker/recurrentes.md");
    let note = dir.path().join("Casa.md");
    let text = "Aseo | patio @cada miércoles  ";
    let body = format!("- [ ] {text}\n");
    fs::write(&note, &body).unwrap();
    let mut index = Index::open(data.path(), vault.path()).unwrap();
    assert!(recurring::list(&index, &vault, "2026-12-01", "2026-12-31").unwrap().completed.is_empty());
    recurring::set_done(&vault, "2026-12-09", "Casa", text, false).unwrap();
    assert!(!file.parent().unwrap().exists());

    recurring::set_done(&vault, "2026-12-09", "Casa", text, true).unwrap();
    recurring::set_done(&vault, "2026-12-16", "Casa", text, true).unwrap();
    recurring::set_done(&vault, "2026-12-09", "Casa", text, true).unwrap();
    let first = format!("- 2026-12-09 | Casa | {text}\n");
    let second = format!("- 2026-12-16 | Casa | {text}\n");
    let malformed = "malformed\n- 2026-02-30 | Casa | inválida\n";
    assert_eq!(fs::read_to_string(&file).unwrap(), format!("{first}{second}"));
    fs::write(&file, format!("{first}{malformed}{second}")).unwrap();

    let read = recurring::list(&index, &vault, "2026-01-01", "2026-12-31").unwrap();
    assert_eq!(read.completed, ["2026-12-09", "2026-12-16"].map(|date| recurring::Completion {
        date: date.into(), title: "Casa".into(), text: text.into(),
    }));
    assert!(!read.tasks[0].done);
    recurring::set_done(&vault, "2026-12-09", "Casa", text, false).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), format!("{malformed}{second}"));
    assert_eq!(recurring::list(&index, &vault, "2026-12-09", "2026-12-09").unwrap().completed, vec![]);
    assert_eq!(fs::read_to_string(&note).unwrap(), body);
    assert_eq!(vault.list().unwrap().into_iter().map(|n| n.title).collect::<Vec<_>>(), vec!["Casa"]);
    let changes = notetaker_lib::watcher::reindex_paths(
        &vault, &mut index, &mut Default::default(), &[file.parent().unwrap().to_owned(), file],
    ).unwrap();
    assert_eq!(changes, Default::default());
}

#[test]
fn rejects_non_iso_dates_without_creating_or_changing_the_completion_file() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let file = dir.path().join(".notetaker/recurrentes.md");
    let text = "Aseo @cada día";
    for date in ["", "09-12-2026", "2026-12-9", "2026-02-30"] {
        let error = recurring::set_done(&vault, date, "Casa", text, true).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidInput);
        assert_eq!(error.to_string(), "fecha inválida: se esperaba YYYY-MM-DD");
        assert!(!file.parent().unwrap().exists());
    }
    recurring::set_done(&vault, "2026-12-09", "Casa", text, true).unwrap();
    let before = fs::read(&file).unwrap();
    let error = recurring::set_done(&vault, "2026-12-9", "Casa", text, false).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidInput);
    assert_eq!(error.to_string(), "fecha inválida: se esperaba YYYY-MM-DD");
    assert_eq!(fs::read(&file).unwrap(), before);
}
