//! One device in one file, to hand to somebody else: what Desktopus knows about it and its 3D model.
//! Data only, like the files it is made of. No settings, no serial number.
use crate::Result;
use kit::store::Memory;
use kit::{Device, Services};
use serde::Serialize;
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const MOST: usize = 1_500_000;

/// What the 3D side knows about model files. `scene::files` has the same functions.
pub trait Models: Send + Sync {
    /// A file by its id, the user's own before that of the app.
    fn file(&self, id: &str) -> Option<Value>;
    /// Only one that comes with the app.
    fn shipped(&self, id: &str) -> Option<Value>;
    /// What is wrong with a file, in words.
    fn check(&self, file: &Value) -> Vec<String>;
    /// Whether it can be used for this kind of device. Asks `of` for it and for every file it extends.
    fn usable(&self, id: &str, of: &dyn Fn(&str) -> Option<Value>, kind: &str) -> Result<()>;
}

/// The model files a model is made of, the wanted one first.
pub fn chain(models: &dyn Models, id: &str, kind: &str) -> Result<Vec<Value>> {
    let files = RefCell::new(Vec::<Value>::new());
    models.usable(id, &|next| {
        let f = models.file(next)?;
        let mut files = files.borrow_mut();
        if !files.iter().any(|x| x["id"] == f["id"]) { files.push(f.clone()); }
        Some(f)
    }, kind)?;
    Ok(files.into_inner())
}

/// `definition` and `models` as they are on disk. One of them may be missing.
pub fn pack(name: &str, kind: &str, definition: Option<&Value>, models: &[Value]) -> Result<String> {
    #[derive(Serialize)]
    struct File<'a> {
        desktopus: u8, name: &'a str, kind: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")] definition: Option<&'a Value>,
        #[serde(skip_serializing_if = "<[Value]>::is_empty")] models: &'a [Value],
    }
    if definition.is_none() && models.is_empty() { return Err("Desktopus has nothing of its own to share about this device yet. Save its device report instead.".into()); }
    let mut out = vec![];
    File { desktopus: 1, name, kind, definition, models }.serialize(&mut serde_json::Serializer::with_formatter(&mut out, serde_json::ser::PrettyFormatter::with_indent(b" "))).map_err(|e| e.to_string())?;
    String::from_utf8(out).map_err(|e| e.to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shared { pub name: Option<String>, pub kind: String, pub definition: Option<Value>, pub models: Vec<Value> }

/// What a file holds, whichever kind it is: a shared device, a device file, a VIA file or a 3D model.
pub fn unpack(text: &str) -> Result<Shared> {
    if text.len() > MOST { return Err("The file is too large.".into()); }
    let Ok(Value::Object(mut file)) = serde_json::from_str(text.strip_prefix('\u{feff}').unwrap_or(text)) else { return Err("This is not a Desktopus file.".into()) };
    let words = |file: &Map<String, Value>, key: &str| file.get(key).and_then(Value::as_str).map(String::from);
    let (name, kind) = (words(&file, "name"), words(&file, "kind"));
    if let Some(version) = file.get("desktopus") {
        if version.as_f64() != Some(1.0) { return Err("This file was made by a newer Desktopus. Update the app to open it.".into()); }
        let definition = file.remove("definition").filter(|d| !d.is_null());
        let models = match file.remove("models") { None => Some(vec![]), Some(Value::Array(m)) => Some(m), _ => None };
        return match (name, kind, models) {
            (Some(name), Some(kind), Some(models)) if !name.is_empty() && name.chars().count() <= 100 && models.len() <= 5 && (definition.is_some() || !models.is_empty()) => Ok(Shared { name: Some(name), kind, definition, models }),
            _ => Err("This file is not complete.".into()),
        };
    }
    if file.contains_key("schema") || file.contains_key("matrix") { return Ok(Shared { name, kind: kind.unwrap_or("keyboard".into()), definition: Some(Value::Object(file)), models: vec![] }); }
    // A model on its own: the user says in the settings which device wears it.
    Ok(Shared { name: None, kind: kind.unwrap_or_default(), definition: None, models: vec![Value::Object(file)] })
}

/// Under which name a shared model waits for its device.
pub fn name_key(kind: &str, name: &str) -> String { format!("{kind}:{}", name.to_lowercase()) }
/// 1 and 1.0 are one number.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same(a, b)),
        (Value::Object(a), Value::Object(b)) => a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}

/// The user's own models by id. Reads files and waits for the devices' engine: only on a thread.
pub fn own_models(services: &Services) -> BTreeMap<String, Value> {
    services.engine().store.models().into_iter().filter_map(|m| Some((m.id, serde_json::from_str(&m.text).ok()?))).collect()
}

/// "models:for" says which model the user chose for a device id, "models:name" which one waits for a name.
pub fn choices(memory: &Memory, key: &str) -> Map<String, Value> { match memory.get(key) { Value::Object(m) => m, _ => Map::new() } }
/// Nothing uses this model any more.
pub fn unname(memory: &Memory, model: &str) {
    for key in ["models:for", "models:name"] {
        let mut all = choices(memory, key);
        all.retain(|_, v| v != model);
        memory.set(key, all);
    }
}

/// What came in a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Opened { name: Option<String>, kind: String }
impl Opened {
    /// What to say, once the devices were listed and dressed again.
    pub fn toast(&self, shown: &[&Device]) -> String {
        let Some(name) = &self.name else { return "Model added. Choose its device in the settings.".into() };
        let key = name_key(&self.kind, name);
        if shown.iter().any(|d| name_key(&d.kind, &d.name) == key) { format!("Added {name}") } else { format!("Added {name}. It appears when you connect it.") }
    }
}

/// A file is for a device that is known already. The user chooses which of the two counts.
#[derive(Clone, Debug, PartialEq)]
pub struct Question { /** What the file calls it. */ pub name: String, /** What is here. */ pub here: String, /** The one here is a file the user added, not a part of the app. */ pub own: bool }
/// Whether a file needs the user's word before it is opened. A bad file does not: `open_file` says what is wrong. Only on a thread.
pub fn question(services: &Services, content: &[u8]) -> Option<Question> {
    let shared = unpack(std::str::from_utf8(content).ok()?).ok()?;
    let def = desktopus_core::definition::import(&shared.definition?.to_string()).ok()?;
    let here = services.engine().store.clash(&def).into_iter().next()?;
    Some(Question { name: def.name, here: here.name, own: here.own })
}

/// Any file Desktopus can take. Everything is checked before the first part of it is kept. Only on a thread.
/// Afterwards the window lists the devices again. `over`: the user has answered the `question` with yes.
pub fn open_file(services: &Services, models: &dyn Models, content: &[u8], over: bool) -> Result<Opened> {
    if content.len() > MOST { return Err("The file is too large.".into()); }
    let Shared { name, kind, definition, models: files } = unpack(&String::from_utf8_lossy(content))?;
    let id = |m: &Value| m["id"].as_str().unwrap_or_default().to_string();
    for m in &files { if let Some(wrong) = models.check(m).first() { return Err(format!("Its 3D model cannot be used: {wrong}")); } }
    if let Some(first) = files.first() { models.usable(&id(first), &|next| files.iter().find(|m| m["id"] == next).cloned().or_else(|| models.file(next)), &kind)?; }
    // A model the user already has under this name, but another one, is not replaced without a word.
    let own = own_models(services);
    let mut fresh = vec![];
    for m in &files {
        let (id, mine) = (id(m), own.get(&id(m)));
        if models.shipped(&id).is_some_and(|s| same(&s, m)) || mine.is_some_and(|o| same(o, m)) { continue; }
        if mine.is_some() && name.is_some() { return Err(format!("You already have another 3D model called {id}. Remove it in the settings first.")); }
        fresh.push((id, m));
    }
    let engine = services.engine();
    let def = definition.map(|d| if over { engine.store.import_over(&d.to_string()) } else { engine.store.import(&d.to_string()) }).transpose()?;
    for (id, m) in fresh { engine.store.save_model(&id, &m.to_string())?; }
    if let (Some(first), Some(name)) = (files.first(), &name) && def.as_ref().and_then(|d| d.model3d.clone()) != Some(id(first)) {
        let mut named = choices(&services.memory, "models:name");
        named.insert(name_key(&kind, name), id(first).into());
        services.memory.set("models:name", named);
    }
    Ok(Opened { name: name.or(def.map(|d| d.name)), kind })
}

pub fn downloads() -> Result<PathBuf> { dirs::download_dir().ok_or("There is no Downloads folder".into()) }
/// A device as one file in `dir`, which is `downloads()`. `model` is the id of its real 3D model, if it has one.
/// Returns what to say. Only on a thread.
pub fn share(services: &Services, models: &dyn Models, device: &Device, model: Option<&str>, dir: &Path) -> Result<String> {
    let known = device.definition.as_ref().filter(|d| !d.starts_with("perihub-")).and_then(|d| services.engine().definition(d));
    let about = known.map(serde_json::to_value).transpose().map_err(|e| e.to_string())?;
    let files = model.map_or(Ok(vec![]), |m| chain(models, m, &device.kind))?;
    let file = desktopus_core::store::save_share(dir, &device.name, &pack(&device.name, &device.kind, about.as_ref(), &files)?)?;
    Ok(format!("Saved in Downloads as {file}. Anyone can open it in Desktopus."))
}
