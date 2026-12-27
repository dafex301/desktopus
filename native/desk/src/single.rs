//! A second start only shows the window of the running program.
//! A locked file says who runs: the system frees it also after a crash, and each user has an own one. A named pipe, or a
//! socket next to the file, carries the wake-up.
use interprocess::local_socket::{GenericFilePath, ListenerOptions, Name, Stream, ToFsName, traits::{ListenerExt, Stream as _}};
use std::fs::{self, File, TryLockError};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Keep it for as long as the program runs.
pub struct Only { _lock: Option<File> }

/// None when the program already runs: it has shown its window, so end at once. `show` is called on a thread.
/// Call it before anything touches a device.
pub fn first(show: impl Fn() + Send + 'static) -> Option<Only> {
    // Somebody who tries things out with a separate data folder may do so beside their own Desktopus.
    let dir = desktopus_core::store::Store::elsewhere().unwrap_or_else(|| dirs::data_local_dir().unwrap_or_else(std::env::temp_dir).join("dev.desktopus.app"));
    claim(&dir, show)
}

fn address(dir: &Path) -> std::io::Result<Name<'static>> {
    // Pipes have one namespace for all users of the computer. The folder tells them apart.
    let path = if cfg!(windows) { PathBuf::from(format!(r"\\.\pipe\desktopus-{}", dir.to_string_lossy().replace(['\\', '/', ':'], "-"))) } else { dir.join("show.sock") };
    path.to_fs_name::<GenericFilePath>()
}

fn claim(dir: &Path, show: impl Fn() + Send + 'static) -> Option<Only> {
    let lock = fs::create_dir_all(dir).and_then(|_| File::options().create(true).truncate(false).write(true).open(dir.join("running.lock")));
    // Without the file, better two programs than none.
    let Ok(lock) = lock else { return Some(Only { _lock: None }) };
    match lock.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => { wake(dir); return None; }
        Err(TryLockError::Error(_)) => return Some(Only { _lock: None }),
    }
    if !cfg!(windows) { let _ = fs::remove_file(dir.join("show.sock")); } // Left by a crash.
    match address(dir).and_then(|name| ListenerOptions::new().name(name).create_sync()) {
        // Hanging up tells the other side that it was heard.
        Ok(listener) => drop(std::thread::spawn(move || for call in listener.incoming() {
            match call { Ok(call) => { show(); drop(call); } Err(_) => std::thread::sleep(Duration::from_millis(100)) }
        })),
        Err(e) => desktopus_core::store::note(format!("A second start will not show the window: {e}")),
    }
    Some(Only { _lock: Some(lock) })
}

fn wake(dir: &Path) {
    // Windows lets only the program the user just started bring a window to the front. Hand that on.
    #[cfg(windows)]
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows_sys::Win32::UI::WindowsAndMessaging::ASFW_ANY); }
    // The running one may itself have started just now.
    for _ in 0..40 {
        if let Ok(mut call) = address(dir).and_then(Stream::connect) {
            let _ = call.read(&mut [0]);
            return;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};
    use std::sync::mpsc::channel;

    fn folder(name: &str) -> PathBuf { std::env::temp_dir().join(format!("desktopus-single-{}-{name}", std::process::id())) }

    #[test]
    fn a_second_start_shows_the_first() {
        let (dir, (tx, rx)) = (folder("two"), channel());
        let one = claim(&dir, move || tx.send(()).unwrap());
        assert!(one.is_some());
        for _ in 0..3 {
            assert!(claim(&dir, || panic!("the second one listens")).is_none());
            rx.recv_timeout(Duration::from_secs(5)).unwrap();
        }
        assert!(claim(&folder("another user"), || {}).is_some());
        for d in ["two", "another user"] { let _ = fs::remove_dir_all(folder(d)); }
    }

    /// Not a test by itself: the program that crashes in the next one.
    #[test]
    fn child() {
        let Some(dir) = std::env::var_os("DESK_SINGLE_TEST") else { return };
        let dir = PathBuf::from(dir);
        let _only = claim(&dir, || {}).unwrap();
        fs::write(dir.join("ready"), "").unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }
    #[test]
    fn a_crash_leaves_nothing_behind() {
        let dir = folder("crash");
        let mut other = Command::new(std::env::current_exe().unwrap()).args(["--exact", "single::tests::child"]).env("DESK_SINGLE_TEST", &dir).stdout(Stdio::null()).spawn().unwrap();
        for _ in 0..200 { if dir.join("ready").exists() { break; } std::thread::sleep(Duration::from_millis(50)); }
        assert!(claim(&dir, || {}).is_none(), "the other process runs");
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(claim(&dir, || {}).is_some());
        let _ = fs::remove_dir_all(&dir);
    }
}
