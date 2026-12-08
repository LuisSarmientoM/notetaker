use crate::vault::title_key;
use regex::{Captures, Regex};
use std::collections::HashSet;
use std::sync::LazyLock;

static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"#([\p{L}\p{N}_/-]+)").unwrap());
static LINK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\[\]|\r\n]+)\]\]").unwrap());
static TICKS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"`+").unwrap());

pub fn extract_tags(markdown: &str) -> Vec<String> {
    let mut tags = Vec::new();
    let mut seen = HashSet::new();
    let mut fence = None;
    let mut start = 0;
    let mut cursor = 0;
    for line in markdown.split_inclusive('\n') {
        if let Some((marker, width)) = fence {
            if let Some((ch, count, tail)) = fence_marker(line)
                && ch == marker && count >= width && tail.trim().is_empty()
            {
                fence = None;
            }
            start = cursor + line.len();
        } else if let Some((ch, count, tail)) = fence_marker(line)
            && (ch != b'`' || !tail.contains('`'))
        {
            collect_tags(&markdown[start..cursor], &mut seen, &mut tags);
            fence = Some((ch, count));
            start = cursor + line.len();
        } else if line.trim().is_empty() {
            collect_tags(&markdown[start..cursor], &mut seen, &mut tags);
            start = cursor + line.len();
        }
        cursor += line.len();
    }
    collect_tags(&markdown[start..], &mut seen, &mut tags);
    tags
}

pub(crate) fn fence_marker(line: &str) -> Option<(u8, usize, &str)> {
    let indented = line.trim_start_matches(' ');
    if line.len() - indented.len() > 3 {
        return None;
    }
    let marker = *indented.as_bytes().first()?;
    if marker != b'`' && marker != b'~' {
        return None;
    }
    let width = indented.bytes().take_while(|&b| b == marker).count();
    (width >= 3).then(|| (marker, width, &indented[width..]))
}

fn collect_tags(text: &str, seen: &mut HashSet<String>, tags: &mut Vec<String>) {
    let ticks: Vec<_> = TICKS.find_iter(text).collect();
    let mut spans = Vec::new();
    let mut i = 0;
    while let Some(open) = ticks.get(i) {
        let escapes = text[..open.start()].bytes().rev().take_while(|&b| b == b'\\').count();
        let width = open.len() - escapes % 2;
        if width > 0
            && let Some(end) = ticks[i + 1..].iter().position(|close| close.len() == width)
        {
            i += end + 1;
            spans.push(open.start()..ticks[i].end());
        }
        i += 1;
    }
    let mut spans = spans.into_iter().peekable();
    for capture in TAG.captures_iter(text) {
        let start = capture.get(0).unwrap().start();
        while spans.peek().is_some_and(|span| span.end <= start) {
            spans.next();
        }
        if spans.peek().is_some_and(|span| span.contains(&start)) {
            continue;
        }
        if text[..start].chars().next_back().is_none_or(char::is_whitespace) {
            let tag = &capture[1];
            if seen.insert(title_key(tag)) {
                tags.push(tag.to_owned());
            }
        }
    }
}

fn link_parts(target: &str) -> (&str, &str) {
    let (title, suffix) = target.split_at(target.find('#').unwrap_or(target.len()));
    (title.trim(), suffix)
}

pub fn extract_links(markdown: &str) -> Vec<String> {
    extract_note_links(markdown, "")
}

pub(crate) fn extract_note_links(markdown: &str, current_title: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    LINK.captures_iter(markdown)
        .filter_map(|capture| {
            let (title, suffix) = link_parts(capture.get(1)?.as_str());
            let title = if title.is_empty() && suffix.len() > 1 && !suffix[1..].trim().is_empty() {
                current_title
            } else {
                title
            };
            (!title.is_empty() && seen.insert(title_key(title))).then(|| title.to_owned())
        })
        .collect()
}

pub(crate) fn rewrite_links(markdown: &str, old: &str, new: &str) -> Option<String> {
    let old = title_key(old);
    let mut changed = false;
    let rewritten = LINK.replace_all(markdown, |capture: &Captures<'_>| {
        let (title, suffix) = link_parts(&capture[1]);
        if !title.is_empty() && title_key(title) == old {
            changed = true;
            format!("[[{new}{suffix}]]")
        } else {
            capture[0].to_owned()
        }
    });
    changed.then(|| rewritten.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_require_start_or_whitespace_and_headings_are_not_tags() {
        let text = "#start after #café/2026-1_2 not#tag\n# Heading\n## Section";
        assert_eq!(extract_tags(text), ["start", "café/2026-1_2"]);
    }

    #[test]
    fn tags_ignore_fenced_and_inline_code() {
        let text = "`code #inline` #outside\n`` code ` #double `` #after\n\
                    ````rs\n#fenced\n```\n#still-fenced\n````\n~~~\n#tilde\n~~~";
        assert_eq!(extract_tags(text), ["outside", "after"]);
    }

    #[test]
    fn several_links_on_one_line_are_unique_case_insensitively() {
        assert_eq!(extract_links("[[One]] [[Two things]] [[one]]"), ["One", "Two things"]);
    }
}
