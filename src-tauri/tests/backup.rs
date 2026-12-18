use assert_cmd::Command;
use chrono::{DateTime, Duration, TimeZone, Utc};
use flate2::read::GzDecoder;
use notetaker_lib::{backup, config};
use std::{fs, path::{Path, PathBuf}};
use tempfile::{TempDir, tempdir};

fn now() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 6, 21, 12, 30, 45).unwrap()
}

fn write(path: &Path, bytes: &[u8]) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, bytes).unwrap();
}

struct Fixture {
    _root: TempDir,
    vault: PathBuf,
    backups: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let root = tempdir().unwrap();
        let vault = root.path().join("My vault");
        let backups = root.path().join("backups");
        fs::create_dir(&vault).unwrap();
        Self { _root: root, vault, backups }
    }

    fn filename(&self, now: DateTime<Utc>) -> String {
        format!("{}{}.tar.gz", backup::archive_prefix(&self.vault).unwrap(), now.format("%Y-%m-%d_%H%M%S%.3f"))
    }
}

#[test]
fn backup_is_due_if_missing_or_at_least_24_hours_old() {
    let f = Fixture::new();
    assert!(backup::is_due(&f.vault, &f.backups, now()).unwrap());
    assert!(!f.backups.exists());

    let old = now() - Duration::hours(24);
    write(&f.backups.join(f.filename(old)), b"old");
    assert!(backup::is_due(&f.vault, &f.backups, now()).unwrap());

    let recent = old + Duration::seconds(1);
    write(&f.backups.join(f.filename(recent)), b"recent");
    assert!(!backup::is_due(&f.vault, &f.backups, now()).unwrap());
    assert_eq!(fs::read_dir(&f.backups).unwrap().count(), 2);
}

#[test]
fn backup_round_trips_vault_data_but_not_trash() {
    let f = Fixture::new();
    let included: &[(&str, &[u8])] = &[
        ("note.md", b"# Note\n"),
        ("folders/nested/another.md", b"nested content\n"),
        ("attachments/binary.png", &[0, 255, 42, 128]),
        (".notetaker/recordatorios.md", b"- reminder\n"),
        (".notetaker/recurrentes.md", b"- recurring\n"),
        ("attachments/example.sqlite", b"not the app cache"),
        ("exports/index-0123456789abcdef.sqlite", b"user export named like the app index"),
        ("exports/index-0123456789abcdef.sqlite-wal", b"user wal"),
    ];
    for (name, bytes) in included {
        write(&f.vault.join(name), bytes);
    }
    fs::create_dir(f.vault.join("empty")).unwrap();
    write(&f.vault.join(".papelera/2026-06/deleted.md"), b"trash");

    let archive = backup::create(&f.vault, &f.backups, now()).unwrap();
    assert_eq!(archive, f.backups.canonicalize().unwrap().join(f.filename(now())));
    assert_eq!(fs::read_dir(&f.backups).unwrap().count(), 1);

    let restored = tempdir().unwrap();
    tar::Archive::new(GzDecoder::new(fs::File::open(archive).unwrap()))
        .unpack(restored.path()).unwrap();
    for (name, bytes) in included {
        assert_eq!(fs::read(restored.path().join(name)).unwrap(), *bytes);
    }
    assert!(restored.path().join("empty").is_dir());
    assert!(!restored.path().join(".papelera").exists());
}

#[test]
fn backup_retains_seven_newest_only_for_the_current_vault() {
    let f = Fixture::new();
    for days in [4, 9, 2, 8, 5, 1, 7, 3, 6] {
        write(&f.backups.join(f.filename(now() - Duration::days(days))), b"own backup");
    }
    let unrelated = [
        "Other vault-2026-06-02_123045.tar.gz",
        "My vault-Other-2026-06-02_123045.tar.gz",
        "My vault-2026-06-02_123045.tar.gz",
        "My vault-2026-02-30_123045.tar.gz",
        "My vault-2026-06-02_123045.tar.gz.tmp",
        "readme.txt",
    ];
    for name in unrelated {
        write(&f.backups.join(name), name.as_bytes());
    }
    let matching_directory = f.backups.join(f.filename(now() - Duration::days(30)));
    fs::create_dir(&matching_directory).unwrap();

    assert!(backup::create(&f.vault, &f.backups, now()).unwrap().is_file());
    for days in 0..=9 {
        assert_eq!(
            f.backups.join(f.filename(now() - Duration::days(days))).is_file(),
            days < 7,
            "backup {days} days old",
        );
    }
    for name in unrelated {
        assert_eq!(fs::read(f.backups.join(name)).unwrap(), name.as_bytes());
    }
    assert!(matching_directory.is_dir());
    assert_eq!(fs::read_dir(&f.backups).unwrap().count(), 7 + unrelated.len() + 1);
}

#[test]
fn backup_rejects_a_destination_inside_the_vault_without_writing() {
    let f = Fixture::new();
    let inside = f.vault.join("nested/backups");
    let err = backup::create(&f.vault, &inside, now()).unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::InvalidInput);
    assert!(!f.vault.join("nested").exists());
}

#[test]
fn notes_backup_prints_the_created_archive_path() {
    let f = Fixture::new();
    write(&f.vault.join("note.md"), b"# Note\n");
    let home = tempdir().unwrap();
    let output = Command::cargo_bin("sarmu-notes").unwrap()
        .env("HOME", home.path())
        .env("XDG_DATA_HOME", home.path())
        .arg("--vault").arg(&f.vault).arg("backup")
        .assert().success().stderr("");
    let stdout = std::str::from_utf8(&output.get_output().stdout).unwrap();
    let archive = Path::new(stdout.strip_suffix('\n').unwrap());
    assert!(archive.is_absolute());
    assert!(archive.is_file());
    assert!(archive.starts_with(home.path().canonicalize().unwrap()));
    assert!(archive.parent().unwrap().ends_with(Path::new(config::APP_IDENTIFIER).join("backups")));
    let filename = archive.file_name().unwrap().to_str().unwrap();
    let timestamp = filename.strip_prefix(&backup::archive_prefix(&f.vault).unwrap()).unwrap().strip_suffix(".tar.gz").unwrap();
    assert_eq!(chrono::NaiveDateTime::parse_from_str(timestamp, "%Y-%m-%d_%H%M%S%.3f")
        .unwrap().format("%Y-%m-%d_%H%M%S%.3f").to_string(), timestamp);
    assert_eq!(fs::read_dir(archive.parent().unwrap()).unwrap().count(), 1);
    assert_eq!(fs::read_dir(&f.vault).unwrap().count(), 1);
}

#[test]
fn backup_retention_never_touches_another_vault_with_the_same_folder_name() {
    let f = Fixture::new();
    let twin = f._root.path().join("elsewhere").join("My vault");
    fs::create_dir_all(&twin).unwrap();
    let twin_prefix = backup::archive_prefix(&twin).unwrap();
    assert_ne!(twin_prefix, backup::archive_prefix(&f.vault).unwrap());
    let twin_backups: Vec<_> = (1..=9)
        .map(|days| f.backups.join(format!("{twin_prefix}{}.tar.gz", (now() - Duration::days(days)).format("%Y-%m-%d_%H%M%S%.3f"))))
        .collect();
    for path in &twin_backups {
        write(path, b"twin backup");
    }
    assert!(backup::is_due(&f.vault, &f.backups, now()).unwrap());
    backup::create(&f.vault, &f.backups, now()).unwrap();
    for path in &twin_backups {
        assert!(path.is_file(), "{} was deleted", path.display());
    }
}

#[test]
fn backups_in_the_same_second_keep_both_and_never_overwrite() {
    let f = Fixture::new();
    write(&f.vault.join("note.md"), b"before");
    let first = backup::create(&f.vault, &f.backups, now()).unwrap();
    write(&f.vault.join("note.md"), b"after");
    let second = backup::create(&f.vault, &f.backups, now() + Duration::milliseconds(1)).unwrap();
    assert_ne!(first, second);
    let original = fs::read(&first).unwrap();
    let again = backup::create(&f.vault, &f.backups, now()).unwrap_err();
    assert_eq!(again.kind(), std::io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&first).unwrap(), original);
    assert_eq!(fs::read_dir(&f.backups).unwrap().count(), 2);
}

#[cfg(unix)]
#[test]
fn backup_preserves_symbolic_links() {
    let f = Fixture::new();
    write(&f.vault.join("real/note.md"), b"real");
    std::os::unix::fs::symlink("real/note.md", f.vault.join("linked.md")).unwrap();
    std::os::unix::fs::symlink("real", f.vault.join("linked-dir")).unwrap();
    let archive = backup::create(&f.vault, &f.backups, now()).unwrap();
    let restored = tempdir().unwrap();
    tar::Archive::new(GzDecoder::new(fs::File::open(archive).unwrap()))
        .unpack(restored.path()).unwrap();
    assert_eq!(fs::read_link(restored.path().join("linked.md")).unwrap(), Path::new("real/note.md"));
    assert_eq!(fs::read_link(restored.path().join("linked-dir")).unwrap(), Path::new("real"));
    assert_eq!(fs::read(restored.path().join("linked.md")).unwrap(), b"real");
}
