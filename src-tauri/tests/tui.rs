//! Read-only terminal UI (`sarmu-notes tui`): navigation, search and preview, driven
//! through key events and rendered into an in-memory terminal.

use notetaker_lib::index::Index;
use notetaker_lib::tui::{App, Focus};
use notetaker_lib::vault::Vault;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use std::fs;
use tempfile::{TempDir, tempdir};

struct Env {
    _index: TempDir,
    vault: TempDir,
}

impl Env {
    fn new(notes: &[(&str, &str)]) -> Self {
        let vault = tempdir().unwrap();
        for (location, content) in notes {
            let path = vault.path().join(format!("{location}.md"));
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        Self { _index: tempdir().unwrap(), vault }
    }

    fn app(&self) -> App {
        let vault = Vault::new(self.vault.path());
        let mut index = Index::open(self._index.path(), self.vault.path()).unwrap();
        index.sync_with_vault(&vault).unwrap();
        App::new(vault, index).unwrap()
    }

    fn snapshot(&self) -> Vec<(String, String)> {
        let mut files: Vec<_> = walk(self.vault.path());
        files.sort();
        files
    }
}

fn walk(dir: &std::path::Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push((path.display().to_string(), fs::read_to_string(&path).unwrap()));
        }
    }
    out
}

fn press(app: &mut App, code: KeyCode) {
    app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
}

fn typing(app: &mut App, text: &str) {
    for c in text.chars() {
        press(app, KeyCode::Char(c));
    }
}

fn screen(app: &App) -> String {
    let mut terminal = Terminal::new(TestBackend::new(100, 20)).unwrap();
    terminal.draw(|frame| app.render(frame)).unwrap();
    let buffer = terminal.backend().buffer();
    let width = buffer.area.width as usize;
    buffer
        .content()
        .chunks(width)
        .map(|row| row.iter().map(|cell| cell.symbol()).collect::<String>().trim_end().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

fn titles(app: &App) -> Vec<&str> {
    app.entries().iter().map(|entry| entry.title.as_str()).collect()
}

#[test]
fn lists_every_note_and_previews_the_selected_body_without_frontmatter() {
    let env = Env::new(&[
        ("Beta", "---\nsource: app\n---\nbeta body"),
        ("Proyectos/Alpha", "alpha body"),
    ]);
    let app = env.app();

    assert_eq!(titles(&app), ["Alpha", "Beta"]);
    assert_eq!(app.selected_title(), Some("Alpha"));
    let shown = screen(&app);
    assert!(shown.contains("Alpha"), "{shown}");
    assert!(shown.contains("Proyectos"), "{shown}");
    assert!(shown.contains("alpha body"), "{shown}");

    let mut app = app;
    press(&mut app, KeyCode::Char('j'));
    let shown = screen(&app);
    assert_eq!(app.selected_title(), Some("Beta"));
    assert!(shown.contains("beta body"), "{shown}");
    assert!(!shown.contains("source: app"), "{shown}");
}

#[test]
fn moves_with_arrows_and_jumps_without_leaving_the_list() {
    let env = Env::new(&[("A", "a"), ("B", "b"), ("C", "c")]);
    let mut app = env.app();

    press(&mut app, KeyCode::Char('k'));
    assert_eq!(app.selected_title(), Some("A"));
    press(&mut app, KeyCode::Char('G'));
    assert_eq!(app.selected_title(), Some("C"));
    press(&mut app, KeyCode::Down);
    assert_eq!(app.selected_title(), Some("C"));
    press(&mut app, KeyCode::Up);
    assert_eq!(app.selected_title(), Some("B"));
    press(&mut app, KeyCode::Char('g'));
    assert_eq!(app.selected_title(), Some("A"));
}

#[test]
fn search_filters_with_the_index_and_escape_restores_all_notes() {
    let env = Env::new(&[
        ("Ideas", "try the #notetaker search"),
        ("Compras", "pan y leche"),
    ]);
    let mut app = env.app();

    press(&mut app, KeyCode::Char('/'));
    assert_eq!(app.focus(), Focus::Search);
    typing(&mut app, "leche");
    assert!(screen(&app).contains("leche"));
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.focus(), Focus::List);
    assert_eq!(titles(&app), ["Compras"]);

    press(&mut app, KeyCode::Char('/'));
    for _ in 0.."leche".len() {
        press(&mut app, KeyCode::Backspace);
    }
    typing(&mut app, "t:notetaker");
    press(&mut app, KeyCode::Enter);
    assert_eq!(titles(&app), ["Ideas"]);

    press(&mut app, KeyCode::Esc);
    assert_eq!(titles(&app), ["Compras", "Ideas"]);
}

#[test]
fn escape_while_typing_keeps_the_previous_filter() {
    let env = Env::new(&[("Ideas", "uno"), ("Compras", "dos")]);
    let mut app = env.app();

    press(&mut app, KeyCode::Char('/'));
    typing(&mut app, "uno");
    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('/'));
    typing(&mut app, "zzz");
    press(&mut app, KeyCode::Esc);

    assert_eq!(app.focus(), Focus::List);
    assert_eq!(titles(&app), ["Ideas"]);
}

#[test]
fn search_without_hits_shows_an_empty_list_message() {
    let env = Env::new(&[("Ideas", "uno")]);
    let mut app = env.app();

    press(&mut app, KeyCode::Char('/'));
    typing(&mut app, "inexistente");
    press(&mut app, KeyCode::Enter);

    assert!(titles(&app).is_empty());
    assert_eq!(app.selected_title(), None);
    assert!(screen(&app).contains("No notes"));
}

#[test]
fn letters_typed_in_search_do_not_trigger_shortcuts() {
    let env = Env::new(&[("A", "a"), ("B", "b")]);
    let mut app = env.app();

    press(&mut app, KeyCode::Char('/'));
    typing(&mut app, "qjG");

    assert!(!app.should_quit());
    assert_eq!(app.selected_title(), Some("A"));
    assert_eq!(app.focus(), Focus::Search);
}

#[test]
fn preview_focus_scrolls_and_returns_to_the_list() {
    let body: String = (1..=60).map(|n| format!("linea {n}\n")).collect();
    let env = Env::new(&[("Larga", &body), ("Otra", "x")]);
    let mut app = env.app();

    press(&mut app, KeyCode::Enter);
    assert_eq!(app.focus(), Focus::Preview);
    press(&mut app, KeyCode::Char('j'));
    press(&mut app, KeyCode::Char('j'));
    assert_eq!(app.scroll(), 2);
    assert_eq!(app.selected_title(), Some("Larga"));
    press(&mut app, KeyCode::Char('k'));
    assert_eq!(app.scroll(), 1);

    press(&mut app, KeyCode::Esc);
    assert_eq!(app.focus(), Focus::List);
    press(&mut app, KeyCode::Char('j'));
    assert_eq!(app.selected_title(), Some("Otra"));
    assert_eq!(app.scroll(), 0);
}

#[test]
fn d_selects_today_daily_note_or_reports_it_is_missing() {
    let (folder, title) = notetaker_lib::daily::daily_location(chrono::Local::now().date_naive());
    let location = format!("{folder}/{title}");
    let env = Env::new(&[("A", "a")]);
    let mut app = env.app();

    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.selected_title(), Some("A"));
    assert!(screen(&app).contains(&format!("No daily note for {title}")));

    let env = Env::new(&[("A", "a"), (location.as_str(), "hoy")]);
    let mut app = env.app();
    press(&mut app, KeyCode::Char('d'));
    assert_eq!(app.selected_title(), Some(title.as_str()));
    assert!(screen(&app).contains("hoy"));
}

#[test]
fn q_and_ctrl_c_quit() {
    let env = Env::new(&[("A", "a")]);
    let mut app = env.app();
    press(&mut app, KeyCode::Char('q'));
    assert!(app.should_quit());

    let mut app = env.app();
    press(&mut app, KeyCode::Char('/'));
    app.handle_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(app.should_quit());
}

#[test]
fn browsing_never_writes_to_the_vault() {
    let env = Env::new(&[("A", "---\nsource: app\n---\na"), ("Carpeta/B", "b")]);
    let before = env.snapshot();
    let mut app = env.app();

    for key in ['j', 'k', 'G', 'g', 'd', '/', 'b', '\n', 'q'] {
        let code = if key == '\n' { KeyCode::Enter } else { KeyCode::Char(key) };
        press(&mut app, code);
        screen(&app);
    }

    assert_eq!(env.snapshot(), before);
}

#[test]
fn preview_can_scroll_to_the_end_of_a_wrapped_single_line() {
    let body = format!("START {} WRAPPED_END", "word ".repeat(500));
    let env = Env::new(&[("Long", &body)]);
    let mut app = env.app();
    assert!(!screen(&app).contains("WRAPPED_END"));

    press(&mut app, KeyCode::Enter);
    press(&mut app, KeyCode::Char('G'));

    let shown = screen(&app);
    assert!(app.scroll() > 0);
    assert!(shown.contains("WRAPPED_END"), "{shown}");
    assert!(!shown.contains("START"), "{shown}");
}

#[test]
fn preview_renders_markdown() {
    let env = Env::new(&[("Nota", "# Título\n- [ ] pendiente\nver [[Otra]]")]);
    let shown = screen(&env.app());
    assert!(shown.contains("Título") && !shown.contains("# Título"), "{shown}");
    assert!(shown.contains("☐ pendiente"), "{shown}");
    assert!(shown.contains("ver Otra") && !shown.contains("[[Otra]]"), "{shown}");
}
