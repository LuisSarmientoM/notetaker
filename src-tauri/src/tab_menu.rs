use tauri::menu::{Menu, MenuEvent, MenuItem, MenuItemKind, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Emitter, Wry};

const NEW_TAB: &str = "notetaker-new-tab";
const CLOSE_TAB: &str = "notetaker-close-tab";

pub(crate) fn build(app: &AppHandle<Wry>) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::default(app)?;
    let close_window = PredefinedMenuItem::close_window(app, None)?.text()?;
    let new_tab = MenuItem::with_id(app, NEW_TAB, "New Tab", true, Some("CmdOrCtrl+Shift+T"))?;
    let close_tab = MenuItem::with_id(app, CLOSE_TAB, "Close Tab", true, Some("CmdOrCtrl+W"))?;

    let mut has_file_menu = false;
    for item in menu.items()? {
        if let MenuItemKind::Submenu(submenu) = item {
            // Tauri installs the native Close Window role in both File and Window.
            for child in submenu.items()? {
                if let MenuItemKind::Predefined(native) = &child {
                    if native.text()? == close_window {
                        submenu.remove(&child)?;
                    }
                }
            }
            if submenu.text()? == "File" {
                submenu.insert(&new_tab, 0)?;
                submenu.insert(&close_tab, 1)?;
                has_file_menu = true;
            }
        }
    }
    if !has_file_menu {
        menu.append(&Submenu::with_items(
            app,
            "File",
            true,
            &[&new_tab, &close_tab],
        )?)?;
    }
    Ok(menu)
}

pub(crate) fn dispatch(app: &AppHandle<Wry>, event: MenuEvent) {
    let action = match event.id().as_ref() {
        NEW_TAB => "new-tab",
        CLOSE_TAB => "close-tab",
        _ => return,
    };
    if let Err(error) = app.emit_to("main", "tab-shortcut", action) {
        eprintln!("could not dispatch tab shortcut: {error}");
    }
}
