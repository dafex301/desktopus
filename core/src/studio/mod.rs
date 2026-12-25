//! Cameras and microphones. Hardware settings go through the system's standard
//! interfaces only, and looks and effects are handed to OBS Studio.
pub mod camera;
pub mod look;
pub mod microphone;
pub mod obs;
#[cfg(target_os = "linux")]
mod v4l2;
#[cfg(windows)]
mod windows;

use crate::Result;
use serde::{de::DeserializeOwned, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Camera,
    Microphone,
}

#[derive(Clone, Debug, Serialize)]
pub struct Device {
    pub key: String,
    pub name: String,
    pub kind: Kind,
    /// Whether Desktopus can reach the device's own settings on this system.
    pub hardware: bool,
    /// What the system calls it.
    #[serde(skip)]
    pub path: String,
}

impl Device {
    #[allow(dead_code)] // macOS lists no devices of its own
    fn new(kind: Kind, name: String, path: String) -> Self {
        let word = if kind == Kind::Camera { "camera" } else { "microphone" };
        // The path can hold a serial number, so only a short hash of it is used.
        Device { key: format!("{word}:{}", short_hash(path.as_bytes())), name, kind, hardware: true, path }
    }

    /// For systems where Desktopus only offers the preview and OBS.
    #[allow(dead_code)]
    fn general(kind: Kind) -> Self {
        let (key, name) = if kind == Kind::Camera { ("camera:any", "Camera") } else { ("microphone:any", "Microphone") };
        Device { key: key.into(), name: name.into(), kind, hardware: false, path: String::new() }
    }
}

/// Lists devices without turning any of them on.
pub fn devices() -> Result<Vec<Device>> {
    #[cfg(windows)]
    return windows::devices();
    #[cfg(target_os = "linux")]
    return Ok(v4l2::devices().into_iter().chain([Device::general(Kind::Microphone)]).collect());
    #[cfg(not(any(windows, target_os = "linux")))]
    return Ok(vec![Device::general(Kind::Camera), Device::general(Kind::Microphone)]);
}

fn find(key: &str) -> Result<Device> {
    devices()?.into_iter().find(|d| d.key == key).ok_or_else(|| "The device is no longer connected".into())
}

pub(crate) fn short_hash(data: &[u8]) -> String {
    Sha256::digest(data).iter().take(6).map(|b| format!("{b:02x}")).collect()
}

fn original_path(home: &Path, key: &str) -> PathBuf {
    home.join("studio").join(format!("{}.json", key.replace(':', "-")))
}

/// The settings from before Desktopus's first change, if it changed any.
pub(crate) fn original<T: DeserializeOwned>(home: &Path, key: &str) -> Result<Option<T>> {
    let path = original_path(home, key);
    if !path.exists() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map(Some).map_err(|e| format!("The saved settings in {} cannot be read: {e}", path.display()))
}

/// Saves the settings once. Later changes never overwrite the first copy.
pub(crate) fn keep_original<T: Serialize + DeserializeOwned>(home: &Path, key: &str, now: &T) -> Result<()> {
    if original::<T>(home, key)?.is_none() {
        crate::store::write(&original_path(home, key), now)?;
    }
    Ok(())
}
