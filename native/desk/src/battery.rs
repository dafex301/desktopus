//! Tells the user once when a battery is low.
use crate::Result;
use desktopus_core::{engine::Engine, hid::SystemBus, model::Battery, store::Store};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Duration;

const LOW: u8 = 20;
/// A level that moves around the limit must not warn again and again.
const FINE: u8 = 30;

/// How often in a row each device was low.
#[derive(Default)]
pub struct Low(HashMap<String, u32>);
impl Low {
    /// What to say now. A single low value can be a slip of a device that just woke up, so two in a row count.
    /// Devices that are asleep are not in the list, and nothing changes for them.
    pub fn news(&mut self, levels: &[(String, Battery)]) -> Vec<String> {
        let mut out = vec![];
        for (name, b) in levels {
            if b.charging || b.percent >= FINE {
                self.0.remove(name);
            } else if b.percent <= LOW {
                let times = self.0.entry(name.clone()).or_default();
                *times = times.saturating_add(1);
                if *times == 2 { out.push(format!("{name} has {}% battery left", b.percent)); }
            } else if self.0.get(name) == Some(&1) {
                self.0.remove(name);
            }
        }
        out
    }
}

/// The file is there only when the user wants no alerts.
fn off(home: &Path) -> PathBuf { home.join("no-battery-alerts.txt") }
pub fn alerts() -> bool { !off(Store::system().home()).exists() }
pub fn set_alerts(on: bool) -> Result<()> { set_in(Store::system().home(), on) }
fn set_in(home: &Path, on: bool) -> Result<()> {
    match on {
        true if !off(home).exists() => Ok(()),
        true => std::fs::remove_file(off(home)),
        false => std::fs::create_dir_all(home).and_then(|_| std::fs::write(off(home), "")),
    }.map_err(|e| e.to_string())
}

fn show(text: &str) {
    let mut n = notify_rust::Notification::new();
    n.summary("Low battery").body(text);
    #[cfg(windows)]
    {
        // Windows shows nothing from a program it has no name for.
        const ID: &str = "dev.desktopus.app";
        let _ = windows_registry::CURRENT_USER.create(format!(r"Software\Classes\AppUserModelId\{ID}")).and_then(|k| k.set_string("DisplayName", "Desktopus"));
        n.app_id(ID);
    }
    #[cfg(target_os = "linux")]
    n.appname("Desktopus").icon("Desktopus");
    if let Err(e) = n.show() { crate::log::note(format!("No notification: {e}")); }
}

fn tooltip(levels: &[(String, Battery)]) -> String {
    let lines: Vec<String> = levels.iter().map(|(name, b)| format!("{name}: {}%", b.percent)).collect();
    if lines.is_empty() { "Desktopus".into() } else { lines.join("\n") }
}

/// Gives the tray's tooltip every two minutes, from its own thread, and warns when a battery is low. It only listens.
pub fn watch(tell: impl Fn(String) + Send + 'static) {
    std::thread::spawn(move || {
        let engine = Engine::new(Box::new(SystemBus), Store::system());
        let mut low = Low::default();
        loop {
            let levels = engine.batteries();
            for text in low.news(&levels) { if alerts() { show(&text); } }
            tell(tooltip(&levels));
            std::thread::sleep(Duration::from_secs(120));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(name: &str, percent: u8, charging: bool) -> (String, Battery) { (name.into(), Battery { percent, charging }) }

    #[test]
    fn warns_once_until_it_was_charged() {
        let mut low = Low::default();
        let mut say = |percent, charging| low.news(&[at("Mouse", percent, charging)]).len();
        assert_eq!([say(21, false), say(20, false), say(20, false), say(19, false), say(21, false), say(18, false)], [0, 0, 1, 0, 0, 0]);
        assert_eq!([say(18, true), say(20, false), say(20, false)], [0, 0, 1], "again after charging");
        assert_eq!([say(80, false), say(0, false), say(80, false), say(0, false)], [0; 4], "one odd value says nothing");
        assert!(low.news(&[]).is_empty());
    }
    #[test]
    fn the_tooltip_lists_all_batteries() {
        assert_eq!(tooltip(&[]), "Desktopus");
        assert_eq!(tooltip(&[at("Mouse", 80, false), at("Buds", 5, true)]), "Mouse: 80%\nBuds: 5%");
    }
    #[test]
    fn alerts_are_on_until_switched_off() {
        let home = std::env::temp_dir().join(format!("desktopus-battery-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        for (on, there) in [(true, false), (false, true), (false, true), (true, false)] {
            set_in(&home, on).unwrap();
            assert_eq!(off(&home).exists(), there);
        }
        let _ = std::fs::remove_dir_all(&home);
    }
}
