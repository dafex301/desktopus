//! Draws every tab into D:/Project/desktopus-work/shots/pages-hid, to look at them.
use super::pages::found;
use super::sim;
use crate::session::pretend;
use desktopus_core::families::bitdo_input::Input;
use desktopus_core::model::*;
use desktopus_core::scan::Status;
use desktopus_core::store::built_in;
use kit::draw::State;
use kit::preview::{Desk, panel, save};
use kit::page::Ask;
use kit::{Device, Event, Page};
use serde_json::{Value, json};
use std::path::Path;

fn shoot(page: &dyn Page, name: &str, color: &str) {
    for t in page.tabs() { shot(page, t.id, &format!("{name}-{}", t.id), color, 900.0); }
}
fn shot(page: &dyn Page, tab: &str, name: &str, color: &str, high: f32) {
    for dark in [false, true] {
        let picture = panel(page, tab, &State::default(), color, dark, high);
        assert!(picture.2.chunks(4).any(|p| p != &picture.2[..4]), "{name} is empty");
        let path = format!("D:/Project/desktopus-work/shots/pages-hid/{name}{}.png", if dark { "-dark" } else { "" });
        if Path::new("D:/Project/desktopus-work").exists() { save(Path::new(&path), picture); }
    }
}
/// A page on a made-up state. It never asks a device: there is none.
fn show(kind: &str, definition: &str, state: Value, f: impl FnOnce(&mut Desk, &mut dyn Page, &crate::session::One)) {
    let services = sim::nothing();
    let mut d = found(kind);
    d.definition = Some(definition.into());
    let state: DeviceState = serde_json::from_value(state).unwrap();
    let (hub, one) = pretend(&services, d, built_in().into_iter().find(|b| b.id == definition), Some(state));
    let mut desk = Desk::new(services);
    let mut page = desk.with(true, |cx| crate::page::open(&hub, &Device { id: "1:2".into(), ..Default::default() }, cx));
    f(&mut desk, &mut *page, &one);
}
fn state(more: Value) -> Value {
    let mut all = json!({ "firmware": "1.13", "battery": null, "dpi": null, "polling": null, "buttons": [], "keymap": null, "raw": {} });
    for (k, v) in more.as_object().unwrap() { all[k] = v.clone(); }
    all
}
fn choices(names: &[&str]) -> Value { names.iter().enumerate().map(|(i, n)| json!({ "value": i, "name": n })).collect() }
fn setting(group: &str, id: &str, name: &str, value: Value, shown: &str, kind: Value) -> Value { json!({ "group": group, "id": id, "name": name, "value": value, "shown": shown, "kind": kind }) }
fn named(list: &[(u32, &str)]) -> Value { list.iter().map(|(c, n)| json!({ "code": c, "name": n })).collect() }

#[test]
fn mouse() {
    let colors = ["#ff0000", "#00ff00", "#0000ff", "#ffff00", "#00ffff", "#ff00ff"];
    let stages: Value = [800, 1600, 2400, 3200, 8000, 24000].iter().zip(colors).map(|(d, c)| json!({ "dpi": d, "enabled": *d != 8000, "color": c })).collect();
    let button = |slot: usize, code: u8, action: &str| json!({ "slot": slot, "code": code, "action": action, "modifier": u8::from(code == 17) * 3, "key": u8::from(code == 17) * 6 });
    show("mouse", "vortexseries-ignix-f7", state(json!({ "dpi": { "active": 2, "min": 50, "max": 12000, "stages": stages }, "polling": { "hz": 1000, "options": [125, 250, 500, 1000] }, "power": { "sleep_seconds": 90, "debounce_ms": 8 },
        "actions": named(&[(2, "Left click"), (3, "Right click"), (4, "Middle click"), (5, "Back"), (6, "Forward"), (9, "Scroll up"), (10, "Scroll down"), (13, "Next DPI stage"), (17, "Keyboard shortcut"), (24, "Play or pause"), (1, "Nothing")]),
        "buttons": [button(0, 2, "Left click"), button(1, 3, "Right click"), button(2, 4, "Middle click"), button(3, 13, "Next DPI stage"), button(4, 17, "Keyboard shortcut"), button(5, 6, "Forward"), button(16, 10, "Scroll down"), button(17, 9, "Scroll up")] })), |desk, p, _| {
        shoot(p, "mouse", "#ff7a4d");
        desk.event(p, "dpi", Event::Pick("5".into()));
        shot(p, "pointer", "mouse-too-fast", "#ff7a4d", 700.0);
    });
}
#[test]
fn keyboard() {
    let mut first = vec![0u16; 128];
    for (i, c) in [0x29u16, 0x3a, 0x3b, 0x106, 0x7f09, 0x5221].iter().enumerate() { first[i] = *c; }
    let macros = json!({ "slots": [{ "steps": [{ "type": "down", "key": 224 }, { "type": "wait", "ms": 20 }, { "type": "down", "key": 6 }, { "type": "wait", "ms": 20 }, { "type": "up", "key": 6 }, { "type": "wait", "ms": 700 }, { "type": "up", "key": 224 }] }, { "steps": [], "foreign": true }, { "steps": [] }, { "steps": [] }, { "steps": [] }, { "steps": [] }] });
    let keymap = json!({ "rows": 8, "cols": 16, "layers": [first, vec![1u16; 128], vec![1u16; 128], vec![1u16; 128]] });
    show("keyboard", "wobkey-rainy-75", state(json!({ "keymap": keymap, "lighting": { "effect": 5, "brightness": 4, "speed": 1, "hue": 180, "saturation": 200 }, "macros": macros })), |desk, p, one| {
        shot(p, "keys", "keyboard-none", "#6E94DB", 400.0);
        desk.with(false, |cx| p.part("0.3", cx));
        desk.event(p, "key-hold", Event::Pick("512".into()));
        shoot(p, "keyboard", "#6E94DB");
        desk.event(p, "macro", Event::Pick("2".into()));
        desk.event(p, "steps2", Event::Pick("record".into()));
        shot(p, "macros", "keyboard-recording", "#6E94DB", 700.0);
        one.lock().ui.take = None;
        desk.event(p, "macro", Event::Pick("1".into()));
        shot(p, "macros", "keyboard-foreign", "#6E94DB", 700.0);
    });
}
#[test]
fn controller() {
    let names = ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Left stick", "Right stick", "View", "Menu", "Capture", "Home", "Up", "Down", "Left", "Right", "R4", "L4"];
    let outputs: Vec<(u32, &str)> = ["Nothing", "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Left stick click", "Right stick click", "View", "Menu", "Home", "D-pad up", "D-pad down", "D-pad left", "D-pad right", "Left stick up", "Screenshot"].into_iter().enumerate().map(|(i, n)| (i as u32, n)).collect();
    let usual = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 19, 13, 14, 15, 16, 17, 0, 0];
    let profile = json!({ "enabled": true, "buttons": null, "sticks": { "left": [10, 95], "right": [10, 100] }, "triggers": { "left": [5, 95], "right": [5, 95] }, "vibration": [75, 75], "options": 1, "curves": [1, 7] });
    let mut pad = json!({ "always_on": true, "active": 0, "profiles": [profile, profile, { "enabled": false, "buttons": null, "sticks": null, "triggers": null, "vibration": null, "options": null }, profile], "button_names": names, "usual_buttons": usual,
        "outputs": named(&outputs), "options": named(&[(1, "Invert left stick X"), (2, "Invert left stick Y"), (4, "Invert right stick X"), (16, "Swap sticks"), (128, "Swap triggers"), (256, "Swap left stick and D-pad")]),
        "light": 0, "lights": named(&[(0, "Effect 1"), (1, "Effect 2"), (2, "Effect 3"), (3, "Effect 4")]), "gyro_buttons": [], "stick_max": 100, "trigger_max": 100, "curves": named(&[(0, "Straight"), (1, "Finer near the centre"), (2, "Quicker near the centre")]) });
    show("controller", "gamesir-cyclone-2", state(json!({ "controller": pad, "polling": { "hz": 1000, "options": [250, 500, 1000] } })), |desk, p, one| {
        shot(p, "buttons", "pad-waiting", "#E99AB5", 400.0);
        one.lock().input = Some(Input { held: vec!["A", "LB", "D-pad up"], left: [80, -40], right: [0, 0], triggers: 30 });
        shoot(p, "pad", "#E99AB5");
        assert_eq!((p.scene().held.len(), p.scene().values["trigger_left"][0]), (3, 0.3));
        desk.event(p, "profile", Event::Pick("2".into()));
        desk.event(p, "side", Event::Pick("right".into()));
        shot(p, "sticks", "pad-closed", "#E99AB5", 900.0);
    });
    (pad["always_on"], pad["active"], pad["gyro_buttons"]) = (false.into(), Value::Null, named(&[(16384, "ZL"), (32768, "ZR")]));
    pad["profiles"][0]["gyro"] = json!({ "left": false, "button": 16384, "toggle": false, "sensitivity": 10, "dead_zone": 40 });
    show("controller", "8bitdo-ultimate-2-bluetooth", state(json!({ "controller": pad })), |_, p, _| { shot(p, "motion", "tilt-motion", "#484848", 800.0); shot(p, "triggers", "tilt-triggers", "#484848", 900.0); });
}
#[test]
fn settings_by_group() {
    let press = |b: u32| json!({ "type": "mouse", "button": b });
    let button = json!({ "type": "button", "list": "actions" });
    let mut all = vec![];
    for p in 1..=3 {
        let group = format!("Profile {p}{}", ["", ", in use", "", ", switched off"][p]);
        let id = |n: &str| format!("/mouse/profiles/{p}/{n}");
        all.extend([setting(&group, &id("rate"), "Polling rate", json!(1), "500 Hz", json!({ "type": "choice", "list": "rates" })), setting(&group, &id("dpi"), "DPI level 1", json!(800), "800", json!({ "type": "number", "min": 100, "max": 25600, "step": 50 })),
            setting(&group, &id("b0"), "Button 1", press(1), "Left click", button.clone()), setting(&group, &id("b4"), "Button 5", json!({ "type": "key", "modifiers": 16, "key": 6 }), "Ctrl+C", button.clone()),
            setting(&group, &id("b5"), "Button 6", json!({ "type": "macro", "at": 3 }), "Macro", button.clone()), setting(&group, &id("led"), "Logo: colour", json!("#33aaff"), "", json!({ "type": "color" }))]);
    }
    all.push(setting("Device", "m", "Memory", json!("On the mouse"), "On the mouse", json!({ "type": "text" })));
    let actions: Value = ["Left click", "Right click", "Middle click"].iter().enumerate().map(|(i, n)| json!({ "value": press(i as u32 + 1), "name": n })).collect();
    show("mouse", "perihub-046d-c099", state(json!({ "settings": all, "choices": { "rates": choices(&["1000 Hz", "500 Hz"]), "actions": actions } })), |desk, p, one| {
        shot(p, "profiles", "groups-profile", "#50565F", 1100.0);
        desk.event(p, "/mouse/profiles/1/b4-hold", Event::Pick("1".into()));
        desk.event(p, "/mouse/profiles/1/b5", Event::Pick("1".into()));
        desk.event(p, "/mouse/profiles/1/b0", Event::Pick("shortcut".into()));
        let s = one.lock();
        let value = |id: &str| s.now().settings.iter().find(|x| x.id == id).unwrap().value.clone();
        // Right Ctrl goes with the left one.
        assert_eq!([value("/mouse/profiles/1/b4"), value("/mouse/profiles/1/b5"), value("/mouse/profiles/1/b0")], [json!({ "type": "key", "modifiers": 0, "key": 6 }), press(2), json!({ "type": "key", "modifiers": 1, "key": 6 })]);
    });

    let keys: Vec<_> = desktopus_core::keycodes::all().into_iter().filter(|k| (4..=0x65).contains(&k.code)).collect();
    let key = |code: u16| json!({ "type": "key", "usage": code });
    let list = json!({ "type": "choice", "list": "keys" });
    let mut all: Vec<Value> = keys.iter().map(|k| setting("Keys", &format!("/k/{}", k.code), &k.name, key(k.code), &k.name, list.clone())).collect();
    all.extend(keys.iter().map(|k| setting("Keys held with the SteelSeries key", &format!("/s/{}", k.code), &k.name, key(k.code), &k.name, list.clone())));
    all.extend(keys.iter().map(|k| setting("Key colors", &format!("/c/{}", k.code), &k.name, json!("#2f6bff"), "", json!({ "type": "color" }))));
    all.extend([setting("Lighting", "/leds/mode", "Keys: mode", json!(0), "Static", json!({ "type": "choice", "list": "modes" })), setting("Lighting", "/leds/b", "Keys: brightness", json!(80), "80", json!({ "type": "number", "min": 0, "max": 100, "step": 5 })),
        setting("Options", "/o", "Windows key off in games", json!(0), "Off", json!({ "type": "choice", "list": "modes" })), setting("Buttons", "/b", "Volume wheel", json!("Volume"), "Volume", json!({ "type": "text" }))]);
    let known: Value = keys.iter().map(|k| json!({ "value": key(k.code), "name": k.name })).collect();
    show("keyboard", "perihub-1b1c-1b55", state(json!({ "polling": { "hz": 1000, "options": [125, 250, 500, 1000, 2000, 4000, 8000] }, "settings": all, "choices": { "keys": known, "modes": choices(&["Static", "Wave", "Off"]) } })), |desk, p, one| {
        assert_eq!(p.tabs().iter().map(|t| t.label.clone()).collect::<Vec<_>>(), ["Pointer", "Keys", "Lighting", "Colors", "More"]);
        desk.event(p, "one-keys-Alone-which", Event::Pick("/k/4".into()));
        desk.event(p, "one-keys-Alone-job", Event::Pick("3".into()));
        desk.event(p, "one-colours-Key colors-which", Event::Pick("/c/4".into()));
        desk.event(p, "/c/4", Event::Color("#ff0000".into()));
        desk.event(p, "one-colours-Key colors-all", Event::Pick("all".into()));
        assert_eq!(one.lock().diff().len(), 1 + keys.len());
        shoot(p, "groups", "#50565F");
    });
}

#[test]
fn a_device_that_is_not_available_yet_offers_the_text_for_an_assistant() {
    for (status, kind, name, offered) in [(Status::Unknown, "mouse", "new", true), (Status::NeedsLayout, "keyboard", "layout", true), (Status::Unknown, "none", "other", false), (Status::Ready, "mouse", "ready", false)] {
        let services = sim::nothing();
        let mut d = found(kind);
        (d.status, d.definition, d.name) = (status, None, "Fast Mouse 3".into());
        let (hub, _one) = pretend(&services, d, None, None);
        let mut desk = Desk::new(services);
        let mut page = desk.with(true, |cx| crate::page::open(&hub, &Device { id: "1:2".into(), ..Default::default() }, cx));
        let shown = page.tabs().iter().any(|t| page.items(t.id).iter().any(|i| i.id == "ai"));
        assert_eq!(shown, offered, "{name}");
        if !offered { continue; }
        shoot(&*page, &format!("ai-{name}"), "#6E94DB");
        desk.event(&mut *page, "ai", Event::Pick("copy".into()));
        assert!(desk.asks.iter().any(|a| matches!(a, Ask::Copy(t) if t.contains("Fast Mouse 3") && t.contains("guide"))));
    }
}
