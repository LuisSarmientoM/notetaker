//! Read-only terminal UI for `sarmu-notes tui`: browse, search and read notes.
//!
//! `App` holds the state and reacts to key events without touching the
//! terminal, so tests drive it directly and render into a `TestBackend`.
//! `run` owns the real terminal loop.

pub mod markdown;

use crate::daily::daily_location;
use crate::index::Index;
use crate::meta;
use crate::vault::Vault;
use chrono::Local;
use std::cell::Cell;
use ratatui::Frame;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span, Text};
use ratatui::widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap};

const ACCENT: Color = Color::Rgb(0x35, 0xc9, 0x8b);
const MUTED: Color = Color::Rgb(0x8f, 0xa5, 0xaa);
const PAGE: u16 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    List,
    Preview,
    Search,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub title: String,
    pub folder: String,
    /// Search snippet; `None` when listing every note.
    pub snippet: Option<String>,
}

pub struct App {
    vault: Vault,
    index: Index,
    entries: Vec<Entry>,
    selected: usize,
    /// Applied search query; empty lists every note.
    query: String,
    /// Text being typed in the search bar.
    input: String,
    focus: Focus,
    /// Selected note body without frontmatter, styled as Markdown.
    preview: Text<'static>,
    scroll: u16,
    /// Inner preview size `(width, height)` from the last render; scroll limits
    /// count wrapped rows, which depend on it.
    viewport: Cell<(u16, u16)>,
    status: Option<String>,
    quit: bool,
}

impl App {
    pub fn new(vault: Vault, index: Index) -> Result<Self, String> {
        let mut app = Self {
            vault,
            index,
            entries: Vec::new(),
            selected: 0,
            query: String::new(),
            input: String::new(),
            focus: Focus::List,
            preview: Text::default(),
            scroll: 0,
            viewport: Cell::new((0, 0)),
            status: None,
            quit: false,
        };
        app.load_entries()?;
        Ok(app)
    }

    pub fn entries(&self) -> &[Entry] { &self.entries }
    pub fn focus(&self) -> Focus { self.focus }
    pub fn scroll(&self) -> u16 { self.scroll }
    pub fn should_quit(&self) -> bool { self.quit }

    pub fn selected_title(&self) -> Option<&str> {
        self.entries.get(self.selected).map(|entry| entry.title.as_str())
    }

    pub fn handle_key(&mut self, key: KeyEvent) {
        if key.kind != KeyEventKind::Press {
            return;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            self.quit = true;
            return;
        }
        self.status = None;
        match self.focus {
            Focus::Search => self.search_key(key.code),
            Focus::List => self.list_key(key.code),
            Focus::Preview => self.preview_key(key.code),
        }
    }

    fn list_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Char('j') | KeyCode::Down => self.select(self.selected.saturating_add(1)),
            KeyCode::Char('k') | KeyCode::Up => self.select(self.selected.saturating_sub(1)),
            KeyCode::Char('g') | KeyCode::Home => self.select(0),
            KeyCode::Char('G') | KeyCode::End => self.select(usize::MAX),
            KeyCode::Enter | KeyCode::Char('l') | KeyCode::Right | KeyCode::Tab
                if !self.entries.is_empty() => self.focus = Focus::Preview,
            KeyCode::Char('/') => {
                self.input = self.query.clone();
                self.focus = Focus::Search;
            }
            KeyCode::Esc if !self.query.is_empty() => self.apply_query(String::new()),
            KeyCode::Char('d') => self.open_daily(),
            _ => {}
        }
    }

    fn preview_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Char('q') => self.quit = true,
            KeyCode::Esc | KeyCode::Char('h') | KeyCode::Left | KeyCode::Tab => self.focus = Focus::List,
            KeyCode::Char('j') | KeyCode::Down => self.scroll_by(1),
            KeyCode::Char('k') | KeyCode::Up => self.scroll_by(-1),
            KeyCode::Char(' ') | KeyCode::PageDown => self.scroll_by(PAGE as i32),
            KeyCode::Char('b') | KeyCode::PageUp => self.scroll_by(-(PAGE as i32)),
            KeyCode::Char('g') | KeyCode::Home => self.scroll = 0,
            KeyCode::Char('G') | KeyCode::End => self.scroll = self.max_scroll(),
            _ => {}
        }
    }

    fn search_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Esc => self.focus = Focus::List,
            KeyCode::Enter => {
                self.focus = Focus::List;
                self.apply_query(self.input.trim().to_owned());
            }
            KeyCode::Backspace => {
                self.input.pop();
            }
            KeyCode::Char(c) => self.input.push(c),
            _ => {}
        }
    }

    fn apply_query(&mut self, query: String) {
        let previous = std::mem::replace(&mut self.query, query);
        if let Err(err) = self.load_entries() {
            self.query = previous;
            self.status = Some(format!("Search failed: {err}"));
        }
    }

    fn load_entries(&mut self) -> Result<(), String> {
        let notes = self.index.list_notes().map_err(|e| e.to_string())?;
        let folder_of = |title: &str| {
            notes.iter().find(|n| n.title == title).map(|n| n.folder.clone()).unwrap_or_default()
        };
        let mut entries: Vec<Entry> = if self.query.is_empty() {
            notes.iter()
                .map(|n| Entry { title: n.title.clone(), folder: n.folder.clone(), snippet: None })
                .collect()
        } else {
            self.index.search(&self.query).map_err(|e| e.to_string())?
                .into_iter()
                .map(|hit| Entry {
                    folder: folder_of(&hit.title),
                    snippet: Some(hit.snippet.replace(['\n', '\r', '\t'], " ")),
                    title: hit.title,
                })
                .collect()
        };
        if self.query.is_empty() {
            entries.sort_by_key(|entry| entry.title.to_lowercase());
        }
        self.entries = entries;
        self.selected = 0;
        self.load_preview();
        Ok(())
    }

    fn select(&mut self, position: usize) {
        let last = self.entries.len().saturating_sub(1);
        let position = position.min(last);
        if position != self.selected {
            self.selected = position;
            self.load_preview();
        }
    }

    fn load_preview(&mut self) {
        self.scroll = 0;
        self.preview = match self.selected_title() {
            None => Text::default(),
            Some(title) => match self.vault.read(title) {
                Ok(content) => markdown::render(meta::split(&content).1),
                Err(err) => Text::raw(format!("Could not read note: {err}")),
            },
        };
    }

    fn open_daily(&mut self) {
        let (_, title) = daily_location(Local::now().date_naive());
        if !self.query.is_empty() {
            self.apply_query(String::new());
        }
        match self.entries.iter().position(|e| e.title.eq_ignore_ascii_case(&title)) {
            Some(position) => self.select(position),
            None => self.status = Some(format!("No daily note for {title}")),
        }
    }

    /// Last scroll offset that still fills the pane, counting wrapped rows.
    /// Before the first render the pane size is unknown, so source lines are used.
    fn max_scroll(&self) -> u16 {
        let rows = match self.viewport.get() {
            (0, _) | (_, 0) => self.preview.lines.len().saturating_sub(1),
            (width, height) => Paragraph::new(self.preview.clone())
                .wrap(Wrap { trim: false })
                .line_count(width)
                .saturating_sub(usize::from(height)),
        };
        u16::try_from(rows).unwrap_or(u16::MAX)
    }

    fn scroll_by(&mut self, delta: i32) {
        let next = (i32::from(self.scroll) + delta).clamp(0, i32::from(self.max_scroll()));
        self.scroll = next as u16;
    }

    pub fn render(&self, frame: &mut Frame) {
        let [search, body, footer] = Layout::vertical([
            Constraint::Length(3),
            Constraint::Min(3),
            Constraint::Length(1),
        ]).areas(frame.area());
        let [list_area, preview_area] = Layout::horizontal([
            Constraint::Percentage(35),
            Constraint::Percentage(65),
        ]).areas(body);

        frame.render_widget(self.search_bar(), search);
        self.render_list(frame, list_area);
        let inner = Block::default().borders(Borders::ALL).inner(preview_area);
        self.viewport.set((inner.width, inner.height));
        frame.render_widget(self.preview_pane(), preview_area);
        frame.render_widget(self.footer(), footer);
    }

    fn border(&self, focus: Focus, title: String) -> Block<'static> {
        let color = if self.focus == focus { ACCENT } else { MUTED };
        Block::default().borders(Borders::ALL).border_style(Style::new().fg(color)).title(title)
    }

    fn search_bar(&self) -> Paragraph<'static> {
        let line = match self.focus {
            Focus::Search => Line::from(vec![Span::raw(self.input.clone()), Span::styled("█", Style::new().fg(ACCENT))]),
            _ if self.query.is_empty() => Line::styled("Press / to search (t: tag, f: folder, s: source)", Style::new().fg(MUTED)),
            _ => Line::raw(self.query.clone()),
        };
        Paragraph::new(line).block(self.border(Focus::Search, " Search ".to_owned()))
    }

    fn render_list(&self, frame: &mut Frame, area: ratatui::layout::Rect) {
        let block = self.border(Focus::List, format!(" Notes ({}) ", self.entries.len()));
        if self.entries.is_empty() {
            let message = Paragraph::new(Line::styled("No notes", Style::new().fg(MUTED))).block(block);
            frame.render_widget(message, area);
            return;
        }
        let items: Vec<ListItem> = self.entries.iter().map(|entry| {
            let mut lines = vec![Line::from(vec![
                Span::raw(entry.title.clone()),
                Span::styled(
                    if entry.folder.is_empty() { String::new() } else { format!("  {}", entry.folder) },
                    Style::new().fg(MUTED),
                ),
            ])];
            if let Some(snippet) = entry.snippet.as_ref().filter(|s| !s.trim().is_empty()) {
                lines.push(Line::styled(format!("  {}", snippet.trim()), Style::new().fg(MUTED)));
            }
            ListItem::new(Text::from(lines))
        }).collect();
        let list = List::new(items)
            .block(block)
            .highlight_style(Style::new().fg(ACCENT).add_modifier(Modifier::BOLD))
            .highlight_symbol("▌ ");
        let mut state = ListState::default().with_selected(Some(self.selected));
        frame.render_stateful_widget(list, area, &mut state);
    }

    fn preview_pane(&self) -> Paragraph<'static> {
        let title = match self.entries.get(self.selected) {
            Some(entry) if entry.folder.is_empty() => format!(" {} ", entry.title),
            Some(entry) => format!(" {}/{} ", entry.folder, entry.title),
            None => " Preview ".to_owned(),
        };
        Paragraph::new(self.preview.clone())
            .block(self.border(Focus::Preview, title))
            .wrap(Wrap { trim: false })
            .scroll((self.scroll, 0))
    }

    fn footer(&self) -> Paragraph<'static> {
        if let Some(status) = &self.status {
            return Paragraph::new(Line::styled(status.clone(), Style::new().fg(Color::Yellow)));
        }
        let help = match self.focus {
            Focus::List => "j/k move · g/G top/bottom · Enter read · / search · Esc clear · d today · q quit",
            Focus::Preview => "j/k scroll · Space/b page · g/G top/bottom · Esc back · q quit",
            Focus::Search => "Enter apply · Esc cancel",
        };
        Paragraph::new(Line::styled(help, Style::new().fg(MUTED)))
    }
}

/// Runs the UI on the current terminal until the user quits.
pub fn run(vault: Vault, index: Index) -> Result<(), String> {
    let mut app = App::new(vault, index)?;
    let mut terminal = ratatui::init();
    let result = (|| -> std::io::Result<()> {
        while !app.should_quit() {
            terminal.draw(|frame| app.render(frame))?;
            if let Event::Key(key) = event::read()? {
                app.handle_key(key);
            }
        }
        Ok(())
    })();
    ratatui::restore();
    result.map_err(|err| err.to_string())
}
