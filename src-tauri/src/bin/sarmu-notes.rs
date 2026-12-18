//! `sarmu-notes`: agent CLI over the sarmu notes vault (PLAN section 9).
//!
//! Note content is read from stdin. File changes go through `vault` and update
//! the index. `delete` moves a note to the hidden `.papelera/` folder; each
//! command except `tui` and `backup` purges trash from earlier calendar months
//! before running.

use chrono::Local;
use clap::{Parser, Subcommand};
use notetaker_lib::{backup, config, daily::daily_location, index::Index, meta, pins, tasks, template, trash, tui, vault};
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Parser)]
#[command(name = "sarmu-notes", version, about = "Read and write the sarmu notes vault")]
struct Cli {
    /// Vault folder (overrides NOTES_VAULT and the app's saved vault)
    #[arg(long, global = true, value_name = "PATH")]
    vault: Option<PathBuf>,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a note with stdin as content
    Create {
        title: String,
        /// Vault-relative folder, created if missing (for example `Proyectos/Atlas`)
        #[arg(long, value_name = "FOLDER", default_value = "")]
        folder: String,
        /// Start from a template in Plantillas/; stdin (optional) is appended after it
        #[arg(long, value_name = "NAME")]
        template: Option<String>,
    },
    /// Append stdin to a note in any folder, creating it if missing
    Append {
        title: String,
        /// Must match an existing note's folder; otherwise sets the folder for a new note.
        /// Use "" for the vault root.
        #[arg(long, value_name = "FOLDER")]
        folder: Option<String>,
    },
    /// Move a note to another folder (`""` is the vault root); links keep working
    Move { title: String, folder: String },
    /// Move a note to recoverable trash in .papelera/ until the end of the month
    Delete { title: String },
    /// Pin an existing note at the end of the sidebar's pinned list
    Pin { title: String },
    /// Remove a pin without changing the note
    Unpin { title: String },
    /// List pinned notes in sidebar order, one title per line
    Pins,
    /// Print a note's content
    Read { title: String },
    /// Full-text search: one `<title>\t<snippet>` line per result
    ///
    /// Filters match case-insensitive prefixes: t: (tag: or #), f: (folder:),
    /// and s: (source:). Use double quotes around folder values with spaces.
    Search { query: String },
    /// Notes that reference [[title]]
    Backlinks { title: String },
    /// All tags with their count: one `<tag>\t<count>` line per tag
    Tags,
    /// Tasks (`- [ ]` lines): one `<title>\t<line>\t[ ]\t<text>` line per task
    ///
    /// Pending tasks only unless the query has the word `hechas`. Accepts the
    /// t:/f:/s: filters of `search`; other words must appear in the task text.
    /// `<line>` is the file line as printed by `read`.
    Tasks {
        #[arg(default_value = "")]
        query: String,
    },
    /// Mark the task on file line `<line>` of a note as done
    Done { title: String, line: usize },
    /// Print today's daily-note title (`dd-mm-yyyy`); `daily append` writes to it
    Daily {
        #[command(subcommand)]
        action: Option<DailyAction>,
    },
    /// Create a compressed vault backup immediately and print its path
    Backup,
    /// Browse, search and read notes in a terminal UI (read-only)
    ///
    /// Keys: j/k move, Enter read, / search, Esc clear or back, d today's
    /// daily note, q quit.
    Tui,
}

#[derive(Subcommand)]
enum DailyAction {
    /// Append stdin to today's daily note, creating it from Plantillas/Diario if missing
    Append,
}

/// Frontmatter `source` / `updated_by` for everything this CLI writes.
const AGENT: &str = "agent";

const NO_VAULT: &str =
    "no vault configured (use --vault, NOTES_VAULT or choose a folder in the app)";

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::from(1)
        }
    }
}

fn resolve_vault(flag: Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(path) = flag {
        return Ok(path);
    }
    if let Some(path) = std::env::var_os("NOTES_VAULT").filter(|v| !v.is_empty()) {
        return Ok(PathBuf::from(path));
    }
    config::load_vault(None)
        .map_err(|err| err.to_string())?
        .ok_or_else(|| NO_VAULT.to_owned())
}

fn read_stdin() -> Result<String, String> {
    let mut content = String::new();
    io::stdin().read_to_string(&mut content).map_err(|err| err.to_string())?;
    if content.is_empty() {
        return Err("empty content".to_owned());
    }
    Ok(content)
}

/// Reads stdin, treating an interactive terminal as empty input.
fn read_stdin_allow_empty() -> Result<String, String> {
    let mut content = String::new();
    if !io::IsTerminal::is_terminal(&io::stdin()) {
        io::stdin().read_to_string(&mut content).map_err(|err| err.to_string())?;
    }
    Ok(content)
}

/// Appends `addition` to an existing note's body and stamps the edit.
fn append_to(vault: &vault::Vault, existing: &vault::NoteFile, addition: &str) -> Result<vault::NoteFile, String> {
    let current = vault.read(&existing.title).map_err(|e| e.to_string())?;
    let body = meta::split(&current).1;
    let joined = format!("{}\n\n{addition}", body.trim_end_matches(['\n', '\r']));
    let birth = vault.created_time(existing).map(meta::format_time);
    let stamped = meta::stamp_edit(&meta::replace_body(&current, &joined), AGENT, &meta::now(), birth.as_deref());
    vault.write(&existing.title, &stamped).map_err(|e| e.to_string())
}

fn open_index(vault: &vault::Vault) -> Result<Index, String> {
    let dir = config::index_dir(None).map_err(|e| e.to_string())?;
    Index::open(&dir, vault.path()).map_err(|e| e.to_string())
}

fn run(cli: Cli) -> Result<(), String> {
    let interactive = io::IsTerminal::is_terminal(&io::stdout()) && io::IsTerminal::is_terminal(&io::stdin());
    if matches!(cli.command, Command::Tui) && !interactive {
        return Err("sarmu-notes tui needs an interactive terminal".to_owned());
    }
    let vault = vault::Vault::new(resolve_vault(cli.vault)?);
    // Neither the backup nor the read-only TUI needs to modify the vault.
    if let Command::Backup = cli.command {
        let path = backup::create_now(vault.path()).map_err(|err| err.to_string())?;
        return writeln!(io::stdout().lock(), "{}", path.display()).map_err(|err| err.to_string());
    }
    if let Command::Tui = cli.command {
        let index = synced_index(&vault)?;
        return tui::run(vault, index);
    }
    let today = Local::now().date_naive();
    if let Err(err) = trash::purge_trash(&vault, today) {
        eprintln!("warning: could not purge trash: {err}");
    }
    let mut out = io::stdout().lock();
    let mut print = |s: &str| out.write_all(s.as_bytes()).map_err(|e| e.to_string());

    match cli.command {
        Command::Create { title, folder, template: name } => {
            vault::validate_title(&title).map_err(|e| e.to_string())?;
            vault::validate_folder(&folder).map_err(|e| e.to_string())?;
            let body = match name {
                Some(name) => {
                    let rendered = template::note_body(&vault, &name, title.trim(), Local::now().naive_local())
                        .map_err(|e| e.to_string())?;
                    let extra = read_stdin_allow_empty()?;
                    if extra.is_empty() { rendered } else { format!("{}\n\n{extra}", rendered.trim_end_matches(['\n', '\r'])) }
                }
                None => read_stdin()?,
            };
            let content = meta::stamp_new(&body, AGENT, &meta::now());
            let file = vault.create_in(&folder, &title, &content).map_err(|e| e.to_string())?;
            reindex(&vault, &file.title);
            print(&format!("created: {}\n", location(&file.folder(), title.trim())))
        }
        Command::Append { title, folder } => {
            vault::validate_title(&title).map_err(|e| e.to_string())?;
            let folder = folder.as_deref().map(vault::validate_folder).transpose().map_err(|e| e.to_string())?;
            let addition = read_stdin()?;
            let (file, verb) = match vault.resolve(&title) {
                Ok(existing) => {
                    if let Some(requested) = folder.as_deref() {
                        let actual = existing.folder();
                        if actual != requested {
                            return Err(format!("note {:?} is in folder {}, not {}",
                                existing.title, folder_label(&actual), folder_label(requested)));
                        }
                    }
                    (append_to(&vault, &existing, &addition)?, "appended")
                }
                Err(vault::Error::NotFound(_)) => {
                    let content = meta::stamp_new(&addition, AGENT, &meta::now());
                    (vault.create_in(folder.as_deref().unwrap_or_default(), &title, &content).map_err(|e| e.to_string())?, "created")
                }
                Err(err) => return Err(err.to_string()),
            };
            reindex(&vault, &file.title);
            print(&format!("{verb}: {title}\n"))
        }
        Command::Move { title, folder } => {
            let before = vault.resolve(&title).map_err(|e| e.to_string())?;
            let after = vault.move_to(&before.title, &folder).map_err(|e| e.to_string())?;
            reindex(&vault, &after.title);
            print(&format!("moved: {} -> {}\n",
                location(&before.folder(), &before.title), location(&after.folder(), &after.title)))
        }
        Command::Delete { title } => {
            let (file, destination) = vault.delete_at(&title, today).map_err(|e| e.to_string())?;
            if let Err(err) = open_index(&vault).and_then(|mut index| {
                index.remove_note(&file.title).map_err(|e| e.to_string())
            }) {
                eprintln!("warning: note deleted but index not updated: {err}");
            }
            print(&format!("deleted: {} (moved to {destination})\n", file.title))
        }
        Command::Pin { title } => pins::pin(&vault, &title).map_err(|e| e.to_string()),
        Command::Unpin { title } => pins::unpin(&vault, &title).map_err(|e| e.to_string()),
        Command::Pins => {
            for title in pins::list(&vault).map_err(|e| e.to_string())? {
                print(&format!("{title}\n"))?;
            }
            Ok(())
        }
        Command::Read { title } => {
            let content = vault.read(&title).map_err(|e| e.to_string())?;
            print(&content)
        }
        Command::Search { query } => {
            let index = synced_index(&vault)?;
            for hit in index.search(&query).map_err(|e| e.to_string())? {
                let snippet = hit.snippet.replace(['\n', '\r', '\t'], " ");
                print(&format!("{}\t{snippet}\n", hit.title))?;
            }
            Ok(())
        }
        Command::Backlinks { title } => {
            let index = synced_index(&vault)?;
            for source in index.backlinks(&title).map_err(|e| e.to_string())? {
                print(&format!("{source}\n"))?;
            }
            Ok(())
        }
        Command::Tasks { query } => {
            let index = synced_index(&vault)?;
            for task in index.tasks(&query).map_err(|e| e.to_string())? {
                let mark = if task.done { "[x]" } else { "[ ]" };
                let text = task.text.replace(['\n', '\r', '\t'], " ");
                print(&format!("{}\t{}\t{mark}\t{text}\n", task.title, task.line))?;
            }
            Ok(())
        }
        Command::Done { title, line } => {
            let file = tasks::set_task(&vault, &title, line, None, true, AGENT).map_err(|e| e.to_string())?;
            reindex(&vault, &file.title);
            print(&format!("done: {}:{line}\n", file.title))
        }
        Command::Daily { action: None } => {
            let (_, title) = daily_location(Local::now().date_naive());
            print(&format!("{title}\n"))
        }
        Command::Daily { action: Some(DailyAction::Append) } => {
            let addition = read_stdin()?;
            let now = Local::now().naive_local();
            let (folder, title) = daily_location(now.date());
            let (file, verb) = match vault.resolve(&title) {
                Ok(existing) => (append_to(&vault, &existing, &addition)?, "appended"),
                Err(vault::Error::NotFound(_)) => {
                    let rendered = template::daily_body(&vault, now).map_err(|e| e.to_string())?;
                    let body = if rendered.is_empty() { addition } else { format!("{}\n\n{addition}", rendered.trim_end_matches(['\n', '\r'])) };
                    let content = meta::stamp_new(&body, AGENT, &meta::now());
                    (vault.create_in(&folder, &title, &content).map_err(|e| e.to_string())?, "created")
                }
                Err(err) => return Err(err.to_string()),
            };
            reindex(&vault, &file.title);
            print(&format!("{verb}: {title}\n"))
        }
        Command::Backup | Command::Tui => unreachable!("handled before stdout is locked"),
        Command::Tags => {
            let index = synced_index(&vault)?;
            for tag in index.list_tags().map_err(|e| e.to_string())? {
                print(&format!("{}\t{}\n", tag.tag, tag.count))?;
            }
            Ok(())
        }
    }
}

fn folder_label(folder: &str) -> String {
    if folder.is_empty() { "the vault root".to_owned() } else { format!("{folder:?}") }
}

fn location(folder: &str, title: &str) -> String {
    if folder.is_empty() { title.to_owned() } else { format!("{folder}/{title}") }
}

/// Opens the index and runs the startup scan so results match the files on disk.
fn synced_index(vault: &vault::Vault) -> Result<Index, String> {
    let mut index = open_index(vault)?;
    index.sync_with_vault(vault).map_err(|e| e.to_string())?;
    Ok(index)
}

/// The file is already written; an index failure is reported but does not fail
/// the command, because every read command rescans the vault anyway.
fn reindex(vault: &vault::Vault, title: &str) {
    let result = open_index(vault).and_then(|mut index| {
        index.reindex_note(vault, title).map_err(|e| e.to_string())
    });
    if let Err(err) = result {
        eprintln!("warning: note saved but index not updated: {err}");
    }
}
