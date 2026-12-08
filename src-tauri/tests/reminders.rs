use chrono::NaiveDate;
use notetaker_lib::{reminders::{self, Reminder}, vault::Vault};
use std::{collections::HashSet, fs, io::ErrorKind};
use tempfile::tempdir;

const TODAY: &str = "2026-12-05";
const FILE: &str = ".notetaker/recordatorios.md";

fn reminder(date: &str, time: &str, text: &str) -> Reminder {
    Reminder { date: date.into(), time: time.into(), text: text.into(), done: false, copy: 0 }
}

fn second(reminder: Reminder) -> Reminder {
    Reminder { copy: 1, ..reminder }
}

fn done(date: &str, time: &str, text: &str) -> Reminder {
    Reminder { done: true, ..reminder(date, time, text) }
}

#[test]
fn lists_only_valid_lines_in_inclusive_date_and_time_order() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    assert!(reminders::list(&vault, TODAY, TODAY).unwrap().is_empty());
    assert!(!dir.path().join(".notetaker").exists());
    fs::create_dir(dir.path().join(".notetaker")).unwrap();
    fs::write(dir.path().join(FILE), b"# Manual\r\n- 2026-12-06 00:00 Next\r\n- 2026-12-01 23:59 Start\n\
        - 2026-12-05 10:00 Pagar la luz\n- 2026-12-05 08:00 Early\n- 2026-12-05 10:00 Same time\n\
        - 2026-12-5 10:00 Nope\n- 2026-02-30 10:00 Nope\n- 2026-12-05 24:00 Nope\n\
        - 2026-12-05 8:00 Nope\n- 2026-12-05 10:60 Nope\n- 2026-12-05 10:00  \n\
        - 2026-12-05 10:00 Invalid \xff\n- 2026-11-30 23:59 Previous\n- 2026-12-05 23:59 End").unwrap();

    assert_eq!(reminders::list(&vault, "2026-12-01", TODAY).unwrap(), [
        reminder("2026-12-01", "23:59", "Start"),
        reminder(TODAY, "08:00", "Early"),
        reminder(TODAY, "10:00", "Pagar la luz"),
        reminder(TODAY, "10:00", "Same time"),
        reminder(TODAY, "23:59", "End"),
    ]);
    assert_eq!(reminders::list(&vault, "2026-12-06", "2026-12-06").unwrap(), [
        reminder("2026-12-06", "00:00", "Next"),
    ]);
}

#[test]
fn adds_and_removes_without_touching_notes_or_other_ledger_bytes() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let file = dir.path().join(FILE);
    let note = dir.path().join("Casa.md");
    let body = b"- [ ] Pagar la luz @2026-12-05\r\n";
    fs::write(&note, body).unwrap();
    reminders::remove(&vault, TODAY, "10:00", "Pagar la luz").unwrap();
    assert!(!file.parent().unwrap().exists());

    reminders::add(&vault, TODAY, "10:00", "Pagar la luz").unwrap();
    let line = b"- 2026-12-05 10:00 Pagar la luz\n";
    assert_eq!(fs::read(&file).unwrap(), line);

    let before = b"\xffmalformed\r\n- 2026-12-05 10:00 Pagar la luz\r\n- 2026-12-05 10:00 Pagar la luz\n\
        - 2026-12-05 10:00 Pagar la luz  \n# no newline";
    fs::write(&file, before).unwrap();
    reminders::add(&vault, TODAY, "10:00", "Pagar la luz").unwrap();
    assert_eq!(fs::read(&file).unwrap(), before);
    reminders::remove(&vault, TODAY, "10:00", "Pagar la luz").unwrap();
    let after = b"\xffmalformed\r\n- 2026-12-05 10:00 Pagar la luz\n- 2026-12-05 10:00 Pagar la luz  \n# no newline";
    assert_eq!(fs::read(&file).unwrap(), after);
    reminders::add(&vault, TODAY, "11:15", "Llamar a Ana").unwrap();
    assert_eq!(fs::read(&file).unwrap(), [after.as_slice(), b"\n- 2026-12-05 11:15 Llamar a Ana\n"].concat());
    assert_eq!(fs::read(&note).unwrap(), body);
    assert_eq!(vault.list().unwrap().into_iter().map(|n| n.title).collect::<Vec<_>>(), ["Casa"]);
}

#[test]
fn invalid_input_does_not_create_or_change_the_ledger() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let file = dir.path().join(FILE);
    let cases = [
        ("2026-02-30", "10:00", "Text", "fecha inválida: se esperaba YYYY-MM-DD"),
        ("2026-12-5", "10:00", "Text", "fecha inválida: se esperaba YYYY-MM-DD"),
        (TODAY, "24:00", "Text", "hora inválida: se esperaba HH:MM"),
        (TODAY, "10:60", "Text", "hora inválida: se esperaba HH:MM"),
        (TODAY, "9:05", "Text", "hora inválida: se esperaba HH:MM"),
        (TODAY, "10:00", "  ", "texto del recordatorio no válido"),
        (TODAY, "10:00", "a\nb", "texto del recordatorio no válido"),
        (TODAY, "10:00", "a\rb", "texto del recordatorio no válido"),
    ];
    for existing in [false, true] {
        if existing {
            reminders::add(&vault, TODAY, "10:00", "Text").unwrap();
        }
        let before = fs::read(&file).ok();
        for (date, time, text, message) in cases {
            for result in [reminders::add(&vault, date, time, text), reminders::remove(&vault, date, time, text)] {
                let error = result.unwrap_err();
                assert_eq!(error.kind(), ErrorKind::InvalidInput);
                assert_eq!(error.to_string(), message);
            }
            assert_eq!(fs::read(&file).ok(), before);
            assert_eq!(file.parent().unwrap().exists(), existing);
        }
        for (from, to) in [("2026-12-5", TODAY), (TODAY, "2026-02-30")] {
            let error = reminders::list(&vault, from, to).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidInput);
            assert_eq!(error.to_string(), "fecha inválida: se esperaba YYYY-MM-DD");
        }
    }
}

#[test]
fn due_reminders_are_today_at_or_after_vault_opening_and_not_already_fired() {
    let date = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
    let start = date.and_hms_opt(9, 0, 1).unwrap();
    let now = date.and_hms_opt(10, 0, 0).unwrap();
    let due = reminder(TODAY, "10:00", "Due right now");
    let already_fired = reminder(TODAY, "09:50", "Fired");
    let entries = [
        reminder("2026-12-04", "23:59", "Yesterday"),
        reminder(TODAY, "09:00", "Past when vault opened"),
        already_fired.clone(),
        due.clone(),
        due.clone(),
        reminder(TODAY, "10:01", "Future"),
        reminder("2026-12-06", "00:00", "Tomorrow"),
    ];
    let mut fired = HashSet::from([already_fired]);
    assert_eq!(reminders::due_now(&entries, now, start, &fired), [&due]);
    // Opening exactly on the minute does not make it a past reminder.
    assert_eq!(reminders::due_now(&entries, now, now, &fired), [&due]);
    fired.insert(due);
    assert!(reminders::due_now(&entries, now, start, &fired).is_empty());
    assert!(reminders::due_now(&entries, now, now + chrono::TimeDelta::seconds(1), &HashSet::new()).is_empty());
}

#[cfg(unix)]
#[test]
fn refuses_symlinked_folders_and_files_without_touching_the_destination() {
    use std::os::unix::fs::symlink;

    let outside = tempdir().unwrap();
    let target = outside.path().join("recordatorios.md");
    let initial = b"- 2026-12-05 10:00 Text\n";
    fs::write(&target, initial).unwrap();

    for link_folder in [true, false] {
        let dir = tempdir().unwrap();
        let vault = Vault::new(dir.path());
        let folder = dir.path().join(".notetaker");
        if link_folder {
            symlink(outside.path(), &folder).unwrap();
        } else {
            fs::create_dir(&folder).unwrap();
            symlink(&target, dir.path().join(FILE)).unwrap();
        }
        let error = reminders::list(&vault, TODAY, TODAY).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidData);
        for result in [reminders::add(&vault, TODAY, "12:00", "New"), reminders::remove(&vault, TODAY, "10:00", "Text")] {
            let error = result.unwrap_err();
            assert_eq!(error.kind(), ErrorKind::InvalidData);
            assert_eq!(error.to_string(), if link_folder { ".notetaker no es una carpeta" } else { "recordatorios.md no es un archivo regular" });
        }
        assert_eq!(fs::read(&target).unwrap(), initial);
        assert!(fs::symlink_metadata(if link_folder { folder } else { dir.path().join(FILE) }).unwrap().is_symlink());
    }
}

#[test]
fn marks_reminders_done_and_pending_in_place_keeping_other_bytes() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let file = dir.path().join(FILE);
    fs::create_dir(dir.path().join(".notetaker")).unwrap();
    fs::write(&file, b"# Manual\r\n- 2026-12-05 10:00 Pagar la luz\r\n- 2026-12-05 10:00 Pagar la luz\n- [ ] 2026-12-06 08:00 Old style").unwrap();

    reminders::set_done(&vault, TODAY, "10:00", "Pagar la luz", 0, true).unwrap();
    assert_eq!(fs::read(&file).unwrap(),
        b"# Manual\r\n- [x] 2026-12-05 10:00 Pagar la luz\r\n- 2026-12-05 10:00 Pagar la luz\n- [ ] 2026-12-06 08:00 Old style");
    assert_eq!(reminders::list(&vault, TODAY, "2026-12-06").unwrap(), [
        done(TODAY, "10:00", "Pagar la luz"),
        second(reminder(TODAY, "10:00", "Pagar la luz")),
        reminder("2026-12-06", "08:00", "Old style"),
    ]);
    // Marking an already done reminder again changes nothing; adding it again does not duplicate it.
    reminders::set_done(&vault, "2026-12-06", "08:00", "Old style", 0, true).unwrap();
    reminders::set_done(&vault, "2026-12-06", "08:00", "Old style", 0, true).unwrap();
    reminders::add(&vault, "2026-12-06", "08:00", "Old style").unwrap();
    assert_eq!(fs::read(&file).unwrap(),
        b"# Manual\r\n- [x] 2026-12-05 10:00 Pagar la luz\r\n- 2026-12-05 10:00 Pagar la luz\n- [x] 2026-12-06 08:00 Old style");

    reminders::set_done(&vault, "2026-12-06", "08:00", "Old style", 0, false).unwrap();
    reminders::set_done(&vault, TODAY, "10:00", "Pagar la luz", 0, false).unwrap();
    assert_eq!(fs::read(&file).unwrap(),
        b"# Manual\r\n- 2026-12-05 10:00 Pagar la luz\r\n- 2026-12-05 10:00 Pagar la luz\n- 2026-12-06 08:00 Old style");

    // A done reminder is removed like a pending one.
    reminders::set_done(&vault, "2026-12-06", "08:00", "Old style", 0, true).unwrap();
    reminders::remove(&vault, "2026-12-06", "08:00", "Old style").unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"# Manual\r\n- 2026-12-05 10:00 Pagar la luz\r\n- 2026-12-05 10:00 Pagar la luz\n");

    let before = fs::read(&file).unwrap();
    let missing = reminders::set_done(&vault, TODAY, "11:00", "Nope", 0, true).unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    assert_eq!(missing.to_string(), "recordatorio no encontrado");
    let invalid = reminders::set_done(&vault, TODAY, "24:00", "Nope", 0, true).unwrap_err();
    assert_eq!(invalid.to_string(), "hora inválida: se esperaba HH:MM");
    assert_eq!(fs::read(&file).unwrap(), before);
}

#[test]
fn open_reminders_are_future_or_not_done() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let now = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap().and_hms_opt(10, 0, 30).unwrap();
    assert!(reminders::open(&vault, now).unwrap().is_empty());
    fs::create_dir(dir.path().join(".notetaker")).unwrap();
    fs::write(dir.path().join(FILE), b"- 2027-01-02 09:00 Next year\n- [x] 2026-12-01 08:00 Old done\n\
        - 2026-11-20 08:00 Old pending\n- [x] 2026-12-05 10:00 Done this minute\n- [x] 2026-12-05 09:59 Done before\n\
        - [x] 2026-12-06 07:00 Done ahead\n- 2026-12-05 09:00 Missed today\n").unwrap();
    assert_eq!(reminders::open(&vault, now).unwrap(), [
        reminder("2026-11-20", "08:00", "Old pending"),
        reminder(TODAY, "09:00", "Missed today"),
        done(TODAY, "10:00", "Done this minute"),
        done("2026-12-06", "07:00", "Done ahead"),
        reminder("2027-01-02", "09:00", "Next year"),
    ]);
}

#[test]
fn done_reminders_never_notify() {
    let date = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap();
    let now = date.and_hms_opt(10, 0, 0).unwrap();
    let entries = [done(TODAY, "10:00", "Already handled"), reminder(TODAY, "10:00", "Due")];
    assert_eq!(reminders::due_now(&entries, now, now, &HashSet::new()), [&entries[1]]);
}

#[test]
fn identical_duplicates_are_addressed_by_their_copy_number() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let file = dir.path().join(FILE);
    fs::create_dir(dir.path().join(".notetaker")).unwrap();
    let both = b"- 2026-12-05 10:00 Pagar\r\n- 2026-12-05 10:00 Pagar\n- 2026-12-05 09:00 Otro\n";
    fs::write(&file, both).unwrap();
    assert_eq!(reminders::list(&vault, TODAY, TODAY).unwrap(), [
        reminder(TODAY, "09:00", "Otro"),
        reminder(TODAY, "10:00", "Pagar"),
        second(reminder(TODAY, "10:00", "Pagar")),
    ]);

    // Completing the second copy changes only that line, and repeating it is a no-op.
    let marked = b"- 2026-12-05 10:00 Pagar\r\n- [x] 2026-12-05 10:00 Pagar\n- 2026-12-05 09:00 Otro\n";
    reminders::set_done(&vault, TODAY, "10:00", "Pagar", 1, true).unwrap();
    assert_eq!(fs::read(&file).unwrap(), marked);
    reminders::set_done(&vault, TODAY, "10:00", "Pagar", 1, true).unwrap();
    assert_eq!(fs::read(&file).unwrap(), marked);
    assert_eq!(reminders::list(&vault, TODAY, TODAY).unwrap()[1..], [
        reminder(TODAY, "10:00", "Pagar"),
        second(done(TODAY, "10:00", "Pagar")),
    ]);

    let missing = reminders::set_done(&vault, TODAY, "10:00", "Pagar", 2, true).unwrap_err();
    assert_eq!(missing.kind(), ErrorKind::NotFound);
    assert_eq!(missing.to_string(), "recordatorio no encontrado");
    assert_eq!(fs::read(&file).unwrap(), marked);

    // Removing a copy deletes exactly that line; a missing copy changes nothing.
    reminders::remove_copy(&vault, TODAY, "10:00", "Pagar", 2).unwrap();
    assert_eq!(fs::read(&file).unwrap(), marked);
    reminders::remove_copy(&vault, TODAY, "10:00", "Pagar", 1).unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"- 2026-12-05 10:00 Pagar\r\n- 2026-12-05 09:00 Otro\n");
}

#[test]
fn identical_copies_notify_once() {
    let now = NaiveDate::from_ymd_opt(2026, 12, 5).unwrap().and_hms_opt(10, 0, 0).unwrap();
    let entries = [reminder(TODAY, "10:00", "Due"), second(reminder(TODAY, "10:00", "Due"))];
    assert_eq!(reminders::due_now(&entries, now, now, &HashSet::new()), [&entries[0]]);
    assert!(reminders::due_now(&entries, now, now, &HashSet::from([entries[0].clone()])).is_empty());
    // A done first copy leaves the pending second copy to notify.
    let entries = [done(TODAY, "10:00", "Due"), second(reminder(TODAY, "10:00", "Due"))];
    assert_eq!(reminders::due_now(&entries, now, now, &HashSet::new()), [&entries[1]]);
}
