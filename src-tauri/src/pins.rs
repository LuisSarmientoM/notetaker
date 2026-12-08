//! Ordered pins in the vault's private Markdown ledger.

use crate::{atomic, hidden, vault::{Error, Vault, title_key, validate_title}};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::io;
use std::path::PathBuf;

pub(crate) const FILE: &str = "fijadas.md";

struct Ledger {
    folder: PathBuf,
    content: String,
}

impl Ledger {
    fn read(vault: &Vault) -> io::Result<Self> {
        let folder = hidden::folder(vault);
        let path = folder.join(FILE);
        let content = match hidden::check_folder(&folder).and_then(|()| fs::symlink_metadata(&path)) {
            Ok(metadata) if metadata.is_file() => fs::read_to_string(&path)?,
            Ok(_) => return Err(io::Error::new(io::ErrorKind::InvalidData, "fijadas.md no es un archivo regular")),
            Err(err) if err.kind() == io::ErrorKind::NotFound => String::new(),
            Err(err) => return Err(err),
        };
        Ok(Self { folder, content })
    }

    fn write(&self, updated: &str) -> io::Result<()> {
        if updated != self.content {
            hidden::ensure_folder(&self.folder)?;
            atomic::write(&self.folder.join(FILE), updated.as_bytes(), true)?;
        }
        Ok(())
    }

    fn lines(&self) -> impl Iterator<Item = &str> {
        self.content.split_inclusive('\n')
    }
}

fn line_ending(line: &str) -> &str {
    if line.ends_with("\r\n") { "\r\n" }
    else if line.ends_with('\n') { "\n" }
    else { "" }
}

fn entry(line: &str) -> Option<&str> {
    let line = line.strip_suffix(line_ending(line))?;
    let title = line.trim().strip_prefix("- [[")?.strip_suffix("]]")?;
    validate_title(title).ok().filter(|title| !title.contains(['\r', '\n']))
}

fn entry_line(title: &str, ending: &str) -> String {
    format!("- [[{title}]]{ending}")
}

fn check_entry_title(title: &str) -> Result<(), Error> {
    if title.contains(['\r', '\n']) {
        return Err(Error::InvalidTitle { title: title.to_owned(), reason: "contains a line break".into() });
    }
    Ok(())
}

fn note_titles(vault: &Vault) -> Result<HashMap<String, String>, Error> {
    Ok(vault.list()?.into_iter().map(|note| (title_key(&note.title), note.title)).collect())
}

/// Returns existing notes in ledger order and with their on-disk spelling.
/// Unknown and duplicate entries are not rewritten when listing.
pub fn list(vault: &Vault) -> Result<Vec<String>, Error> {
    let ledger = Ledger::read(vault)?;
    if ledger.content.is_empty() { return Ok(Vec::new()); }
    let mut known = note_titles(vault)?;
    Ok(ledger.lines().filter_map(entry).filter_map(|title| known.remove(&title_key(title))).collect())
}

/// Appends an existing note unless it is already pinned.
pub fn pin(vault: &Vault, title: &str) -> Result<(), Error> {
    let title = vault.resolve(title)?.title;
    check_entry_title(&title)?;
    let ledger = Ledger::read(vault)?;
    let key = title_key(&title);
    if ledger.lines().filter_map(entry).any(|old| title_key(old) == key) { return Ok(()); }
    let mut updated = ledger.content.clone();
    let ending = if ledger.content.contains("\r\n") { "\r\n" } else { "\n" };
    if !updated.is_empty() && !updated.ends_with('\n') { updated.push_str(ending); }
    updated.push_str(&entry_line(&title, ending));
    Ok(ledger.write(&updated)?)
}

/// Removes all copies of the named pin, if present.
pub fn unpin(vault: &Vault, title: &str) -> Result<(), Error> {
    let commit = prepare_retarget(vault, validate_title(title)?, None)?;
    Ok(commit()?)
}

/// Reorders selected, existing pins in their first-occurrence slots. Omitted
/// pins, unknown titles, and non-pin lines keep their relative order.
pub fn reorder(vault: &Vault, titles: &[String]) -> Result<(), Error> {
    let ledger = Ledger::read(vault)?;
    if ledger.content.is_empty() { return Ok(()); }
    let known = note_titles(vault)?;
    let mut slots = HashMap::new();
    let lines: Vec<_> = ledger.lines().collect();
    for (index, title) in lines.iter().enumerate().filter_map(|(i, line)| Some((i, entry(line)?))) {
        let key = title_key(title);
        if known.contains_key(&key) { slots.entry(key).or_insert((index, title)); }
    }
    let selected: Vec<_> = titles.iter().filter_map(|title| slots.remove(&title_key(title.trim()))).collect();
    let mut positions: Vec<_> = selected.iter().map(|&(index, _)| index).collect();
    positions.sort_unstable();
    if positions.iter().copied().eq(selected.iter().map(|&(index, _)| index)) { return Ok(()); }
    let selected_keys: HashSet<_> = selected.iter().map(|&(_, title)| title_key(title)).collect();
    let replacements: HashMap<_, _> = positions.into_iter().zip(selected.iter().map(|&(_, title)| title)).collect();
    let mut updated = String::new();
    for (index, line) in lines.into_iter().enumerate() {
        match replacements.get(&index) {
            Some(&title) if entry(line) != Some(title) => updated.push_str(&entry_line(title, line_ending(line))),
            // An earlier duplicate could otherwise take precedence over the new slot.
            None if entry(line).is_some_and(|title| selected_keys.contains(&title_key(title))) => (),
            _ => updated.push_str(line),
        }
    }
    Ok(ledger.write(&updated)?)
}

/// Read and validate before the note operation, publish only after it succeeds.
pub(crate) fn prepare_retarget(vault: &Vault, old: &str, new: Option<&str>) -> Result<impl FnOnce() -> io::Result<()> + use<>, Error> {
    let ledger = Ledger::read(vault)?;
    let key = title_key(old);
    let mut updated = String::new();
    let mut replacement = new;
    for line in ledger.lines() {
        if entry(line).is_some_and(|title| title_key(title) == key) {
            if let Some(title) = replacement.take() {
                check_entry_title(title)?;
                updated.push_str(&entry_line(title, line_ending(line)));
            }
        } else {
            updated.push_str(line);
        }
    }
    Ok(move || ledger.write(&updated))
}
