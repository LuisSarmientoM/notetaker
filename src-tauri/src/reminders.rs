//! Date and local time reminders, stored separately from notes.

use crate::{atomic, daily, hidden, vault::Vault};
use chrono::{NaiveDate, NaiveDateTime, NaiveTime};
use serde::Serialize;
use std::collections::HashSet;
use std::{fs, io, ops::Range, path::Path};

const FILE: &str = "recordatorios.md";

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
pub struct Reminder {
    pub date: String,
    pub time: String,
    pub text: String,
    /// Stored as `- [x] date time text`; plain `- date time text` is pending.
    pub done: bool,
}

/// A parsed ledger line: done state, date, time and text.
type Entry<'a> = (bool, &'a str, &'a str, &'a str);

fn parse_date(date: &str) -> Option<NaiveDate> {
    daily::parse_iso_date(date).filter(|value| value.format("%Y-%m-%d").to_string() == date)
}

fn parse_time(time: &str) -> Option<NaiveTime> {
    NaiveTime::parse_from_str(time, "%H:%M").ok()
        .filter(|value| value.format("%H:%M").to_string() == time)
}

fn require_date(date: &str) -> io::Result<()> {
    parse_date(date).map(|_| ()).ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "fecha inválida: se esperaba YYYY-MM-DD")
    })
}

fn valid_text(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains(['\n', '\r'])
}

fn validate(date: &str, time: &str, text: &str) -> io::Result<()> {
    require_date(date)?;
    if parse_time(time).is_none() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "hora inválida: se esperaba HH:MM"));
    }
    if !valid_text(text) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "texto del recordatorio no válido"));
    }
    Ok(())
}

fn parse_line(raw: &[u8]) -> Option<Entry<'_>> {
    // Decode just this line, so even non-UTF-8 lines survive an edit untouched.
    let line = std::str::from_utf8(raw).ok()?;
    let line = match line.strip_suffix('\n') {
        Some(line) => line.strip_suffix('\r').unwrap_or(line),
        None => line,
    };
    let line = line.strip_prefix("- ")?;
    let (done, line) = if let Some(rest) = line.strip_prefix("[ ] ") {
        (false, rest)
    } else if let Some(rest) = line.strip_prefix("[x] ").or_else(|| line.strip_prefix("[X] ")) {
        (true, rest)
    } else {
        (false, line)
    };
    let (date, rest) = line.split_once(' ')?;
    let (time, text) = rest.split_once(' ')?;
    (parse_date(date).is_some() && parse_time(time).is_some() && valid_text(text)).then_some((done, date, time, text))
}

/// Same reminder regardless of its done state.
fn same(raw: &[u8], date: &str, time: &str, text: &str) -> bool {
    parse_line(raw).is_some_and(|(_, d, t, x)| (d, t, x) == (date, time, text))
}

fn to_reminder((done, date, time, text): Entry<'_>) -> Reminder {
    Reminder { date: date.into(), time: time.into(), text: text.into(), done }
}

fn sorted(mut entries: Vec<Entry<'_>>) -> Vec<Reminder> {
    entries.sort_by_key(|&(_, date, time, _)| (date, time));
    entries.into_iter().map(to_reminder).collect()
}

fn lines(content: &[u8]) -> impl Iterator<Item = &[u8]> {
    content.split_inclusive(|byte| *byte == b'\n')
}

fn read_ledger(folder: &Path) -> io::Result<Vec<u8>> {
    let path = folder.join(FILE);
    match hidden::check_folder(folder).and_then(|()| fs::symlink_metadata(&path)) {
        Ok(metadata) if metadata.is_file() => fs::read(path),
        Ok(_) => Err(io::Error::new(io::ErrorKind::InvalidData, "recordatorios.md no es un archivo regular")),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

/// List valid reminders in the inclusive date range, ordered by date and time.
pub fn list(vault: &Vault, from: &str, to: &str) -> io::Result<Vec<Reminder>> {
    require_date(from)?;
    require_date(to)?;
    let content = read_ledger(&hidden::folder(vault))?;
    let entries = lines(&content).filter_map(parse_line)
        .filter(|(_, date, _, _)| (from..=to).contains(date))
        .collect();
    Ok(sorted(entries))
}

/// Reminders still ahead (from the current minute on) or not yet done,
/// ordered by date and time.
pub fn open(vault: &Vault, now: NaiveDateTime) -> io::Result<Vec<Reminder>> {
    let content = read_ledger(&hidden::folder(vault))?;
    let minute = (now.format("%Y-%m-%d").to_string(), now.format("%H:%M").to_string());
    let entries = lines(&content).filter_map(parse_line)
        .filter(|&(done, date, time, _)| !done || (date, time) >= (minute.0.as_str(), minute.1.as_str()))
        .collect();
    Ok(sorted(entries))
}

/// Byte range, done state and line ending of the first line for this
/// reminder, preferring a line in the `prefer` state over identical copies.
fn find(content: &[u8], date: &str, time: &str, text: &str, prefer: Option<bool>) -> Option<(Range<usize>, bool, &'static str)> {
    let mut offset = 0;
    let mut first = None;
    for raw in lines(content) {
        let end = offset + raw.len();
        if same(raw, date, time, text) {
            let state = parse_line(raw).is_some_and(|(done, ..)| done);
            let ending = if raw.ends_with(b"\r\n") { "\r\n" } else if raw.ends_with(b"\n") { "\n" } else { "" };
            let found = (offset..end, state, ending);
            if prefer.is_none_or(|wanted| wanted == state) {
                return Some(found);
            }
            first.get_or_insert(found);
        }
        offset = end;
    }
    first
}

/// Mark a matching reminder done (`- [x] …`) or pending (`- …`), keeping its
/// line ending and every other ledger byte. Among identical copies it changes
/// the first one still in the opposite state.
pub fn set_done(vault: &Vault, date: &str, time: &str, text: &str, done: bool) -> io::Result<()> {
    validate(date, time, text)?;
    let folder = hidden::folder(vault);
    let mut content = read_ledger(&folder)?;
    let Some((range, current, ending)) = find(&content, date, time, text, Some(!done)) else {
        return Err(io::Error::new(io::ErrorKind::NotFound, "recordatorio no encontrado"));
    };
    if current == done {
        return Ok(());
    }
    let mark = if done { "[x] " } else { "" };
    content.splice(range, format!("- {mark}{date} {time} {text}{ending}").into_bytes());
    atomic::write(&folder.join(FILE), &content, true)?;
    Ok(())
}

/// Add a reminder unless an identical line already exists.
pub fn add(vault: &Vault, date: &str, time: &str, text: &str) -> io::Result<()> {
    validate(date, time, text)?;
    let folder = hidden::folder(vault);
    let mut content = read_ledger(&folder)?;
    if lines(&content).any(|raw| same(raw, date, time, text)) {
        return Ok(());
    }
    hidden::ensure_folder(&folder)?;
    if !content.is_empty() && !content.ends_with(b"\n") {
        // Do not turn a malformed final bare CR into part of a CRLF delimiter.
        if content.ends_with(b"\r") {
            content.push(b'\r');
        }
        content.push(b'\n');
    }
    content.extend_from_slice(format!("- {date} {time} {text}\n").as_bytes());
    atomic::write(&folder.join(FILE), &content, true)?;
    Ok(())
}

/// Remove the first exact match; leave all other ledger bytes intact.
pub fn remove(vault: &Vault, date: &str, time: &str, text: &str) -> io::Result<()> {
    remove_matching(vault, date, time, text, None)
}

/// Remove the first copy in the `done` state (else the first identical one).
pub fn remove_in_state(vault: &Vault, date: &str, time: &str, text: &str, done: bool) -> io::Result<()> {
    remove_matching(vault, date, time, text, Some(done))
}

fn remove_matching(vault: &Vault, date: &str, time: &str, text: &str, prefer: Option<bool>) -> io::Result<()> {
    validate(date, time, text)?;
    let folder = hidden::folder(vault);
    let mut content = read_ledger(&folder)?;
    if let Some((range, ..)) = find(&content, date, time, text, prefer) {
        content.drain(range);
        atomic::write(&folder.join(FILE), &content, true)?;
    }
    Ok(())
}

/// Today's reminders whose minute has arrived but was not already past when
/// the vault opened. Repeated identical lines represent one notification.
pub fn due_now<'a>(
    reminders: &'a [Reminder],
    now: NaiveDateTime,
    start: NaiveDateTime,
    fired: &HashSet<Reminder>,
) -> Vec<&'a Reminder> {
    let mut seen = HashSet::new();
    reminders.iter().filter(|reminder| {
        let Some(at) = parse_date(&reminder.date).zip(parse_time(&reminder.time))
            .map(|(date, time)| date.and_time(time)) else { return false };
        !reminder.done && at.date() == now.date() && start <= at && at <= now
            && !fired.contains(*reminder) && seen.insert(*reminder)
    }).collect()
}
