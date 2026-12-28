//! What the program does around its window: the list of devices, tray icon, start at login, battery alerts, shared
//! files, settings. Nothing here opens a window.
pub mod log;
pub mod moving;
pub mod report;
pub mod battery;
pub mod changes;
pub mod gather;
pub mod place;
pub mod settings;
pub mod share;
pub mod single;
pub mod startup;
pub mod tray;

pub use gather::Desk;
pub use kit::Result;

/// The window library asks Windows for every raw move of the mouse, also outside the window, and wakes up a thousand times
/// a second for nothing. Call it once the loop runs, on the main thread. Clicks, moves and keys in the window still arrive.
pub fn no_raw_input() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::Input::{RAWINPUTDEVICE, RIDEV_REMOVE, RegisterRawInputDevices};
        // Page 1 is for desktops: 2 is a mouse, 6 a keyboard.
        let off = [2, 6].map(|usage| RAWINPUTDEVICE { usUsagePage: 1, usUsage: usage, dwFlags: RIDEV_REMOVE, hwndTarget: std::ptr::null_mut() });
        RegisterRawInputDevices(off.as_ptr(), 2, size_of::<RAWINPUTDEVICE>() as u32);
    }
}

/// A program with windows has no terminal of its own on Windows. This one writes into the terminal it was started from,
/// unless its words go to a file or another program anyway.
pub fn terminal() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE};
        if GetStdHandle(STD_OUTPUT_HANDLE).is_null() { AttachConsole(ATTACH_PARENT_PROCESS); }
    }
}

/// Gives memory that was used and is free again back to Windows, which otherwise leaves it with the program.
pub fn tidy() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Memory::{HeapOptimizeResources, HeapSetInformation};
        // Version 1 of what this call takes, and no flags.
        let what = [1u32, 0];
        HeapSetInformation(std::ptr::null_mut(), HeapOptimizeResources, (&raw const what).cast(), size_of_val(&what));
    }
}

/// Call it on a thread that draws what the user waits for. On a Mac an ordinary thread stands behind everything that another
/// program computes, so that things stutter while a video is being made. These threads only work while something moves.
pub fn drawing() {
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" { fn pthread_set_qos_class_self_np(class: u32, less: i32) -> i32; }
        const USER_INTERACTIVE: u32 = 0x21;
        // SAFETY: it only touches the thread that calls it.
        unsafe { pthread_set_qos_class_self_np(USER_INTERACTIVE, 0); }
    }
}

/// Whether the user asked the system for fewer animations.
pub fn still() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW};
        let mut on = 1i32;
        return SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut on).cast(), 0) != 0 && on == 0;
    }
    #[cfg(target_os = "macos")]
    return said("defaults", &["read", "com.apple.universalaccess", "reduceMotion"]) == "1";
    #[cfg(target_os = "linux")]
    return said("gsettings", &["get", "org.gnome.desktop.interface", "enable-animations"]) == "false";
}
#[cfg(not(windows))]
fn said(program: &str, args: &[&str]) -> String {
    std::process::Command::new(program).args(args).output().map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
}

/// How to get more out of a device, on our website.
pub const GUIDE: &str = "https://dafex301.github.io/desktopus/customize/";
/// Opens a page of the project in the user's browser. Only addresses that are written in the program or start like ours.
pub fn visit(page: &str) -> Result<()> {
    if !["https://github.com/dafex301/desktopus", GUIDE].iter().any(|ours| page.starts_with(ours)) || page.chars().any(|c| c.is_whitespace() || c.is_control() || c == '"') { return Err("This is not a page of Desktopus".into()); }
    open(page.as_ref())
}
/// Shows a folder of the program, or the folder a file lies in with the file picked.
pub fn reveal(path: &std::path::Path) -> Result<()> {
    #[cfg(windows)]
    if path.is_file() { 
        use std::os::windows::process::CommandExt;
        // Explorer reads this its own way: one word, with quotes around the path only.
        return start(std::process::Command::new(explorer()).raw_arg(format!("/select,\"{}\"", path.display())));
    }
    #[cfg(target_os = "macos")]
    if path.is_file() { return start(std::process::Command::new("open").arg("-R").arg(path)); }
    open(if path.is_file() { path.parent().unwrap_or(path) } else { path }.as_os_str())
}
#[cfg(windows)]
fn explorer() -> std::path::PathBuf { std::env::var_os("SystemRoot").map_or_else(|| "C:\\Windows".into(), std::path::PathBuf::from).join("explorer.exe") }
fn open(what: &std::ffi::OsStr) -> Result<()> {
    #[cfg(windows)]
    let program = explorer();
    #[cfg(target_os = "macos")]
    let program = "open";
    #[cfg(target_os = "linux")]
    let program = "xdg-open";
    start(std::process::Command::new(program).arg(what))
}
fn start(c: &mut std::process::Command) -> Result<()> { c.spawn().map(drop).map_err(|e| format!("This could not be opened: {e}")) }
