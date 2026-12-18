//! Markdown task lines (`- [ ] text` / `- [x] text`) outside frontmatter and
//! fenced code. Line numbers are 1-based: `line` counts from the top of the
//! file (what `sarmu-notes read` prints) and `body_line` from the top of the body
//! (what the editor shows).

use crate::vault::{Error, NoteFile, Vault};
use crate::{meta, parser};
use regex::Regex;
use serde::Serialize;
use std::sync::LazyLock;

static TASK: LazyLock<Regex> =
    // The text is the exact rest of the line after one separator, so a stale-line
    // check also notices whitespace-only edits.
    LazyLock::new(|| Regex::new(r"^\s*[-*+] \[([ xX])\](?:[ \t](.*))?$").unwrap());

/// An explicit due date: `@YYYY-MM-DD` at the end of the text, alone or after whitespace.
static DUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|\s)@(\d{4}-\d{2}-\d{2})\s*$").unwrap());
static REPEAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|\s)@cada").unwrap());
static WEEKDAY_SEPARATOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*,\s*|\s+y\s+").unwrap());

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct TaskLine {
    pub line: usize,
    pub body_line: usize,
    pub done: bool,
    pub text: String,
    /// ISO date from a trailing `@YYYY-MM-DD`; `None` when absent or not a real date.
    pub due: Option<String>,
    /// Normalized recurrence: `dia`, `semana:1,4`, or `mes:15`.
    pub repeat: Option<String>,
}

/// The task's due date, if its text ends with a valid `@YYYY-MM-DD`.
pub fn due_date(text: &str) -> Option<String> {
    let date = DUE.captures(text)?.get(1)?.as_str();
    crate::daily::parse_iso_date(date).map(|_| date.to_owned())
}

/// The task's normalized rule, if its text ends with a valid recurrence.
fn repeat_rule(text: &str) -> Option<String> {
    let raw = REPEAT.find_iter(text).map(|marker| &text[marker.end()..])
        .filter(|tail| tail.starts_with(char::is_whitespace)).last()?;
    let rule: String = raw.trim().chars()
        .flat_map(char::to_lowercase)
        .filter_map(|ch| Some(match ch {
            'á' => 'a', 'é' => 'e', 'í' => 'i', 'ó' => 'o', 'ú' => 'u',
            '\u{301}' => return None, // decomposed acute accent
            _ => ch,
        }))
        .collect();
    if rule == "dia" {
        return Some(rule);
    }
    if let Some((kind, day)) = rule.split_once(char::is_whitespace)
        && kind == "mes"
    {
        let day = day.trim_start();
        if day.bytes().all(|byte| byte.is_ascii_digit()) {
            let day: u8 = day.parse().ok()?;
            if (1..=31).contains(&day) {
                return Some(format!("mes:{day}"));
            }
        }
        return None;
    }
    let weekdays = ["lunes", "martes", "miercoles", "jueves", "viernes", "sabado", "domingo"];
    let mut days = [false; 7];
    for name in WEEKDAY_SEPARATOR.split(&rule) {
        days[weekdays.iter().position(|&day| day == name)?] = true;
    }
    let numbers: Vec<_> = days.iter().enumerate().filter(|&(_, present)| *present)
        .map(|(index, _)| (index + 1).to_string()).collect();
    Some(format!("semana:{}", numbers.join(",")))
}

/// Number of lines taken by the frontmatter block (0 without one).
fn frontmatter_lines(markdown: &str) -> usize {
    let body = meta::split(markdown).1;
    markdown[..markdown.len() - body.len()].matches('\n').count()
}

fn strip_eol(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

/// Parses one line; returns `(done, text, byte offset of the mark)`.
fn parse(line: &str) -> Option<(bool, String, usize)> {
    let captures = TASK.captures(strip_eol(line))?;
    let mark = captures.get(1)?;
    let text = captures.get(2).map_or("", |m| m.as_str()).to_owned();
    Some((mark.as_str() != " ", text, mark.start()))
}

pub fn extract(markdown: &str) -> Vec<TaskLine> {
    let offset = frontmatter_lines(markdown);
    let body = meta::split(markdown).1;
    let mut tasks = Vec::new();
    let mut fence = None;
    for (index, line) in body.split_inclusive('\n').enumerate() {
        if let Some((marker, width)) = fence {
            if let Some((ch, count, tail)) = parser::fence_marker(line)
                && ch == marker && count >= width && tail.trim().is_empty()
            {
                fence = None;
            }
            continue;
        }
        if let Some((ch, count, tail)) = parser::fence_marker(line)
            && (ch != b'`' || !tail.contains('`'))
        {
            fence = Some((ch, count));
            continue;
        }
        if let Some((done, text, _)) = parse(line) {
            let due = due_date(&text);
            let repeat = repeat_rule(&text);
            tasks.push(TaskLine { line: offset + index + 1, body_line: index + 1, done, text, due, repeat });
        }
    }
    tasks
}

/// Marks file line `line` of note `title` as done or pending and stamps the
/// edit by `editor`. With `expected`, the line must still be a task with that
/// text (else [`Error::NoteChanged`]); without it, the line must be a task.
pub fn set_task(vault: &Vault, title: &str, line: usize, expected: Option<&str>, done: bool, editor: &str) -> Result<NoteFile, Error> {
    let file = vault.resolve(title)?;
    let content = vault.read(&file.title)?;
    let current = extract(&content).into_iter().find(|task| task.line == line);
    let matches = match (&current, expected) {
        (Some(task), Some(text)) => task.text == text,
        (Some(_), None) => true,
        (None, _) => false,
    };
    if !matches {
        return Err(match expected {
            Some(_) => Error::NoteChanged,
            None => Error::NotATask { title: file.title, line },
        });
    }
    let start: usize = content.split_inclusive('\n').take(line - 1).map(str::len).sum();
    let raw = content[start..].split_inclusive('\n').next().unwrap_or_default();
    let (_, _, mark) = parse(raw).ok_or(Error::NoteChanged)?;
    let mut updated = content.clone();
    updated.replace_range(start + mark..start + mark + 1, if done { "x" } else { " " });
    let birth = vault.created_time(&file).map(meta::format_time);
    let stamped = meta::stamp_edit(&updated, editor, &meta::now(), birth.as_deref());
    vault.write(&file.title, &stamped)
}
