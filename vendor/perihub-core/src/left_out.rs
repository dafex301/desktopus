//! Written for Desktopus: what the drivers name from the modules that were left out. None of it does anything.

pub mod softmacro {
    pub const TRIGGER_KEYS: [u8; 8] = [0x6E, 0x73, 0x68, 0x69, 0x6A, 0x6B, 0x6C, 0x6D];
}

pub mod game_lighting {
    pub mod discovery {
        pub fn only_ours(_folder: &std::path::Path) -> bool {
            false
        }
    }
}

#[cfg(target_os = "linux")]
pub mod focus {
    pub mod hyprland {
        use std::path::{Path, PathBuf};
        pub fn socket_dir() -> Option<PathBuf> {
            None
        }
        pub fn request(_dir: &Path, _command: &str) -> Option<serde_json::Value> {
            None
        }
    }
}

/// Desktopus never listens to keys.
#[cfg(windows)]
pub mod rawinput {
    pub struct Subscription;
    pub struct KeyEvent {
        pub usage: u8,
        pub released: bool,
    }
    pub fn subscribe(_device: &str, _on_key: impl Fn(KeyEvent) + Send + 'static) -> crate::Result<Subscription> {
        Err(crate::Error::Invalid("left out of Desktopus".into()))
    }
}
