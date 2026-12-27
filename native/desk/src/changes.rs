//! Tells when a device was plugged in or pulled out, and when the computer wakes up. Costs nothing while nothing happens.
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::Duration;

type Tell = Box<dyn Fn() + Send + Sync>;
static TELL: OnceLock<Tell> = OnceLock::new();
static LAST: AtomicU64 = AtomicU64::new(0);

/// `tell` is called on a thread, once things have been quiet for a second: one mouse is many devices for the system.
pub fn watch(tell: impl Fn() + Send + Sync + 'static) {
    if TELL.set(Box::new(tell)).is_ok() { system::start(); }
}
fn changed() {
    let mine = LAST.fetch_add(1, SeqCst) + 1;
    // Only the first of a row starts a thread, and that one waits for the others.
    static WAITS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if WAITS.swap(true, SeqCst) { return; }
    std::thread::spawn(move || {
        let mut seen = mine;
        loop {
            std::thread::sleep(Duration::from_millis(1000));
            let now = LAST.load(SeqCst);
            if now == seen { break; }
            seen = now;
        }
        WAITS.store(false, SeqCst);
        if let Some(t) = TELL.get() { t(); }
    });
}

#[cfg(windows)]
mod system {
    use std::ffi::c_void;
    use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
    use windows_sys::Win32::System::Power::{DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, PowerRegisterSuspendResumeNotification};
    use windows_sys::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_APMRESUMEAUTOMATIC};

    // Both run on threads of the system and must return at once.
    unsafe extern "system" fn plugged(_: HCMNOTIFICATION, _: *const c_void, action: CM_NOTIFY_ACTION, _: *const CM_NOTIFY_EVENT_DATA, _: u32) -> u32 {
        if matches!(action, CM_NOTIFY_ACTION_DEVICEINTERFACEARRIVAL | CM_NOTIFY_ACTION_DEVICEINTERFACEREMOVAL) { super::changed(); }
        0
    }
    unsafe extern "system" fn power(_: *const c_void, what: u32, _: *const c_void) -> u32 {
        if what == PBT_APMRESUMEAUTOMATIC { super::changed(); }
        0
    }
    /// For the whole life of the program, so nothing is ever taken back.
    pub fn start() {
        unsafe {
            let mut filter: CM_NOTIFY_FILTER = std::mem::zeroed();
            (filter.cbSize, filter.FilterType, filter.Flags) = (size_of::<CM_NOTIFY_FILTER>() as u32, CM_NOTIFY_FILTER_TYPE_DEVICEINTERFACE, CM_NOTIFY_FILTER_FLAG_ALL_INTERFACE_CLASSES);
            let mut handle = std::mem::zeroed();
            CM_Register_Notification(&filter, std::ptr::null(), Some(plugged), &mut handle);
            let wake = Box::leak(Box::new(DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(power), Context: std::ptr::null_mut() }));
            let mut handle = std::ptr::null_mut();
            PowerRegisterSuspendResumeNotification(DEVICE_NOTIFY_CALLBACK, (&raw mut *wake).cast(), &mut handle);
        }
    }
}
/// The names in /dev change with the devices, and reading them asks no device anything.
#[cfg(target_os = "linux")]
mod system {
    pub fn start() {
        std::thread::spawn(|| {
            let names = || { let mut v: Vec<_> = std::fs::read_dir("/dev").into_iter().flatten().flatten().map(|e| e.file_name()).filter(|n| { let n = n.to_string_lossy(); n.starts_with("hidraw") || n.starts_with("video") }).collect(); v.sort(); v };
            let mut last = names();
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3));
                let now = names();
                if now != last { last = now; super::changed(); }
            }
        });
    }
}
/// Tells whether the desktop is dark, now and whenever that changes. Not every Linux desktop has a word for it: then nothing comes.
#[cfg(target_os = "linux")]
pub fn dark(tell: impl Fn(bool) + Send + 'static) {
    use std::io::BufRead;
    use std::process::{Command, Stdio};
    std::thread::spawn(move || {
        let ask = |what: &str| { let mut c = Command::new("gsettings"); c.args([what, "org.gnome.desktop.interface", "color-scheme"]).stderr(Stdio::null()); c };
        let Ok(now) = ask("get").output() else { return };
        if !now.status.success() { return; }
        tell(String::from_utf8_lossy(&now.stdout).contains("dark"));
        let Ok(mut child) = ask("monitor").stdout(Stdio::piped()).spawn() else { return };
        for line in child.stdout.take().into_iter().flat_map(|o| std::io::BufReader::new(o).lines()).map_while(|l| l.ok()) { tell(line.contains("dark")); }
        let _ = child.wait();
    });
}
/// The window looks again whenever it comes to the front.
#[cfg(target_os = "macos")]
mod system { pub fn start() {} }

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    #[test]
    fn many_changes_at_once_are_told_once() {
        static N: AtomicUsize = AtomicUsize::new(0);
        TELL.get_or_init(|| Box::new(|| { N.fetch_add(1, SeqCst); }));
        for _ in 0..30 { changed(); std::thread::sleep(Duration::from_millis(10)); }
        assert_eq!(N.load(SeqCst), 0);
        std::thread::sleep(Duration::from_millis(2300));
        assert_eq!(N.load(SeqCst), 1);
    }
}
