use crate::index::{Index, NoteSummary, SearchHit, TagCount};
use crate::vault::{self, Vault};
use crate::watcher::{self, SelfWrites};
use crate::{config, meta};
use chrono::Local;
use serde::Serialize;
use notify::RecommendedWatcher;
use notify_debouncer_mini::Debouncer;
use std::path::Path;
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
pub(crate) fn list_notes(state: State<'_, Backend>) -> Result<Vec<NoteSummary>, String> {
    state.with_vault(|active| active.index.list_notes().map_err(message))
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

/// `location` is a title or `folder/sub/Title`; returns the created title.
#[tauri::command]
pub(crate) fn create_note(state: State<'_, Backend>, location: String) -> Result<String, String> {
    state.with_vault(|active| {
        let (folder, title) = vault::split_location(&location);
        let file = active.vault.create_in(folder, title, &meta::stamp_new("", APP, &meta::now())).map_err(message)?;
        active.index.reindex_file(&active.vault, &file).map_err(message)?;
        Ok(file.title)
    })
}

/// Opens today's local daily note and returns its title.
#[tauri::command]
pub(crate) fn open_daily(state: State<'_, Backend>) -> Result<String, String> {
    state.with_vault(|active| {
        let date = Local::now().date_naive();
        let content = meta::stamp_new("", APP, &meta::now());
        let (file, created) = active.vault.open_or_create_daily(date, &content).map_err(message)?;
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
        let title = vault::validate_title(title).map_err(message)?.to_owned();
        if moving {
            vault::validate_folder(folder).map_err(message)?;
        }
        let current = active.vault.resolve(&old).map_err(message)?;
        if current.title != title {
            active.vault.rename(&current.title, &title).map_err(message)?;
        }
        if moving {
            active.vault.move_to(&title, folder).map_err(message)?;
        }
        active.index.sync_with_vault(&active.vault).map_err(message)?;
        Ok(title)
    })
}

#[tauri::command]
pub(crate) fn delete_note(state: State<'_, Backend>, title: String) -> Result<(), String> {
    state.with_vault(|active| {
        let file = active.vault.delete(&title).map_err(message)?;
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
