//! The keyboard light with a simulated keyboard, and once with the real one when somebody asks for it.
use desktopus_core::studio::keyboard::{change, restore, state, Change, Glow, Light};
use desktopus_core::Result;
use std::cell::Cell;

struct Fake {
    now: Cell<Glow>,
    stuck: bool,
}
impl Fake {
    fn set(&self, f: impl Fn(&mut Glow)) -> Result<()> {
        let mut g = self.now.get();
        if !self.stuck {
            f(&mut g);
        }
        self.now.set(g);
        Ok(())
    }
}
impl Light for Fake {
    fn now(&self) -> Result<Glow> { Ok(self.now.get()) }
    fn bright_room(&self) -> bool { false }
    fn set_percent(&self, p: u8) -> Result<()> { self.set(|g| g.percent = p) }
    fn set_auto(&self, on: bool) -> Result<()> { self.set(|g| g.auto = on) }
    fn set_rest(&self, s: u32) -> Result<()> { self.set(|g| g.rest = s) }
}
fn home(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("desktopus-light-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}
const FIRST: Glow = Glow { percent: 28, auto: true, rest: 0 };

#[test]
fn the_first_settings_come_back() {
    let (home, k) = (home("back"), Fake { now: Cell::new(FIRST), stuck: false });
    assert!(!state(&k, &home).unwrap().saved);
    assert!(restore(&k, &home).is_err());
    assert_eq!(change(&k, &home, Change::Percent(60)).unwrap().glow, Glow { percent: 60, ..FIRST });
    assert_eq!(change(&k, &home, Change::Auto(false)).unwrap().glow, Glow { percent: 60, auto: false, rest: 0 });
    let now = change(&k, &home, Change::Rest(30)).unwrap();
    assert_eq!((now.glow.rest, now.saved), (30, true));
    assert_eq!(restore(&k, &home).unwrap().glow, FIRST);
    let _ = std::fs::remove_dir_all(home);
}
#[test]
fn a_change_that_did_not_happen_is_told() {
    let (home, k) = (home("stuck"), Fake { now: Cell::new(FIRST), stuck: true });
    for c in [Change::Percent(60), Change::Percent(101), Change::Auto(false), Change::Rest(5)] {
        assert!(change(&k, &home, c).is_err(), "{c:?}");
    }
    assert_eq!(k.now.get(), FIRST);
    let _ = std::fs::remove_dir_all(home);
}

/// Changes this Mac's keyboard light and microphone a little and puts both back: `cargo test -p desktopus-core --test studio_keyboard -- --ignored --nocapture`.
#[test]
#[ignore]
#[cfg(target_os = "macos")]
fn this_mac_takes_changes_and_gets_them_back() {
    use desktopus_core::studio::{devices, keyboard, microphone, Kind};
    let home = home("real");
    let first = keyboard::read(&home).unwrap().glow;
    println!("keyboard light before: {first:?}");
    let changed = (|| {
        keyboard::set(&home, Change::Percent(if first.percent > 50 { first.percent - 10 } else { first.percent + 10 }))?;
        keyboard::set(&home, Change::Rest(if first.rest == 30 { 60 } else { 30 }))?;
        keyboard::set(&home, Change::Auto(!first.auto))
    })();
    println!("changed: {changed:?}");
    let back = keyboard::put_back(&home);
    println!("back: {back:?}");
    assert!(changed.is_ok() && back.unwrap().glow == first);
    let mic = devices().unwrap().into_iter().find(|d| d.kind == Kind::Microphone && d.built_in).unwrap();
    let first = microphone::read(&home, &mic.key).unwrap().level;
    println!("microphone before: {first:?}");
    let changed = microphone::set(&home, &mic.key, microphone::Level { percent: if first.percent > 50 { first.percent - 5 } else { first.percent + 5 }, muted: !first.muted });
    println!("changed: {changed:?}");
    let back = microphone::put_back(&home, &mic.key);
    println!("back: {back:?}");
    assert!(changed.is_ok() && back.unwrap().level == first);
    let _ = std::fs::remove_dir_all(home);
}
