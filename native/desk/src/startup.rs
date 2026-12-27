//! Starting at login, in the tray menu and in the settings.
use crate::Result;
use auto_launch::{AutoLaunch, AutoLaunchBuilder};
use desktopus_core::store::Store;

/// One entry in the system's list, by its name.
trait Entry {
    fn on(&self) -> bool;
    fn enable(&self) -> Result<()>;
    fn disable(&self) -> Result<()>;
}
impl Entry for AutoLaunch {
    fn on(&self) -> bool { self.is_enabled().unwrap_or(false) }
    fn enable(&self) -> Result<()> { AutoLaunch::enable(self).map_err(|e| e.to_string()) }
    fn disable(&self) -> Result<()> { AutoLaunch::disable(self).map_err(|e| e.to_string()) }
}
/// The version with web pages wrote the same name and argument through the same crate, so this is also its entry.
fn entry(name: &str) -> Result<AutoLaunch> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    #[cfg(target_os = "macos")]
    let exe = exe.canonicalize().map_err(|e| e.to_string())?;
    AutoLaunchBuilder::new().set_app_name(name).set_app_path(&exe.to_string_lossy()).set_args(&["--hidden"]).build().map_err(|e| e.to_string())
}

/// Whether the system started the program, so that no window opens.
pub fn hidden() -> bool { std::env::args().any(|a| a == "--hidden") }
pub fn on() -> bool { entry("Desktopus").is_ok_and(|e| e.on()) }
/// Returns what the system has now: show that in the tray menu, also after an error.
pub fn set(on: bool) -> Result<bool> { change(&entry("Desktopus")?, on, Store::elsewhere().is_some()) }
fn change(ours: &dyn Entry, on: bool, elsewhere: bool) -> Result<bool> {
    if elsewhere { return Err("Start at login stays as it is while the app uses a separate data folder".into()); }
    if on { ours.enable() } else { ours.disable() }?;
    Ok(ours.on())
}

/// An entry from when the app was called Setel starts the old program. Ours takes its place. Once at the start.
pub fn take_over() {
    // A build that somebody is only trying out must not end up in the system's settings.
    if cfg!(debug_assertions) || Store::elsewhere().is_some() { return; }
    if let (Ok(old), Ok(ours)) = (entry("Setel"), entry("Desktopus")) { replace(&old, &ours); }
}
fn replace(old: &dyn Entry, ours: &dyn Entry) {
    if old.on() && ours.enable().is_ok() { let _ = old.disable(); }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    /// The system's list in memory. `locked` refuses to write.
    struct Fake<'a> { list: &'a RefCell<BTreeMap<String, String>>, name: &'a str, line: &'a str, locked: bool }
    impl Entry for Fake<'_> {
        fn on(&self) -> bool { self.list.borrow().contains_key(self.name) }
        fn enable(&self) -> Result<()> { if self.locked { return Err("no".into()); } self.list.borrow_mut().insert(self.name.into(), self.line.into()); Ok(()) }
        fn disable(&self) -> Result<()> { self.list.borrow_mut().remove(self.name); Ok(()) }
    }

    #[test]
    fn the_entry_of_the_version_before_is_replaced_and_not_doubled() {
        let list = RefCell::new(BTreeMap::from([("Desktopus".to_string(), "before.exe --hidden".to_string())]));
        let ours = Fake { list: &list, name: "Desktopus", line: "now.exe --hidden", locked: false };
        assert!(ours.on());
        assert_eq!(change(&ours, true, false), Ok(true));
        assert_eq!(*list.borrow(), BTreeMap::from([("Desktopus".into(), "now.exe --hidden".into())]));
        assert_eq!(change(&ours, false, false), Ok(false));
        assert!(list.borrow().is_empty());
        assert!(change(&ours, true, true).is_err() && list.borrow().is_empty(), "a separate data folder changes nothing");
    }
    #[test]
    fn the_old_name_goes_only_when_ours_is_there() {
        for (locked, left) in [(false, "Desktopus"), (true, "Setel")] {
            let list = RefCell::new(BTreeMap::from([("Setel".to_string(), "setel.exe".to_string())]));
            let [old, ours] = ["Setel", "Desktopus"].map(|name| Fake { list: &list, name, line: "", locked });
            replace(&old, &ours);
            assert_eq!(list.borrow().keys().collect::<Vec<_>>(), [left]);
        }
        let list = RefCell::default();
        let [old, ours] = ["Setel", "Desktopus"].map(|name| Fake { list: &list, name, line: "", locked: false });
        replace(&old, &ours);
        assert!(list.borrow().is_empty(), "nobody asked for a start at login");
    }
}
