//! The window's commands for the equalizer and volume.
use crate::Result;
use desktopus_core::sound::preset::{self, Import, Preset};
use desktopus_core::sound::{self, Export, Sound, State, Tuning};
use desktopus_core::store::Store;
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

/// Apart from the devices, so a slow mouse never holds up the sound.
pub struct Shared(Mutex<Sound>);

pub fn shared() -> Shared {
    Shared(Mutex::new(Sound::new(sound::system(), Store::system().home())))
}

async fn run<T: Send + 'static>(app: AppHandle, job: impl FnOnce(&Sound) -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let shared = app.state::<Shared>();
        let sound = shared.0.lock().unwrap_or_else(|e| e.into_inner());
        job(&sound)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A comparison may be playing when the window goes away.
pub fn settle(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = run(app, |s| s.settle()).await;
    });
}

#[tauri::command]
pub async fn sound_state(app: AppHandle) -> Result<State> {
    run(app, |s| s.state()).await
}

#[tauri::command]
pub async fn sound_save(app: AppHandle, output: String, tuning: Tuning) -> Result<()> {
    run(app, move |s| s.save(&output, tuning)).await
}

#[tauri::command]
pub async fn sound_switch(app: AppHandle, peace: bool) -> Result<()> {
    run(app, move |s| s.switch(peace)).await
}

#[tauri::command]
pub async fn sound_undo(app: AppHandle) -> Result<bool> {
    run(app, |s| s.undo()).await
}

#[tauri::command]
pub async fn sound_compare(app: AppHandle, output: String, a: Option<Preset>, b: Option<Preset>, second: bool) -> Result<[f64; 2]> {
    run(app, move |s| s.compare(&output, a, b, second)).await
}

#[tauri::command]
pub async fn sound_compare_end(app: AppHandle) -> Result<()> {
    run(app, |s| s.settle()).await
}

#[tauri::command]
pub async fn sound_keep_preset(app: AppHandle, preset: Preset) -> Result<()> {
    run(app, move |s| s.keep_preset(preset)).await
}

#[tauri::command]
pub async fn sound_delete_preset(app: AppHandle, name: String) -> Result<()> {
    run(app, move |s| s.delete_preset(&name)).await
}

#[tauri::command]
pub fn sound_import(name: String, text: String) -> Result<Import> {
    preset::import(&name, &text)
}

#[tauri::command]
pub async fn sound_import_peace(app: AppHandle, name: String) -> Result<Import> {
    run(app, move |s| s.import_peace(&name)).await
}

#[tauri::command]
pub async fn sound_export(app: AppHandle, preset: Preset) -> Result<Export> {
    run(app, move |s| s.export(&preset)).await
}

#[tauri::command]
pub async fn sound_volume(app: AppHandle, output: String, percent: f32) -> Result<()> {
    run(app, move |s| s.set_volume(&output, percent)).await
}

#[tauri::command]
pub async fn sound_mute(app: AppHandle, output: String, muted: bool) -> Result<()> {
    run(app, move |s| s.set_muted(&output, muted)).await
}

/// Opens Equalizer APO's own site in the browser. The address is fixed.
#[tauri::command]
pub fn sound_site() -> Result<()> {
    // With its full path, so that no other explorer.exe can take its place.
    let windows = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let opened = std::process::Command::new(std::path::Path::new(&windows).join("explorer.exe")).arg("https://sourceforge.net/projects/equalizerapo/").spawn();
    opened.map(|_| ()).map_err(|e| e.to_string())
}
