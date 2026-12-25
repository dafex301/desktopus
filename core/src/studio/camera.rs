//! The camera's own settings: brightness, exposure, focus and so on.
use super::{keep_original, original};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Control {
    pub id: String,
    pub name: String,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub default: i32,
    pub value: i32,
    /// Whether the camera chooses the value by itself now.
    pub auto: bool,
    pub can_auto: bool,
    pub can_manual: bool,
}

/// An open camera. It is a trait so tests can use a simulated one.
pub trait Camera {
    fn controls(&self) -> Result<Vec<Control>>;
    /// With `auto` the camera picks the value and may ignore the one given.
    fn set(&self, id: &str, value: i32, auto: bool) -> Result<()>;
}

#[derive(Debug, Serialize)]
pub struct State {
    pub controls: Vec<Control>,
    /// Whether there is a first copy to go back to.
    pub saved: bool,
}

fn state(cam: &dyn Camera, home: &Path, key: &str) -> Result<State> {
    Ok(State { controls: cam.controls()?, saved: original::<Vec<Control>>(home, key)?.is_some() })
}

/// Whether a setting is as wanted. A value the camera moves by itself does not
/// count, and automatic exposure usually moves the gain as well.
fn holds(list: &[Control], id: &str, value: i32, auto: bool) -> bool {
    let auto_exposure = || list.iter().any(|c| c.id == "exposure" && c.auto);
    list.iter().any(|c| c.id == id && c.auto == auto && (auto || c.value == value || id == "gain" && auto_exposure()))
}

/// Some cameras need a moment before they report the new value.
fn check(cam: &dyn Camera, id: &str, value: i32, auto: bool) -> Result<()> {
    let mut now = None;
    for _ in 0..8 {
        let list = cam.controls()?;
        if holds(&list, id, value, auto) {
            return Ok(());
        }
        now = list.into_iter().find(|c| c.id == id);
        std::thread::sleep(Duration::from_millis(40));
    }
    Err(match now {
        Some(c) if c.auto != auto => format!("The camera did not switch {} {}", c.name.to_lowercase(), if auto { "to automatic" } else { "to manual" }),
        Some(c) => format!("The camera did not keep {} at {value}. It reports {}", c.name.to_lowercase(), c.value),
        None => "The camera no longer reports this setting".into(),
    })
}

pub fn change(cam: &dyn Camera, home: &Path, key: &str, id: &str, value: i32, auto: bool) -> Result<State> {
    let now = cam.controls()?;
    let c = now.iter().find(|c| c.id == id).ok_or("This camera does not have that setting")?;
    if auto && !c.can_auto || !auto && !c.can_manual {
        return Err(format!("This camera cannot do that for {}", c.name.to_lowercase()));
    }
    if value < c.min || value > c.max || (!auto && (i64::from(value) - i64::from(c.min)) % i64::from(c.step.max(1)) != 0) {
        return Err(format!("{} must be from {} to {} in steps of {}", c.name, c.min, c.max, c.step));
    }
    if c.auto != auto || !auto && c.value != value {
        keep_original(home, key, &now)?;
        cam.set(id, value, auto)?;
        check(cam, id, value, auto)?;
    }
    state(cam, home, key)
}

/// Puts back every value from before the first change.
pub fn restore(cam: &dyn Camera, home: &Path, key: &str) -> Result<State> {
    let first: Vec<Control> = original(home, key)?.ok_or("Desktopus has not changed this camera")?;
    let mut problems = vec![];
    // Changing one setting can move another, so go over them until all hold.
    for last in [false, false, true] {
        let now = cam.controls()?;
        let wrong: Vec<&Control> = first.iter().filter(|f| now.iter().any(|c| c.id == f.id) && !holds(&now, &f.id, f.value, f.auto)).collect();
        if wrong.is_empty() {
            break;
        }
        for f in wrong {
            let result = cam.set(&f.id, f.value, f.auto).and_then(|_| check(cam, &f.id, f.value, f.auto));
            if let (true, Err(e)) = (last, result) {
                problems.push(e);
            }
        }
    }
    if problems.is_empty() { state(cam, home, key) } else { Err(problems.join(". ")) }
}

fn with<T>(key: &str, job: impl FnOnce(&dyn Camera) -> Result<T>) -> Result<T> {
    let device = super::find(key)?;
    #[cfg(windows)]
    return super::windows::with_camera(&device.path, |cam| job(cam));
    #[cfg(target_os = "linux")]
    return job(&super::v4l2::open(&device.path)?);
    #[cfg(not(any(windows, target_os = "linux")))]
    {
        let _ = (device, job);
        Err("On this system Desktopus cannot reach the camera's own settings".into())
    }
}

pub fn read(home: &Path, key: &str) -> Result<State> {
    with(key, |cam| state(cam, home, key))
}

pub fn set(home: &Path, key: &str, id: &str, value: i32, auto: bool) -> Result<State> {
    with(key, |cam| change(cam, home, key, id, value, auto))
}

pub fn put_back(home: &Path, key: &str) -> Result<State> {
    with(key, |cam| restore(cam, home, key))
}
