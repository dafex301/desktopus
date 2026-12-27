//! A mouse: pointer speed, buttons and power.
use crate::changes::{name_of, snap_dpi};
use crate::controls::{Stage, stages};
use crate::parts::{HID_MODS, Part, Row, choose, hold, number, numbered, plain_keys, steps, tab};
use crate::session::Session;
use desktopus_core::definition::Place;
use desktopus_core::model::{Change, Dpi, Feature, Power};
use kit::{Event, Item, Scene};
use std::collections::BTreeMap;

const PLACES: [(Place, &str, &str); 8] = [
    (Place::Left, "left", "Left button"), (Place::Right, "right", "Right button"), (Place::Wheel, "wheel", "Wheel press"), (Place::SideFront, "side_front", "Side front"), (Place::SideBack, "side_back", "Side back"),
    (Place::Top, "top", "DPI button"), (Place::WheelUp, "", "Wheel up"), (Place::WheelDown, "", "Wheel down"),
];
const SHORTCUT: u8 = 0x11;
const EMPTY: u8 = 0x3c;

/// The stage the slider belongs to.
fn chosen(s: &Session, dpi: &Dpi) -> usize { s.ui.stage.filter(|i| dpi.stages.get(*i).is_some_and(|x| x.dpi.is_some())).unwrap_or(dpi.active) }
/// Some mice only change the stage in use with their own button.
fn can_switch(s: &Session) -> bool { !s.d.definition.as_deref().is_some_and(|d| d.starts_with("perihub-")) || s.now().settings.iter().any(|x| x.id.starts_with("/mouse/")) }

/// Switches a stage on or off. The stage in use cannot go off, so the next one takes over first.
pub fn switch_stage(dpi: &Dpi, index: usize, enabled: bool) -> Vec<Change> {
    let next = if index == dpi.active && !enabled { dpi.stages.iter().enumerate().position(|(i, s)| i != index && s.enabled && s.dpi.is_some()) } else { Some(dpi.active) };
    let Some(next) = next else { return vec![] };
    let hand_over = (next != dpi.active).then_some(Change::ActiveStage { index: next });
    hand_over.into_iter().chain([Change::StageEnabled { index, enabled }]).collect()
}

/// Sets the DPI of the chosen stage.
fn speed(s: &mut Session, v: f64) {
    let Some(d) = &s.now().dpi else { return };
    let c = Change::DpiStage { index: chosen(s, d), dpi: snap_dpi(v, d.min, d.max) };
    s.set([c]);
}
/// Takes a number that was typed and then left alone, as a field does when it loses the focus.
pub fn finish_typing(s: &mut Session) { if let Some(v) = s.ui.typed.take().and_then(|t| t.trim().parse().ok()) { speed(s, v); } }

fn pointer(s: &Session) -> Vec<Row> {
    let mut out = vec![];
    if let Some(dpi) = &s.now().dpi {
        let index = chosen(s, dpi);
        let all: Vec<Stage> = dpi.stages.iter().enumerate().filter_map(|(i, x)| Some(Stage { index: i, dpi: x.dpi?, color: x.color.clone(), on: x.enabled })).collect();
        if all.len() == 1 && s.now().locked.contains(&Feature::Dpi) { out.push(Item::text("dpi", "Speed", format!("{} DPI", all[0].dpi)).into()); }
        else if let Some(stage) = dpi.stages.get(index) {
            let note = if stage.dpi.is_some_and(|v| v > dpi.max) { format!("Only up to {} DPI can be changed here.", thousands(dpi.max)) } else { String::new() };
            let (range, typed, off, many) = ([dpi.min, dpi.max], s.ui.typed.clone(), !s.can(Feature::Dpi), all.len() > 1);
            let mut item = Item::own("dpi", move |t, _| stages(t, &all, index, range, typed.as_deref(), off)).note(note).disabled(off);
            if many { item.label = "DPI stages".into(); }
            out.push(Row::from(item).on(|s, e| match e {
                Event::Pick(i) => {
                    let i = number(i);
                    s.ui.stage = Some(i);
                    let on = s.now().dpi.as_ref().is_some_and(|d| d.stages.get(i).is_some_and(|x| x.enabled));
                    if on && s.can(Feature::Dpi) && can_switch(s) { s.set([Change::ActiveStage { index: i }]); }
                }
                Event::Slide(v) | Event::Release(v) => speed(s, *v),
                Event::Own(typed, _) => s.ui.typed = typed.strip_prefix("typed:").map(|t| t.chars().filter(char::is_ascii_digit).take(5).collect()),
                // Nothing typed is the lowest speed, as in the original.
                Event::Submit(v) => { s.ui.typed = None; speed(s, v.parse().unwrap_or(0.0)); }
                _ => {}
            }));
            // Mice whose stages have no light also cannot leave one out.
            if !stage.color.is_empty() {
                let off = !s.can(Feature::StageColors);
                let last = stage.enabled && switch_stage(dpi, index, false).is_empty();
                out.push(Row::from(Item::toggle("on", format!("Use stage {}", index + 1), stage.enabled).disabled(off || last)).toggle(move |s, on| {
                    s.ui.stage = Some(index);
                    let changes = s.now().dpi.as_ref().map(|d| switch_stage(d, index, on)).unwrap_or_default();
                    s.set(changes);
                }));
                out.push(Row::from(Item::color("color", format!("Light of stage {}", index + 1), Some(stage.color.clone())).disabled(off || !stage.enabled)).color(move |s, color| s.set([Change::StageColor { index, color: color.into() }])));
            }
        }
    }
    out.extend(rate(s));
    out
}
fn thousands(v: u16) -> String { if v < 1000 { v.to_string() } else { format!("{},{:03}", v / 1000, v % 1000) } }

pub fn rate(s: &Session) -> Option<Row> {
    let p = s.now().polling.as_ref()?;
    if p.options.is_empty() { return Some(Item::text("polling", "Polling rate", format!("{} Hz", p.hz)).into()); }
    let item = choose("polling", "Polling rate, Hz", p.hz, numbered(p.options.iter().map(|o| (o, o.to_string())))).disabled(!s.can(Feature::Polling));
    Some(Row::from(item).pick(|s, hz| s.set([Change::Polling { hz: number(hz) }])))
}

fn buttons(s: &Session) -> Vec<Row> {
    let placed = |slot: usize| s.about.as_ref().and_then(|a| a.mouse_buttons.iter().find(|m| m.slot == slot)).and_then(|m| PLACES.iter().position(|p| p.0 == m.place));
    let disabled = !s.can(Feature::MouseButtons);
    let mut list: Vec<_> = s.now().buttons.iter().filter(|b| b.code != EMPTY).collect();
    list.sort_by_key(|b| placed(b.slot).unwrap_or(99));
    list.into_iter().map(|b| {
        let (slot, at) = (b.slot, placed(b.slot).map(|i| PLACES[i]));
        let set = move |s: &mut Session, f: &dyn Fn(&mut [u8; 3])| {
            let Some(b) = s.now().buttons.iter().find(|b| b.slot == slot) else { return };
            let mut v = [b.code, b.modifier, b.key];
            f(&mut v);
            let [code, modifier, key] = if v[0] == SHORTCUT { v } else { [v[0], 0, 0] };
            s.set([Change::Button { slot, code, modifier, key }]);
        };
        let known = s.now().actions.iter().any(|a| a.code == b.code as u32);
        let own = (!known).then(|| (b.code.to_string(), b.action.clone()));
        let options = numbered(own.into_iter().chain(s.now().actions.iter().map(|a| (a.code.to_string(), a.name.clone()))));
        let mut item = Item::select(format!("button{slot}"), at.map_or(format!("Button {}", slot + 1), |p| p.2.into()), b.code.to_string(), options).disabled(disabled);
        if let Some(p) = at.filter(|p| !p.1.is_empty()) { item = item.part(p.1); }
        let row = Row::from(item).pick(move |s, code| set(s, &|v| *v = match number(code) { SHORTCUT => [SHORTCUT, 1, 6], code => [code, v[1], v[2]] }));
        if b.code != SHORTCUT { return row; }
        row.under(vec![
            Row::from(Item::actions(format!("button{slot}-hold"), "Hold together", hold(&HID_MODS, |bit| b.modifier & bit != 0)).disabled(disabled)).pick(move |s, bit| set(s, &|v| v[1] ^= number::<u8>(bit))),
            Row::from(Item::select(format!("button{slot}-key"), "Key", b.key.to_string(), plain_keys(s, 0xa4, b.key.into())).disabled(disabled)).pick(move |s, key| set(s, &|v| v[2] = number(key))),
        ])
    }).collect()
}

fn time(s: u16) -> String { if s < 60 { format!("{s} s") } else { format!("{} min", kit::item::plain(s as f64 / 60.0)) } }
fn power(s: &Session) -> Vec<Row> {
    let Some(now) = s.now().power else { return vec![] };
    let set = |s: &mut Session, f: &dyn Fn(&mut Power)| if let Some(mut p) = s.now().power { f(&mut p); s.set([Change::Power(p)]); };
    let mut rows = vec![
        steps("sleep", "Sleep after", now.sleep_seconds, &[30, 60, 120, 180, 300, 600, 900, 1800], time, move |s, v| set(s, &|p| p.sleep_seconds = v)),
        steps("delay", "Click delay", now.debounce_ms.into(), &[4, 6, 8, 10, 12, 16, 20, 30], |v| format!("{v} ms"), move |s, v| set(s, &|p| p.debounce_ms = v as u8)),
    ];
    rows[1].item.note = "Raise it only if one click counts as two.".into();
    for r in &mut rows { r.item.disabled = !s.can(Feature::Power); }
    rows
}

pub fn tabs(s: &Session) -> Vec<Part> {
    let now = s.now();
    let mut out = vec![];
    if now.dpi.is_some() || (now.polling.is_some() && now.controller.is_none()) {
        out.push(tab("pointer", "Pointer", pointer, s.undo(|c| matches!(c, Change::DpiStage { .. } | Change::StageColor { .. } | Change::StageEnabled { .. } | Change::ActiveStage { .. } | Change::Polling { .. }))));
    }
    if !now.buttons.is_empty() { out.push(tab("buttons", "Buttons", buttons, s.undo(|c| matches!(c, Change::Button { .. })))); }
    if now.power.is_some() { out.push(tab("power", "Power", power, s.undo(|c| matches!(c, Change::Power(_))))); }
    out
}

pub fn quick(s: &Session) -> Vec<Row> {
    let mut out = vec![];
    if let Some(d) = &s.now().dpi {
        let stages: Vec<_> = d.stages.iter().enumerate().filter(|(_, x)| x.enabled).filter_map(|(i, x)| Some((i, x.dpi?.to_string()))).collect();
        if stages.len() > 1 && can_switch(s) { out.push(Row::from(choose("stage", "DPI", d.active, numbered(stages)).disabled(!s.can(Feature::Dpi))).pick(|s, i| s.set([Change::ActiveStage { index: number(i) }]))); }
    }
    out.extend(rate(s));
    out
}

pub fn scene(s: &Session) -> Scene {
    let now = s.now();
    let mut out = Scene { light: now.dpi.as_ref().and_then(|d| d.stages.get(chosen(s, d))).map(|x| x.color.clone()).filter(|c| !c.is_empty()), ..Default::default() };
    let mut names = BTreeMap::new();
    for m in s.about.iter().flat_map(|a| &a.mouse_buttons) {
        let Some((_, part, label)) = PLACES.iter().find(|p| p.0 == m.place && !p.1.is_empty()) else { continue };
        let Some(b) = now.buttons.iter().find(|b| b.slot == m.slot) else { continue };
        names.insert(part.to_string(), format!("{label}: {}", name_of(&now.actions, b.code.into()).unwrap_or(&b.action)));
        if s.diff().iter().any(|c| matches!(c, Change::Button { slot, .. } if *slot == m.slot)) { out.changed.insert(part.to_string()); }
    }
    out.names = Some(names);
    out
}

pub fn on_part(s: &mut Session, part: &str) {
    let slot = s.about.as_ref().and_then(|a| a.mouse_buttons.iter().find(|m| PLACES.iter().any(|p| p.0 == m.place && p.1 == part && !part.is_empty()))).map(|m| m.slot);
    if let Some(slot) = slot && s.now().buttons.iter().any(|b| b.slot == slot) { s.go_to("buttons", Some(format!("button{slot}"))); }
}
