//! What the program does around its window: the list of devices, tray icon, start at login, battery alerts, shared
//! files, settings. Nothing here opens a window.
pub mod battery;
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
