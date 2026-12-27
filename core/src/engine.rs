//! The one entry point used by both the app and the command line.
use crate::definition::{Definition, Family};
use crate::families::{beken, bitdo, gamesir, perihub, via};
use crate::hid::{Bus, Interface};
use crate::model::{Battery, Change, DeviceState};
use crate::scan::{self, Found};
use crate::store::{Backup, Store};
use crate::Result;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub struct Engine {
    bus: Arc<dyn Bus + Send + Sync>,
    pub store: Store,
    /// The interface sends every small change at once. One backup covers all of them for so long.
    pub backup_every: Duration,
    /// Device and name, because other mice can share a receiver -> its last backup in this run.
    saved: Mutex<HashMap<(String, String), Instant>>,
    /// How long a device counts as identified. Finding out again takes up to 5 s with a mouse.
    pub trust: Duration,
    trusted: Mutex<HashMap<String, (Instant, Target)>>,
    /// Device and name -> what it held when it was last read or changed in this run.
    known: Mutex<HashMap<(String, String), DeviceState>>,
}

const OTHER: &str = "Another device is connected here now";

#[derive(Clone)]
struct Target {
    found: Found,
    list: Vec<Interface>,
    def: Option<Definition>,
}

impl Target {
    /// The devices whose settings are remembered, so that they are asked for less.
    fn remembers(&self) -> Option<Family> {
        match &self.def {
            Some(d) if matches!(d.family, Family::Via | Family::Beken1d57) => Some(d.family),
            None if beken::is_family(&self.list) => Some(Family::Beken1d57),
            _ => None,
        }
    }
}

impl Engine {
    pub fn new(bus: Box<dyn Bus + Send + Sync>, store: Store) -> Self {
        Engine { bus: bus.into(), store, backup_every: Duration::from_secs(600), saved: Mutex::default(), trust: Duration::from_secs(10), trusted: Mutex::default(), known: Mutex::default() }
    }

    /// For `live::watch`, which goes on for as long as somebody looks and must not hold up the engine.
    pub fn bus(&self) -> Arc<dyn Bus + Send + Sync> {
        self.bus.clone()
    }

    pub fn scan(&self) -> Result<Vec<Found>> {
        scan::scan(&*self.bus, &self.store.definitions().0)
    }

    /// Everything but the mice of `slow_scan`.
    pub fn quick_scan(&self) -> Result<Vec<Found>> {
        scan::part(&*self.bus, &self.store.definitions().0, false)
    }

    /// Looks for the mice that take seconds. The engine is free meanwhile.
    pub fn slow_scan(&self) -> impl FnOnce() -> Result<Vec<Found>> + Send + use<> {
        let (bus, defs) = (self.bus.clone(), self.store.definitions().0);
        move || scan::part(&*bus, &defs, true)
    }

    /// One device, without waiting for others that are slow.
    pub fn find(&self, key: &str) -> Result<Option<Found>> {
        let slow = scan::groups(&*self.bus)?.get(key).is_some_and(|list| beken::is_family(list));
        Ok(scan::part(&*self.bus, &self.store.definitions().0, slow)?.into_iter().find(|f| f.key == key))
    }

    /// Battery levels that devices announce by themselves. Sends nothing.
    pub fn batteries(&self) -> Vec<(String, Battery)> {
        let defs = self.store.definitions().0;
        let Ok(groups) = scan::groups(&*self.bus) else { return vec![] };
        let mice = groups.iter().filter(|(_, list)| beken::is_family(list));
        mice.filter_map(|(key, list)| {
            let f = scan::identify(&*self.bus, &defs, key, list);
            Some((f.name, f.battery?))
        })
        .chain(self.bus.bluetooth_batteries().into_iter().map(|(name, percent)| (name, Battery { percent, charging: false })))
        .collect()
    }

    pub fn definition(&self, id: &str) -> Option<Definition> {
        self.store.definitions().0.into_iter().find(|d| d.id == id).or_else(|| perihub::definition(id))
    }

    /// Identifies the device again after a few seconds, because another mouse may
    /// have connected to the same receiver.
    fn target(&self, key: &str) -> Result<Target> {
        let mut trusted = self.trusted.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((at, t)) = trusted.remove(key).filter(|(at, _)| at.elapsed() < self.trust) {
            // Unplugged devices do not open.
            let there = match t.remembers() {
                Some(Family::Via) => via::open(&*self.bus, &t.list).is_ok(),
                _ => beken::open(&*self.bus, &t.list).is_ok(),
            };
            if there {
                trusted.insert(key.into(), (at, t.clone()));
                return Ok(t);
            }
        }
        let t = self.identify(key)?;
        if t.remembers().is_some() && t.found.status == scan::Status::Ready {
            trusted.insert(key.into(), (Instant::now(), t.clone()));
        }
        Ok(t)
    }

    fn identify(&self, key: &str) -> Result<Target> {
        let list = scan::groups(&*self.bus)?.remove(key).ok_or("The device is no longer connected")?;
        let defs = self.store.definitions().0;
        let found = scan::identify(&*self.bus, &defs, key, &list);
        let def = defs.into_iter().find(|d| Some(&d.id) == found.definition.as_ref()).or_else(|| {
            let mut d = perihub::definition(found.definition.as_deref()?)?;
            // What is behind a receiver is known only now.
            d.name = found.name.clone();
            d.support.write_tested = found.write_tested;
            Some(d)
        });
        Ok(Target { found, list, def })
    }

    fn read_target(&self, t: &Target) -> Result<DeviceState> {
        let mut state = match (&t.def, t.found.status) {
            (_, scan::Status::Asleep) => return Err(t.found.hint.clone()),
            (Some(d), scan::Status::Ready) if d.family == Family::Via => {
                let k = d.keyboard.as_ref().ok_or("This keyboard has no layout")?;
                via::read(&mut *via::open(&*self.bus, &t.list)?, k)?
            }
            (Some(d), scan::Status::Ready) if bitdo::model(d.family).is_some() => {
                let m = bitdo::model(d.family).ok_or("unknown model")?;
                bitdo::read(&mut *bitdo::open(&*self.bus, &t.list)?, m)?
            }
            (Some(d), scan::Status::Ready) if d.family == Family::Gamesir => {
                gamesir::read(&mut gamesir::open(&*self.bus, &t.list)?)?
            }
            (Some(d), scan::Status::Ready | scan::Status::ReadOnly) if d.family == Family::Perihub => {
                perihub::read(&*self.bus, &t.list, self.store.home())?
            }
            (_, scan::Status::Ready | scan::Status::ReadOnly) => beken::read(&mut *beken::open(&*self.bus, &t.list)?)?,
            _ => return Err("Desktopus cannot read this device yet".into()),
        };
        // Macros are read only when somebody wants to see them, so earlier ones stay.
        if t.remembers() == Some(Family::Via) {
            if let Some(old) = self.recall(t).filter(|old| old.macros.is_some()) {
                let count = old.macros.map_or(0, |m| m.slots.len());
                if let Some(memory) = old.raw.get("macros").and_then(|m| beken::unhex(m)) {
                    state = via::with_macros(state, &memory, count);
                }
            }
        }
        self.learn(t, &state, true);
        state.battery = t.found.battery.clone().or(state.battery);
        Ok(state)
    }

    fn slot(t: &Target) -> (String, String) {
        (t.found.key.clone(), t.def.as_ref().map_or(&t.found.name, |d| &d.name).clone())
    }

    fn learn(&self, t: &Target, state: &DeviceState, lasting: bool) {
        if t.remembers().is_some() {
            let state = DeviceState { battery: None, ..state.clone() };
            // The next start works without it, only slower.
            if lasting {
                let _ = self.store.save_last(&t.found.key, &Self::slot(t).1, &state);
            }
            self.known.lock().unwrap_or_else(|e| e.into_inner()).insert(Self::slot(t), state);
        }
    }

    fn recall(&self, t: &Target) -> Option<DeviceState> {
        self.known.lock().unwrap_or_else(|e| e.into_inner()).get(&Self::slot(t)).cloned()
    }

    /// Asks the device for everything.
    pub fn read(&self, key: &str) -> Result<DeviceState> {
        self.read_target(&self.target(key)?)
    }

    /// Leaves a mouse alone when its settings are known: it stops moving while it answers.
    pub fn read_gently(&self, key: &str) -> Result<DeviceState> {
        let t = self.target(key)?;
        match self.known_mouse(&t) {
            Some(state) => Ok(DeviceState { battery: t.found.battery.clone(), ..state }),
            None => self.read_target(&t),
        }
    }

    fn known_mouse(&self, t: &Target) -> Option<DeviceState> {
        if t.found.status == scan::Status::Asleep || t.remembers() != Some(Family::Beken1d57) {
            return None;
        }
        // Read from its reports again, because an older version may have saved more than is known now.
        self.recall(t).or_else(|| self.store.last(&t.found.key, &Self::slot(t).1).map(|s| beken::parse(s.raw)))
    }

    /// What a device held the last time, also while it is asleep. Touches nothing.
    pub fn last(&self, key: &str, definition: &str) -> Option<DeviceState> {
        let def = self.definition(definition)?;
        let state = self.store.last(key, &def.name)?;
        Some(if def.family == Family::Beken1d57 { beken::parse(state.raw) } else { state })
    }

    /// Reads the macros too, which takes seconds.
    pub fn load_macros(&self, key: &str) -> Result<DeviceState> {
        let t = self.target(key)?;
        let now = self.read_target(&t)?;
        let state = match t.remembers() {
            Some(Family::Via) if now.macros_unread || now.macros.is_some() => via::load_macros(&mut *via::open(&*self.bus, &t.list)?, now)?,
            _ => return Err("Desktopus knows no macros on this device".into()),
        };
        self.learn(&t, &state, true);
        Ok(DeviceState { battery: t.found.battery.clone(), ..state })
    }

    pub fn active_profile(&self, key: &str) -> Result<Option<usize>> {
        let t = self.target(key)?;
        match (&t.def, t.found.status) {
            (Some(d), scan::Status::Ready) if d.family == Family::Gamesir => {
                gamesir::active(&mut gamesir::open(&*self.bus, &t.list)?)
            }
            (Some(d), scan::Status::Ready) if bitdo::model(d.family).is_some() => {
                let m = bitdo::model(d.family).ok_or("unknown model")?;
                bitdo::active(&mut *bitdo::open(&*self.bus, &t.list)?, m)
            }
            _ => Err("This device has no profiles".into()),
        }
    }

    /// `expected`: the definition the caller believes to be there. Another mouse can take
    /// over the same receiver, and its settings must not get what was meant for the first one.
    fn writable(&self, key: &str, expected: Option<&str>, accept_untested: bool) -> Result<(Target, Definition)> {
        let t = self.target(key)?;
        let def = match (&t.def, t.found.status) {
            (_, scan::Status::Asleep) => return Err(t.found.hint.clone()),
            (Some(d), scan::Status::Ready) => d.clone(),
            _ if expected.is_some() && t.found.definition.as_deref() != expected => return Err(OTHER.into()),
            _ => return Err("Desktopus does not change settings on this device".into()),
        };
        if expected.is_some_and(|id| id != def.id) {
            return Err(OTHER.into());
        }
        if !def.support.write_tested && !accept_untested {
            return Err("Nobody has tested changing this device yet. Allow untested changes first.".into());
        }
        Ok((t, def))
    }

    fn check_untried(def: &Definition, now: &DeviceState, changes: &[Change], accept_untested: bool) -> Result<()> {
        let touched = changes.iter().flat_map(|c| c.features(now));
        if !accept_untested && touched.into_iter().any(|f| def.support.untried.contains(&f)) {
            return Err("Nobody has tested this setting on this device yet. Allow untested changes first.".into());
        }
        Ok(())
    }

    fn keep(&self, key: &str, name: &str, state: &DeviceState, auto: bool) -> Result<Backup> {
        let backup = self.store.save_backup(key, name, state, auto)?;
        self.saved.lock().unwrap_or_else(|e| e.into_inner()).insert((key.into(), name.into()), Instant::now());
        Ok(backup)
    }

    pub fn apply(&self, key: &str, changes: &[Change], accept_untested: bool) -> Result<DeviceState> {
        self.apply_to(key, None, changes, accept_untested)
    }

    /// Saves a backup unless there is a recent one, sends the changes, and returns what the device now holds.
    pub fn apply_to(&self, key: &str, expected: Option<&str>, changes: &[Change], accept_untested: bool) -> Result<DeviceState> {
        if changes.is_empty() {
            return Err("There is nothing to change".into());
        }
        let (t, def) = self.writable(key, expected, accept_untested)?;
        if let Some(family) = t.remembers() {
            return self.apply_part(&t, &def, family, changes, accept_untested).inspect_err(|_| {
                self.trusted.lock().unwrap_or_else(|e| e.into_inner()).remove(key);
            });
        }
        let now = self.read_target(&t)?;
        Self::check_untried(&def, &now, changes, accept_untested)?;
        if def.family == Family::Perihub {
            perihub::check(&*self.bus, &t.list, self.store.home(), changes, accept_untested)?;
        }
        if self.backup_due(key, &def.name, changes) {
            self.keep(key, &def.name, &now, true)?;
        }
        if def.family == Family::Perihub {
            perihub::apply(&*self.bus, &t.list, self.store.home(), changes, accept_untested)?;
        } else if let Some(m) = bitdo::model(def.family) {
            bitdo::apply(&mut *bitdo::open(&*self.bus, &t.list)?, m, changes)?;
        } else {
            gamesir::apply(&mut gamesir::open(&*self.bus, &t.list)?, changes)?;
        }
        self.read_target(&t)
    }

    fn backup_due(&self, key: &str, name: &str, changes: &[Change]) -> bool {
        let last = self.saved.lock().unwrap_or_else(|e| e.into_inner()).get(&(key.into(), name.into())).copied();
        // Macros can hold a lot of work, so each change of one gets its own.
        changes.iter().any(|c| matches!(c, Change::Macro { .. })) || last.is_none_or(|at| at.elapsed() >= self.backup_every)
    }

    /// `apply_to` for devices that need not be read completely before and after each change.
    /// The parts that change are always read again, before and after.
    fn apply_part(&self, t: &Target, def: &Definition, family: Family, changes: &[Change], accept_untested: bool) -> Result<DeviceState> {
        let key = &t.found.key;
        let due = self.backup_due(key, &def.name, changes);
        let state = if family == Family::Via {
            let k = def.keyboard.as_ref().ok_or("This keyboard has no layout")?;
            let mut now = match self.recall(t) {
                Some(now) => now,
                None => self.read_target(t)?,
            };
            Self::check_untried(def, &now, changes, accept_untested)?;
            let mut ch = via::open(&*self.bus, &t.list)?;
            if due {
                now = via::refresh(&mut *ch, now, k, changes)?;
                self.keep(key, &def.name, &now, true)?;
            }
            via::apply(&mut *ch, k, &now, changes)
        } else {
            let now = match self.known_mouse(t) {
                Some(now) => now,
                None => self.read_target(t)?,
            };
            Self::check_untried(def, &now, changes, accept_untested)?;
            let mut ch = beken::open(&*self.bus, &t.list)?;
            let now = beken::refresh(&mut *ch, &now, changes)?;
            if due {
                self.keep(key, &def.name, &now, true)?;
            }
            beken::apply(&mut *ch, &now, changes)
        };
        let state = state.inspect_err(|_| {
            // Nobody knows what it holds now, so the next look asks for everything.
            self.known.lock().unwrap_or_else(|e| e.into_inner()).remove(&Self::slot(t));
            self.store.forget_last(key, &def.name);
        })?;
        // A slider sends many previews. The last one is followed by a lasting change.
        self.learn(t, &state, !changes.iter().all(|c| matches!(c, Change::LightingPreview(_))));
        Ok(DeviceState { battery: t.found.battery.clone(), ..state })
    }

    pub fn backup(&self, key: &str) -> Result<Backup> {
        let t = self.target(key)?;
        self.keep(key, &t.found.name, &self.read_target(&t)?, false)
    }

    pub fn restore(&self, key: &str, file: &str, accept_untested: bool) -> Result<DeviceState> {
        self.restore_to(key, None, file, accept_untested)
    }

    pub fn restore_to(&self, key: &str, expected: Option<&str>, file: &str, accept_untested: bool) -> Result<DeviceState> {
        let backup = self.store.backups(key).into_iter().find(|b| b.file == file).ok_or("Backup not found")?;
        let (t, def) = self.writable(key, expected, accept_untested)?;
        if backup.name != def.name {
            return Err(format!("This backup belongs to {}", backup.name));
        }
        let now = self.read_target(&t)?;
        if def.family == Family::Perihub {
            perihub::check(&*self.bus, &t.list, self.store.home(), &[], accept_untested)?;
        }
        self.keep(key, &def.name, &now, true)?;
        // Should it fail halfway, nobody knows what the device holds.
        self.known.lock().unwrap_or_else(|e| e.into_inner()).remove(&Self::slot(&t));
        self.store.forget_last(key, &def.name);
        if def.family == Family::Perihub {
            perihub::restore(&*self.bus, &t.list, self.store.home(), &backup.state, accept_untested)?;
        } else if def.family == Family::Via {
            let k = def.keyboard.as_ref().ok_or("This keyboard has no layout")?;
            via::restore(&mut *via::open(&*self.bus, &t.list)?, k, &backup.state)?;
        } else if let Some(m) = bitdo::model(def.family) {
            bitdo::restore(&mut *bitdo::open(&*self.bus, &t.list)?, m, &backup.state)?;
        } else if def.family == Family::Gamesir {
            gamesir::restore(&mut gamesir::open(&*self.bus, &t.list)?, &backup.state)?;
        } else {
            beken::restore(&mut *beken::open(&*self.bus, &t.list)?, &backup.state)?;
        }
        self.read_target(&t)
    }

    pub fn report(&self, key: &str) -> Result<serde_json::Value> {
        let t = self.target(key)?;
        Ok(scan::report(&t.found, &t.list))
    }
}
