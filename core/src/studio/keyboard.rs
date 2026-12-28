//! The light under the keys of a MacBook.
use super::{keep_original, original};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Where the settings from before the first change are kept.
const KEY: &str = "keyboard:light";

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Glow {
    /// 0 to 100
    pub percent: u8,
    /// The system changes it with the light in the room.
    pub auto: bool,
    /// After how many seconds without a key it goes out. 0 is never.
    pub rest: u32,
}

/// It is a trait so tests can use a simulated one.
pub trait Light {
    fn now(&self) -> Result<Glow>;
    /// The room is so bright that the system keeps the light off.
    fn bright_room(&self) -> bool;
    fn set_percent(&self, percent: u8) -> Result<()>;
    fn set_auto(&self, on: bool) -> Result<()>;
    fn set_rest(&self, seconds: u32) -> Result<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct State {
    #[serde(flatten)]
    pub glow: Glow,
    pub bright_room: bool,
    pub saved: bool,
}

/// One thing at a time: with `auto` on the system moves the brightness by itself, so what was not asked for is not sent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Percent(u8),
    Auto(bool),
    Rest(u32),
}

pub fn state(light: &dyn Light, home: &Path) -> Result<State> {
    Ok(State { glow: light.now()?, bright_room: light.bright_room(), saved: original::<Glow>(home, KEY)?.is_some() })
}

fn send(light: &dyn Light, change: Change) -> Result<()> {
    match change {
        Change::Percent(p) => light.set_percent(p)?,
        Change::Auto(on) => light.set_auto(on)?,
        Change::Rest(s) => light.set_rest(s)?,
    }
    let now = light.now()?;
    let kept = match change {
        Change::Percent(p) => now.percent.abs_diff(p) <= 2,
        Change::Auto(on) => now.auto == on,
        Change::Rest(s) => now.rest == s,
    };
    if kept { Ok(()) } else { Err("The keyboard light did not keep the change".into()) }
}

pub fn change(light: &dyn Light, home: &Path, wanted: Change) -> Result<State> {
    if matches!(wanted, Change::Percent(101..)) {
        return Err("The brightness goes from 0 to 100".into());
    }
    keep_original(home, KEY, &light.now()?)?;
    send(light, wanted)?;
    state(light, home)
}

pub fn restore(light: &dyn Light, home: &Path) -> Result<State> {
    let first: Glow = original(home, KEY)?.ok_or("Desktopus has not changed the keyboard light")?;
    send(light, Change::Rest(first.rest))?;
    // The brightness last: the system chooses its own when `auto` comes on.
    send(light, Change::Auto(first.auto))?;
    send(light, Change::Percent(first.percent))?;
    state(light, home)
}

/// Whether this computer has such a light and lets Desktopus reach it.
pub fn there() -> bool {
    #[cfg(target_os = "macos")]
    return super::macos::has_light();
    #[cfg(not(target_os = "macos"))]
    false
}

fn with<T>(job: impl FnOnce(&dyn Light) -> Result<T>) -> Result<T> {
    #[cfg(target_os = "macos")]
    return super::macos::with_light(job);
    #[cfg(not(target_os = "macos"))]
    {
        let _ = job;
        Err("On this system Desktopus cannot reach a keyboard light".into())
    }
}

pub fn read(home: &Path) -> Result<State> {
    with(|l| state(l, home))
}
pub fn set(home: &Path, wanted: Change) -> Result<State> {
    with(|l| change(l, home, wanted))
}
pub fn put_back(home: &Path) -> Result<State> {
    with(|l| restore(l, home))
}
