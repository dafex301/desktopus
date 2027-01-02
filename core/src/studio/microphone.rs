//! Input level and mute, as the system keeps them.
use super::{keep_original, original};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Level {
    /// 0 to 100, the same number the system's sound settings show.
    pub percent: u8,
    pub muted: bool,
}

/// It is a trait so tests can use a simulated one.
pub trait Microphone {
    fn level(&self) -> Result<Level>;
    fn set_percent(&self, percent: u8) -> Result<()>;
    fn set_muted(&self, muted: bool) -> Result<()>;
    /// The loudest sample since the last question, 0 to 1. It never starts the
    /// microphone, so it stays at 0 until some program listens.
    fn peak(&self) -> Result<f32>;
}

#[derive(Debug, Serialize)]
pub struct State {
    #[serde(flatten)]
    pub level: Level,
    pub saved: bool,
}

fn state(mic: &dyn Microphone, home: &Path, key: &str) -> Result<State> {
    Ok(State { level: mic.level()?, saved: original::<Level>(home, key)?.is_some() })
}

fn send(mic: &dyn Microphone, now: Level, wanted: Level) -> Result<()> {
    if now.percent != wanted.percent {
        mic.set_percent(wanted.percent)?;
    }
    if now.muted != wanted.muted {
        mic.set_muted(wanted.muted)?;
    }
    let got = mic.level()?;
    // Drivers round to their own steps.
    if got.percent.abs_diff(wanted.percent) > 2 || got.muted != wanted.muted {
        return Err(format!("The microphone did not keep the change. It is at {}%{}", got.percent, if got.muted { ", muted" } else { "" }));
    }
    Ok(())
}

pub fn change(mic: &dyn Microphone, home: &Path, key: &str, wanted: Level) -> Result<State> {
    if wanted.percent > 100 {
        return Err("The level goes from 0 to 100".into());
    }
    let now = mic.level()?;
    if now != wanted {
        keep_original(home, key, &now)?;
        send(mic, now, wanted)?;
    }
    state(mic, home, key)
}

pub fn restore(mic: &dyn Microphone, home: &Path, key: &str) -> Result<State> {
    let first: Level = original(home, key)?.ok_or("Desktopus has not changed this microphone")?;
    send(mic, mic.level()?, first)?;
    state(mic, home, key)
}

fn with<T>(key: &str, job: impl FnOnce(&dyn Microphone) -> Result<T>) -> Result<T> {
    let device = super::find(key)?;
    #[cfg(windows)]
    return super::windows::with_microphone(&device.path, |mic| job(mic));
    #[cfg(target_os = "macos")]
    return super::macos::with_microphone(&device.path, |mic| job(mic));
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (device, job);
        Err("On this system Desktopus cannot reach the microphone's own settings".into())
    }
}

pub fn read(home: &Path, key: &str) -> Result<State> {
    with(key, |mic| state(mic, home, key))
}

pub fn set(home: &Path, key: &str, wanted: Level) -> Result<State> {
    with(key, |mic| change(mic, home, key, wanted))
}

pub fn put_back(home: &Path, key: &str) -> Result<State> {
    with(key, |mic| restore(mic, home, key))
}

pub fn peak(key: &str) -> Result<f32> {
    // Asked many times a second, so the device list is not read again.
    #[cfg(windows)]
    return super::windows::peak(key);
    #[cfg(not(windows))]
    with(key, |mic| mic.peak())
}
