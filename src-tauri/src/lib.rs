mod atomic;
mod commands;
pub mod config;
pub mod daily;
pub mod index;
pub mod meta;
pub mod parser;
pub mod recurring;
#[cfg(target_os = "macos")]
mod tab_menu;
pub mod tasks;
pub mod template;
pub mod trash;
pub mod vault;
pub mod watcher;

use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder
        .menu(tab_menu::build)
        .on_menu_event(tab_menu::dispatch);
    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::Backend::default())
        .setup(|app| {
            let start = || -> Result<(), String> {
                if let Some(path) = config::load_vault(None).map_err(|err| err.to_string())? {
                    app.state::<commands::Backend>()
                        .activate(app.handle(), &path, false)?;
                }
                Ok(())
            };
            if let Err(err) = start() {
                eprintln!("could not open configured vault: {err}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_vault,
            commands::set_vault,
            commands::list_notes,
            commands::read_note,
            commands::save_note,
            commands::create_note,
            commands::list_templates,
            commands::list_tasks,
            commands::list_dated_tasks,
            commands::list_recurring_tasks,
            commands::set_recurring_done,
            commands::set_task,
            commands::open_daily,
            commands::save_attachment,
            commands::rename_note,
            commands::delete_note,
            commands::search,
            commands::list_tags,
            commands::notes_by_tag,
            commands::backlinks,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
