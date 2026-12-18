//! Markdown rendering for the `sarmu-notes tui` preview.

use notetaker_lib::tui::markdown::render;
use ratatui::style::Modifier;
use ratatui::text::{Span, Text};

fn lines(text: &Text) -> Vec<String> {
    text.lines.iter().map(|line| line.spans.iter().map(|s| s.content.as_ref()).collect()).collect()
}

/// The span whose content is exactly `content`, with the line style patched in.
fn span<'a>(text: &'a Text, content: &str) -> Span<'a> {
    text.lines.iter()
        .flat_map(|line| line.spans.iter().map(move |s| Span::styled(s.content.as_ref(), line.style.patch(s.style))))
        .find(|s| s.content == content)
        .unwrap_or_else(|| panic!("no span {content:?} in {:?}", lines(text)))
}

fn has(span: &Span, modifier: Modifier) -> bool {
    span.style.add_modifier.contains(modifier)
}

#[test]
fn headings_hide_their_markers_and_are_bold() {
    let text = render("# Título\n### Sección\n#etiqueta no es título");
    assert_eq!(lines(&text), ["Título", "Sección", "#etiqueta no es título"]);
    assert!(has(&span(&text, "Título"), Modifier::BOLD));
    assert!(has(&span(&text, "Sección"), Modifier::BOLD));
}

#[test]
fn lists_and_tasks_use_symbols_and_keep_indentation() {
    let text = render("- uno\n* dos\n- [ ] pendiente\n- [x] hecha\n  - anidado\n1. primero");
    assert_eq!(lines(&text), ["• uno", "• dos", "☐ pendiente", "☑ hecha", "  • anidado", "1. primero"]);
    assert!(has(&span(&text, "hecha"), Modifier::CROSSED_OUT));
    assert!(!has(&span(&text, "pendiente"), Modifier::CROSSED_OUT));
}

#[test]
fn inline_markup_is_styled_and_markers_are_hidden() {
    let text = render("Texto **fuerte** y *suave* con `code`, [[Otra nota]], [sitio](https://x.y) y #tag");
    assert_eq!(lines(&text), ["Texto fuerte y suave con code, Otra nota, sitio y #tag"]);
    assert!(has(&span(&text, "fuerte"), Modifier::BOLD));
    assert!(has(&span(&text, "suave"), Modifier::ITALIC));
    assert!(span(&text, "code").style.fg.is_some());
    assert!(has(&span(&text, "Otra nota"), Modifier::UNDERLINED));
    assert!(has(&span(&text, "sitio"), Modifier::UNDERLINED));
    assert!(span(&text, "#tag").style.fg.is_some());
    assert!(span(&text, "Texto ").style.fg.is_none());
}

#[test]
fn words_with_underscores_or_inner_hashes_stay_plain() {
    let text = render("mi_variable_larga y a#b");
    assert_eq!(lines(&text), ["mi_variable_larga y a#b"]);
    let styled = text.lines[0].spans.iter().any(|s| s.style != Default::default());
    assert!(!styled, "{:?}", text.lines[0]);
}

#[test]
fn code_blocks_are_shown_verbatim() {
    let text = render("```rust\nlet x = **no**; #notag\n- [ ] no es tarea\n```\ndespués **sí**");
    assert_eq!(lines(&text), ["```rust", "let x = **no**; #notag", "- [ ] no es tarea", "```", "después sí"]);
    assert!(text.lines[1].spans.iter().chain(&text.lines[2].spans).all(|s| !has(s, Modifier::BOLD)));
    assert!(has(&span(&text, "sí"), Modifier::BOLD));
}

#[test]
fn quotes_and_rules_are_drawn() {
    let text = render("> cita\n---");
    assert_eq!(lines(&text)[0], "│ cita");
    assert!(has(&span(&text, "cita"), Modifier::ITALIC));
    assert!(lines(&text)[1].chars().all(|c| c == '─') && lines(&text)[1].len() > 3);
}

#[test]
fn plain_lines_and_blank_lines_are_kept() {
    let text = render("uno\n\ndos");
    assert_eq!(lines(&text), ["uno", "", "dos"]);
}
