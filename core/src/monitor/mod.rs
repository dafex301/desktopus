//! Monitor settings over DDC/CI, the control channel inside the video cable.
//! Everything goes through `Screens`, so tests run against simulated monitors.
use crate::store::{self, Store};
use crate::Result;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub mod protocol;
pub mod scenes;
#[cfg(windows)]
#[path = "windows.rs"]
mod system;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod system;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod system;

pub use protocol::Feature;
use protocol::{parse_capabilities, Capabilities};
use scenes::Scene;
pub use system::SystemScreens;
use Feature::*;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Info {
    /// Stays the same while the monitor stays on the same port. Holds no serial number.
    pub key: String,
    pub name: String,
    /// The brand on the front, when it is a known one.
    pub maker: String,
    pub connection: String,
    /// HDR is on.
    pub hdr: bool,
    /// The system can turn HDR on and off for this monitor.
    pub hdr_ready: bool,
    /// A laptop panel. It has brightness only.
    pub built_in: bool,
    /// Connected, but not part of the desktop right now.
    pub in_use: bool,
    /// Left, top, width and height on the desktop in real pixels, when the system says so.
    pub area: Option<[i32; 4]>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fault {
    /// The monitor answered that it does not have this setting.
    Unsupported,
    /// No answer or a damaged one. Worth another try.
    Failed(String),
}

pub trait Screen {
    fn info(&self) -> Info;
    /// The text in which a monitor lists what it supports.
    fn capabilities(&mut self) -> std::result::Result<String, Fault>;
    /// Current value and maximum.
    fn get(&mut self, feature: Feature) -> std::result::Result<(u16, u16), Fault>;
    fn set(&mut self, feature: Feature, value: u16) -> std::result::Result<(), Fault>;
    /// HDR is a setting of the system, not of the monitor.
    fn set_hdr(&mut self, _on: bool) -> Result<()> {
        Err("Desktopus cannot change HDR on this system yet".into())
    }
}

pub trait Screens: Send + Sync {
    /// Finds the monitors without asking them anything, so it is quick.
    fn list(&self) -> Result<Vec<Box<dyn Screen>>>;
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
    pub value: u16,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Setting {
    pub feature: Feature,
    pub value: u16,
    pub min: u16,
    pub max: u16,
    /// Empty for a range. Holds the values the monitor lists, plus the current one.
    pub options: Vec<Choice>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct State {
    pub settings: Vec<Setting>,
    /// When the original values were saved, in milliseconds since 1970.
    pub saved_at: Option<u64>,
}

impl State {
    pub fn setting(&self, feature: Feature) -> Option<&Setting> {
        self.settings.iter().find(|s| s.feature == feature)
    }
}

pub type Values = BTreeMap<Feature, u16>;

/// What a monitor held before Desktopus changed anything on it.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Stored {
    pub name: String,
    pub saved_at: u64,
    pub values: Values,
    /// The colour preset and gains the user last chose by hand. Scenes tint from here.
    pub balance: Values,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Outcome {
    pub value: u16,
    /// The monitor kept another value than the one Desktopus sent.
    pub blocked: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Applied {
    pub state: State,
    pub blocked: Vec<Feature>,
}

#[derive(Clone, Debug, Serialize)]
pub struct AllResult {
    pub key: String,
    pub outcome: Option<Outcome>,
    pub problem: Option<String>,
}

const NO_ANSWER: &str = "This monitor does not answer. Open the menu on the monitor and look for DDC/CI, often under Other, Extra or System, and switch it on. Some adapters, docks and KVM switches also block it.";
const NOT_IN_USE: &str = "This monitor is connected, but your computer is not showing a picture on it, so it cannot be reached. Extend or duplicate the desktop to it in the display settings, then come back.";
const GONE: &str = "This monitor is no longer connected";

/// What Desktopus learned about one monitor while running.
#[derive(Default)]
struct Wire {
    capabilities: Option<Capabilities>,
    silent: bool,
}

struct Switch {
    id: u64,
    key: String,
    back_to: u16,
}

pub struct Monitors {
    screens: Box<dyn Screens>,
    folder: PathBuf,
    /// One lock per monitor, so a slow one does not hold up the others.
    wires: Mutex<HashMap<String, Arc<Mutex<Wire>>>>,
    /// The input change that still waits for a yes.
    switch: Mutex<Option<Switch>>,
    /// The time a monitor needs between two messages.
    pub pause: Duration,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Monitors {
    pub fn new(screens: Box<dyn Screens>, store: &Store) -> Self {
        let folder = store.home().join("monitors");
        Monitors { screens, folder, wires: Default::default(), switch: Default::default(), pause: Duration::from_millis(60) }
    }

    /// Two equal monitors can end up with the same key, so later ones get a number.
    fn open(&self) -> Result<Vec<(Info, Box<dyn Screen>)>> {
        let mut out: Vec<(Info, Box<dyn Screen>)> = vec![];
        for screen in self.screens.list()? {
            let mut info = screen.info();
            // The key is also a file name.
            info.key = info.key.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
            let same = out.iter().filter(|(i, _)| i.key == info.key).count();
            if same > 0 {
                info.key = format!("{}-{}", info.key, same + 1);
            }
            out.push((info, screen));
        }
        Ok(out)
    }

    pub fn list(&self) -> Result<Vec<Info>> {
        Ok(self.open()?.into_iter().map(|(info, _)| info).collect())
    }

    /// Turns HDR on or off and waits until the system shows it. Returns the monitors as they are then.
    pub fn set_hdr(&self, key: &str, on: bool) -> Result<Vec<Info>> {
        let (info, mut screen) = self.open()?.into_iter().find(|(i, _)| i.key == key).ok_or(GONE)?;
        if !info.in_use {
            return Err(NOT_IN_USE.into());
        }
        if !info.hdr_ready {
            return Err("This monitor has no HDR that can be turned on or off".into());
        }
        if info.hdr != on {
            screen.set_hdr(on)?;
        }
        // The screen goes dark for some seconds, and may be missing from the list during that time.
        for _ in 0..120 {
            if let Ok(now) = self.list() {
                if now.iter().any(|i| i.key == key && i.hdr == on) {
                    return Ok(now);
                }
            }
            std::thread::sleep(self.pause);
        }
        Err(format!("HDR did not turn {}. Try it in the display settings of your computer.", if on { "on" } else { "off" }))
    }

    /// Finds the monitor again every time: its handle ends when a cable moves
    /// or the resolution changes.
    fn with<T>(&self, key: &str, job: impl FnOnce(&mut Link) -> Result<T>) -> Result<T> {
        let wire = lock(&self.wires).entry(key.into()).or_default().clone();
        let mut wire = lock(&wire);
        let (info, screen) = self.open()?.into_iter().find(|(i, _)| i.key == key).ok_or(GONE)?;
        if !info.in_use {
            return Err(NOT_IN_USE.into());
        }
        job(&mut Link { info, screen, wire: &mut wire, pause: self.pause, file: self.folder.join(format!("{key}.json")) })
    }

    pub fn read(&self, key: &str) -> Result<State> {
        self.with(key, |link| link.read())
    }

    /// The text the monitor sent, for the command line.
    pub fn capabilities(&self, key: &str) -> Result<String> {
        self.with(key, |link| {
            link.retry(|s| s.capabilities()).map_err(|f| match f {
                Fault::Unsupported => "The monitor sends no list".into(),
                Fault::Failed(e) => e,
            })
        })
    }

    /// Changes one setting and reads it back.
    pub fn set(&self, key: &str, feature: Feature, value: u16) -> Result<Outcome> {
        if feature == Input {
            return Err("Changing the input needs a confirmation".into());
        }
        self.with(key, |link| {
            let (_, max) = link.value(feature)?;
            if value < feature.lowest(max) {
                return Err("This low, the screen would be black".into());
            }
            let outcome = link.change(feature, value, false)?;
            let mut stored = link.back_up()?;
            if feature == Preset || Feature::GAINS.contains(&feature) {
                for f in [Preset, Red, Green, Blue] {
                    if let Ok((v, _)) = link.value(f) {
                        stored.balance.insert(f, v);
                    }
                }
                store::write(&link.file, &stored)?;
            }
            Ok(outcome)
        })
    }

    /// Changes several settings. The input is never part of this.
    pub fn apply(&self, key: &str, values: &Values) -> Result<Applied> {
        self.with(key, |link| link.apply(values, false))
    }

    /// Puts back what the monitor held before Desktopus first changed it, except the input.
    pub fn restore(&self, key: &str) -> Result<Applied> {
        self.with(key, |link| {
            let mut stored = link.stored().ok_or("Desktopus has not changed this monitor")?;
            let applied = link.apply(&stored.values, true)?;
            stored.balance = balance(&stored.values);
            store::write(&link.file, &stored)?;
            Ok(applied)
        })
    }

    /// Sets the same share of the range on every monitor that has brightness.
    /// Monitors that did not answer before are skipped, so they cannot slow this down.
    pub fn brightness_everywhere(&self, percent: u8) -> Result<Vec<AllResult>> {
        let percent = percent.min(100) as u32;
        let mut out = vec![];
        for info in self.list()?.into_iter().filter(|i| i.in_use) {
            let result = self.with(&info.key, |link| {
                if link.wire.silent {
                    return Err(NO_ANSWER.into());
                }
                let (_, max) = link.value(Brightness)?;
                link.change(Brightness, ((max as u32 * percent + 50) / 100) as u16, false)
            });
            let (outcome, problem) = match result {
                Ok(o) => (Some(o), None),
                Err(e) => (None, Some(e)),
            };
            out.push(AllResult { key: info.key, outcome, problem });
        }
        Ok(out)
    }

    fn own_scenes(&self) -> Vec<Scene> {
        let text = std::fs::read_to_string(self.scene_file()).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn scene_file(&self) -> PathBuf {
        // No monitor key contains a dot, so this name is free.
        self.folder.join("own.scenes.json")
    }

    pub fn scenes(&self) -> Vec<Scene> {
        scenes::ready_made().into_iter().chain(self.own_scenes()).collect()
    }

    pub fn apply_scene(&self, key: &str, name: &str) -> Result<Applied> {
        let scene = self.scenes().into_iter().find(|s| s.name == name).ok_or("This scene no longer exists")?;
        self.with(key, |link| {
            let stored = link.back_up()?;
            let state = link.read()?;
            link.apply(&scenes::resolve(&scene, &state, &stored), false)
        })
    }

    /// Saves the current look of a monitor under a name.
    pub fn save_scene(&self, key: &str, name: &str) -> Result<Vec<Scene>> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 24 {
            return Err("Use a name of 1 to 24 letters".into());
        }
        if scenes::ready_made().iter().any(|s| s.name.eq_ignore_ascii_case(name)) {
            return Err("A ready-made scene already has this name".into());
        }
        let scene = scenes::from_state(name, &self.read(key)?);
        let mut own = self.own_scenes();
        own.retain(|s| s.name != name);
        own.push(scene);
        store::write(&self.scene_file(), &own)?;
        Ok(self.scenes())
    }

    pub fn remove_scene(&self, name: &str) -> Result<Vec<Scene>> {
        let mut own = self.own_scenes();
        own.retain(|s| s.name != name);
        store::write(&self.scene_file(), &own)?;
        Ok(self.scenes())
    }

    /// Switches to another input and returns a number for `keep_input` or
    /// `undo_input`. The caller must undo it unless the user says yes in time.
    pub fn switch_input(&self, key: &str, value: u16) -> Result<u64> {
        let mut switch = lock(&self.switch);
        if switch.is_some() {
            return Err("Another input change still waits for your answer".into());
        }
        self.with(key, |link| {
            let state = link.read()?;
            let now = state.setting(Input).ok_or("This monitor cannot switch its input from here")?;
            if now.value == value {
                return Err("The monitor already shows this input".into());
            }
            if !now.options.iter().any(|o| o.value == value) {
                return Err("The monitor does not list this input".into());
            }
            link.back_up_with(Input, now.value)?;
            let id = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
            // Noted before sending: an error can also mean that it did switch.
            *switch = Some(Switch { id, key: key.into(), back_to: now.value });
            // Not read back, because many monitors stop answering for a moment.
            let _ = link.write(Input, value);
            Ok(id)
        })
    }

    /// The user sees the new input and wants it. False when it is too late.
    pub fn keep_input(&self, id: u64) -> bool {
        lock(&self.switch).take_if(|s| s.id == id).is_some()
    }

    /// Switches back unless the change was kept. Ok(false) means there was nothing to do.
    /// On an error it can be called again, because the monitor may come back.
    pub fn undo_input(&self, id: u64) -> Result<bool> {
        let mut switch = lock(&self.switch);
        let Some(s) = switch.as_ref().filter(|s| s.id == id) else { return Ok(false) };
        self.with(&s.key, |link| {
            link.write(Input, s.back_to).map_err(|_| NO_ANSWER)?;
            match link.value(Input) {
                Ok((v, _)) if v != s.back_to => Err("The monitor stayed on the other input".into()),
                _ => Ok(()),
            }
        })?;
        *switch = None;
        Ok(true)
    }

    /// Stops trying to switch back, so another input change becomes possible.
    pub fn give_up_input(&self, id: u64) {
        self.keep_input(id);
    }

    /// The input change that waits, so quitting can undo it first.
    pub fn waiting_input(&self) -> Option<u64> {
        lock(&self.switch).as_ref().map(|s| s.id)
    }
}

fn balance(values: &Values) -> Values {
    values.iter().filter(|(f, _)| **f == Preset || Feature::GAINS.contains(f)).map(|(f, v)| (*f, *v)).collect()
}

/// One open monitor during one operation.
struct Link<'a> {
    info: Info,
    screen: Box<dyn Screen>,
    wire: &'a mut Wire,
    pause: Duration,
    file: PathBuf,
}

impl Link<'_> {
    fn retry<T>(&mut self, mut job: impl FnMut(&mut dyn Screen) -> std::result::Result<T, Fault>) -> std::result::Result<T, Fault> {
        let mut tries = 0;
        loop {
            match job(&mut *self.screen) {
                Err(Fault::Failed(_)) if tries < 2 => tries += 1,
                done => return done,
            }
            std::thread::sleep(self.pause);
        }
    }

    fn get(&mut self, feature: Feature) -> std::result::Result<(u16, u16), Fault> {
        let (value, max) = self.retry(|s| s.get(feature))?;
        if feature.is_choice() {
            return Ok((value & 0xff, max & 0xff));
        }
        // A range that ends at 0 cannot be set. Monitors answer this for parts they lack.
        if max == 0 { Err(Fault::Unsupported) } else { Ok((value, max)) }
    }

    fn value(&mut self, feature: Feature) -> Result<(u16, u16)> {
        self.get(feature).map_err(|f| match f {
            Fault::Unsupported => "This monitor does not have this setting".into(),
            Fault::Failed(e) => e,
        })
    }

    /// What the monitor lists. Empty when it sends no list.
    fn learn(&mut self) -> Capabilities {
        if let Some(c) = &self.wire.capabilities {
            return c.clone();
        }
        // The slowest and least reliable message, so it is asked for once.
        let caps = match self.retry(|s| s.capabilities()) {
            Ok(text) => parse_capabilities(&text),
            // Try again on the next visit.
            Err(Fault::Failed(_)) => return Capabilities::default(),
            Err(Fault::Unsupported) => Capabilities::default(),
        };
        self.wire.capabilities = Some(caps.clone());
        caps
    }

    fn read(&mut self) -> Result<State> {
        // "No such setting" is an answer too. Silence means there is no point in asking more.
        let brightness = self.get(Brightness);
        self.wire.silent = matches!(brightness, Err(Fault::Failed(_)));
        if self.wire.silent {
            return Err(NO_ANSWER.into());
        }
        let caps = self.learn();
        let mut settings = vec![];
        for feature in Feature::ALL {
            let listed = caps.codes.get(&feature.code());
            // Lists are often incomplete, so ranges are asked for anyway. An unlisted
            // choice is left out, because its possible values are unknown.
            if listed.is_none() && !caps.codes.is_empty() && feature.is_choice() {
                continue;
            }
            let got = if feature == Brightness { brightness.clone() } else { self.get(feature) };
            let Ok((value, max)) = got else { continue };
            let mut options = vec![];
            if feature.is_choice() {
                let mut values: Vec<u16> = listed.into_iter().flatten().map(|v| *v as u16).filter(|v| *v > 0).collect();
                if values.is_empty() && feature == Mute {
                    values = vec![1, 2];
                }
                values.push(value);
                values.sort();
                values.dedup();
                options = values.into_iter().map(|value| Choice { value, name: feature.value_name(value) }).collect();
            }
            settings.push(Setting { feature, value, min: feature.lowest(max).min(value), max, options });
        }
        if settings.is_empty() {
            return Err("This monitor has no settings that Desktopus can change".into());
        }
        Ok(State { settings, saved_at: self.stored().map(|s| s.saved_at) })
    }

    fn stored(&self) -> Option<Stored> {
        serde_json::from_str(&std::fs::read_to_string(&self.file).ok()?).ok()
    }

    /// Saves every value before the first change. Later calls keep that file.
    fn back_up(&mut self) -> Result<Stored> {
        if let Some(stored) = self.stored() {
            return Ok(stored);
        }
        let values: Values = self.read()?.settings.iter().map(|s| (s.feature, s.value)).collect();
        let saved_at = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e| e.to_string())?.as_millis() as u64;
        let stored = Stored { name: self.info.name.clone(), saved_at, balance: balance(&values), values };
        store::write(&self.file, &stored)?;
        Ok(stored)
    }

    /// Also makes sure this setting is in it, in case it could not be read back then.
    fn back_up_with(&mut self, feature: Feature, now: u16) -> Result<()> {
        let mut stored = self.back_up()?;
        if stored.values.contains_key(&feature) {
            return Ok(());
        }
        stored.values.insert(feature, now);
        store::write(&self.file, &stored)
    }

    fn write(&mut self, feature: Feature, value: u16) -> std::result::Result<(), Fault> {
        let done = self.retry(|s| s.set(feature, value));
        // Monitors ignore or garble a message that follows too soon.
        std::thread::sleep(self.pause);
        done
    }

    /// `trusted` values come from the saved originals and need no listing.
    fn change(&mut self, feature: Feature, value: u16, trusted: bool) -> Result<Outcome> {
        let (now, max) = self.value(feature)?;
        if now == value {
            return Ok(Outcome { value, blocked: false });
        }
        if feature.is_choice() {
            let caps = self.learn();
            let listed = caps.codes.get(&feature.code()).is_some_and(|l| l.contains(&(value as u8)));
            let usual = feature == Mute && (value == 1 || value == 2);
            // Some monitors start on a choice they do not list. The way back to it must stay open.
            let trusted = trusted || self.stored().is_some_and(|s| s.values.get(&feature) == Some(&value));
            if value > 0xff || !(listed || usual || trusted) {
                return Err("The monitor does not list this choice".into());
            }
        } else if value > max {
            return Err(format!("The highest value is {max}"));
        }
        self.back_up_with(feature, now)?;
        let mut kept = now;
        for _ in 0..2 {
            if self.write(feature, value) == Err(Fault::Unsupported) {
                break;
            }
            kept = self.value(feature)?.0;
            if kept == value {
                return Ok(Outcome { value, blocked: false });
            }
        }
        Ok(Outcome { value: kept, blocked: true })
    }

    fn apply(&mut self, values: &Values, trusted: bool) -> Result<Applied> {
        let mut blocked = vec![];
        let had: Vec<Feature> = self.read()?.settings.iter().map(|s| s.feature).collect();
        for (feature, value) in values.iter().filter(|(f, _)| **f != Input && had.contains(f)) {
            // One refused setting must not stop the others.
            if !self.change(*feature, *value, trusted).is_ok_and(|o| !o.blocked) {
                blocked.push(*feature);
            }
        }
        // Writing gains can move the monitor to its user preset.
        if let Some(preset) = values.get(&Preset).filter(|_| had.contains(&Preset) && !blocked.contains(&Preset)) {
            if !self.change(Preset, *preset, trusted).is_ok_and(|o| !o.blocked) {
                blocked.push(Preset);
            }
        }
        Ok(Applied { state: self.read()?, blocked })
    }
}
