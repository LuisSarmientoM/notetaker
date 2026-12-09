use crate::index::{Index, NoteSummary, SearchHit, TagCount, TaskHit};
use crate::vault::{self, Vault};
use crate::watcher::{self, SelfWrites};
use crate::{backup, config, meta, pins, recurring, reminders, tasks, template, trash};
use chrono::Local;
use serde::Serialize;
use notify::RecommendedWatcher;
use notify_debouncer_mini::Debouncer;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::ipc::{InvokeBody, Request};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Default)]
pub(crate) struct Backend(Mutex<Option<ActiveVault>>);

struct ActiveVault {
    vault: Vault,
    index: Index,
    writes: SelfWrites,
    generation: Arc<()>,
    _watcher: Debouncer<RecommendedWatcher>,
}

fn message(err: impl std::fmt::Display) -> String { err.to_string() }

impl Backend {
    pub(crate) fn activate(&self, app: &AppHandle, path: &Path, persist: bool) -> Result<(), String> {
        let mut active = self.0.lock().map_err(message)?;
        let root = path.canonicalize().map_err(message)?;
        let vault = Vault::new(&root);
        if let Err(err) = trash::purge_trash(&vault, Local::now().date_naive()) {
            eprintln!("could not purge trash: {err}");
        }
        let mut index = Index::open(&config::index_dir(None).map_err(message)?, vault.path()).map_err(message)?;
        let generation = Arc::new(());
        let current_generation = generation.clone();
        let handle = app.clone();
        let watcher = watcher::watch(vault.path(), move |paths| {
            let state = handle.state::<Backend>();
            let Ok(mut active) = state.0.lock() else { return };
            let Some(active) = active.as_mut() else { return };
            if !Arc::ptr_eq(&current_generation, &active.generation) {
                return;
            }
            match watcher::reindex_paths(&active.vault, &mut active.index, &mut active.writes, &paths) {
                Ok(changes) if !changes.changed.is_empty() || !changes.removed.is_empty() => {
                    if let Err(err) = handle.emit("vault-changed", changes) {
                        eprintln!("vault event error: {err}");
                    }
                }
                Ok(_) => (),
                Err(err) => eprintln!("vault index update error: {err}"),
            }
            if watcher::pins_changed(&active.vault, &paths)
                && let Err(err) = handle.emit("pins-changed", ())
            {
                eprintln!("pins event error: {err}");
            }
        }).map_err(message)?;

        // Register the watcher before scanning, so writes during startup are not lost.
        if persist {
            index.rebuild(&vault).map_err(message)?;
        } else {
            index.sync_with_vault(&vault).map_err(message)?;
        }
        app.asset_protocol_scope().allow_directory(&root, true).map_err(message)?;
        if persist {
            config::save_vault(None, vault.path()).map_err(message)?;
        }
        let old = active.replace(ActiveVault { vault, index, writes: SelfWrites::default(), generation, _watcher: watcher });
        drop(active);
        drop(old);
        Ok(())
    }

    pub(crate) fn vault_path(&self) -> Result<PathBuf, String> {
        self.with_vault(|active| Ok(active.vault.path().to_path_buf()))
    }

    fn with_vault<T>(&self, operation: impl FnOnce(&mut ActiveVault) -> Result<T, String>) -> Result<T, String> {
        let mut active = self.0.lock().map_err(message)?;
        operation(active.as_mut().ok_or("no vault configured")?)
    }
}

#[tauri::command]
pub(crate) fn get_vault(state: State<'_, Backend>) -> Result<Option<String>, String> {
    Ok(state.0.lock().map_err(message)?.as_ref().map(|active| active.vault.path().to_string_lossy().into_owned()))
}

#[tauri::command]
pub(crate) fn set_vault(app: AppHandle, state: State<'_, Backend>, path: String) -> Result<(), String> {
    state.activate(&app, Path::new(&path), true)
}

#[tauri::command]
pub(crate) async fn backup_now(state: State<'_, Backend>) -> Result<String, String> {
    let vault = state.vault_path()?;
    tauri::async_runtime::spawn_blocking(move || backup::create_now(&vault))
        .await
        .map_err(message)?
        .map(|path| path.to_string_lossy().into_owned())
        .map_err(message)
}

#[tauri::command]
pub(crate) fn list_notes(state: State<'_, Backend>) -> Result<Vec<NoteSummary>, String> {
    state.with_vault(|active| active.index.list_notes().map_err(message))
}

#[tauri::command]
pub(crate) fn list_pins(state: State<'_, Backend>) -> Result<Vec<String>, String> {
    state.with_vault(|active| pins::list(&active.vault).map_err(message))
}

#[tauri::command]
pub(crate) fn pin_note(state: State<'_, Backend>, title: String) -> Result<(), String> {
    state.with_vault(|active| pins::pin(&active.vault, &title).map_err(message))
}

#[tauri::command]
pub(crate) fn unpin_note(state: State<'_, Backend>, title: String) -> Result<(), String> {
    state.with_vault(|active| pins::unpin(&active.vault, &title).map_err(message))
}

#[tauri::command]
pub(crate) fn reorder_pins(state: State<'_, Backend>, titles: Vec<String>) -> Result<(), String> {
    state.with_vault(|active| pins::reorder(&active.vault, &titles).map_err(message))
}

/// Frontmatter `source` / `updated_by` for everything the app writes.
const APP: &str = "app";

/// A note as the editor sees it: the body without frontmatter, plus metadata.
#[derive(Serialize)]
pub(crate) struct NoteDoc {
    title: String,
    folder: String,
    body: String,
    meta: meta::Meta,
}

#[tauri::command]
pub(crate) fn read_note(state: State<'_, Backend>, title: String) -> Result<NoteDoc, String> {
    state.with_vault(|active| {
        let file = active.vault.resolve(&title).map_err(message)?;
        let content = active.vault.read(&file.title).map_err(message)?;
        Ok(NoteDoc {
            folder: file.folder(),
            title: file.title,
            body: meta::split(&content).1.to_owned(),
            meta: meta::read(&content),
        })
    })
}

/// Saves the editor body, keeping the note's frontmatter and stamping the edit.
#[tauri::command]
pub(crate) fn save_note(state: State<'_, Backend>, title: String, body: String) -> Result<(), String> {
    state.with_vault(|active| {
        let existing = active.vault.resolve(&title).map_err(message)?;
        let current = active.vault.read(&existing.title).map_err(message)?;
        let birth = active.vault.created_time(&existing).map(meta::format_time);
        let content = meta::stamp_edit(&meta::replace_body(&current, &body), APP, &meta::now(), birth.as_deref());
        let file = active.vault.write(&existing.title, &content).map_err(message)?;
        active.index.reindex_file(&active.vault, &file).map_err(message)?;
        active.writes.record(&file);
        Ok(())
    })
}

/// `location` is a title or `folder/sub/Title`; `template` names a note in
/// Plantillas/ to start from. Returns the created title.
#[tauri::command]
pub(crate) fn create_note(state: State<'_, Backend>, location: String, template: Option<String>) -> Result<String, String> {
    state.with_vault(|active| {
        let (folder, title) = vault::split_location(&location);
        let body = match template.as_deref().filter(|name| !name.trim().is_empty()) {
            Some(name) => template::note_body(&active.vault, name, title.trim(), Local::now().naive_local()).map_err(message)?,
            None => String::new(),
        };
        let file = active.vault.create_in(folder, title, &meta::stamp_new(&body, APP, &meta::now())).map_err(message)?;
        active.index.reindex_file(&active.vault, &file).map_err(message)?;
        Ok(file.title)
    })
}

/// Opens the daily note of `date` (`YYYY-MM-DD`, default today), creating it
/// from the Diario template when missing, and returns its title.
#[tauri::command]
pub(crate) fn open_daily(state: State<'_, Backend>, date: Option<String>) -> Result<String, String> {
    let now = Local::now().naive_local();
    let now = match date.as_deref() {
        Some(value) => crate::daily::parse_iso_date(value)
            .ok_or_else(|| format!("invalid date: {value}"))?
            .and_time(now.time()),
        None => now,
    };
    state.with_vault(|active| {
        let content = meta::stamp_new(&template::daily_body(&active.vault, now).map_err(message)?, APP, &meta::now());
        let (file, created) = active.vault.open_or_create_daily(now.date(), &content).map_err(message)?;
        if created {
            active.index.reindex_file(&active.vault, &file).map_err(message)?;
        }
        Ok(file.title)
    })
}

/// Accepts an image as a raw IPC body with its extension in `x-ext`.
#[tauri::command]
pub(crate) fn save_attachment(state: State<'_, Backend>, request: Request<'_>) -> Result<String, String> {
    let InvokeBody::Raw(bytes) = request.body() else {
        return Err("attachment requires a raw byte body".into());
    };
    let extension = request.headers().get("x-ext").ok_or("missing x-ext attachment header")?
        .to_str().map_err(message)?;
    state.with_vault(|active| {
        active.vault.save_attachment(bytes, extension, Local::now().naive_local()).map_err(message)
    })
}

/// `new` is a title (rename in place) or `folder/sub/Title` (rename and move);
/// a leading `/` moves to the vault root. Returns the resulting title.
#[tauri::command]
pub(crate) fn rename_note(state: State<'_, Backend>, old: String, new: String) -> Result<String, String> {
    state.with_vault(|active| {
        let moving = new.contains('/');
        let (folder, title) = vault::split_location(&new);
        let title = active.vault.relocate(&old, moving.then_some(folder), title).map_err(message)?;
        active.index.sync_with_vault(&active.vault).map_err(message)?;
        Ok(title)
    })
}

/// Tasks matching `query` (see `Index::tasks`).
#[tauri::command]
pub(crate) fn list_tasks(state: State<'_, Backend>, query: String) -> Result<Vec<TaskHit>, String> {
    state.with_vault(|active| active.index.tasks(&query).map_err(message))
}

/// Tasks due between `from` and `to` (inclusive `YYYY-MM-DD`), done or not.
#[tauri::command]
pub(crate) fn list_dated_tasks(state: State<'_, Backend>, from: String, to: String) -> Result<Vec<TaskHit>, String> {
    state.with_vault(|active| active.index.dated_tasks(&from, &to).map_err(message))
}

/// Pending recurring lines and their recorded completions in the given range.
#[tauri::command]
pub(crate) fn list_recurring_tasks(state: State<'_, Backend>, from: String, to: String) -> Result<recurring::Listing, String> {
    state.with_vault(|active| recurring::list(&active.index, &active.vault, &from, &to).map_err(message))
}

/// Sets the completion of one recurring occurrence without editing the note.
#[tauri::command]
pub(crate) fn set_recurring_done(state: State<'_, Backend>, date: String, title: String, text: String, done: bool) -> Result<(), String> {
    state.with_vault(|active| recurring::set_done(&active.vault, &date, &title, &text, done).map_err(message))
}

/// Reminders stored in the hidden vault folder, within the inclusive range.
#[tauri::command]
pub(crate) fn list_reminders(state: State<'_, Backend>, from: String, to: String) -> Result<Vec<reminders::Reminder>, String> {
    state.with_vault(|active| reminders::list(&active.vault, &from, &to).map_err(message))
}

#[tauri::command]
pub(crate) fn add_reminder(state: State<'_, Backend>, date: String, time: String, text: String) -> Result<(), String> {
    state.with_vault(|active| reminders::add(&active.vault, &date, &time, &text).map_err(message))
}

#[tauri::command]
pub(crate) fn remove_reminder(state: State<'_, Backend>, date: String, time: String, text: String, copy: Option<u32>) -> Result<(), String> {
    state.with_vault(|active| reminders::remove_copy(&active.vault, &date, &time, &text, copy.unwrap_or(0)).map_err(message))
}

#[tauri::command]
pub(crate) fn set_reminder_done(state: State<'_, Backend>, date: String, time: String, text: String, copy: Option<u32>, done: bool) -> Result<(), String> {
    state.with_vault(|active| reminders::set_done(&active.vault, &date, &time, &text, copy.unwrap_or(0), done).map_err(message))
}

/// Reminders from the current minute on, plus earlier ones not yet done.
#[tauri::command]
pub(crate) fn list_open_reminders(state: State<'_, Backend>) -> Result<Vec<reminders::Reminder>, String> {
    let now = chrono::Local::now().naive_local();
    state.with_vault(|active| reminders::open(&active.vault, now).map_err(message))
}

impl Backend {
    /// Today's reminders in the active vault, or none when no vault is open.
    pub(crate) fn todays_reminders(&self, today: &str) -> Vec<reminders::Reminder> {
        self.with_vault(|active| reminders::list(&active.vault, today, today).map_err(message))
            .unwrap_or_default()
    }
}

/// Checks or unchecks file line `line` if it still reads `text`; otherwise fails
/// with "la nota cambió" without writing.
#[tauri::command]
pub(crate) fn set_task(state: State<'_, Backend>, title: String, line: usize, text: String, done: bool) -> Result<(), String> {
    state.with_vault(|active| {
        let file = tasks::set_task(&active.vault, &title, line, Some(&text), done, APP).map_err(message)?;
        active.index.reindex_file(&active.vault, &file).map_err(message)?;
        active.writes.record(&file);
        Ok(())
    })
}

/// Template names in Plantillas/, for the new-note picker.
#[tauri::command]
pub(crate) fn list_templates(state: State<'_, Backend>) -> Result<Vec<String>, String> {
    state.with_vault(|active| template::list(&active.vault).map_err(message))
}

#[tauri::command]
pub(crate) fn delete_note(state: State<'_, Backend>, title: String) -> Result<(), String> {
    state.with_vault(|active| {
        let (file, _) = active.vault.delete_at(&title, Local::now().date_naive()).map_err(message)?;
        active.index.remove_note(&file.title).map_err(message)?;
        Ok(())
    })
}

#[tauri::command]
pub(crate) fn search(state: State<'_, Backend>, query: String) -> Result<Vec<SearchHit>, String> {
    state.with_vault(|active| active.index.search(&query).map_err(message))
}

#[tauri::command]
pub(crate) fn list_tags(state: State<'_, Backend>) -> Result<Vec<TagCount>, String> {
    state.with_vault(|active| active.index.list_tags().map_err(message))
}

#[tauri::command]
pub(crate) fn notes_by_tag(state: State<'_, Backend>, tag: String) -> Result<Vec<String>, String> {
    state.with_vault(|active| active.index.notes_by_tag(&tag).map_err(message))
}

#[tauri::command]
pub(crate) fn backlinks(state: State<'_, Backend>, title: String) -> Result<Vec<String>, String> {
    state.with_vault(|active| active.index.backlinks(&title).map_err(message))
}
