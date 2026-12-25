//! Commands for the camera and microphone pages.
use desktopus_core::studio::obs::{Applied, Effects, Obs, Status};
use desktopus_core::studio::{camera, look, microphone, Device, Kind};
use desktopus_core::store::Store;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;
use tauri::webview::{PermissionKind, PermissionResponse};
use tauri::{AppHandle, Manager, State};

type Result<T> = std::result::Result<T, String>;

/// The connection to OBS. The password is not kept.
#[derive(Default)]
pub struct Studio(Mutex<Option<Obs>>);

async fn away<T: Send + 'static>(job: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(job).await.map_err(|e| e.to_string())?
}

/// Camera and microphone settings, one change at a time.
async fn device<T: Send + 'static>(job: impl FnOnce(PathBuf) -> Result<T> + Send + 'static) -> Result<T> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    away(move || {
        let _guard = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        job(Store::system().home().to_path_buf())
    })
    .await
}

async fn obs<T: Send + 'static>(app: AppHandle, job: impl FnOnce(&mut Obs) -> Result<T> + Send + 'static) -> Result<T> {
    away(move || {
        let studio: State<Studio> = app.state();
        let mut held = studio.0.lock().unwrap_or_else(|e| e.into_inner());
        let result = job(held.as_mut().ok_or("Connect to OBS first")?);
        if held.as_ref().is_some_and(|o| !o.open) {
            *held = None;
        }
        result
    })
    .await
}

fn kind(word: &str) -> Kind {
    if word == "camera" { Kind::Camera } else { Kind::Microphone }
}

#[tauri::command]
pub async fn studio_devices() -> Result<Vec<Device>> {
    device(|_| desktopus_core::studio::devices()).await
}

#[tauri::command]
pub async fn camera_read(key: String) -> Result<camera::State> {
    device(move |home| camera::read(&home, &key)).await
}

#[tauri::command]
pub async fn camera_set(key: String, id: String, value: i32, auto: bool) -> Result<camera::State> {
    device(move |home| camera::set(&home, &key, &id, value, auto)).await
}

#[tauri::command]
pub async fn camera_restore(key: String) -> Result<camera::State> {
    device(move |home| camera::put_back(&home, &key)).await
}

#[tauri::command]
pub async fn microphone_read(key: String) -> Result<microphone::State> {
    device(move |home| microphone::read(&home, &key)).await
}

#[tauri::command]
pub async fn microphone_set(key: String, percent: u8, muted: bool) -> Result<microphone::State> {
    device(move |home| microphone::set(&home, &key, microphone::Level { percent, muted })).await
}

#[tauri::command]
pub async fn microphone_restore(key: String) -> Result<microphone::State> {
    device(move |home| microphone::put_back(&home, &key)).await
}

#[tauri::command]
pub async fn microphone_peak(key: String) -> Result<f32> {
    away(move || microphone::peak(&key)).await
}

#[tauri::command]
pub async fn obs_connect(app: AppHandle, port: u16, password: String) -> Result<Status> {
    away(move || {
        let mut new = Obs::connect(port, &password)?;
        let status = new.status()?;
        *app.state::<Studio>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(new);
        Ok(status)
    })
    .await
}

/// None while Desktopus is not connected.
#[tauri::command]
pub async fn obs_status(app: AppHandle) -> Option<Status> {
    obs(app, |o| o.status()).await.ok()
}

#[tauri::command]
pub fn obs_disconnect(app: AppHandle) {
    *app.state::<Studio>().0.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[tauri::command]
pub async fn obs_read(app: AppHandle, group: String, source: String) -> Result<Applied> {
    obs(app, move |o| o.read(kind(&group), &source)).await
}

#[derive(serde::Deserialize)]
pub struct LutFile {
    name: String,
    text: String,
}

#[tauri::command]
pub async fn obs_apply(app: AppHandle, group: String, source: String, effects: Effects, lut: Option<LutFile>) -> Result<Applied> {
    obs(app, move |o| {
        let path = lut.map(|l| look::save(Store::system().home(), &l.name, &l.text)).transpose()?;
        o.apply(kind(&group), &source, &effects, path.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn obs_create_source(app: AppHandle, group: String, name: String) -> Result<Status> {
    obs(app, move |o| o.create_source(kind(&group), &name)).await
}

#[tauri::command]
pub async fn obs_virtual_camera(app: AppHandle, on: bool) -> Result<Status> {
    obs(app, move |o| o.virtual_camera(on)).await
}

/// 1 for the camera, 2 for the microphone, 0 for nothing.
static CLICKED: AtomicU8 = AtomicU8::new(0);

/// The page calls this right after the user pressed a start button.
#[tauri::command]
pub fn allow_media(group: String) {
    CLICKED.store(if group == "camera" { 1 } else { 2 }, Ordering::SeqCst);
}

/// Says yes once to what the user just clicked. Everything else gets the web
/// view's own question. It is never a no, because the web view would keep that.
pub fn permission(asked: PermissionKind) -> PermissionResponse {
    let number = match asked {
        PermissionKind::Camera => 1,
        PermissionKind::Microphone => 2,
        _ => return PermissionResponse::Default,
    };
    match CLICKED.compare_exchange(number, 0, Ordering::SeqCst, Ordering::SeqCst) {
        Ok(_) => PermissionResponse::Allow,
        Err(_) => PermissionResponse::Default,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_click_allows_one_device_once() {
        assert!(matches!(permission(PermissionKind::Camera), PermissionResponse::Default));
        allow_media("camera".into());
        assert!(matches!(permission(PermissionKind::Microphone), PermissionResponse::Default));
        assert!(matches!(permission(PermissionKind::Geolocation), PermissionResponse::Default));
        assert!(matches!(permission(PermissionKind::Camera), PermissionResponse::Allow));
        assert!(matches!(permission(PermissionKind::Camera), PermissionResponse::Default));
    }
}
