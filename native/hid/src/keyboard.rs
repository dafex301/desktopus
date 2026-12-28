//! A keyboard with VIA: what each key does on each layer, and its light.
use crate::changes::{MODS, from_hex, is_plain, key_name, mods_of, to_hex};
use crate::macros;
use crate::parts::{Keymap, Part, Row, choose, hold, number, numbered, tab};
use crate::session::Session;
use desktopus_core::definition::{Key, Keyboard, LightingInfo};
use desktopus_core::keycodes::MACRO;
use desktopus_core::model::{Change, Feature, Lighting};
use kit::theme::color;
use kit::{Choice, Item, Kind, LookCard, Scene, item::action};
use serde_json::{Value, json};

const NOTHING: u16 = 0;
/// The key does what the layer below says.
const PASS: u16 = 1;
fn part_of(k: &Key) -> String { format!("{}.{}", k.row, k.col) }

struct Ready { name: &'static str, why: &'static str, effect: &'static str, brightness: f32, speed: f32, color: &'static str }
const fn ready(name: &'static str, why: &'static str, effect: &'static str, brightness: f32, speed: f32, color: &'static str) -> Ready { Ready { name, why, effect, brightness, speed, color } }
/// Looks that work well, by effect name, so they fit any keyboard that has the effect.
const LOOKS: [Ready; 8] = [
    ready("Warm desk", "Calm light for long work", "Solid", 0.45, 0.5, "#ff9a3c"),
    ready("Clear white", "Best to read the keys", "Solid", 0.7, 0.5, "#ffffff"),
    ready("Night", "Dim red, easy on the eyes", "Solid", 0.15, 0.5, "#ff2a00"),
    ready("Quiet typing", "Lights up what you press", "Fade after key press", 0.6, 0.5, "#5ad1ff"),
    ready("Slow breath", "Soft, in one color", "Breathing", 0.5, 0.25, "#7a5cff"),
    ready("Ripple", "A wave from each key", "Ripple from key press", 0.7, 0.5, "#28e0a0"),
    ready("Rainbow", "Moving colors", "Wave", 0.6, 0.5, "#ff3c8c"),
    ready("Battery saver", "No light at all", "Off", 0.0, 0.0, "#000000"),
];
const RAINBOW: [&str; 5] = ["#ff5d5d", "#ffd60a", "#5be08a", "#4dd2ff", "#7a5cff"];

pub struct Look { pub card: LookCard, pub light: Lighting, /** The name the user gave it. */ own: Option<String> }
/// The ready-made looks this keyboard can show, with its own numbers. A look without light keeps the colour.
pub fn ready_looks(info: &LightingInfo, now: &Lighting) -> Vec<Look> {
    LOOKS.iter().filter_map(|l| {
        let effect = info.effects.iter().position(|e| e == l.effect)? as u8;
        let off = l.effect == "Off";
        let (hue, saturation) = if off { (now.hue, now.saturation) } else { from_hex(l.color) };
        let swatch = if l.name == "Rainbow" { RAINBOW.map(color).into() } else if off { vec![] } else { vec![color(l.color)] };
        let part = |v: f32, max: u8| (v * max as f32).round() as u8;
        Some(Look { card: LookCard { id: l.name.into(), label: l.name.into(), note: l.why.into(), swatch, ..Default::default() }, own: None,
            light: Lighting { effect, brightness: part(l.brightness, info.max_brightness), speed: part(l.speed, info.max_speed), hue, saturation } })
    }).collect()
}
fn own_looks(s: &Session) -> Vec<(String, Lighting)> {
    let all = s.recall("looks");
    all.as_array().into_iter().flatten().filter_map(|l| Some((l["name"].as_str()?.to_string(), serde_json::from_value(l["light"].clone()).ok()?))).collect()
}
fn keep_looks(s: &mut Session, list: Vec<(String, Lighting)>) { s.keep("looks", list.into_iter().map(|(name, light)| json!({ "name": name, "light": light })).collect::<Vec<Value>>().into()); }

fn board(s: &Session) -> Option<&Keyboard> { s.now().keymap.as_ref().and(s.about.as_ref()?.keyboard.as_ref()) }
/// What the keyboard can show, and what it shows now.
fn light(s: &Session) -> Option<(&LightingInfo, Lighting)> { Some((s.about.as_ref()?.keyboard.as_ref()?.lighting.as_ref()?, s.now().lighting?)) }
fn all_looks(s: &Session) -> Vec<Look> {
    let Some((info, now)) = light(s) else { return vec![] };
    let own = own_looks(s).into_iter().map(|(name, light)| Look { card: LookCard { id: format!("own:{name}"), label: name.clone(), note: info.effects.get(light.effect as usize).cloned().unwrap_or_default(), swatch: vec![color(&to_hex(&light))], ..Default::default() }, light, own: Some(name) });
    ready_looks(info, &now).into_iter().chain(own).collect()
}
fn set_light(s: &mut Session, f: impl FnOnce(&mut Lighting)) { if let Some(mut l) = s.now().lighting { f(&mut l); s.set([Change::Lighting(l)]); } }
fn set_look(s: &mut Session, id: &str) { if let Some(l) = all_looks(s).into_iter().find(|l| l.card.id == id) { s.set([Change::Lighting(l.light)]); } }
/// Changes the light and lets it be seen: while it is off, a new color or brightness would do nothing.
fn light_up(s: &mut Session, f: impl FnOnce(&mut Lighting)) {
    let Some((off, usual, most)) = light(s).map(|(info, _)| {
        let find = |name: &str| info.effects.iter().position(|e| e == name);
        (find("Off"), find("Solid").or_else(|| info.effects.iter().position(|e| e != "Off")), info.max_brightness)
    }) else { return };
    set_light(s, |l| {
        let dark = l.brightness == 0;
        f(l);
        // Brought to zero by hand, it stays dark.
        if l.brightness == 0 && !dark { return; }
        if Some(l.effect as usize) == off && let Some(e) = usual { l.effect = e as u8; }
        if l.brightness == 0 { l.brightness = most.div_ceil(2); }
    });
}
fn percent(id: &str, label: &str, value: u8, max: u8, off: bool) -> Item {
    Item::slider(id, label, value.into(), 0.0..=max.into(), 1.0).show(move |v| format!("{}%", (v / max as f64 * 100.0).round())).disabled(off)
}
fn brightness(s: &Session) -> Option<Row> {
    let (info, now) = light(s)?;
    Some(Row::from(percent("brightness", "Brightness", now.brightness, info.max_brightness, !s.can(Feature::Lighting))).slide(|s, v| if v < 1.0 { set_light(s, |l| l.brightness = 0) } else { light_up(s, |l| l.brightness = v as u8) }))
}

fn lighting(s: &Session) -> Vec<Row> {
    let Some((info, now)) = light(s) else { return vec![] };
    let disabled = !s.can(Feature::Lighting);
    let looks = all_looks(s);
    let look = looks.iter().find(|l| l.light == now);
    let mut out = vec![
        Row::from(Item::looks("looks", "Looks", look.map_or("", |l| &l.card.id), looks.iter().map(|l| l.card.clone()).collect()).disabled(disabled)).pick(set_look),
        Row::from(choose("effect", "Effect", now.effect, numbered(info.effects.iter().enumerate())).disabled(disabled)).pick(|s, e| { let e = number(e); if light(s).is_some_and(|(i, _)| i.effects.get(e as usize).is_some_and(|n| n == "Off")) { set_light(s, |l| l.effect = e) } else { light_up(s, |l| l.effect = e) } }),
        Row::from(Item::color("color", "Color", Some(to_hex(&now))).disabled(disabled)).color(|s, hex| light_up(s, |l| (l.hue, l.saturation) = from_hex(hex))),
    ];
    out.extend(brightness(s));
    if info.max_speed > 0 { out.push(Row::from(percent("speed", "Speed", now.speed, info.max_speed, disabled)).slide(|s, v| set_light(s, |l| l.speed = v as u8))); }
    match look {
        Some(Look { own: Some(name), .. }) => {
            let name = name.clone();
            out.push(Row::from(Item::actions("drop", "", vec![action("drop", format!("Remove {name}"))])).pick(move |s, _| { let mut l = own_looks(s); l.retain(|l| l.0 != name); keep_looks(s, l); }));
        }
        Some(_) => {}
        None => {
            // Another id after each look, so that the field is empty again.
            let mut item = Item::entry(format!("keep{}", own_looks(s).len()), "Keep this look", "Name", "Save");
            if let Kind::Entry { most, .. } = &mut item.kind { *most = 24; }
            out.push(Row::from(item).submit(move |s, name| { let mut l = own_looks(s); l.retain(|l| l.0 != name); l.push((name.into(), now)); keep_looks(s, l); }));
        }
    }
    if !info.hint.is_empty() && now.brightness > 0 && info.effects.get(now.effect as usize).is_some_and(|e| e != "Off") { out.push(Item::sentence("hint", info.hint.clone()).into()); }
    out
}

fn layer(s: &Session) -> usize { s.ui.layer.min(s.now().keymap.as_ref().map_or(0, |k| k.layers.len().saturating_sub(1))) }
fn code_at(s: &Session, layer: usize, row: usize, col: usize) -> u16 { s.now().keymap.as_ref().and_then(|k| k.layers.get(layer)?.get(row * k.cols + col).copied()).unwrap_or(0) }
/// A row in the menu of all keys: what the key is on the base layer, or where it sits.
fn key_label(s: &Session, row: usize, col: usize) -> String {
    let code = code_at(s, 0, row, col);
    if code > PASS { key_name(&s.names, code) } else { format!("Key {} in row {}", col + 1, row + 1) }
}

fn keys(s: &Session) -> Vec<Row> {
    let (Some(map), Some(board)) = (&s.now().keymap, board(s)) else { return vec![] };
    let layer = layer(s);
    let picked = board.keys.iter().find(|k| Some(part_of(k)) == s.ui.key).map(|k| (k.row, k.col));
    let code = picked.map_or(0, |(row, col)| code_at(s, layer, row, col));
    let mods = mods_of(code);
    let plain = if mods != 0 { code & 0xff } else { code };
    let set = move |s: &mut Session, code: u16| if let Some((row, col)) = picked { s.set([Change::Key { layer, row, col, code }]); };
    let plays = macros::list(s);
    let jobs = s.names.iter().filter_map(|n| {
        let label = if n.group == "Macros" { plays.get((n.code - MACRO) as usize)?.clone() } else { n.name.clone() };
        Some(Choice { id: n.code.to_string(), label, group: n.group.clone(), ..Default::default() })
    }).collect();
    let mut out = vec![];
    if map.layers.len() > 1 {
        let names = (0..map.layers.len()).map(|n| (n, if n > 0 { n.to_string() } else { "Base".into() }));
        out.push(Row::from(choose("layer", "Layer", layer, numbered(names))).pick(|s, n| s.ui.layer = number(n)));
    }
    let changed = s.diff().iter().filter_map(|c| match *c {
        Change::Key { layer: l, row, col, .. } if l == layer => Some((format!("{row}.{col}"), key_label(s, row, col), key_name(&s.names, code_at(s, layer, row, col)))),
        _ => None,
    }).collect();
    out.extend(Keymap {
        id: "key-".into(), value: picked.map(|(r, c)| format!("{r}.{c}")), name: picked.map(|(r, c)| key_label(s, r, c)).unwrap_or_default(), disabled: !s.can(Feature::Keys),
        keys: board.keys.iter().map(|k| Choice { id: part_of(k), label: key_label(s, k.row, k.col), group: format!("Row {}", k.row + 1), ..Default::default() }).collect(),
        job: (plain.to_string(), key_name(&s.names, code)), jobs, hold: is_plain(plain).then(|| hold(&MODS, |bit| mods & bit != 0)), changed,
        hint: if picked.is_some() { "" } else { "Click a key on the 3D keyboard to change it" },
    }.rows(|s, id| s.ui.key = Some(id.into()), move |s, to| { let to = number(to); set(s, if is_plain(to) { mods | to } else { to }) }, move |s, bit| set(s, (mods ^ bit) | plain)));
    out
}

pub fn tabs(s: &Session) -> Vec<Part> {
    let mut out = vec![];
    if board(s).is_some() { out.push(tab("keys", "Keys", keys, s.undo(|c| matches!(c, Change::Key { .. })))); }
    if light(s).is_some() { out.push(tab("lighting", "Lighting", lighting, s.undo(|c| matches!(c, Change::Lighting(_))))); }
    out
}

pub fn quick(s: &Session) -> Vec<Row> {
    let Some((_, now)) = light(s) else { return vec![] };
    let looks = all_looks(s);
    let look = looks.iter().find(|l| l.light == now).map(|l| l.card.id.clone()).unwrap_or_default();
    let (own, ready): (Vec<_>, Vec<_>) = looks.into_iter().partition(|l| l.own.is_some());
    let list = |l: Vec<Look>| numbered(l.into_iter().map(|l| (l.card.id, l.card.label)));
    vec![Row::from(Item::presets("look", "Light", look, list(own), list(ready)).disabled(!s.can(Feature::Lighting))).pick(set_look)]
}

pub fn scene(s: &Session) -> Scene {
    let mut out = Scene::default();
    if let Some(board) = board(s) {
        let layer = layer(s);
        let legend = |code| match code { NOTHING => String::new(), PASS => "▽".into(), _ => key_name(&s.names, code) };
        out.names = Some(board.keys.iter().map(|k| (part_of(k), legend(code_at(s, layer, k.row, k.col)))).collect());
        out.changed = s.diff().iter().filter_map(|c| match c { Change::Key { layer: l, row, col, .. } if *l == layer => Some(format!("{row}.{col}")), _ => None }).collect();
        out.picked = s.ui.key.clone();
    }
    if let Some((info, now)) = light(s) {
        let on = info.effects.get(now.effect as usize).is_some_and(|e| e != "Off") && now.brightness > 0;
        out.on = Some(on);
        out.light = on.then(|| to_hex(&now));
        out.level = Some(if on { (now.brightness as f32 / info.max_brightness as f32 * 100.0).round() } else { 0.0 });
    }
    out
}

pub fn on_part(s: &mut Session, part: &str) {
    if !board(s).is_some_and(|b| b.keys.iter().any(|k| part_of(k) == part)) { return; }
    s.ui.key = if s.ui.key.as_deref() == Some(part) { None } else { Some(part.into()) };
    s.go_to("keys", None);
}
