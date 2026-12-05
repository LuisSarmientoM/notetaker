//! Date-specific completions for recurring task lines, stored outside notes.

use crate::index::{self, Index, TaskHit};
use crate::{atomic, daily, vault::Vault};
use serde::Serialize;
use std::fs;
use std::io;
use std::path::Path;

const FOLDER: &str = ".notetaker";
const FILE: &str = "recurrentes.md";
const SEPARATOR: &str = " | ";

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Completion {
    pub date: String,
    pub title: String,
    pub text: String,
}

#[derive(Debug, Serialize)]
pub struct Listing {
    pub tasks: Vec<TaskHit>,
    pub completed: Vec<Completion>,
}

fn valid_date(date: &str) -> bool {
    daily::parse_iso_date(date).is_some_and(|parsed| parsed.format("%Y-%m-%d").to_string() == date)
}

fn require_date(date: &str) -> io::Result<()> {
    if valid_date(date) {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidInput, "fecha inválida: se esperaba YYYY-MM-DD"))
    }
}

fn parse_line(line: &str) -> Option<(&str, &str, &str)> {
    let (date, rest) = line.strip_prefix("- ")?.split_once(SEPARATOR)?;
    let (title, text) = rest.split_once(SEPARATOR)?;
    (valid_date(date) && valid_identity(title, text)).then_some((date, title, text))
}

fn valid_identity(title: &str, text: &str) -> bool {
    // The title cannot contain pipes (vault title rules). The final field can,
    // and its whitespace is significant.
    !title.trim().is_empty() && !title.contains(['|', '\n', '\r'])
        && !text.trim().is_empty() && !text.contains(['\n', '\r'])
}

fn check_folder(folder: &Path) -> io::Result<()> {
    if fs::symlink_metadata(folder)?.is_dir() {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::InvalidData, ".notetaker no es una carpeta"))
    }
}

fn read_ledger(folder: &Path) -> io::Result<String> {
    let path = folder.join(FILE);
    match check_folder(folder).and_then(|()| fs::symlink_metadata(&path)) {
        Ok(metadata) if metadata.is_file() => fs::read_to_string(path),
        Ok(_) => Err(io::Error::new(io::ErrorKind::InvalidData, "recurrentes.md no es un archivo regular")),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(err) => Err(err),
    }
}

/// All pending recurring lines, and stored completions within the inclusive range.
pub fn list(index: &Index, vault: &Vault, from: &str, to: &str) -> Result<Listing, index::Error> {
    require_date(from)?;
    require_date(to)?;
    let completed = read_ledger(&vault.path().join(FOLDER))?.lines()
        .filter_map(parse_line)
        .filter(|(date, _, _)| (from..=to).contains(date))
        .map(|(date, title, text)| Completion { date: date.into(), title: title.into(), text: text.into() })
        .collect();
    Ok(Listing { tasks: index.recurring_tasks()?, completed })
}

/// Set one occurrence by its date, note title and exact task text. The backend
/// serializes these read/modify/write operations with the active-vault lock.
pub fn set_done(vault: &Vault, date: &str, title: &str, text: &str, done: bool) -> io::Result<()> {
    require_date(date)?;
    if !valid_identity(title, text) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "título o tarea no válidos"));
    }
    let folder = vault.path().join(FOLDER);
    let mut content = read_ledger(&folder)?;
    let matches = |line: &str| parse_line(line) == Some((date, title, text));
    if content.lines().any(matches) == done {
        return Ok(());
    }
    if done {
        match fs::create_dir(&folder) {
            Ok(()) => (),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => check_folder(&folder)?,
            Err(err) => return Err(err),
        }
        if !content.is_empty() && !content.ends_with('\n') {
            content.push('\n');
        }
        content.push_str(&format!("- {date}{SEPARATOR}{title}{SEPARATOR}{text}\n"));
    } else {
        // Keep untouched lines byte-for-byte, including any handwritten comments.
        content = content.split_inclusive('\n')
            .filter(|raw| !raw.lines().next().is_some_and(matches))
            .collect();
    }
    atomic::write(&folder.join(FILE), content.as_bytes(), true)?;
    Ok(())
}
