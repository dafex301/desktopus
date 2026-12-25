//! Starting at login, in the tray menu and in the window.
use crate::Result;
use desktopus_core::store::Store;
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_autostart::ManagerExt;

/// The entry in the tray menu, which shows the same.
pub struct Item(pub CheckMenuItem<Wry>);

#[tauri::command]
pub fn autostart(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

/// Returns what the system has now.
#[tauri::command]
pub fn set_autostart(app: AppHandle, on: bool) -> Result<bool> {
    let auto = app.autolaunch();
    let done = match Store::elsewhere() {
        Some(_) => Err("Start at login stays as it is while the app uses a separate data folder".into()),
        None => if on { auto.enable() } else { auto.disable() }.map_err(|e| e.to_string()),
    };
    let now = autostart(app.clone());
    let _ = app.state::<Item>().0.set_checked(now);
    done.map(|_| now)
}

/// An entry from when the app was called Setel starts the old program. Ours takes its place.
pub fn take_over(app: &AppHandle) {
    // A build that somebody is only trying out must not end up in the system's settings.
    if cfg!(debug_assertions) || Store::elsewhere().is_some() {
        return;
    }
    let Ok(exe) = std::env::current_exe() else { return };
    let old = auto_launch::AutoLaunchBuilder::new().set_app_name("Setel").set_app_path(&exe.to_string_lossy()).build();
    let Ok(old) = old else { return };
    if old.is_enabled().unwrap_or(false) && app.autolaunch().enable().is_ok() {
        let _ = old.disable();
    }
}
