mod atomic;
pub mod backup;
mod commands;
pub mod config;
pub mod daily;
mod hidden;
pub mod index;
pub mod meta;
pub mod parser;
pub mod pins;
pub mod recurring;
pub mod reminders;
#[cfg(target_os = "macos")]
mod tab_menu;
pub mod tasks;
pub mod template;
pub mod trash;
pub mod tui;
pub mod vault;
pub mod watcher;

use tauri::Manager;

/// Polls today's reminders and shows a system notification when each one is
/// due. Reminders already past when the app started never fire.
fn spawn_reminder_loop(app: tauri::AppHandle) {
    use std::collections::HashSet;
    use tauri_plugin_notification::NotificationExt;
    let start = chrono::Local::now().naive_local();
    std::thread::spawn(move || {
        let mut fired = HashSet::new();
        loop {
            let now = chrono::Local::now().naive_local();
            let today = now.format("%Y-%m-%d").to_string();
            let todays = app.state::<commands::Backend>().todays_reminders(&today);
            let due: Vec<_> = reminders::due_now(&todays, now, start, &fired).into_iter().cloned().collect();
            for reminder in due {
                let shown = app.notification().builder()
                    .title("Recordatorio")
                    .body(format!("{} {}", reminder.time, reminder.text))
                    .show();
                if let Err(err) = shown {
                    eprintln!("could not show reminder: {err}");
                }
                fired.insert(reminder);
            }
            std::thread::sleep(std::time::Duration::from_secs(15));
        }
    });
}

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
        .plugin(tauri_plugin_notification::init())
        .manage(commands::Backend::default())
        .setup(|app| {
            let start = || -> Result<(), String> {
                if let Some(path) = config::load_vault(None).map_err(|err| err.to_string())? {
                    let backend = app.state::<commands::Backend>();
                    backend.activate(app.handle(), &path, false)?;
                    let vault = backend.vault_path()?;
                    std::thread::spawn(move || {
                        if let Err(err) = backup::create_if_due(&vault) {
                            eprintln!("could not back up vault: {err}");
                        }
                    });
                }
                Ok(())
            };
            if let Err(err) = start() {
                eprintln!("could not open configured vault: {err}");
            }
            spawn_reminder_loop(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_vault,
            commands::set_vault,
            commands::backup_now,
            commands::list_notes,
            commands::list_pins,
            commands::pin_note,
            commands::unpin_note,
            commands::reorder_pins,
            commands::read_note,
            commands::save_note,
            commands::create_note,
            commands::list_templates,
            commands::list_tasks,
            commands::list_dated_tasks,
            commands::list_recurring_tasks,
            commands::set_recurring_done,
            commands::list_reminders,
            commands::add_reminder,
            commands::remove_reminder,
            commands::set_reminder_done,
            commands::list_open_reminders,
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
