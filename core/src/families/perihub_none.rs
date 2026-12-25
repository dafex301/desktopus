//! The same functions as `perihub.rs`, for systems PeriHub does not support.
use crate::definition::Definition;
use crate::hid::{Bus, Interface};
use crate::model::{Change, DeviceState};
use crate::scan::Found;
use crate::Result;
use std::path::Path;

const NO: &str = "This device works on Windows and Linux only";

pub fn identify(_: &dyn Bus, _: &[Interface], _: &mut Found) -> bool {
    false
}

pub fn definition(_: &str) -> Option<Definition> {
    None
}

pub fn listed() -> Vec<serde_json::Value> {
    vec![]
}

pub fn table() -> String {
    String::new()
}

pub fn read(_: &dyn Bus, _: &[Interface], _: &Path) -> Result<DeviceState> {
    Err(NO.into())
}

pub fn check(_: &dyn Bus, _: &[Interface], _: &Path, _: &[Change], _: bool) -> Result<()> {
    Err(NO.into())
}

pub fn apply(_: &dyn Bus, _: &[Interface], _: &Path, _: &[Change], _: bool) -> Result<()> {
    Err(NO.into())
}

pub fn restore(_: &dyn Bus, _: &[Interface], _: &Path, _: &DeviceState, _: bool) -> Result<()> {
    Err(NO.into())
}
