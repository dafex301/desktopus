//! Settings that a protocol describes by itself, by group, as PeriHub's devices do.
use crate::parts::{HID_MODS, Keymap, Part, Row, Undo, choose, hold, number, numbered, plain_keys, tab};
use crate::session::Session;
use desktopus_core::model::{Change, Choice as Known, Feature, Setting, SettingKind};
use kit::{Choice, Item, item::action};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::sync::{Mutex, PoisonError};

/// More settings than this are picked one at a time.
const MANY: usize = 14;
/// Tab ids live as long as the program. There are only a few.
fn fixed(id: &str) -> &'static str {
    static ALL: Mutex<Vec<&str>> = Mutex::new(vec![]);
    let mut all = ALL.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(old) = all.iter().find(|a| **a == id) { return old; }
    let new: &'static str = Box::leak(id.to_string().into_boxed_str());
    all.push(new);
    new
}
pub struct Place { pub id: &'static str, pub label: String, pub part: String }
/// The tab a group belongs on, its name, and what tells it from the other groups there.
pub fn place(group: &str) -> Place {
    let at = |id, label: &str, part: &str| Place { id, label: label.into(), part: part.into() };
    if let Some(rest) = group.strip_prefix("Profile ").filter(|r| r.starts_with(|c: char| c.is_ascii_digit())) { return at("profiles", "Profiles", rest); }
    if let Some(rest) = group.strip_prefix("Keys held with ") { return at("keys", "Keys", &format!("With {}", rest.strip_prefix("the ").unwrap_or(rest).trim_end_matches(" key"))); }
    if group == "Keys" { return at("keys", "Keys", "Alone"); }
    let low = group.to_lowercase();
    if low.ends_with("colors") || low.ends_with("colours") { return at("colours", "Colors", group); }
    let first = group.split([' ', ',', ':']).next().unwrap_or(group);
    at(fixed(&first.to_lowercase()), first, group)
}
const ORDER: [&str; 6] = ["profiles", "keys", "lighting", "colours", "buttons", "options"];

/// At most five tabs. When there are more, the first four stay and the rest become folds under "More". Tabs with one id
/// become one.
pub fn fit(tabs: Vec<Part>) -> Vec<Part> {
    let mut all: Vec<Part> = vec![];
    for t in tabs {
        let Some(old) = all.iter_mut().find(|x| x.id == t.id) else { all.push(t); continue };
        let (a, b) = (old.rows.clone(), t.rows);
        old.rows = std::rc::Rc::new(move |s| { let mut r = a(s); r.extend(b(s)); r });
        old.reset = old.reset.take().or(t.reset);
    }
    if all.len() <= 5 { return all; }
    let rest = all.split_off(4);
    let resets: Vec<Undo> = rest.iter().filter_map(|t| t.reset.clone()).collect();
    let undo = (!resets.is_empty()).then(|| Undo { label: "Undo changes".into(), disabled: resets.iter().all(|r| r.disabled), changes: resets.into_iter().filter(|r| !r.disabled).flat_map(|r| r.changes).collect() });
    all.push(tab("more", "More", move |s| rest.iter().map(|t| Row::from(Item::fold(format!("fold-{}", t.id), t.label.clone(), vec![])).under((t.rows)(s))).collect(), undo));
    all
}

/// Left or right, as in Ctrl 1 and right Ctrl 16.
fn both(bit: u8) -> u64 { (bit | bit << 4).into() }
fn list_of<'a>(s: &'a Session, x: &Setting) -> &'a [Known] {
    match &x.kind { SettingKind::Choice { list } | SettingKind::Button { list } => s.now().choices.get(list).map_or(&[], |l| l), _ => &[] }
}
fn change(id: &str, value: Value) -> Change { Change::Setting { id: id.into(), value } }

/// One setting as an item of the panel.
fn item(s: &Session, x: &Setting) -> Row {
    let disabled = !s.can(Feature::Settings);
    let id = x.id.clone();
    let set = move |s: &mut Session, value: Value| s.set([change(&id, value)]);
    match &x.kind {
        SettingKind::Text if x.shown.chars().count() > 24 => Item::sentence(&x.id, format!("{}: {}", x.name, x.shown)).into(),
        SettingKind::Text => Item::text(&x.id, &x.name, &x.shown).into(),
        SettingKind::Color => Row::from(Item::color(&x.id, &x.name, x.value.as_str().map(Into::into)).disabled(disabled)).color(move |s, hex| set(s, hex.into())),
        SettingKind::Number { min, max, step } => {
            let name = x.name.to_lowercase();
            let item = Item::slider(&x.id, &x.name, x.value.as_f64().unwrap_or(0.0), *min as f64..=*max as f64, (*step).max(1).into()).disabled(disabled);
            let item = if name.contains("dpi") { item.unit("DPI") } else if name.contains("brightness") && *max == 100 { item.unit("%") } else { item };
            Row::from(item).slide(move |s, v| set(s, json!(v.round() as i64)))
        }
        SettingKind::Choice { .. } | SettingKind::Button { .. } => {
            let all = list_of(s, x);
            let at = all.iter().position(|c| c.value == x.value);
            let button = matches!(x.kind, SettingKind::Button { .. });
            let keys = button && at.is_none() && x.value["type"] == "key";
            // Something made in another app: shown, and gone once it is replaced.
            let mut options = if at.is_none() && !keys { numbered([("-1", &x.shown)]) } else { vec![] };
            options.extend(numbered(all.iter().enumerate().map(|(i, c)| (i, &c.name))));
            if button { options.extend(numbered([("shortcut", "Keyboard shortcut")])); }
            let values: Vec<Value> = all.iter().map(|c| c.value.clone()).collect();
            let value = if keys { "shortcut".into() } else { at.map_or("-1".into(), |i| i.to_string()) };
            let item = if button { Item::select(&x.id, &x.name, value, options) } else { choose(&x.id, &x.name, value, options) }.disabled(disabled);
            let row = { let set = set.clone(); Row::from(item).pick(move |s, id| if id == "shortcut" { set(s, json!({ "type": "key", "modifiers": 1, "key": 6 })) } else if let Some(v) = id.parse().ok().and_then(|i: usize| values.get(i)) { set(s, v.clone()) }) };
            if !keys { return row; }
            let (now, held, key) = (x.value.clone(), x.value["modifiers"].as_u64().unwrap_or(0), x.value["key"].as_u64().unwrap_or(0));
            let with = move |k: &str, v: u64| { let mut value = now.clone(); value[k] = v.into(); value };
            let (with2, set2) = (with.clone(), set.clone());
            row.under(vec![
                Row::from(Item::actions(format!("{}-hold", x.id), "Hold together", hold(&HID_MODS, |bit| held & both(bit) != 0)).disabled(disabled)).pick(move |s, bit| { let bit = number(bit); set(s, with("modifiers", if held & both(bit) != 0 { held & !both(bit) } else { held | bit as u64 })) }),
                Row::from(Item::select(format!("{}-key", x.id), "Key", key.to_string(), plain_keys(s, 0x65, key as u16)).disabled(disabled)).pick(move |s, k| set2(s, with2("key", number(k)))),
            ])
        }
    }
}

/// Hundreds of keys or lights: pick one, then change it.
fn one(s: &Session, id: &str, list: &[&Setting]) -> Vec<Row> {
    let now = s.ui.picked.get(id).and_then(|p| list.iter().find(|x| x.id == *p));
    let disabled = !s.can(Feature::Settings);
    let key = id.to_string();
    let pick = move |s: &mut Session, to: &str| { s.ui.picked.insert(key.clone(), to.into()); };
    if list[0].kind == SettingKind::Color {
        let none = now.is_none().then(|| (String::new(), "Choose one".to_string()));
        let options = numbered(none.into_iter().chain(list.iter().map(|x| (x.id.clone(), x.name.clone()))));
        let mut out = vec![Row::from(Item::select(format!("{id}-which"), "Light", now.map_or("", |x| &x.id), options)).pick(pick)];
        if let Some(now) = now {
            out.push(item(s, &Setting { name: "Color".into(), ..(*now).clone() }));
            let (ids, value): (Vec<String>, _) = (list.iter().map(|x| x.id.clone()).collect(), now.value.clone());
            out.push(Row::from(Item::actions(format!("{id}-all"), "", vec![action("all", "Use this color for all")]).disabled(disabled)).pick(move |s, _| s.set(ids.iter().map(|id| change(id, value.clone())))));
        }
        return out;
    }
    let all = list_of(s, list[0]);
    let job = |x: &Setting| all.iter().position(|c| c.value == x.value).map_or(("-1".to_string(), x.shown.clone()), |i| (i.to_string(), all[i].name.clone()));
    let group = |name: &str| s.names.iter().rev().find(|n| n.name == name).map_or("Others".to_string(), |n| n.group.clone());
    let changed: HashSet<&str> = s.diff().iter().filter_map(|c| if let Change::Setting { id, .. } = c { Some(id.as_str()) } else { None }).collect();
    let values: Vec<Value> = all.iter().map(|c| c.value.clone()).collect();
    let mine = now.map(|x| x.id.clone()).unwrap_or_default();
    Keymap {
        id: format!("{id}-"), value: now.map(|x| x.id.clone()), name: now.map(|x| x.name.clone()).unwrap_or_default(), disabled,
        keys: numbered(list.iter().map(|x| (x.id.clone(), x.name.clone()))), job: now.map(|x| job(x)).unwrap_or_default(),
        jobs: all.iter().enumerate().map(|(i, c)| Choice { id: i.to_string(), label: c.name.clone(), group: group(&c.name), ..Default::default() }).collect(),
        hold: None, changed: list.iter().filter(|x| changed.contains(x.id.as_str())).map(|x| (x.id.clone(), x.name.clone(), job(x).1)).collect(), hint: "",
    }.rows(pick, move |s, n| if let Some(v) = n.parse().ok().and_then(|n: usize| values.get(n)) { s.set([change(&mine, v.clone())]) }, |_, _| {})
}

fn group(s: &Session, id: &str, list: &[&Setting]) -> Vec<Row> {
    let (texts, open): (Vec<&Setting>, Vec<&Setting>) = list.iter().partition(|x| x.kind == SettingKind::Text);
    let alike = open.len() > MANY && open.iter().all(|x| x.kind == open[0].kind) && matches!(open[0].kind, SettingKind::Color | SettingKind::Choice { .. });
    if !alike { return list.iter().map(|x| item(s, x)).collect(); }
    one(s, id, &open).into_iter().chain(texts.iter().map(|x| item(s, x))).collect()
}

/// Facts about the device itself. They go with the firmware and the USB id.
pub fn facts(s: &Session) -> Vec<Row> { s.now().settings.iter().filter(|x| x.group == "Device").map(|x| item(s, x)).collect() }

/// The parts of one tab with their settings, in the order they come.
fn parts<'a>(s: &'a Session, id: &str) -> Vec<(String, Vec<&'a Setting>)> {
    let mut out: Vec<(String, Vec<&Setting>)> = vec![];
    for x in s.now().settings.iter().filter(|x| x.group != "Device") {
        let p = place(&x.group);
        if p.id != id { continue; }
        match out.iter_mut().find(|o| o.0 == p.part) { Some(o) => o.1.push(x), None => out.push((p.part, vec![x])) }
    }
    out
}
fn rows(s: &Session, id: &'static str) -> Vec<Row> {
    let parts = parts(s, id);
    let key = format!("part-{id}");
    let Some(open) = s.ui.picked.get(&key).and_then(|p| parts.iter().find(|x| x.0 == *p)).or_else(|| parts.iter().find(|x| x.0.contains("in use"))).or(parts.first()) else { return vec![] };
    let mut out = vec![];
    if parts.len() > 1 {
        let label = match id { "profiles" => "Profile", "keys" => "Pressed", _ => "Group" };
        out.push(Row::from(choose(&key, label, &open.0, numbered(parts.iter().map(|x| (&x.0, &x.0))))).pick({ let key = key.clone(); move |s, n| { s.ui.picked.insert(key.clone(), n.into()); } }));
    }
    out.extend(group(s, &format!("one-{id}-{}", open.0), &open.1));
    out
}
pub fn tabs(s: &Session) -> Vec<Part> {
    let mut found: Vec<Place> = vec![];
    for x in s.now().settings.iter().filter(|x| x.group != "Device") { let p = place(&x.group); if !found.iter().any(|f| f.id == p.id) { found.push(p); } }
    found.sort_by_key(|p| ORDER.iter().position(|o| *o == p.id).unwrap_or(99));
    found.into_iter().map(|p| {
        let mine: HashSet<String> = parts(s, p.id).iter().flat_map(|x| &x.1).filter(|x| x.kind != SettingKind::Text).map(|x| x.id.clone()).collect();
        let undo = if mine.is_empty() { None } else { s.undo(|c| matches!(c, Change::Setting { id, .. } if mine.contains(id))) };
        let id = p.id;
        tab(id, p.label, move |s| rows(s, id), undo)
    }).collect()
}
