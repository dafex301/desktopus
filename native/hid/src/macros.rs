//! Macros: keys that one key plays. They are stored in the device.
use crate::parts::{Part, Row, choose, number, numbered, tab};
use crate::session::{Session, Want};
use desktopus_core::macros::{Macro, Step};
use desktopus_core::model::{Change, Feature};
use kit::iced::keyboard::key::Code;
use kit::{Event, Item, Kind, item::action};
use std::time::Instant;

/// The USB code of a key, by place on the board and not by letter.
pub fn usage(code: Code) -> Option<u8> {
    let name = format!("{code:?}");
    let first = |list: &str, from: u8| list.split(' ').position(|n| n == name).map(|i| from + i as u8);
    let digit = |n: &str| n.parse::<u8>().ok().filter(|d| n.len() == 1 && *d < 10).map(|d| (d + 9) % 10);
    if let Some([c @ b'A'..=b'Z']) = name.strip_prefix("Key").map(str::as_bytes) { return Some(4 + c - b'A'); }
    if let Some(d) = name.strip_prefix("Digit").and_then(digit) { return Some(0x1e + d); }
    if let Some(d) = name.strip_prefix("Numpad").and_then(digit) { return Some(0x59 + d); }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()) { return match n { 1..=12 => Some(0x39 + n), 13..=24 => Some(0x5b + n), _ => None }; }
    first("Enter Escape Backspace Tab Space Minus Equal BracketLeft BracketRight Backslash", 0x28)
        .or_else(|| first("Semicolon Quote Backquote Comma Period Slash CapsLock", 0x33))
        .or_else(|| first("PrintScreen ScrollLock Pause Insert Home PageUp Delete End PageDown ArrowRight ArrowLeft ArrowDown ArrowUp NumLock NumpadDivide NumpadMultiply NumpadSubtract NumpadAdd NumpadEnter", 0x46))
        .or_else(|| first("NumpadDecimal IntlBackslash ContextMenu", 0x63))
        .or_else(|| first("ControlLeft ShiftLeft AltLeft SuperLeft ControlRight ShiftRight AltRight SuperRight", 0xe0))
}
/// A pause between two keys when the real ones are not kept. Shorter ones get lost in some programs.
const SHORT: u32 = 20;
const LONGEST: f64 = 5000.0;

/// Turns key events into steps. Every key that went down also comes up again.
pub struct Recorder { pub steps: Vec<Step>, held: Vec<u8>, last: Option<f64>, pauses: bool, start: Instant }
impl Recorder {
    pub fn new(pauses: bool) -> Self { Self { steps: vec![], held: vec![], last: None, pauses, start: Instant::now() } }
    fn step(&mut self, step: Step, time: f64) {
        if let Some(last) = self.last { self.steps.push(Step::Wait { ms: if self.pauses { (((time - last) / 10.0).round() * 10.0).clamp(10.0, LONGEST) as u32 } else { SHORT } }); }
        self.last = Some(time);
        self.steps.push(step);
    }
    /// `time` in milliseconds.
    pub fn key(&mut self, code: Code, down: bool, time: f64) {
        let Some(key) = usage(code) else { return };
        if down == self.held.contains(&key) { return; }
        if down { self.held.push(key); self.step(Step::Down { key }, time); } else { self.held.retain(|k| *k != key); self.step(Step::Up { key }, time); }
    }
    pub fn press(&mut self, code: Code, down: bool) { self.key(code, down, self.start.elapsed().as_secs_f64() * 1000.0); }
    pub fn stop(mut self) -> Vec<Step> {
        for key in std::mem::take(&mut self.held).into_iter().rev() { self.step(Step::Up { key }, self.last.unwrap_or(0.0) + SHORT as f64); }
        self.steps
    }
}

/// The steps in a few words each. A key that goes down and up again is one word.
pub fn shown(steps: &[Step], name: impl Fn(u8) -> String) -> Vec<String> {
    let (mut out, mut i) = (vec![], 0);
    while let Some(s) = steps.get(i) {
        match s {
            Step::Text { text } => out.push(format!("\"{}\"", text.replace('\n', "⏎").replace('\t', "⇥"))),
            Step::Wait { ms } if *ms < 50 => {}
            Step::Wait { ms } => out.push(if *ms < 1000 { format!("{ms} ms") } else { format!("{} s", kit::item::plain(*ms as f64 / 1000.0)) }),
            Step::Down { key } => {
                let next = if matches!(steps.get(i + 1), Some(Step::Wait { ms }) if *ms < 200) { i + 2 } else { i + 1 };
                if steps.get(next) == Some(&Step::Up { key: *key }) { out.push(name(*key)); i = next; } else { out.push(format!("{} ↓", name(*key))); }
            }
            Step::Up { key } => out.push(format!("{} ↑", name(*key))),
        }
        i += 1;
    }
    out
}

/// The macros as choices, also for the menu of a key.
pub fn list(s: &Session) -> Vec<String> {
    s.now().macros.iter().flat_map(|m| &m.slots).enumerate().map(|(i, m)| format!("Macro {}{}", i + 1, if m.steps.is_empty() && !m.foreign { " (empty)" } else { "" })).collect()
}
fn at(s: &Session) -> usize { s.ui.macro_at.min(s.now().macros.as_ref().map_or(0, |m| m.slots.len().saturating_sub(1))) }
fn store(s: &mut Session, steps: Vec<Step>) { let index = at(s); s.set([Change::Macro { index, value: Macro { steps, foreign: false } }]); }
/// Ends a recording. What was recorded stays when the user wants to `keep` it.
pub fn end(s: &mut Session, keep: bool) {
    if let Some(steps) = s.ui.take.take().map(Recorder::stop).filter(|steps| keep && !steps.is_empty()) { store(s, steps); }
}

fn items(s: &Session) -> Vec<Row> {
    let Some(macros) = &s.now().macros else {
        let label = if s.ui.loading { "Reading…" } else { "Show macros" };
        return vec![
            Item::sentence("why", "Macros play several keys with one key. They are stored in the keyboard.").into(),
            Row::from(Item::actions("load", "", vec![action("load", label).primary().disabled(s.ui.loading || !s.writable())])).pick(|s, _| s.wants.push(Want::Macros)),
        ];
    };
    let index = at(s);
    let Some(now) = macros.slots.get(index) else { return vec![] };
    let disabled = !s.can(Feature::Macros);
    let name = |k: u8| s.names.iter().find(|n| n.code == k as u16).map_or(format!("Key {k}"), |n| n.name.clone());
    let recording = s.ui.take.is_some();
    let words = shown(s.ui.take.as_ref().map_or(&now.steps, |t| &t.steps), name);
    let foreign = now.foreign;
    let mut steps = Item::own(format!("steps{index}"), move |t, _| crate::controls::recorder(t, &words, recording, foreign, disabled)).disabled(disabled);
    steps.label = "Keys".into();
    let mut text = Item::entry(format!("text{index}"), "Or type a text", "Text", "Use").note("Plain English letters, digits and signs.").disabled(disabled);
    if let Kind::Entry { value, most, .. } = &mut text.kind { *most = 200; if let [Step::Text { text }] = &now.steps[..] { *value = text.clone(); } }
    vec![
        Row::from(choose("macro", "Macro", index, numbered(list(s).into_iter().enumerate()))).pick(|s, i| { end(s, false); s.ui.macro_at = number(i); }),
        Row::from(steps).on(|s, e| match e {
            Event::Pick(what) if what == "record" => s.ui.take = Some(Recorder::new(s.ui.pauses)),
            Event::Pick(what) if what == "stop" => end(s, true),
            Event::Pick(what) if what == "clear" => store(s, vec![]),
            _ => {}
        }),
        Row::from(Item::toggle("pauses", "Record my pauses too", s.ui.pauses).disabled(disabled)).toggle(|s, on| s.ui.pauses = on),
        Row::from(text).submit(|s, text| store(s, vec![Step::Text { text: text.into() }])),
        Item::sentence("next", "Choose it for a key under Keys. Do not store passwords: anyone with the keyboard can play them.").into(),
    ]
}

pub fn tabs(s: &Session) -> Vec<Part> {
    let some = s.now().macros.is_some() || (s.now().macros_unread && s.writable());
    if some { vec![tab("macros", "Macros", items, s.undo(|c| matches!(c, Change::Macro { .. })))] } else { vec![] }
}
