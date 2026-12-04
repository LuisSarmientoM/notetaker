use chrono::NaiveDate;
use notetaker_lib::{daily::daily_location, vault::Vault};
use std::fs;
use tempfile::tempdir;

const MAX_ATTACHMENT_BYTES: usize = 25 * 1024 * 1024;

fn december() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 12, 3).unwrap()
}

#[test]
fn formats_daily_location_with_zero_padding() {
    assert_eq!(daily_location(december()), ("Diario/2026/12".into(), "03-12-2026".into()));
    let january = NaiveDate::from_ymd_opt(2026, 1, 9).unwrap();
    assert_eq!(daily_location(january), ("Diario/2026/01".into(), "09-01-2026".into()));
}

#[test]
fn opens_existing_daily_note_without_altering_it_or_creating_folders() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let original = vault.create_in("Journal/Old", "03-12-2026", "original").unwrap();

    let (note, created) = vault.open_or_create_daily(december(), "replacement").unwrap();

    assert!(!created);
    assert_eq!(note, original);
    assert_eq!(vault.read(&note.title).unwrap(), "original");
    assert_eq!(vault.list().unwrap(), vec![original]);
    assert!(!dir.path().join("Diario").exists());
}

#[test]
fn creates_daily_note_in_year_and_month_folders() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());

    let (note, created) = vault.open_or_create_daily(december(), "new content").unwrap();

    assert!(created);
    assert_eq!(note.title, "03-12-2026");
    assert_eq!(note.rel_path(), "Diario/2026/12/03-12-2026.md");
    assert_eq!(fs::read_to_string(dir.path().join(note.rel_path())).unwrap(), "new content");
    assert_eq!(vault.resolve(&note.title).unwrap(), note);
}

#[cfg(unix)]
#[test]
fn daily_creation_rejects_a_symlinked_destination_folder() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.path().join("Diario")).unwrap();
    let vault = Vault::new(dir.path());

    let result = vault.open_or_create_daily(december(), "body");
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    assert_eq!(result.unwrap_err().to_string(),
        "invalid folder \"Diario/2026/12\": segment \"Diario\" is a symbolic link");
    assert!(vault.list().unwrap().is_empty());
}

#[test]
fn saves_timestamped_attachments_with_lowercase_extensions_and_no_clobber() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let now = december().and_hms_opt(22, 52, 51).unwrap();

    for (extension, filename, bytes) in [
        ("PNG", "pasted-20261203-225251.png", b"1"),
        ("png", "pasted-20261203-225251-2.png", b"2"),
        ("Png", "pasted-20261203-225251-3.png", b"3"),
        ("JPG", "pasted-20261203-225251.jpg", b"4"),
        ("JPEG", "pasted-20261203-225251.jpeg", b"5"),
        ("GIF", "pasted-20261203-225251.gif", b"6"),
        ("WEBP", "pasted-20261203-225251.webp", b"7"),
    ] {
        let path = vault.save_attachment(bytes, extension, now).unwrap();
        assert_eq!(path, format!("attachments/{filename}"));
    }
    let mut contents: Vec<_> = fs::read_dir(dir.path().join("attachments"))
        .unwrap()
        .map(|entry| fs::read(entry.unwrap().path()).unwrap())
        .collect();
    contents.sort();
    assert_eq!(contents, [b"1", b"2", b"3", b"4", b"5", b"6", b"7"]);
}

#[test]
fn rejects_invalid_attachments_without_writing_anything() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let now = december().and_hms_opt(22, 52, 51).unwrap();
    let oversized = vec![0; MAX_ATTACHMENT_BYTES + 1];

    for (bytes, extension, error) in [
        (&b"image"[..], "svg", "unsupported attachment extension \"svg\"; expected png, jpg, jpeg, gif, or webp"),
        (&b"image"[..], "", "unsupported attachment extension \"\"; expected png, jpg, jpeg, gif, or webp"),
        (&b"image"[..], "../png", "unsupported attachment extension \"../png\"; expected png, jpg, jpeg, gif, or webp"),
        (&b""[..], "png", "attachment cannot be empty"),
        (oversized.as_slice(), "png", "attachment exceeds 25 MiB"),
    ] {
        assert_eq!(vault.save_attachment(bytes, extension, now).unwrap_err().to_string(), error);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
}

#[cfg(unix)]
#[test]
fn rejects_an_attachment_directory_symlink_without_writing_outside_the_vault() {
    let dir = tempdir().unwrap();
    let outside = tempdir().unwrap();
    let link = dir.path().join("attachments");
    std::os::unix::fs::symlink(outside.path(), &link).unwrap();
    let vault = Vault::new(dir.path());
    let now = december().and_hms_opt(22, 52, 51).unwrap();

    let error = vault.save_attachment(b"image", "png", now).unwrap_err();

    assert_eq!(error.to_string(), "attachments must be a directory, not a symlink or other file");
    assert_eq!(fs::read_link(link).unwrap(), outside.path());
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}

#[test]
fn accepts_an_attachment_of_exactly_25_mib() {
    let dir = tempdir().unwrap();
    let vault = Vault::new(dir.path());
    let bytes = vec![1; MAX_ATTACHMENT_BYTES];
    let now = december().and_hms_opt(22, 52, 51).unwrap();

    let path = vault.save_attachment(&bytes, "png", now).unwrap();

    assert_eq!(fs::read(dir.path().join(path)).unwrap(), bytes);
}
