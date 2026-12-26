//! The window's commands for monitors. Each runs away from the window's thread,
//! and none of them waits for the other devices.
use desktopus_core::monitor::{scenes::Scene, *};
use desktopus_core::store::Store;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State as Managed};

type Result<T> = std::result::Result<T, String>;

pub fn system() -> Monitors {
    Monitors::new(Box::new(SystemScreens), &Store::system())
}

async fn run<T: Send + 'static>(app: AppHandle, job: impl FnOnce(&Monitors) -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let monitors: Managed<Monitors> = app.state();
        job(&monitors)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn monitor_list(app: AppHandle) -> Result<Vec<Info>> {
    run(app, |m| m.list()).await
}

#[tauri::command]
pub async fn monitor_hdr(app: AppHandle, key: String, on: bool) -> Result<Vec<Info>> {
    run(app, move |m| m.set_hdr(&key, on)).await
}

#[tauri::command]
pub async fn monitor_read(app: AppHandle, key: String) -> Result<State> {
    run(app, move |m| m.read(&key)).await
}

#[tauri::command]
pub async fn monitor_set(app: AppHandle, key: String, feature: Feature, value: u16) -> Result<Outcome> {
    run(app, move |m| m.set(&key, feature, value)).await
}

#[tauri::command]
pub async fn monitor_apply(app: AppHandle, key: String, values: Values) -> Result<Applied> {
    run(app, move |m| m.apply(&key, &values)).await
}

#[tauri::command]
pub async fn monitor_restore(app: AppHandle, key: String) -> Result<Applied> {
    run(app, move |m| m.restore(&key)).await
}

#[tauri::command]
pub async fn monitor_brightness_everywhere(app: AppHandle, percent: u8) -> Result<Vec<AllResult>> {
    run(app, move |m| m.brightness_everywhere(percent)).await
}

#[tauri::command]
pub async fn monitor_scenes(app: AppHandle) -> Result<Vec<Scene>> {
    run(app, |m| Ok(m.scenes())).await
}

#[tauri::command]
pub async fn monitor_scene(app: AppHandle, key: String, name: String) -> Result<Applied> {
    run(app, move |m| m.apply_scene(&key, &name)).await
}

#[tauri::command]
pub async fn monitor_save_scene(app: AppHandle, key: String, name: String) -> Result<Vec<Scene>> {
    run(app, move |m| m.save_scene(&key, &name)).await
}

#[tauri::command]
pub async fn monitor_remove_scene(app: AppHandle, name: String) -> Result<Vec<Scene>> {
    run(app, move |m| m.remove_scene(&name)).await
}

/// Switches the input and starts the clock here, not in the window: the window
/// may be on the very screen that went black.
#[tauri::command]
pub async fn monitor_switch_input(app: AppHandle, key: String, value: u16) -> Result<u64> {
    let id = run(app.clone(), move |m| m.switch_input(&key, value)).await?;
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(15));
        let monitors: Managed<Monitors> = app.state();
        // The monitor can need a moment before it listens again.
        for _ in 0..15 {
            match monitors.undo_input(id) {
                Ok(false) => return,
                Ok(true) => {
                    let _ = app.emit("monitor-input", "Nobody confirmed the new input, so Desktopus switched back.");
                    return;
                }
                Err(_) => std::thread::sleep(Duration::from_secs(2)),
            }
        }
        monitors.give_up_input(id);
        let _ = app.emit("monitor-input", "Desktopus could not switch back, because the monitor no longer listens to this computer. Choose the input with the buttons on the monitor.");
    });
    Ok(id)
}

#[tauri::command]
pub async fn monitor_keep_input(app: AppHandle, id: u64) -> Result<bool> {
    run(app, move |m| Ok(m.keep_input(id))).await
}

/// Quitting ends the clock, so go back now.
pub fn before_quit(app: &AppHandle) {
    let monitors: Managed<Monitors> = app.state();
    if let Some(id) = monitors.waiting_input() {
        let _ = monitors.undo_input(id);
    }
}
