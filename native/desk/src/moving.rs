//! All settings in one file, for another computer, and back to the start.
//!
//! In the file: choices of the window, what the user chose for each device, own device files, 3D models, equalizer
//! presets, monitor scenes and keyboard lights. Not in it: anything that belongs to this one computer (ids of ports and
//! sound outputs, the window's place, start at login, OBS), pictures and backups of devices, and agreements such as
//! "use the camera", which everybody gives for themselves.
//!
//! Opening one only adds. What is there already stays:
//! - The same thing again is left out, so opening a file twice changes nothing.
//! - Another device file or 3D model with the same id: the one that is here stays, and `Opened` names it.
//! - Another preset, scene or light with the same name: the new one gets a number behind its name.
//! - A choice the user has made here stays. Only card colours are taken over: the program picks those by itself.
use crate::report::usb;
use crate::share::{self, Models, choices, name_key, own_models};
use crate::{Result, log};
use desktopus_core::definition::{self, Definition};
use desktopus_core::model::Lighting;
use desktopus_core::monitor::{Feature, scenes};
use desktopus_core::sound::{self, Sound, preset::Preset};
use desktopus_core::store::{save_new, write_text};
use kit::store::Memory;
use kit::theme::body_color;
use kit::{Device, Services};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// A few hundred models fit. More is no file of ours.
pub const MOST: usize = 20_000_000;
const KIND: &str = "everything";
const VERSION: u64 = 1;
/// What waits for devices that were not here yet, in the window's memory.
const WAITING: &str = "moved";
/// The same file as in battery.rs.
const NO_ALERTS: &str = "no-battery-alerts.txt";
type Colors = BTreeMap<String, String>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct All {
    /// Versions that only know shared devices read this 2 and say that the file is from a newer one.
    desktopus: u8,
    kind: String,
    version: u64,
    app: String,
    #[serde(default)] choices: Choices,
    #[serde(default)] devices: Vec<Mine>,
    #[serde(default)] definitions: Vec<Value>,
    #[serde(default)] models: Vec<Value>,
    /// "mouse:my mouse" -> id of a model.
    #[serde(default)] model_names: Colors,
    /// By device file.
    #[serde(default)] lights: BTreeMap<String, Vec<Light>>,
    #[serde(default)] presets: Vec<Preset>,
    #[serde(default)] scenes: Vec<scenes::Scene>,
}
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Choices { theme: Option<String>, monitors_together: Option<bool>, battery_alerts: Option<bool>, updates: Option<bool> }
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Light { name: String, light: Lighting }
/// What the user chose for one device. Found again by its USB id, or by its name where the id means nothing elsewhere.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Mine {
    #[serde(skip_serializing_if = "String::is_empty")] id: String,
    #[serde(skip_serializing_if = "String::is_empty")] kind: String,
    #[serde(skip_serializing_if = "String::is_empty")] name: String,
    #[serde(skip_serializing_if = "Option::is_none")] shown: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] card: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] finish: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] model: Option<String>,
    /// Of a camera.
    #[serde(skip_serializing_if = "Option::is_none")] look: Option<Value>,
    /// Of a microphone.
    #[serde(skip_serializing_if = "Option::is_none")] effects: Option<Value>,
}
impl Mine {
    fn says(&self) -> bool { self.shown.is_some() || self.card.is_some() || self.finish.is_some() || self.model.is_some() || self.look.is_some() || self.effects.is_some() }
    fn is(&self, id: &str, d: &Device) -> bool { if self.id.is_empty() { name_key(&self.kind, &self.name) == name_key(&d.kind, &d.name) } else { self.id == id } }
}
fn waiting(memory: &Memory) -> Vec<Mine> { serde_json::from_value(memory.get(WAITING)).unwrap_or_default() }
fn known(memory: &Memory) -> BTreeMap<String, Device> { serde_json::from_value(memory.get("known")).unwrap_or_default() }

// ---- out ----

/// Into Downloads. Reads files and waits for the engine: only on a thread.
pub fn save(services: &Services) -> Result<PathBuf> { save_in(services, &share::downloads()?) }
pub fn save_in(services: &Services, dir: &Path) -> Result<PathBuf> {
    let text = format!("{:#}", serde_json::to_value(collect(services)?).map_err(|e| e.to_string())?);
    if text.len() > MOST { return Err("Your settings are too large for one file.".into()); }
    Ok(dir.join(save_new(dir, "desktopus-settings", ".json", &text)?))
}

fn collect(services: &Services) -> Result<All> {
    let memory = &services.memory;
    let (definitions, scenes, home) = { let s = &services.engine().store; (s.own_definitions(), s.own_scenes()?, s.home().to_path_buf()) };
    let words = |key: &str, id: &str| memory.get(key)[id].as_str().map(String::from);
    let known = known(memory);
    let mut ids: BTreeSet<String> = known.keys().cloned().collect();
    for key in ["shown", "card-colors", "model-colors", "models:for"] { ids.extend(choices(memory, key).keys().cloned()); }
    let mut devices: Vec<Mine> = ids.iter().filter_map(|id| {
        // Other ids name a port or a sound output of this computer. Without a name there is no way to find it elsewhere.
        let d = known.get(id).filter(|d| !d.name.is_empty() && !log::personal(&d.name));
        if d.is_none() && !usb(id) { return None; }
        let some = |v: Value| Some(v).filter(|v| !v.is_null());
        let m = Mine {
            id: if usb(id) { id.clone() } else { String::new() }, kind: d.map(|d| d.kind.clone()).unwrap_or_default(), name: d.map(|d| d.name.clone()).unwrap_or_default(),
            shown: memory.get("shown")[id].as_bool(), card: words("card-colors", id), finish: words("model-colors", id), model: words("models:for", id),
            look: some(memory.get(&format!("look:{id}"))), effects: some(memory.get(&format!("effects:{id}"))),
        };
        m.says().then_some(m)
    }).collect();
    devices.extend(waiting(memory));
    let mut lights = BTreeMap::new();
    for (key, v) in memory.everything() {
        let Some(about) = key.strip_prefix("looks:") else { continue };
        let list: Vec<Light> = v.as_array().into_iter().flatten().filter_map(|l| serde_json::from_value(l.clone()).ok()).collect();
        if !list.is_empty() { lights.insert(about.to_string(), list); }
    }
    let sound = Sound::new(None, &home).state()?.settings;
    let mut presets = sound.presets;
    // What an output plays now belongs to that output of this computer, but a curve nobody saved yet should not get lost.
    for t in sound.outputs.into_values() {
        let p = Preset { name: if t.preset.name.trim().is_empty() { "My curve".into() } else { t.preset.name.trim().into() }, ..t.preset };
        if !p.bands.is_empty() || p.bass != 0.0 || p.treble != 0.0 { add_preset(&mut presets, p); }
    }
    let on = |key: &str| memory.get(key).as_bool();
    Ok(All {
        desktopus: 2, kind: KIND.into(), version: VERSION, app: env!("CARGO_PKG_VERSION").into(),
        choices: Choices { theme: memory.get("theme").as_str().map(String::from), monitors_together: on("monitors:together"), updates: on("update"), battery_alerts: home.join(NO_ALERTS).exists().then_some(false) },
        devices, definitions: definitions.iter().map(|d| json!(d)).collect(), models: own_models(services).into_values().collect(),
        model_names: choices(memory, "models:name").into_iter().filter(|(k, _)| !log::personal(k)).filter_map(|(k, v)| Some((k, v.as_str()?.to_string()))).collect(),
        lights, presets, scenes,
    })
}

// ---- in ----

/// Whether these bytes are such a file. Everything else is for `share::open_file`.
pub fn is_it(bytes: &[u8]) -> bool {
    #[derive(Deserialize)]
    struct Head { kind: String, #[allow(dead_code)] version: u64, #[allow(dead_code)] desktopus: u64 }
    bytes.len() <= MOST && serde_json::from_slice::<Head>(plain(bytes)).is_ok_and(|h| h.kind == KIND)
}
fn plain(bytes: &[u8]) -> &[u8] { bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes) }

/// What happened to the things in a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opened { /** New things. */ pub added: usize, /** Names of what was here in another form and stayed. */ pub kept: Vec<String>, /** Devices that were not here yet. */ pub waiting: usize }
impl Opened {
    pub fn toast(&self) -> String {
        let mut out = if self.added + self.waiting > 0 { "Your settings are here.".to_string() } else if self.kept.is_empty() { return "You already have everything in this file.".into() } else { "Nothing new in this file.".into() };
        match &self.kept[..] {
            [] => {}
            [one] => out += &format!(" {one} was here already in another form and stayed as it was."),
            all => out += &format!(" {} things were here already in another form and stayed as they were.", all.len()),
        }
        if self.waiting > 0 { out += " Some of them wait until you connect their device."; }
        out
    }
}

/// Everything is checked before the first part of it is kept. Only on a thread. Afterwards the window lists and dresses
/// the devices again, reads the settings again and closes the open device page, which still holds the old values.
pub fn open(services: &Services, models: &dyn Models, bytes: &[u8]) -> Result<Opened> {
    if bytes.len() > MOST { return Err("The file is too large.".into()); }
    if !is_it(bytes) { return Err("This file does not hold settings of Desktopus.".into()); }
    let raw: Value = serde_json::from_slice(plain(bytes)).map_err(|e| e.to_string())?;
    if raw["version"].as_u64() != Some(VERSION) { return Err("This file was made by a newer Desktopus. Update the app to open it.".into()); }
    let all: All = serde_json::from_value(raw).map_err(|e| format!("This file is damaged: {e}"))?;
    let definitions = check(&all, models)?;
    let (memory, mut out) = (&services.memory, Opened::default());

    let own = own_models(services);
    let mut fresh = vec![];
    for m in &all.models {
        let id = id_of(m);
        if models.shipped(id).is_some_and(|s| same(&s, m)) { continue; }
        match own.get(id) { Some(o) if same(o, m) => {} Some(_) => out.kept.push(id.into()), None => fresh.push(m) }
    }
    // With the models that are here in the end, not with those in the file that stay out.
    let part = |id: &str| own.get(id).cloned().or_else(|| all.models.iter().find(|m| id_of(m) == id).cloned()).or_else(|| models.file(id));
    for m in &fresh { models.usable(id_of(m), &part, m["kind"].as_str().unwrap_or_default())?; }

    let engine = services.engine();
    let (store, mine) = (&engine.store, engine.store.own_definitions());
    let mut scenes = store.own_scenes()?;
    let sound = Sound::new(None, store.home());
    let mut presets = sound.state()?.settings.presets;
    // From here on everything was checked.
    for d in &definitions {
        match mine.iter().find(|m| m.id == d.id) {
            Some(m) if m == d => {}
            Some(m) => out.kept.push(m.name.clone()),
            // Taking the place of another one is asked about when a device file is opened on its own.
            None if !store.clash(d).is_empty() => out.kept.push(d.name.clone()),
            None => { store.import(&json!(d).to_string())?; out.added += usize::from(store.home().join("devices").join(format!("{}.json", d.id)).exists()); }
        }
    }
    for m in fresh { store.save_model(id_of(m), &m.to_string())?; out.added += 1; }
    let before = scenes.len();
    all.scenes.into_iter().for_each(|s| add_scene(&mut scenes, s));
    if scenes.len() > before { store.save_own_scenes(&scenes)?; out.added += scenes.len() - before; }
    for p in all.presets { if let Some(p) = add_preset(&mut presets, p) { sound.keep_preset(p)?; out.added += 1; } }
    if all.choices.battery_alerts == Some(false) && !store.home().join(NO_ALERTS).exists() { write_text(&store.home().join(NO_ALERTS), "")?; out.added += 1; }
    drop(engine);

    let mut news: Vec<(String, Value)> = vec![];
    let c = all.choices;
    for (key, v) in [("theme", json!(c.theme)), ("monitors:together", json!(c.monitors_together)), ("update", json!(c.updates))] { if !v.is_null() && memory.get(key).is_null() { news.push((key.into(), v)); } }
    let mut named = choices(memory, "models:name");
    let before = named.len();
    for (k, v) in all.model_names { named.entry(k).or_insert(v.into()); }
    out.added += news.len() + named.len() - before;
    if named.len() > before { news.push(("models:name".into(), named.into())); }
    for (about, list) in all.lights {
        let key = format!("looks:{about}");
        let mut now: Vec<Light> = serde_json::from_value(memory.get(&key)).unwrap_or_default();
        let before = now.len();
        for l in list { if let Some(name) = free(&l.name, 60, |n| now.iter().find(|o| same_name(&o.name, n)).map(|o| o.light == l.light)) { now.push(Light { name, ..l }); } }
        if now.len() > before { out.added += now.len() - before; news.push((key, json!(now))); }
    }
    let mut wait = waiting(memory);
    let old = wait.len();
    for m in all.devices { if !wait.contains(&m) { wait.push(m); } }
    if wait.len() > old { news.push((WAITING.into(), json!(wait))); }
    memory.set_all(news);
    let known = known(memory);
    out.added += settle(memory, |m, free| known.iter().find(|(id, d)| m.is(id, d) && free(id)).map(|(id, _)| id.clone()));
    out.waiting = waiting(memory).len();
    Ok(out)
}

/// Gives devices what a file brought for them. Call it with everything that was found, after each `Desk::take` and before
/// `dress`. True when something changed. Costs nothing while nothing waits.
pub fn arrived(memory: &Memory, found: &[Device]) -> bool {
    if memory.get(WAITING).is_null() { return false; }
    settle(memory, |m, free| found.iter().find(|d| m.is(&d.id, d) && free(&d.id)).map(|d| d.id.clone())) > 0
}
/// Returns how many choices were new.
fn settle(memory: &Memory, find: impl Fn(&Mine, &dyn Fn(&str) -> bool) -> Option<String>) -> usize {
    let (mut left, mut news, mut count, mut given) = (vec![], Map::new(), 0, BTreeSet::new());
    let all = waiting(memory);
    if all.is_empty() { return 0; }
    for m in all {
        // A USB id is the same everywhere, so this needs no device. Two of one name each get their own.
        let id = if m.id.is_empty() { find(&m, &|id| !given.contains(id)).inspect(|id| { given.insert(id.clone()); }) } else { Some(m.id.clone()) };
        let Some(id) = id else { left.push(m); continue };
        let mut put = |key: &str, v: Option<Value>, over: bool| {
            let Some(v) = v else { return };
            let mut now = match news.get(key).cloned().unwrap_or_else(|| memory.get(key)) { Value::Object(o) => o, _ => Map::new() };
            if now.get(&id) == Some(&v) || (!over && now.contains_key(&id)) { return; }
            now.insert(id.clone(), v);
            news.insert(key.into(), now.into());
            count += 1;
        };
        put("shown", m.shown.map(Into::into), false);
        put("card-colors", m.card.map(Into::into), true);
        put("model-colors", m.finish.map(Into::into), false);
        put("models:for", m.model.map(Into::into), false);
        for (key, v) in [("look", m.look), ("effects", m.effects)] {
            let key = format!("{key}:{id}");
            if let Some(v) = v && memory.get(&key).is_null() { news.insert(key, v); count += 1; }
        }
    }
    news.insert(WAITING.into(), if left.is_empty() { Value::Null } else { json!(left) });
    memory.set_all(news);
    count
}

fn id_of(m: &Value) -> &str { m["id"].as_str().unwrap_or_default() }
/// 1 and 1.0 are one number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}
fn same_name(a: &str, b: &str) -> bool { a.to_lowercase() == b.to_lowercase() }
/// "Name", else "Name 2" and so on. `taken` says for a name whether the same thing already has it, or another one.
/// None when it is there already.
fn free(name: &str, most: usize, taken: impl Fn(&str) -> Option<bool>) -> Option<String> {
    for n in 1.. {
        let end = if n == 1 { String::new() } else { format!(" {n}") };
        let next = name.chars().take(most - end.len()).collect::<String>().trim_end().to_string() + &end;
        match taken(&next) { None => return Some(next), Some(true) => return None, Some(false) => {} }
    }
    None
}
fn add_preset(all: &mut Vec<Preset>, p: Preset) -> Option<Preset> {
    let ready = sound::preset::built_in();
    let bare = |p: &Preset| Preset { name: String::new(), note: String::new(), ..p.clone() };
    let name = free(&p.name, 60, |n| all.iter().chain(&ready).find(|o| same_name(&o.name, n)).map(|o| bare(o) == bare(&p)))?;
    let p = Preset { name, ..p };
    all.push(p.clone());
    Some(p)
}
fn add_scene(all: &mut Vec<scenes::Scene>, s: scenes::Scene) {
    let ready = scenes::ready_made();
    let same = |o: &scenes::Scene| (&o.percent, o.tint, o.preset) == (&s.percent, s.tint, s.preset);
    if let Some(name) = free(&s.name, 24, |n| all.iter().chain(&ready).find(|o| same_name(&o.name, n)).map(same)) { all.push(scenes::Scene { name, ..s }); }
}

/// As strict as with a single shared file. Returns the device files as they will be kept.
fn check(all: &All, models: &dyn Models) -> Result<Vec<Definition>> {
    let short = |s: &str, most: usize| !s.trim().is_empty() && s.chars().count() <= most && !s.chars().any(char::is_control);
    let id = |s: &str| (1..=120).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
    let bad = |what: &str| Err(format!("This file is damaged: {what} cannot be right."));
    if all.desktopus != 2 || all.devices.len() > 1000 || all.model_names.len() > 1000 || all.lights.len() > 1000 || all.presets.len() > 1000 || all.scenes.len() > 1000 { return bad("its size"); }
    if all.choices.theme.as_ref().is_some_and(|t| t != "dark" && t != "light") { return bad("the appearance"); }
    for m in &all.devices {
        let found = if m.id.is_empty() { short(&m.name, 200) && id(&m.kind) } else { usb(&m.id) && m.name.chars().count() <= 200 };
        let fine = m.card.as_ref().is_none_or(|c| body_color(c).is_some()) && m.finish.as_ref().is_none_or(|f| short(f, 100)) && m.model.as_ref().is_none_or(|m| id(m));
        if !(found && fine && m.look.as_ref().is_none_or(numbers) && m.effects.as_ref().is_none_or(numbers)) { return bad("what it says about a device"); }
    }
    if !all.model_names.iter().all(|(k, m)| short(k, 300) && id(m)) { return bad("the name of a 3D model"); }
    if !all.lights.iter().all(|(k, l)| id(k) && l.len() <= 1000 && l.iter().all(|l| short(&l.name, 60))) { return bad("a light"); }
    for p in &all.presets { if !short(&p.name, 60) || p.name.trim() != p.name || p.note.chars().count() > 1000 { return bad("the name of a preset"); } p.check().map_err(|e| format!("{}: {e}", p.name))?; }
    use Feature::*;
    if !all.scenes.iter().all(|s| s.own && short(&s.name, 24) && s.name.trim() == s.name && s.why.chars().count() <= 200 && s.tint.is_none_or(|t| t.iter().all(|t| *t <= 100)) && s.percent.iter().all(|(f, p)| *p <= 100 && matches!(f, Brightness | Contrast | Red | Green | Blue))) { return bad("a scene"); }
    for m in &all.models {
        if let Some(wrong) = models.check(m).first() { return Err(format!("A 3D model cannot be used: {wrong}")); }
        if !id(id_of(m)) || m.to_string().len() > 200_000 { return bad("a 3D model"); }
    }
    all.definitions.iter().map(|d| definition::import(&d.to_string())).collect()
}
/// What a camera or a microphone page keeps: names with numbers, one level deep. OBS gets nothing outside its own limits.
fn numbers(v: &Value) -> bool {
    let word = |s: &str| s.len() <= 80 && !s.chars().any(char::is_control);
    let leaf = |v: &Value| match v { Value::Null => true, Value::Number(n) => n.as_f64().is_some_and(|n| n.abs() <= 10_000.0), Value::String(s) => word(s), _ => false };
    let flat = |o: &Map<String, Value>| o.len() <= 50 && o.iter().all(|(k, v)| word(k) && leaf(v));
    v.as_object().is_some_and(|o| o.len() <= 50 && o.iter().all(|(k, v)| word(k) && (leaf(v) || v.as_object().is_some_and(flat))))
}

// ---- back to the start ----

/// Forgets the settings, as before the first start. They are kept once in the folder `before-reset`. What devices held
/// before, their backups and start at login stay. Start the program again right after it: pages and pictures that are
/// open still know the old settings. Only on a thread.
pub fn reset(services: &Services) -> Result<()> {
    let engine = services.engine();
    services.memory.start_over(&engine.store)
}
