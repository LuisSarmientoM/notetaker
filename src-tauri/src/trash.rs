//! Recoverable note deletion and calendar-month retention.

use crate::vault::{NoteFile, Vault, slash_path};
use chrono::{Datelike, NaiveDate};
use std::fs::{self, OpenOptions};
use std::io;
use std::path::Path;

pub(crate) const TRASH: &str = ".papelera";

fn invalid_directory(relative: &Path) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, format!(
        "{} must be a directory, not a symlink or other file", slash_path(relative)
    ))
}

fn ensure_directory(vault: &Vault, relative: &Path) -> io::Result<()> {
    let directory = vault.path().join(relative);
    match fs::create_dir(&directory) {
        Ok(()) => Ok(()),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
            if fs::symlink_metadata(&directory)?.is_dir() { Ok(()) } else { Err(invalid_directory(relative)) }
        }
        Err(err) => Err(err),
    }
}

pub(crate) fn move_to_trash(vault: &Vault, note: &NoteFile, today: NaiveDate) -> io::Result<String> {
    let mut parent = Path::new(TRASH).to_path_buf();
    ensure_directory(vault, &parent)?;
    parent.push(today.format("%Y-%m").to_string());
    ensure_directory(vault, &parent)?;
    if let Some(folder) = note.path.parent() {
        for component in folder.components() {
            parent.push(component);
            ensure_directory(vault, &parent)?;
        }
    }

    let source = vault.path().join(&note.path);
    let mut attempt = 1;
    loop {
        let name = if attempt == 1 { format!("{}.md", note.title) } else { format!("{} ({attempt}).md", note.title) };
        let relative = parent.join(name);
        let target = vault.path().join(&relative);
        // Reserve this name exclusively before renaming so simultaneous deletes
        // cannot overwrite each other's files (including a dangling symlink).
        match OpenOptions::new().write(true).create_new(true).open(&target) {
            Ok(reservation) => drop(reservation),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => {
                attempt += 1;
                continue;
            }
            Err(err) => return Err(err),
        }
        if let Err(err) = fs::rename(&source, &target) {
            let _ = fs::remove_file(&target);
            return Err(err);
        }
        return Ok(slash_path(&relative));
    }
}

fn month_start(name: &str) -> Option<NaiveDate> {
    let (year, month) = name.split_once('-')?;
    if year.len() != 4 || month.len() != 2 || !year.bytes().chain(month.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    NaiveDate::from_ymd_opt(year.parse().ok()?, month.parse().ok()?, 1)
}

/// Permanently removes past-month directories, leaving symlinks and other entries alone.
pub fn purge_trash(vault: &Vault, today: NaiveDate) -> io::Result<usize> {
    let relative = Path::new(TRASH);
    let trash = vault.path().join(relative);
    match fs::symlink_metadata(&trash) {
        Ok(metadata) if metadata.is_dir() => (),
        Ok(_) => return Err(invalid_directory(relative)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(err) => return Err(err),
    }

    let current = today.with_day(1).expect("every month has a first day");
    let mut removed = 0;
    for entry in fs::read_dir(trash)? {
        let entry = entry?;
        if entry.file_name().to_str().and_then(month_start).is_some_and(|month| month < current)
            && entry.file_type()?.is_dir()
        {
            // remove_dir_all does not follow symlinks within the directory.
            match fs::remove_dir_all(entry.path()) {
                Ok(()) => removed += 1,
                Err(err) if err.kind() == io::ErrorKind::NotFound => (), // Another process purged it.
                Err(err) => return Err(err),
            }
        }
    }
    Ok(removed)
}
