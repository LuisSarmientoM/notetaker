//! Frontmatter metadata (S5): every note records who created and last edited it.

use notetaker_lib::{index::Index, meta, parser, vault::Vault};
use tempfile::tempdir;

const NOW: &str = "2026-12-03T22:52:51-05:00";
const LATER: &str = "2026-12-04T08:00:00-05:00";

#[test]
fn new_notes_get_source_created_and_updated() {
    assert_eq!(meta::stamp_new("body\n", "agent", NOW),
        format!("---\nsource: agent\ncreated: {NOW}\nupdated: {NOW}\nupdated_by: agent\n---\nbody\n"));
    assert_eq!(meta::stamp_new("", "app", NOW),
        format!("---\nsource: app\ncreated: {NOW}\nupdated: {NOW}\nupdated_by: app\n---\n"));
}

#[test]
fn new_note_keeps_caller_fields_but_source_is_forced() {
    let input = "---\ntitle: x\nsource: human\ncreated: 2020-01-01\n---\nbody";
    assert_eq!(meta::stamp_new(input, "agent", NOW),
        format!("---\ntitle: x\nsource: agent\ncreated: 2020-01-01\nupdated: {NOW}\nupdated_by: agent\n---\nbody"));
}

#[test]
fn edits_update_only_updated_fields_and_preserve_everything_else() {
    let note = format!("---\nsource: app\ncreated: {NOW}\nlist:\n  - a\nupdated: {NOW}\nupdated_by: app\n---\nbody");
    assert_eq!(meta::stamp_edit(&note, "agent", LATER, None),
        format!("---\nsource: app\ncreated: {NOW}\nlist:\n  - a\nupdated: {LATER}\nupdated_by: agent\n---\nbody"));
}

#[test]
fn stamping_preserves_mixed_newline_unknown_fields() {
    let input = "---\r\nunknown: value\nlist:\r\n  - a\n---\r\nbody";
    assert_eq!(meta::stamp_edit(input, "agent", "now", None),
        "---\r\nunknown: value\nlist:\r\n  - a\nupdated: now\r\nupdated_by: agent\r\n---\r\nbody");
}

#[test]
fn stamping_keeps_replaced_line_terminators_and_the_original_closing_line() {
    for closing in ["...\n", "...\r\n", "...", "---"] {
        let input = format!("---\r\nupdated: old\nupdated_by: app\r\n# comment\n{closing}");
        assert_eq!(meta::stamp_edit(&input, "agent", "now", None),
            format!("---\r\nupdated: now\nupdated_by: agent\r\n# comment\n{closing}"));
    }
}

#[test]
fn editing_a_note_without_frontmatter_adds_it_without_inventing_a_source() {
    assert_eq!(meta::stamp_edit("old body", "app", LATER, Some(NOW)),
        format!("---\ncreated: {NOW}\nupdated: {LATER}\nupdated_by: app\n---\nold body"));
    assert_eq!(meta::stamp_edit("old body", "app", LATER, None),
        format!("---\nupdated: {LATER}\nupdated_by: app\n---\nold body"));
}

#[test]
fn body_and_meta_are_read_separately_and_body_can_be_replaced() {
    let note = format!("---\r\nsource: \"agent\"\r\ncreated: {NOW}\r\n---\r\n# Title\nbody");
    let (block, body) = meta::split(&note);
    assert!(block.is_some());
    assert_eq!(body, "# Title\nbody");
    let fields = meta::read(&note);
    assert_eq!(fields.source.as_deref(), Some("agent"));
    assert_eq!(fields.created.as_deref(), Some(NOW));
    assert_eq!(fields.updated, None);
    assert_eq!(meta::replace_body(&note, "new"), format!("---\r\nsource: \"agent\"\r\ncreated: {NOW}\r\n---\r\nnew"));
    assert_eq!(meta::replace_body("plain", "new"), "new");
}

#[test]
fn text_that_only_looks_like_frontmatter_is_body() {
    for text in ["---\nno closing line", "intro\n---\nk: v\n---\n", "----\nk: v\n----\n"] {
        assert_eq!(meta::split(text), (None, text), "{text:?}");
    }
}

#[test]
fn frontmatter_is_not_indexed_as_tags_links_or_text() {
    let note = "---\nsource: agent\nalias: \"#fake [[Ghost]] secretword\"\n---\nreal #real";
    assert_eq!(parser::extract_tags(meta::split(note).1), ["real"]);
    let root = tempdir().unwrap();
    let data = tempdir().unwrap();
    let vault = Vault::new(root.path());
    vault.create("Agent", note).unwrap();
    vault.create("Plain", "no frontmatter").unwrap();
    let index = Index::open(data.path(), vault.path()).unwrap();
    assert!(index.search("secretword").unwrap().is_empty());
    assert!(index.backlinks("Ghost").unwrap().is_empty());
    assert_eq!(index.notes_by_tag("fake").unwrap(), Vec::<String>::new());
    let sources: Vec<_> = index.list_notes().unwrap().into_iter().map(|note| (note.title, note.source)).collect();
    assert!(sources.contains(&("Agent".to_owned(), Some("agent".to_owned()))));
    assert!(sources.contains(&("Plain".to_owned(), None)));
}
