//! A file for somebody who helps: versions, devices and the last lines of the log. Nothing is sent.
//! No serial numbers, no names of people, no folders and no settings.
use crate::Result;
use crate::{log, place, share};
use desktopus_core::scan::Found;
use desktopus_core::store::save_new;
use kit::{Device, Services};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Into Downloads. Slow: asks the devices what they are. Only on a thread.
pub fn write(services: &Services, version: &str) -> Result<PathBuf> { write_in(services, version, &share::downloads()?) }
pub fn write_in(services: &Services, version: &str, dir: &Path) -> Result<PathBuf> {
    Ok(dir.join(save_new(dir, "desktopus-report", ".txt", &text(services, version))?))
}

fn text(services: &Services, version: &str) -> String {
    let (found, home) = { let engine = services.engine(); (engine.scan(), engine.store.home().to_path_buf()) };
    let known: BTreeMap<String, Device> = serde_json::from_value(services.memory.get("known")).unwrap_or_default();
    let scale = place::screen([0.0; 4]).map_or("unknown".into(), |s| format!("{:.0}%", s.scale * 100.0));
    let mut out = format!("Desktopus report\n\nVersion: {version}\nSystem: {}\nScale of the main screen: {scale}\nLast run: {}\n\nDevices\n", system(), if log::last_crash().is_some() { "crashed" } else { "no crash" });
    let mut add = |line: String| { out += "- "; out += &line; out.push('\n'); };
    match &found {
        Ok(all) => all.iter().for_each(|d| add(hid(d))),
        Err(e) => add(format!("Mice, keyboards and controllers could not be listed: {}", log::clean(e))),
    }
    let listed = |id: &str| found.as_ref().is_ok_and(|all| all.iter().any(|d| d.key == id));
    known.iter().filter(|(id, _)| !listed(id)).for_each(|(id, d)| add(other(id, d)));
    out += "\nLog\n";
    for l in log::lines(&home, 200) { out += &l; out.push('\n'); }
    out
}
/// A name somebody gave a device can hold their own.
fn name(name: &str) -> String { if log::personal(name) { "(a device with a personal name)".into() } else { log::people(name) } }
/// "1d57:fa60", the same for every one of this product.
pub(crate) fn usb(id: &str) -> bool { id.len() == 9 && id.bytes().enumerate().all(|(i, b)| if i == 4 { b == b':' } else { b.is_ascii_hexdigit() }) }
fn word(v: Value) -> String { v.as_str().unwrap_or("unknown").replace('_', " ") }
fn hid(d: &Found) -> String {
    let mut parts = vec![name(&d.name), word(json!(d.kind))];
    if usb(&d.key) { parts.push(d.key.clone()); }
    if let Some(c) = d.connection { parts.push(word(json!(c))); }
    parts.push(d.definition.as_ref().map_or("no device file".into(), |f| format!("device file {f}")));
    parts.push(format!("status: {}", word(json!(d.status))));
    parts.join(", ")
}
/// Monitors, cameras and sound, as they were listed last. Their ids belong to this computer and stay here.
fn other(id: &str, d: &Device) -> String {
    let mut parts = vec![name(&d.name), d.kind.clone()];
    if usb(id) { parts.push(id.into()); }
    if !d.connection.is_empty() { parts.push(log::clean(&d.connection)); }
    if let Some(f) = &d.definition { parts.push(format!("device file {f}")); }
    parts.push("status: seen before".into());
    parts.join(", ")
}

/// "Windows 11 (26300)"
pub fn system() -> String {
    #[cfg(windows)]
    {
        let key = windows_registry::LOCAL_MACHINE.open(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
        let build = key.and_then(|k| k.get_string("CurrentBuildNumber")).unwrap_or_default();
        // The name in there still says 10.
        format!("Windows {} ({build})", if build.parse::<u32>().is_ok_and(|b| b >= 22_000) { "11" } else { "10" })
    }
    #[cfg(target_os = "linux")]
    {
        let text = std::fs::read_to_string("/etc/os-release").unwrap_or_default();
        text.lines().find_map(|l| l.strip_prefix("PRETTY_NAME=")).map_or("Linux".into(), |n| n.trim_matches('"').to_string())
    }
    #[cfg(target_os = "macos")]
    {
        let said = std::process::Command::new("sw_vers").arg("-productVersion").output();
        format!("macOS {}", said.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default())
    }
}
