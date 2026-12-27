#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[path = "../../native/desk/src/single.rs"]
mod single;
mod battery;
mod monitor;
mod sound;
mod startup;
mod studio;
mod window;

use desktopus_core::{definition::Definition, engine::Engine, hid::SystemBus, keycodes, live, model::*, scan::Found, store::*};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WebviewWindow, WindowEvent};
use window::show;

type Result<T> = std::result::Result<T, String>;

/// One device operation at a time, so two requests never mix on the wire.
struct Core(Mutex<Engine>);

/// Device work can take seconds, so it runs away from the window's thread.
async fn run<T: Send + 'static>(app: AppHandle, job: impl FnOnce(&Engine) -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(move || {
        let core: State<Core> = app.state();
        let engine = core.0.lock().unwrap_or_else(|e| e.into_inner());
        job(&engine)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn scan(app: AppHandle) -> Result<Vec<Found>> {
    run(app, |e| e.scan()).await
}

#[tauri::command]
async fn definition(app: AppHandle, id: String) -> Result<Option<Definition>> {
    run(app, move |e| Ok(e.definition(&id))).await
}

#[tauri::command]
async fn read(app: AppHandle, window: WebviewWindow, key: String, fresh: Option<bool>) -> Result<DeviceState> {
    // Reading takes seconds. Skip it when the user has moved on to another device in the same window.
    static LATEST: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];
    let latest = &LATEST[usize::from(window.label() == "tray")];
    let mine = latest.fetch_add(1, Ordering::SeqCst) + 1;
    let ask = move |e: &Engine| if fresh == Some(true) { e.read(&key) } else { e.read_gently(&key) };
    run(app, move |e| if latest.load(Ordering::SeqCst) == mine { ask(e) } else { Err("No longer needed".into()) }).await
}

/// What a device held the last time, to show while the real answer is on its way.
#[tauri::command]
async fn last_state(app: AppHandle, key: String, definition: String) -> Result<Option<DeviceState>> {
    run(app, move |e| Ok(e.last(&key, &definition))).await
}

#[tauri::command]
async fn read_macros(app: AppHandle, key: String) -> Result<DeviceState> {
    run(app, move |e| e.load_macros(&key)).await
}

#[tauri::command]
async fn active_profile(app: AppHandle, key: String) -> Result<Option<usize>> {
    run(app, move |e| e.active_profile(&key)).await
}

/// Counts up with every start or stop, which ends the watcher before it.
static INPUT_WATCH: AtomicU32 = AtomicU32::new(0);

/// Sends a `pad-input` event for every change: held buttons and sticks, or null
/// while the controller is not connected. There is one watcher, and it belongs to the main window.
#[tauri::command]
fn watch_input(app: AppHandle, window: WebviewWindow, on: bool, key: Option<String>) {
    if window.label() != "main" {
        return;
    }
    let mine = INPUT_WATCH.fetch_add(1, Ordering::SeqCst) + 1;
    if let Some(key) = key.filter(|_| on) {
        std::thread::spawn(move || {
            live::watch(&SystemBus, &key, || INPUT_WATCH.load(Ordering::SeqCst) == mine, |input| {
                let _ = app.emit("pad-input", input);
            });
        });
    }
}

#[tauri::command]
async fn apply(app: AppHandle, key: String, definition: Option<String>, changes: Vec<Change>, accept_untested: bool) -> Result<DeviceState> {
    run(app, move |e| e.apply_to(&key, definition.as_deref(), &changes, accept_untested)).await
}

#[tauri::command]
async fn backup(app: AppHandle, key: String) -> Result<Backup> {
    run(app, move |e| e.backup(&key)).await
}

#[tauri::command]
async fn backups(app: AppHandle, key: String) -> Result<Vec<Backup>> {
    run(app, move |e| Ok(e.store.backups(&key))).await
}

#[tauri::command]
async fn restore(app: AppHandle, key: String, definition: Option<String>, file: String, accept_untested: bool) -> Result<DeviceState> {
    run(app, move |e| e.restore_to(&key, definition.as_deref(), &file, accept_untested)).await
}

#[tauri::command]
async fn import_definition(app: AppHandle, text: String) -> Result<Definition> {
    run(app, move |e| e.store.import(&text)).await
}

#[tauri::command]
async fn model_list(app: AppHandle) -> Result<Vec<UserModel>> {
    run(app, |e| Ok(e.store.models())).await
}

#[tauri::command]
async fn model_save(app: AppHandle, id: String, text: String) -> Result<()> {
    run(app, move |e| e.store.save_model(&id, &text)).await
}

#[tauri::command]
async fn model_remove(app: AppHandle, id: String) -> Result<()> {
    run(app, move |e| e.store.remove_model(&id)).await
}

/// Saves the report in Desktopus's folder and returns where it went.
#[tauri::command]
async fn save_report(app: AppHandle, key: String) -> Result<String> {
    run(app, move |e| {
        let text = serde_json::to_string_pretty(&e.report(&key)?).map_err(|e| e.to_string())?;
        let dir = e.store.home().join("reports");
        let path = dir.join(format!("{}.json", key.replace(':', "-")));
        std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)).map_err(|e| e.to_string())?;
        Ok(path.display().to_string())
    })
    .await
}

/// Saves a shared device in the Downloads folder, never over another file, and returns its name.
#[tauri::command]
async fn save_share(app: AppHandle, name: String, text: String) -> Result<String> {
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    run(app, move |_| desktopus_core::store::save_share(&dir, &name, &text)).await
}

#[tauri::command]
fn key_names() -> Vec<keycodes::KeyName> {
    keycodes::all()
}

/// Keeps the battery level in the tray tooltip and warns when it is low. It only listens.
fn watch_battery(app: AppHandle) {
    std::thread::spawn(move || {
        let engine = Engine::new(Box::new(SystemBus), Store::system());
        let mut low = battery::Low::default();
        loop {
            let levels = engine.batteries();
            for text in low.news(&levels) {
                if battery::alerts() {
                    battery::show(&text);
                }
            }
            let lines: Vec<String> = levels.iter().map(|(name, b)| format!("{name}: {}%", b.percent)).collect();
            if let Some(tray) = app.tray_by_id("main") {
                let text = if lines.is_empty() { "Desktopus".into() } else { lines.join("\n") };
                let _ = tray.set_tooltip(Some(text));
            }
            std::thread::sleep(Duration::from_secs(120));
        }
    });
}

/// The windows only ever show the app's own pages.
fn ours(url: &tauri::Url) -> bool {
    url.scheme() == "tauri" || (matches!(url.scheme(), "http" | "https") && url.host_str() == Some("tauri.localhost"))
}

static APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

fn main() {
    // A second start only shows the running window.
    let Some(_only) = single::first(|| if let Some(app) = APP.get() { let too = app.clone(); let _ = app.run_on_main_thread(move || show(&too)); }) else { return };
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::Builder::new().args(["--hidden"]).build())
        .plugin(tauri::plugin::Builder::<_, ()>::new("stay").on_navigation(|_, url| ours(url)).build())
        .manage(Core(Mutex::new(Engine::new(Box::new(SystemBus), Store::system()))))
        .manage(sound::shared())
        .manage(studio::Studio::default())
        .on_permission_request(|_, kind| studio::permission(kind))
        .manage(monitor::system())
        .invoke_handler(tauri::generate_handler![
            scan, definition, read, last_state, read_macros, active_profile, watch_input, apply, backup, backups, restore, import_definition, save_report, save_share, key_names,
            model_list, model_save, model_remove, startup::autostart, startup::set_autostart, battery::battery_alerts, battery::set_battery_alerts,
            window::unsaved, window::open_device, window::take_open_device, window::window_theme, window::hide_tray, window::tray_ready,
            monitor::monitor_list, monitor::monitor_hdr, monitor::monitor_read, monitor::monitor_set, monitor::monitor_apply, monitor::monitor_restore,
            monitor::monitor_brightness_everywhere, monitor::monitor_scenes, monitor::monitor_scene, monitor::monitor_save_scene,
            monitor::monitor_remove_scene, monitor::monitor_switch_input, monitor::monitor_keep_input,
            sound::sound_state, sound::sound_save, sound::sound_switch, sound::sound_undo, sound::sound_compare, sound::sound_compare_end,
            sound::sound_keep_preset, sound::sound_delete_preset, sound::sound_import, sound::sound_import_peace, sound::sound_export,
            sound::sound_volume, sound::sound_mute, sound::sound_site,
            studio::studio_devices, studio::camera_read, studio::camera_set, studio::camera_restore,
            studio::microphone_read, studio::microphone_set, studio::microphone_restore, studio::microphone_peak,
            studio::obs_connect, studio::obs_status, studio::obs_disconnect, studio::obs_read, studio::obs_apply,
            studio::obs_create_source, studio::obs_virtual_camera, studio::allow_media
        ])
        .setup(|app| {
            let _ = APP.set(app.handle().clone());
            let open = MenuItem::with_id(app, "open", "Open Desktopus", true, None::<&str>)?;
            startup::take_over(app.handle());
            let start = startup::autostart(app.handle().clone());
            let startup = CheckMenuItem::with_id(app, "startup", "Start at login", true, start, None::<&str>)?;
            app.manage(startup::Item(startup.clone()));
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let line = PredefinedMenuItem::separator(app)?;
            let menu = Menu::with_items(app, &[&open, &startup, &line, &quit])?;
            TrayIconBuilder::with_id("main")
                .icon(tauri::include_image!("icons/tray.png"))
                .tooltip("Desktopus")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "open" => show(app),
                    "startup" => drop(startup::set_autostart(app.clone(), !startup::autostart(app.clone()))),
                    "quit" => {
                        monitor::before_quit(app);
                        app.exit(0)
                    },
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| window::clicked(tray.app_handle(), event))
                .build(app)?;
            if !std::env::args().any(|a| a == "--hidden") {
                show(app.handle());
            }
            watch_battery(app.handle().clone());
            Ok(())
        })
        // Closing frees the window, unless that would lose unsaved changes. The panel closes when it loses
        // the focus; while it is still being made, the focus only moves around inside it.
        .on_window_event(|window, event| match (window.label(), event) {
            ("tray", WindowEvent::Focused(false)) if window.is_visible().unwrap_or(false) => window::hide(window.app_handle()),
            ("main", WindowEvent::CloseRequested { api, .. }) if window::keep_hidden(window) => {
                api.prevent_close();
                let _ = window.hide();
            }
            ("main", WindowEvent::Destroyed) => {
                INPUT_WATCH.fetch_add(1, Ordering::SeqCst);
                window::closed();
                sound::settle(window.app_handle());
            }
            _ => {}
        })
        .build(tauri::generate_context!())
        .expect("Desktopus could not start")
        .run(|_app, event| match event {
            // Stay in the tray without a window. Quit in the tray menu has a code.
            RunEvent::ExitRequested { api, code: None, .. } => api.prevent_exit(),
            #[cfg(target_os = "macos")]
            RunEvent::Reopen { .. } => show(_app),
            _ => {}
        });
}

#[cfg(test)]
mod tests {
    use super::ours;

    #[test]
    fn windows_never_leave_the_app() {
        let is = |u: &str| ours(&u.parse().unwrap());
        assert!(is("tauri://localhost/index.html") && is("http://tauri.localhost/tray.html?clear"));
        for u in ["https://example.com/", "http://tauri.localhost.example.com/", "file:///C:/x.html", "data:text/html,x", "http://localhost/"] {
            assert!(!is(u), "{u}");
        }
    }
}
