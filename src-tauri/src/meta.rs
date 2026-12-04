//! Frontmatter metadata (`source`, `created`, `updated`, `updated_by`).
//!
//! Only a leading block delimited by `---` lines is frontmatter. Edits are
//! line based: known top-level keys are replaced in place and every other line
//! (unknown keys, lists, comments) is preserved byte for byte.

use serde::Serialize;
use std::time::SystemTime;

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Meta {
    pub source: Option<String>,
    pub created: Option<String>,
    pub updated: Option<String>,
    pub updated_by: Option<String>,
}

fn timestamp(time: chrono::DateTime<chrono::Local>) -> String {
    time.to_rfc3339_opts(chrono::SecondsFormat::Secs, false)
}

/// Current local time as RFC 3339 with seconds, e.g. `2026-12-03T22:52:51-05:00`.
pub fn now() -> String {
    timestamp(chrono::Local::now())
}

pub fn format_time(time: SystemTime) -> String {
    timestamp(time.into())
}

fn first_line(text: &str) -> (&str, usize) {
    match text.find('\n') {
        Some(end) => (text[..end].strip_suffix('\r').unwrap_or(&text[..end]), end + 1),
        None => (text.strip_suffix('\r').unwrap_or(text), text.len()),
    }
}

/// Returns the frontmatter's inner lines (without delimiters) and the body.
pub fn split(markdown: &str) -> (Option<&str>, &str) {
    let (opening, mut cursor) = first_line(markdown);
    if opening != "---" || cursor == markdown.len() {
        return (None, markdown);
    }
    let inner_start = cursor;
    while cursor < markdown.len() {
        let (line, length) = first_line(&markdown[cursor..]);
        if line == "---" || line == "..." {
            return (Some(&markdown[inner_start..cursor]), &markdown[cursor + length..]);
        }
        cursor += length;
    }
    (None, markdown)
}

/// Replaces the body and keeps the frontmatter exactly as it is.
pub fn replace_body(markdown: &str, body: &str) -> String {
    match split(markdown) {
        (Some(_), old_body) => format!("{}{body}", &markdown[..markdown.len() - old_body.len()]),
        (None, _) => body.to_owned(),
    }
}

fn key_of(line: &str) -> Option<&str> {
    let (key, _) = line.split_once(':')?;
    let valid = !key.is_empty() && key.chars().all(|ch| ch.is_alphanumeric() || ch == '_' || ch == '-');
    valid.then_some(key)
}

fn unquote(value: &str) -> &str {
    let value = value.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = value.strip_prefix(quote).and_then(|rest| rest.strip_suffix(quote)) {
            return inner;
        }
    }
    value
}

pub fn read(markdown: &str) -> Meta {
    let mut meta = Meta::default();
    let Some(block) = split(markdown).0 else { return meta };
    for line in block.lines() {
        let Some(key) = key_of(line) else { continue };
        let value = unquote(&line[key.len() + 1..]);
        let value = (!value.is_empty()).then(|| value.to_owned());
        match key {
            "source" => meta.source = value,
            "created" => meta.created = value,
            "updated" => meta.updated = value,
            "updated_by" => meta.updated_by = value,
            _ => (),
        }
    }
    meta
}

enum Op<'a> {
    Set(&'a str, &'a str),
    IfMissing(&'a str, &'a str),
}

fn apply(markdown: &str, ops: &[Op<'_>]) -> String {
    let (block, body) = split(markdown);
    let newline = if markdown.starts_with("---\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = block
        .map(|block| block.split_inclusive('\n').map(str::to_owned).collect())
        .unwrap_or_default();
    for op in ops {
        let (key, value, replace) = match *op {
            Op::Set(key, value) => (key, value, true),
            Op::IfMissing(key, value) => (key, value, false),
        };
        match lines.iter().position(|line| key_of(line) == Some(key)) {
            Some(index) if replace => {
                let line = &lines[index];
                let terminator = if line.ends_with("\r\n") { "\r\n" } else { "\n" };
                lines[index] = format!("{key}: {value}{terminator}");
            }
            Some(_) => (),
            None => lines.push(format!("{key}: {value}{newline}")),
        }
    }
    let mut out = format!("---{newline}");
    let opening_len = out.len();
    for line in lines {
        out.push_str(&line);
    }
    if let Some(block) = block {
        out.push_str(&markdown[opening_len + block.len()..]);
    } else {
        out.push_str("---");
        out.push_str(newline);
        out.push_str(body);
    }
    out
}

/// Stamps a note being created by `source` (`app` or `agent`). `source` is
/// always forced; a caller-supplied `created` is kept.
pub fn stamp_new(markdown: &str, source: &str, now: &str) -> String {
    apply(markdown, &[
        Op::Set("source", source),
        Op::IfMissing("created", now),
        Op::Set("updated", now),
        Op::Set("updated_by", source),
    ])
}

/// Stamps an edit by `editor`. A note without `created` gets the fallback
/// (the file's birth time) when known; a missing `source` is never invented.
pub fn stamp_edit(markdown: &str, editor: &str, now: &str, created_fallback: Option<&str>) -> String {
    let mut ops = Vec::new();
    if let Some(created) = created_fallback {
        ops.push(Op::IfMissing("created", created));
    }
    ops.push(Op::Set("updated", now));
    ops.push(Op::Set("updated_by", editor));
    apply(markdown, &ops)
}
