use crate::{meta, parser, tasks, template, vault};
use rusqlite::{Connection, ErrorCode, OptionalExtension, Transaction, TransactionBehavior, params};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use vault::{Fingerprint, NoteFile, Vault, title_key};

/// Excludes notes in Plantillas/ (keys are lowercase; see `template::FOLDER`).
const NOT_TEMPLATE: &str = "notes.folder_key != 'plantillas' AND instr(notes.folder_key, 'plantillas/') != 1";

// 5: notes in Plantillas/ are stored without tags or full-text rows.
// 6: tasks table. `open_checked` writes this version after creating SCHEMA.
// 7: tasks.due (trailing `@YYYY-MM-DD`) for the calendar.
// 8: tasks.repeat (trailing `@cada …`) for recurring calendar tasks.
// 9: rebuild stored link targets so section fragments are not indexed as titles.
const SCHEMA_VERSION: i64 = 9;
const SCHEMA: &str = "
CREATE TABLE notes (
  id     INTEGER PRIMARY KEY,
  title  TEXT NOT NULL UNIQUE COLLATE NOCASE,
  path   TEXT NOT NULL,
  source TEXT,
  folder_key TEXT NOT NULL,
  source_key TEXT,
  mtime  INTEGER NOT NULL,
  size   INTEGER NOT NULL
);
CREATE TABLE tags (
  note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  tag     TEXT NOT NULL COLLATE NOCASE,
  PRIMARY KEY (note_id, tag)
);
CREATE TABLE links (
  source_id    INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  target_title TEXT NOT NULL COLLATE NOCASE,
  PRIMARY KEY (source_id, target_title)
);
CREATE INDEX links_target ON links(target_title);
CREATE TABLE tasks (
  note_id   INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
  line      INTEGER NOT NULL,
  body_line INTEGER NOT NULL,
  done      INTEGER NOT NULL,
  text      TEXT NOT NULL,
  due       TEXT,
  repeat    TEXT,
  PRIMARY KEY (note_id, line)
);
CREATE INDEX tasks_due ON tasks(due) WHERE due IS NOT NULL;
CREATE VIRTUAL TABLE notes_fts USING fts5(title, body, tokenize = 'unicode61 remove_diacritics 2');
";

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Vault(vault::Error),
    Sql(rusqlite::Error),
    InvalidIndex,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(err) => err.fmt(f),
            Self::Vault(err) => err.fmt(f),
            Self::Sql(err) => err.fmt(f),
            Self::InvalidIndex => f.write_str("invalid note index"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(err: io::Error) -> Self { Self::Io(err) }
}

impl From<vault::Error> for Error {
    fn from(err: vault::Error) -> Self { Self::Vault(err) }
}

impl From<rusqlite::Error> for Error {
    fn from(err: rusqlite::Error) -> Self { Self::Sql(err) }
}

impl Error {
    fn is_corrupt(&self) -> bool {
        match self {
            Self::InvalidIndex => true,
            Self::Sql(err) => matches!(err.sqlite_error_code(), Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)),
            _ => false,
        }
    }
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
pub struct Changes {
    pub changed: Vec<String>,
    pub removed: Vec<String>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct NoteSummary {
    pub title: String,
    /// Vault-relative folder with `/` separators; empty for the root.
    pub folder: String,
    /// Frontmatter `source` (`app`, `agent`), if any.
    pub source: Option<String>,
    /// Unix epoch milliseconds for the UI. The index retains nanosecond precision.
    pub mtime: i64,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct SearchHit {
    pub title: String,
    pub snippet: String,
}

/// A task line with its note; `line` is the file line, `body_line` the editor line.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct TaskHit {
    pub title: String,
    pub folder: String,
    pub line: usize,
    pub body_line: usize,
    pub done: bool,
    pub text: String,
    /// ISO due date from a trailing `@YYYY-MM-DD`.
    pub due: Option<String>,
    /// Normalized recurring rule, if present.
    pub repeat: Option<String>,
}

const TASK_COLUMNS: &str = "notes.title, notes.path, tasks.line, tasks.body_line, tasks.done, tasks.text, tasks.due, tasks.repeat";

fn task_hit(row: &rusqlite::Row<'_>) -> rusqlite::Result<TaskHit> {
    let path: String = row.get(1)?;
    Ok(TaskHit {
        title: row.get(0)?,
        folder: path.rsplit_once('/').map(|(folder, _)| folder.to_owned()).unwrap_or_default(),
        line: row.get::<_, i64>(2)? as usize,
        body_line: row.get::<_, i64>(3)? as usize,
        done: row.get(4)?,
        text: row.get(5)?,
        due: row.get(6)?,
        repeat: row.get(7)?,
    })
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct TagCount {
    pub tag: String,
    pub count: u64,
}

pub struct Index {
    conn: Connection,
    path: PathBuf,
}

impl Index {
    pub fn open(index_dir: &Path, vault_path: &Path) -> Result<Self, Error> {
        let vault_path = fs::canonicalize(vault_path)?;
        if !fs::metadata(&vault_path)?.is_dir() {
            return Err(io::Error::new(io::ErrorKind::NotADirectory, "vault path is not a directory").into());
        }
        let vault = Vault::new(vault_path);
        fs::create_dir_all(index_dir)?;
        let mut hash = 0xcbf29ce484222325_u64;
        for byte in vault.path().as_os_str().as_encoded_bytes() {
            hash = (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3);
        }
        let path = index_dir.join(format!("index-{hash:016x}.sqlite"));
        match Self::open_checked(&path, &vault) {
            Err(err) if err.is_corrupt() => {
                for suffix in ["", "-wal", "-shm"] {
                    let mut entry = path.clone().into_os_string();
                    entry.push(suffix);
                    match fs::remove_file(entry) {
                        Ok(()) => (),
                        Err(err) if err.kind() == io::ErrorKind::NotFound => (),
                        Err(err) => return Err(err.into()),
                    }
                }
                Self::open_checked(&path, &vault)
            }
            result => result,
        }
    }

    fn open_checked(path: &Path, vault: &Vault) -> Result<Self, Error> {
        let mut conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA busy_timeout = 5000; PRAGMA foreign_keys = ON; PRAGMA journal_mode = WAL;")?;
        let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let integrity: String = tx.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
        if integrity != "ok" {
            return Err(Error::InvalidIndex);
        }
        let schema_size: u64 = tx.query_row("SELECT count(*) FROM sqlite_schema", [], |row| row.get(0))?;
        if schema_size == 0 {
            tx.execute_batch(SCHEMA)?;
            tx.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))?;
            for file in vault.list()? {
                Self::store(&tx, vault, &file)?;
            }
        } else {
            let version: i64 = tx.query_row("PRAGMA user_version", [], |row| row.get(0))?;
            if version != SCHEMA_VERSION {
                return Err(Error::InvalidIndex);
            }
            let required: u64 = tx.query_row(
                "SELECT count(*) FROM sqlite_schema WHERE (type = 'table' AND name IN ('notes','tags','links','tasks','notes_fts')) OR (type = 'index' AND name IN ('links_target','tasks_due'))", [], |row| row.get(0),
            )?;
            if required != 7 {
                return Err(Error::InvalidIndex);
            }
            tx.execute("INSERT INTO notes_fts(notes_fts) VALUES ('integrity-check')", [])?;
        }
        tx.commit()?;
        Ok(Self { conn, path: path.to_owned() })
    }

    pub fn path(&self) -> &Path { &self.path }

    pub fn reindex_note(&mut self, vault: &Vault, title: &str) -> Result<(), Error> {
        let file = vault.resolve(title)?;
        self.reindex_file(vault, &file)
    }

    pub(crate) fn reindex_file(&mut self, vault: &Vault, file: &NoteFile) -> Result<(), Error> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        Self::store(&tx, vault, file)?;
        tx.commit()?;
        Ok(())
    }

    fn store(tx: &Transaction<'_>, vault: &Vault, file: &NoteFile) -> Result<(), Error> {
        let content = vault.read_file(file)?;
        let source = meta::read(&content).source;
        let body = meta::split(&content).1;
        let title = &file.title;
        let Fingerprint { mtime, size } = file.fingerprint;
        // SQLite's built-in lowercase only handles ASCII. Store normalized filter keys
        // without changing the original path and source shown in the UI.
        let folder_key = title_key(&file.folder());
        let source_key = source.as_deref().map(title_key);
        let id: i64 = tx.query_row(
            "INSERT INTO notes(title, path, source, folder_key, source_key, mtime, size)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(title) DO UPDATE SET title = excluded.title, path = excluded.path,
                 source = excluded.source, folder_key = excluded.folder_key,
                 source_key = excluded.source_key, mtime = excluded.mtime, size = excluded.size
             RETURNING id",
            params![title, file.rel_path(), source, folder_key, source_key, mtime, size], |row| row.get(0),
        )?;
        tx.execute("DELETE FROM tags WHERE note_id = ?", [id])?;
        tx.execute("DELETE FROM links WHERE source_id = ?", [id])?;
        tx.execute("DELETE FROM notes_fts WHERE rowid = ?", [id])?;
        tx.execute("DELETE FROM tasks WHERE note_id = ?", [id])?;
        // Templates stay listed (and can link) but never show up in search or tags.
        let is_template = template::is_template_folder(&file.folder());
        for tag in parser::extract_tags(body).into_iter().filter(|_| !is_template) {
            tx.execute("INSERT INTO tags(note_id, tag) VALUES (?1, ?2)", params![id, title_key(&tag)])?;
        }
        for target in parser::extract_note_links(body, &file.title) {
            tx.execute("INSERT INTO links(source_id, target_title) VALUES (?1, ?2)", params![id, title_key(&target)])?;
        }
        if !is_template {
            tx.execute("INSERT INTO notes_fts(rowid, title, body) VALUES (?1, ?2, ?3)", params![id, title, body])?;
            for task in tasks::extract(&content) {
                tx.execute(
                    "INSERT INTO tasks(note_id, line, body_line, done, text, due, repeat) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                    params![id, task.line as i64, task.body_line as i64, task.done, task.text, task.due, task.repeat],
                )?;
            }
        }
        Ok(())
    }

    pub fn remove_note(&mut self, title: &str) -> Result<bool, Error> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let removed = Self::remove(&tx, title)?;
        tx.commit()?;
        Ok(removed)
    }

    fn remove(tx: &Transaction<'_>, title: &str) -> Result<bool, Error> {
        // An old-path event must not remove a new note after a case-only rename.
        let id: Option<i64> = tx.query_row("SELECT id FROM notes WHERE title = ? COLLATE BINARY", [title], |row| row.get(0)).optional()?;
        if let Some(id) = id {
            tx.execute("DELETE FROM notes_fts WHERE rowid = ?", [id])?;
            tx.execute("DELETE FROM notes WHERE id = ?", [id])?;
        }
        Ok(id.is_some())
    }

    pub fn rebuild(&mut self, vault: &Vault) -> Result<(), Error> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch("DELETE FROM notes_fts; DELETE FROM notes;")?;
        for file in vault.list()? {
            Self::store(&tx, vault, &file)?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn sync_with_vault(&mut self, vault: &Vault) -> Result<Changes, Error> {
        let tx = self.conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let mut previous = {
            let mut stmt = tx.prepare("SELECT title, path, mtime, size FROM notes")?;
            stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, (row.get::<_, String>(1)?, Fingerprint { mtime: row.get(2)?, size: row.get(3)? }))))?
                .collect::<Result<BTreeMap<_, _>, _>>()?
        };
        let modified: Vec<_> = vault.list()?.into_iter().filter(|file| {
            previous.remove(&file.title) != Some((file.rel_path(), file.fingerprint))
        }).collect();
        let mut changes = Changes::default();
        for (title, _) in previous {
            Self::remove(&tx, &title)?;
            changes.removed.push(title);
        }
        for file in modified {
            Self::store(&tx, vault, &file)?;
            changes.changed.push(file.title);
        }
        tx.commit()?;
        Ok(changes)
    }

    /// Search words and AND-combined filters: `t:`/`tag:` (or `#`),
    /// `f:`/`folder:`, and `s:`/`source:`. Filter values are literal,
    /// case-insensitive prefixes of the tag, folder path, or source.
    /// Double quotes keep spaces in a value.
    pub fn search(&self, query: &str) -> Result<Vec<SearchHit>, Error> {
        let Filters { words, mut conditions, mut values } = Filters::parse(query);
        let words: Vec<_> = words.iter().map(|word| format!("\"{}\"*", word.replace('"', "\"\""))).collect();
        let (select, order) = if words.is_empty() {
            if conditions.is_empty() {
                return Ok(Vec::new());
            }
            conditions.push(NOT_TEMPLATE);
            ("SELECT notes.title, '' FROM notes", "notes.mtime DESC, notes.title COLLATE NOCASE")
        } else {
            conditions.push("notes_fts MATCH ?");
            values.push(words.join(" "));
            (
                "SELECT notes.title, snippet(notes_fts, 1, '', '', '…', 16)
                 FROM notes_fts JOIN notes ON notes.id = notes_fts.rowid",
                "bm25(notes_fts), notes.title COLLATE NOCASE",
            )
        };
        let sql = format!("{select} WHERE {} ORDER BY {order}", conditions.join(" AND "));
        let mut stmt = self.conn.prepare(&sql)?;
        Ok(stmt.query_map(rusqlite::params_from_iter(values), |row| Ok(SearchHit { title: row.get(0)?, snippet: row.get(1)? }))?
            .collect::<Result<_, _>>()?)
    }

    /// Tasks grouped by note (title order, then line). Pending only unless the
    /// query contains the word `hechas`. Accepts the same `t:`/`f:`/`s:`
    /// filters as [`Index::search`]; other words must all appear in the task text.
    pub fn tasks(&self, query: &str) -> Result<Vec<TaskHit>, Error> {
        let Filters { words, mut conditions, values } = Filters::parse(query);
        let (done_words, words): (Vec<_>, Vec<_>) = words.into_iter().partition(|word| word.to_lowercase() == "hechas");
        if done_words.is_empty() {
            conditions.push("tasks.done = 0");
        }
        let filter = if conditions.is_empty() { String::new() } else { format!("WHERE {}", conditions.join(" AND ")) };
        let sql = format!(
            "SELECT {TASK_COLUMNS}
             FROM tasks JOIN notes ON notes.id = tasks.note_id {filter}
             ORDER BY notes.title COLLATE NOCASE, tasks.line",
        );
        let words: Vec<_> = words.iter().map(|word| word.to_lowercase()).collect();
        let mut stmt = self.conn.prepare(&sql)?;
        let hits = stmt.query_map(rusqlite::params_from_iter(values), task_hit)?.collect::<Result<Vec<_>, _>>()?;
        Ok(hits.into_iter().filter(|hit| {
            let text = hit.text.to_lowercase();
            words.iter().all(|word| text.contains(word.as_str()))
        }).collect())
    }

    /// Pending and completed tasks due between `from` and `to` (inclusive ISO
    /// dates), ordered by date, note title and line.
    pub fn dated_tasks(&self, from: &str, to: &str) -> Result<Vec<TaskHit>, Error> {
        let sql = format!(
            "SELECT {TASK_COLUMNS}
             FROM tasks JOIN notes ON notes.id = tasks.note_id
             WHERE tasks.due BETWEEN ?1 AND ?2
             ORDER BY tasks.due, notes.title COLLATE NOCASE, tasks.line",
        );
        let mut stmt = self.conn.prepare(&sql)?;
        Ok(stmt.query_map(params![from, to], task_hit)?.collect::<Result<_, _>>()?)
    }
    /// Pending recurring lines; templates are excluded when tasks are indexed.
    pub(crate) fn recurring_tasks(&self) -> Result<Vec<TaskHit>, Error> {
        let sql = format!(
            "SELECT {TASK_COLUMNS}
             FROM tasks JOIN notes ON notes.id = tasks.note_id
             WHERE tasks.repeat IS NOT NULL AND tasks.done = 0
             ORDER BY notes.title COLLATE NOCASE, tasks.line",
        );
        let mut stmt = self.conn.prepare(&sql)?;
        Ok(stmt.query_map([], task_hit)?.collect::<Result<_, _>>()?)
    }
}

/// A query split into free words and SQL filter conditions with their values.
struct Filters {
    words: Vec<String>,
    conditions: Vec<&'static str>,
    values: Vec<String>,
}

impl Filters {
    /// Words and AND-combined filters: `t:`/`tag:` (or `#`), `f:`/`folder:`,
    /// and `s:`/`source:`. Filter values are literal, case-insensitive
    /// prefixes. Double quotes keep spaces in a value.
    fn parse(query: &str) -> Self {
        let query = query.replace('\0', " ");
        let mut quoted = false;
        let tokens = query.split(|ch: char| {
            if ch == '"' {
                quoted = !quoted;
            }
            !quoted && ch.is_whitespace()
        });
        let mut words = Vec::new();
        let mut conditions = Vec::new();
        let mut values = Vec::new();
        for token in tokens.filter(|token| !token.is_empty()) {
            let (prefix, value) = if let Some(tag) = token.strip_prefix('#') {
                ("tag", tag)
            } else {
                token.split_once(':').unwrap_or(("", token))
            };
            let (condition, value) = match prefix.to_ascii_lowercase().as_str() {
                "t" | "tag" => {
                    let tag = value.replace('"', "");
                    let tag = tag.strip_prefix('#').unwrap_or(&tag);
                    ("EXISTS (SELECT 1 FROM tags WHERE note_id = notes.id AND instr(tag, ?) = 1)", title_key(tag))
                }
                "f" | "folder" => {
                    let value = value.replace('"', "");
                    let folder = value.trim_matches('/');
                    if folder.is_empty() {
                        continue;
                    }
                    let mut key = title_key(folder);
                    // An explicit trailing slash still selects the folder and its descendants.
                    if value.ends_with('/') {
                        key.push('/');
                    }
                    ("instr(notes.folder_key || '/', ?) = 1", key)
                }
                "s" | "source" => {
                    ("instr(notes.source_key, ?) = 1", title_key(&value.replace('"', "")))
                }
                _ => {
                    words.push(token.to_owned());
                    continue;
                }
            };
            if !value.is_empty() {
                conditions.push(condition);
                values.push(value);
            }
        }
        Self { words, conditions, values }
    }
}

impl Index {

    pub fn list_notes(&self) -> Result<Vec<NoteSummary>, Error> {
        let mut stmt = self.conn.prepare("SELECT title, mtime, path, source FROM notes ORDER BY mtime DESC, title COLLATE NOCASE")?;
        Ok(stmt.query_map([], |row| {
            let path: String = row.get(2)?;
            let folder = path.rsplit_once('/').map(|(folder, _)| folder.to_owned()).unwrap_or_default();
            Ok(NoteSummary { title: row.get(0)?, folder, source: row.get(3)?, mtime: row.get::<_, i64>(1)?.div_euclid(1_000_000) })
        })?
            .collect::<Result<_, _>>()?)
    }

    pub fn list_tags(&self) -> Result<Vec<TagCount>, Error> {
        let mut stmt = self.conn.prepare("SELECT tag, count(*) AS n FROM tags GROUP BY tag ORDER BY n DESC, tag")?;
        Ok(stmt.query_map([], |row| Ok(TagCount { tag: row.get(0)?, count: row.get(1)? }))?
            .collect::<Result<_, _>>()?)
    }

    pub fn notes_by_tag(&self, tag: &str) -> Result<Vec<String>, Error> {
        self.titles("SELECT title FROM notes JOIN tags ON tags.note_id = notes.id WHERE tag = ? ORDER BY title COLLATE NOCASE", tag)
    }

    pub fn backlinks(&self, title: &str) -> Result<Vec<String>, Error> {
        self.titles("SELECT title FROM notes JOIN links ON links.source_id = notes.id WHERE target_title = ? ORDER BY title COLLATE NOCASE", title)
    }

    fn titles(&self, sql: &str, filter: &str) -> Result<Vec<String>, Error> {
        let mut stmt = self.conn.prepare(sql)?;
        Ok(stmt.query_map([title_key(filter)], |row| row.get(0))?.collect::<Result<_, _>>()?)
    }
}
