//! Changes to a device: what they do to its state, and when they are written. Nothing here knows about threads, devices
//! or windows: time is a number of milliseconds that comes from outside.
use desktopus_core::model::{Change, DeviceState, DpiStage, Lighting, Named, SettingKind};
use kit::theme::{rgb, to_hsl};
use std::collections::HashMap;

/// One id for each thing that can change. A newer change with the same id replaces the older one.
pub fn id_of(c: &Change) -> String {
    match c {
        Change::DpiStage { index, .. } => format!("stage{index}"),
        Change::StageColor { index, .. } => format!("stage{index}color"),
        Change::StageEnabled { index, .. } => format!("stage{index}on"),
        Change::ActiveStage { .. } => "active_stage".into(),
        Change::Button { slot, .. } => format!("button{slot}"),
        Change::Profile { index, .. } => format!("profile{index}"),
        Change::Key { layer, row, col, .. } => format!("key{layer}.{row}.{col}"),
        Change::Setting { id, .. } => format!("setting{id}"),
        Change::Macro { index, .. } => format!("macro{index}"),
        Change::Power(_) => "power".into(),
        Change::Polling { .. } => "polling".into(),
        Change::Lighting(_) | Change::LightingPreview(_) => "lighting".into(),
        Change::Light { .. } => "light".into(),
    }
}

/// Makes the change in `state`. What the state does not have stays away.
pub fn put(state: &mut DeviceState, change: &Change) {
    let stage = |state: &mut DeviceState, i: usize, f: &dyn Fn(&mut DpiStage)| if let Some(s) = state.dpi.as_mut().and_then(|d| d.stages.get_mut(i)) { f(s) };
    match change.clone() {
        Change::DpiStage { index, dpi } => stage(state, index, &|s| s.dpi = Some(dpi)),
        Change::StageColor { index, color } => stage(state, index, &|s| s.color = color.clone()),
        Change::StageEnabled { index, enabled } => stage(state, index, &|s| s.enabled = enabled),
        Change::ActiveStage { index } => if let Some(d) = &mut state.dpi { d.active = index },
        Change::Button { slot, code, modifier, key } => if let Some(b) = state.buttons.iter_mut().find(|b| b.slot == slot) {
            if b.code != code { b.action = name_of(&state.actions, code.into()).unwrap_or_default().into(); }
            (b.code, b.modifier, b.key) = (code, modifier, key);
        },
        Change::Polling { hz } => if let Some(p) = &mut state.polling { p.hz = hz },
        Change::Power(p) => state.power = Some(p),
        Change::Lighting(l) | Change::LightingPreview(l) => state.lighting = Some(l),
        Change::Light { code } => if let Some(c) = &mut state.controller { c.light = Some(code) },
        Change::Profile { index, profile } => if let Some(p) = state.controller.as_mut().and_then(|c| c.profiles.get_mut(index)) { *p = profile },
        Change::Key { layer, row, col, code } => if let Some(k) = &mut state.keymap && let Some(c) = k.layers.get_mut(layer).and_then(|l| l.get_mut(row * k.cols + col)) { *c = code },
        Change::Macro { index, value } => if let Some(m) = state.macros.as_mut().and_then(|m| m.slots.get_mut(index)) { *m = value },
        Change::Setting { id, value } => if let Some(s) = state.settings.iter_mut().find(|s| s.id == id) { s.value = value },
    }
}
pub fn name_of(list: &[Named], code: u32) -> Option<&str> { list.iter().find(|n| n.code == code).map(|n| n.name.as_str()) }

/// The changes that turn the state `now` back into `then`.
pub fn back(now: &DeviceState, then: &DeviceState) -> Vec<Change> {
    let mut out = vec![];
    if let (Some(n), Some(t)) = (&now.dpi, &then.dpi) {
        for (index, (s, old)) in n.stages.iter().zip(&t.stages).enumerate() {
            if let Some(dpi) = old.dpi && s.dpi != old.dpi { out.push(Change::DpiStage { index, dpi }); }
            if s.color != old.color { out.push(Change::StageColor { index, color: old.color.clone() }); }
            if s.enabled != old.enabled { out.push(Change::StageEnabled { index, enabled: old.enabled }); }
        }
        if n.active != t.active { out.push(Change::ActiveStage { index: t.active }); }
    }
    if let (Some(n), Some(t)) = (&now.polling, &then.polling) && n.hz != t.hz { out.push(Change::Polling { hz: t.hz }); }
    if let (Some(n), Some(t)) = (now.power, then.power) && n != t { out.push(Change::Power(t)); }
    if let (Some(n), Some(t)) = (now.lighting, then.lighting) && n != t { out.push(Change::Lighting(t)); }
    for b in &now.buttons {
        if let Some(o) = then.buttons.iter().find(|o| o.slot == b.slot) && (b.code, b.modifier, b.key) != (o.code, o.modifier, o.key) {
            out.push(Change::Button { slot: b.slot, code: o.code, modifier: o.modifier, key: o.key });
        }
    }
    if let (Some(n), Some(t)) = (&now.controller, &then.controller) {
        if let Some(code) = t.light && n.light != t.light { out.push(Change::Light { code }); }
        for (index, (p, old)) in n.profiles.iter().zip(&t.profiles).enumerate() { if p != old { out.push(Change::Profile { index, profile: old.clone() }); } }
    }
    if let (Some(n), Some(t)) = (&now.keymap, &then.keymap) {
        for (layer, (l, old)) in n.layers.iter().zip(&t.layers).enumerate() {
            for (i, (code, old)) in l.iter().zip(old).enumerate() { if code != old { out.push(Change::Key { layer, row: i / n.cols, col: i % n.cols, code: *old }); } }
        }
    }
    if let (Some(n), Some(t)) = (&now.macros, &then.macros) {
        for (index, (m, old)) in n.slots.iter().zip(&t.slots).enumerate() { if !old.foreign && m != old { out.push(Change::Macro { index, value: old.clone() }); } }
    }
    let before: HashMap<_, _> = then.settings.iter().map(|s| (&s.id, &s.value)).collect();
    for s in now.settings.iter().filter(|s| s.kind != SettingKind::Text) {
        if let Some(old) = before.get(&s.id) && **old != s.value { out.push(Change::Setting { id: s.id.clone(), value: (*old).clone() }); }
    }
    out
}

/// The engine refuses a device that sleeps or is gone before it sends anything, so asking again is safe.
pub fn is_away(e: &str) -> bool { let e = e.to_lowercase(); e.contains("wake") || e.contains("no longer connected") }

const WAIT: u64 = 500;
const SOON: u64 = 40;
/// How long a light has to rest before it is stored.
const REST: u64 = 900;

/// Holds changes back until 500 ms after the last one and hands out one batch at a time.
///
/// The owner calls `start` whenever `due` has come, writes what it gets, and answers with `done` or `failed`. A light
/// does not wait for the last change, so it follows its slider: such a batch only shows it. Once it rests, `rested` says
/// so, and `store` then stores it a single time.
#[derive(Debug, Default)]
pub struct Queue {
    /// Oldest first, one for each id.
    waiting: Vec<Change>,
    sending: Option<Vec<Change>>,
    /// Another job has the device, or wants it.
    held: bool,
    wanted: bool,
    tries: u32,
    away: Option<String>,
    due: Option<u64>,
    rest: Option<u64>,
    lasting: bool,
}

impl Queue {
    fn insert(&mut self, c: Change) {
        // The last change goes last: two settings can be parts of one value.
        let id = id_of(&c);
        self.waiting.retain(|w| id_of(w) != id);
        self.waiting.push(c);
    }
    /// `same`: the device already holds this value.
    pub fn set(&mut self, c: Change, same: bool, now: u64) {
        let id = id_of(&c);
        let soon = matches!(c, Change::Lighting(_));
        if same && !self.sending.iter().flatten().any(|s| id_of(s) == id) { self.waiting.retain(|w| id_of(w) != id); } else { self.insert(c); }
        if self.waiting.is_empty() {
            self.due = None;
            if self.sending.is_none() { (self.away, self.tries) = (None, 0); }
        } else if self.away.is_none() {
            self.due = if soon { self.due.or(Some(now + SOON)) } else { Some(now + WAIT) };
        }
    }
    /// All changes the device does not hold yet, oldest first.
    pub fn list(&self) -> impl Iterator<Item = &Change> { self.sending.iter().flatten().chain(&self.waiting) }
    pub fn busy(&self) -> bool { !self.waiting.is_empty() || self.writing() || self.wanted }
    pub fn writing(&self) -> bool { self.sending.is_some() || self.held }
    /// Something is not on the device for good yet.
    pub fn unsaved(&self) -> bool { self.busy() || self.rest.is_some() }
    /// Why the last write has to wait.
    pub fn away(&self) -> Option<&str> { self.away.as_deref() }

    /// When to call `rested` and `start` again.
    pub fn due(&self) -> Option<u64> { [self.rest, self.due.filter(|_| !self.writing() && !self.wanted)].into_iter().flatten().min() }
    /// The next batch, and whether the device was away the last time.
    pub fn start(&mut self, now: u64) -> Option<(Vec<Change>, bool)> {
        if self.writing() || self.wanted || self.waiting.is_empty() || self.due.is_none_or(|d| d > now) { return None; }
        self.due = None;
        let mut batch = std::mem::take(&mut self.waiting);
        self.sending = Some(batch.clone());
        if !std::mem::take(&mut self.lasting) {
            for c in &mut batch { if let Change::Lighting(l) = *c { *c = Change::LightingPreview(l); self.rest = Some(now + REST); } }
        }
        Some((batch, self.away.is_some()))
    }
    pub fn done(&mut self, now: u64) {
        (self.sending, self.away, self.tries) = (None, None, 0);
        self.go_on(now);
    }
    /// True when the device refused: get its real values, then call `release`. When it is only away, the batch waits.
    pub fn failed(&mut self, error: &str, now: u64) -> bool {
        let tried = self.sending.take().unwrap_or_default();
        if !is_away(error) {
            (self.away, self.tries, self.held) = (None, 0, true);
            return true;
        }
        for c in std::mem::replace(&mut self.waiting, tried) { self.insert(c); }
        self.away = Some(error.into());
        self.due = Some(now + if self.tries < 20 { 1500 } else { 5000 });
        self.tries += 1;
        false
    }
    fn go_on(&mut self, now: u64) { if !self.waiting.is_empty() { self.due.get_or_insert(now); } }

    /// The light has rested long enough: call `store` with what it shows now.
    pub fn rested(&self, now: u64) -> bool { self.rest.is_some_and(|r| r <= now) }
    pub fn store(&mut self, light: Option<Lighting>, now: u64) {
        if self.rest.take().is_none() { return; }
        self.lasting = true;
        if let Some(l) = light { self.set(Change::Lighting(l), false, now); }
    }
    /// Writes as soon as possible instead of waiting for more changes.
    pub fn flush(&mut self, now: u64) { if self.away.is_none() && !self.waiting.is_empty() { self.due = Some(now); } }

    /// Asks for the device for another job. False when one has it already.
    pub fn want(&mut self) -> bool { !self.held && !std::mem::replace(&mut self.wanted, true) }
    /// True once that job may start.
    pub fn hold(&mut self) -> bool {
        if !self.wanted || self.writing() { return false; }
        (self.wanted, self.held) = (false, true);
        true
    }
    /// The other job is over. When it `replaced` the settings, the changes that were waiting are gone.
    pub fn release(&mut self, replaced: bool, now: u64) {
        self.held = false;
        if replaced {
            self.waiting.clear();
            (self.due, self.away, self.tries) = (None, None, 0);
        }
        self.go_on(now);
    }
    /// A light that still moves is not stored any more.
    pub fn forget_light(&mut self) { self.rest = None; }
}

// ---- colours: keyboards store hue and saturation as 0 to 255, brightness separately ----

pub fn to_hex(l: &Lighting) -> String {
    let f = |n: f32| {
        let k = (n + l.hue as f32 / 255.0 * 6.0) % 6.0;
        (255.0 * (1.0 - l.saturation as f32 / 255.0 * k.min(4.0 - k).clamp(0.0, 1.0))).round() as u8
    };
    format!("#{:02x}{:02x}{:02x}", f(5.0), f(3.0), f(1.0))
}
/// Hue and saturation.
pub fn from_hex(hex: &str) -> (u8, u8) {
    let c = rgb(hex);
    let (max, min) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    ((to_hsl(hex)[0] / 360.0 * 255.0).round() as u8, if max > 0.0 { ((max - min) / max * 255.0).round() as u8 } else { 0 })
}

// ---- key codes: QMK stores "Ctrl+C" as one code, the key in the low byte and modifiers above it ----

pub const MODS: [(&str, u16); 4] = [("Ctrl", 0x100), ("Shift", 0x200), ("Alt", 0x400), ("Win", 0x800)];
pub fn is_plain(code: u16) -> bool { (0x04..=0xa4).contains(&code) }
pub fn mods_of(code: u16) -> u16 { if (0x100..0x1000).contains(&code) && is_plain(code & 0xff) { code & 0xf00 } else { 0 } }
/// What a key is called, and its group in the menus.
#[derive(Clone, Debug, PartialEq)]
pub struct Name { pub code: u16, pub name: String, pub group: String }
pub fn key_name(names: &[Name], code: u16) -> String {
    let mods = mods_of(code);
    if mods != 0 { return MODS.iter().filter(|m| mods & m.1 != 0).map(|m| m.0.to_string()).chain([key_name(names, code & 0xff)]).collect::<Vec<_>>().join("+"); }
    names.iter().find(|n| n.code == code).map_or_else(|| format!("0x{code:04x}"), |n| n.name.clone())
}

/// DPI values this family of mice can store.
pub fn snap_dpi(raw: f64, min: u16, max: u16) -> u16 {
    let v = raw.max(min.into()).min(max.into());
    let step = if v > 10000.0 { 100.0 } else { 50.0 };
    ((v / step).round() * step).max(min.into()).min(max.into()) as u16
}

/// Moves the start (0) or the end (1) of a range to a percentage, and keeps the start below the end.
pub fn move_range(mut pair: [u8; 2], i: usize, percent: f64, max: u8) -> [u8; 2] {
    pair[i] = (percent / 100.0 * max as f64).round().clamp(0.0, max.into()) as u8;
    if pair[0] >= pair[1] { pair[i] = if i == 1 { pair[0].saturating_add(1) } else { pair[1].saturating_sub(1) }; }
    pair
}
