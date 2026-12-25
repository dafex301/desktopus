//! Tells the user once when a battery is low.
use crate::Result;
use desktopus_core::model::Battery;
use desktopus_core::store::Store;
use std::collections::HashMap;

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
                if *times == 2 {
                    out.push(format!("{name} has {}% battery left", b.percent));
                }
            } else if self.0.get(name) == Some(&1) {
                self.0.remove(name);
            }
        }
        out
    }
}

/// The file is there only when the user wants no alerts.
fn off() -> std::path::PathBuf {
    Store::system().home().join("no-battery-alerts.txt")
}

pub fn alerts() -> bool {
    !off().exists()
}

#[tauri::command]
pub fn battery_alerts() -> bool {
    alerts()
}

#[tauri::command]
pub fn set_battery_alerts(on: bool) -> Result<()> {
    let done = match on {
        true if alerts() => Ok(()),
        true => std::fs::remove_file(off()),
        false => std::fs::create_dir_all(Store::system().home()).and_then(|_| std::fs::write(off(), "")),
    };
    done.map_err(|e| e.to_string())
}

pub fn show(text: &str) {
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
    if let Err(e) = n.show() {
        eprintln!("No notification: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Shows a real one: cargo test -p desktopus-app -- --ignored notification
    #[test]
    #[ignore]
    fn shows_a_notification() {
        show("Test mouse has 20% battery left");
    }

    #[test]
    fn warns_once_until_it_was_charged() {
        let mut low = Low::default();
        let mut at = |percent, charging| low.news(&[("Mouse".into(), Battery { percent, charging })]).len();
        assert_eq!([at(21, false), at(20, false), at(20, false), at(19, false), at(21, false), at(18, false)], [0, 0, 1, 0, 0, 0]);
        assert_eq!([at(18, true), at(20, false), at(20, false)], [0, 0, 1], "again after charging");
        assert_eq!([at(80, false), at(0, false), at(80, false), at(0, false)], [0; 4], "one odd value says nothing");
        assert!(low.news(&[]).is_empty());
    }
}
