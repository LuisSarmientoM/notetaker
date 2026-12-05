//! Line-based Markdown styling for the preview pane.
//!
//! It covers what notes use day to day: headings, lists, tasks, quotes, rules,
//! fenced code, emphasis, inline code, links, `[[wikilinks]]` and `#tags`.
//! Fenced code is shown verbatim, as the index does when it skips tags there.

use super::{ACCENT, MUTED};
use crate::parser::fence_marker;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use regex::Regex;
use std::sync::LazyLock;

const CODE: Color = Color::Rgb(0xe0, 0xa8, 0x5f);
const TAG: Color = Color::Rgb(0x6c, 0xb6, 0xff);
const RULE_WIDTH: usize = 40;

static HEADING: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^ {0,3}#{1,6}\s+(.*?)(?:\s+#+)?\s*$").unwrap());
static BULLET: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(\s*)[-*+]\s+(?:\[([ xX])\]\s+)?(.*)$").unwrap());
static ORDERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\s*\d{1,9}[.)])\s+(.*)$").unwrap());
static QUOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*>\s?(.*)$").unwrap());
static INLINE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"`(?<code>[^`]+)`",
        r"|\[\[(?<wiki>[^\[\]|\r\n]+)\]\]",
        r"|\[(?<link>[^\]]+)\]\([^)\s]*\)",
        r"|\*\*(?<bold>[^*]+)\*\*|__(?<ubold>[^_]+)__",
        r"|\*(?<em>[^*\s][^*]*)\*|_(?<uem>[^_\s][^_]*)_",
        r"|(?<tag>#[\p{L}\p{N}_/-]+)",
    ))
    .unwrap()
});

pub fn render(markdown: &str) -> Text<'static> {
    let mut lines = Vec::new();
    let mut fence: Option<(u8, usize)> = None;
    for line in markdown.lines() {
        let marker = fence_marker(line);
        match (fence, marker) {
            (Some((open, width)), Some((ch, count, tail)))
                if ch == open && count >= width && tail.trim().is_empty() =>
            {
                fence = None;
                lines.push(Line::styled(line.to_owned(), Style::new().fg(MUTED)));
            }
            (Some(_), _) => lines.push(Line::styled(line.to_owned(), Style::new().fg(CODE))),
            (None, Some((ch, count, tail))) if ch != b'`' || !tail.contains('`') => {
                fence = Some((ch, count));
                lines.push(Line::styled(line.to_owned(), Style::new().fg(MUTED)));
            }
            (None, _) => lines.push(block(line)),
        }
    }
    Text::from(lines)
}

fn block(line: &str) -> Line<'static> {
    if is_rule(line) {
        return Line::styled("─".repeat(RULE_WIDTH), Style::new().fg(MUTED));
    }
    if let Some(caps) = HEADING.captures(line) {
        return Line::from(inline(&caps[1], Style::new().fg(ACCENT).add_modifier(Modifier::BOLD)));
    }
    if let Some(caps) = BULLET.captures(line) {
        let (symbol, base) = match caps.get(2).map(|m| m.as_str()) {
            None => ("•", Style::new()),
            Some(" ") => ("☐", Style::new()),
            Some(_) => ("☑", Style::new().fg(MUTED).add_modifier(Modifier::CROSSED_OUT)),
        };
        return prefixed(format!("{}{symbol} ", &caps[1]), &caps[3], base);
    }
    if let Some(caps) = ORDERED.captures(line) {
        return prefixed(format!("{} ", &caps[1]), &caps[2], Style::new());
    }
    if let Some(caps) = QUOTE.captures(line) {
        return prefixed("│ ".to_owned(), &caps[1], Style::new().fg(MUTED).add_modifier(Modifier::ITALIC));
    }
    Line::from(inline(line, Style::new()))
}

fn prefixed(prefix: String, rest: &str, base: Style) -> Line<'static> {
    let mut spans = vec![Span::styled(prefix, Style::new().fg(ACCENT))];
    spans.extend(inline(rest, base));
    Line::from(spans)
}

/// `---`, `***` or `___`, optionally spaced, with at least three marks.
fn is_rule(line: &str) -> bool {
    let marks: Vec<char> = line.chars().filter(|c| !c.is_whitespace()).collect();
    marks.len() >= 3
        && matches!(marks[0], '-' | '*' | '_')
        && marks.iter().all(|&c| c == marks[0])
        && line.len() - line.trim_start().len() <= 3
}

/// A word character, so `snake_case` and `a#b` are not read as markup.
fn wordy(c: Option<char>) -> bool {
    c.is_some_and(|c| c.is_alphanumeric() || c == '_')
}

fn inline(text: &str, base: Style) -> Vec<Span<'static>> {
    let mut spans = Vec::new();
    let mut plain = String::new();
    let mut pos = 0;
    while let Some(caps) = INLINE.captures_at(text, pos) {
        let whole = caps.get(0).unwrap();
        let before = text[..whole.start()].chars().next_back();
        let after = text[whole.end()..].chars().next();
        let underscore = caps.name("ubold").or(caps.name("uem")).is_some();
        let rejected = (caps.name("tag").is_some() || underscore) && wordy(before)
            || underscore && wordy(after);
        if rejected {
            let first = text[whole.start()..].chars().next().unwrap();
            plain.push_str(&text[pos..whole.start() + first.len_utf8()]);
            pos = whole.start() + first.len_utf8();
            continue;
        }
        plain.push_str(&text[pos..whole.start()]);
        if !plain.is_empty() {
            spans.push(Span::styled(std::mem::take(&mut plain), base));
        }
        let (content, style) = if let Some(m) = caps.name("code") {
            (m, Style::new().fg(CODE))
        } else if let Some(m) = caps.name("wiki").or(caps.name("link")) {
            (m, Style::new().fg(ACCENT).add_modifier(Modifier::UNDERLINED))
        } else if let Some(m) = caps.name("bold").or(caps.name("ubold")) {
            (m, Style::new().add_modifier(Modifier::BOLD))
        } else if let Some(m) = caps.name("em").or(caps.name("uem")) {
            (m, Style::new().add_modifier(Modifier::ITALIC))
        } else {
            (caps.name("tag").unwrap(), Style::new().fg(TAG))
        };
        spans.push(Span::styled(content.as_str().to_owned(), base.patch(style)));
        pos = whole.end();
    }
    plain.push_str(&text[pos..]);
    if !plain.is_empty() || spans.is_empty() {
        spans.push(Span::styled(plain, base));
    }
    spans
}
