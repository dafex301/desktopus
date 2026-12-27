//! One list of everything on the desk, from all sources, with a colour for each.
use kit::store::Memory;
use kit::theme::card_colors;
use kit::{Cx, Device, Page, Result, Services, Source};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use unicode_normalization::UnicodeNormalization;

fn plain(s: &str) -> String { s.nfkd().collect::<String>().to_lowercase().replace('ø', "o").chars().filter(char::is_ascii_alphanumeric).collect() }
/// Whether two names mean one product, as with a microphone that is also listed as a plain USB device.
pub fn same(a: &str, b: &str) -> bool { plain(a).len() > 4 && plain(b).contains(&plain(a)) }
/// A camera and an audio box bring a microphone along, with nearly the same name.
fn product(name: &str) -> String {
    let apart = |c: char| !c.is_ascii_alphanumeric() && c != '_';
    let low = name.to_ascii_lowercase();
    // Every word still has the character behind it.
    let words: Vec<&str> = low.split_inclusive(apart).collect();
    let bare = |w: &str| w.trim_end_matches(apart).to_string();
    let rest = words.iter().enumerate().filter(|(i, w)| {
        let camera = matches!(bare(w).as_str(), "camera" | "streamcamera" | "webcam" | "audio" | "microphone");
        !camera && !(**w == "stream " && words.get(i + 1).is_some_and(|n| bare(n) == "camera"))
    });
    plain(&rest.map(|(_, w)| *w).collect::<String>())
}
const ORDER: [&str; 12] = ["keyboard", "mouse", "controller", "headset", "mic", "webcam", "interface", "speaker", "monitor", "pad", "tablet", "other"];

/// Adds what was here before and is not now, and leaves out what is listed twice.
/// `lists` holds one list for each source, or None for one that failed just now.
pub fn gather(lists: Vec<Option<Vec<Device>>>, known: &BTreeMap<String, Device>, before: &[Device]) -> Vec<Device> {
    let now: Vec<Device> = lists.into_iter().enumerate().flat_map(|(source, l)| match l {
        Some(l) => l.into_iter().map(|d| Device { source, ..d }).collect(),
        None => before.iter().filter(|d| d.source == source).cloned().collect::<Vec<_>>(),
    }).collect();
    let twice = |d: &Device| d.kind == "other" && d.quiet && now.iter().any(|m| matches!(m.kind.as_str(), "webcam" | "mic") && same(&d.name, &m.name));
    let mut all: Vec<Device> = now.iter().filter(|d| !twice(d)).cloned().collect();
    // One card for one product: such a microphone waits under "Add device" while there is a real one.
    let mics: Vec<usize> = (0..all.len()).filter(|i| all[*i].kind == "mic" && !all[*i].quiet).collect();
    let extra: Vec<usize> = mics.iter().copied().filter(|m| {
        let name = product(&all[*m].name);
        name.len() > 4 && all.iter().any(|d| matches!(d.kind.as_str(), "webcam" | "speaker" | "interface" | "headset") && !d.quiet && (product(&d.name) == name || d.also.as_ref().is_some_and(|a| product(a) == name)))
    }).collect();
    if extra.len() < mics.len() { for m in extra { all[m].quiet = true; } }
    for k in known.values() {
        // The same product can have another id, for example on its cable and on its receiver.
        if !all.iter().any(|d| d.id == k.id || (d.name == k.name && d.maker == k.maker && d.kind == k.kind)) {
            all.push(Device { battery: None, connected: false, ..k.clone() });
        }
    }
    all.sort_by_key(|d| ORDER.iter().position(|k| *k == d.kind).map_or(-1, |p| p as i32));
    all
}

fn load<T: DeserializeOwned + Default>(memory: &Memory, key: &str) -> T { serde_json::from_value(memory.get(key)).unwrap_or_default() }
fn keep(memory: &Memory, key: &str, value: impl Serialize) { memory.set(key, serde_json::to_value(value).unwrap_or_default()); }

pub type Lists = Vec<Result<Vec<Device>>>;
/// Asks all sources at the same time. Takes a while: call it on a thread and give the answer to `Desk::take`.
pub fn list(sources: &[Arc<dyn Source>]) -> Lists {
    std::thread::scope(|s| {
        let all: Vec<_> = sources.iter().map(|x| s.spawn(|| x.list())).collect();
        all.into_iter().map(|t| t.join().unwrap_or_else(|_| Err("Looking for devices failed.".into()))).collect()
    })
}

/// What stands out on a device: the colour of its body and its other colours, `#rrggbb`.
pub type Colors = (String, Vec<String>);

/// Lives on the window's thread. Nothing in it is slow.
pub struct Desk { pub services: Arc<Services>, pub sources: Vec<Arc<dyn Source>>, found: Vec<Device>, looks: HashMap<String, Colors>, colors: HashMap<String, String> }
impl Desk {
    pub fn new(services: Arc<Services>, sources: Vec<Arc<dyn Source>>) -> Self { Self { services, sources, found: vec![], looks: HashMap::new(), colors: HashMap::new() } }
    /// The new list of devices. Sources that failed keep their last answer, and what they said comes back.
    /// Call `dress` with the looks of `all()` right after it.
    pub fn take(&mut self, lists: Lists) -> Vec<String> {
        let memory = &self.services.memory;
        let problems = lists.iter().filter_map(|l| l.as_ref().err().cloned()).collect();
        let mut known: BTreeMap<String, Device> = load(memory, "known");
        self.found = gather(lists.into_iter().map(Result::ok).collect(), &known, &self.found);
        for d in self.shown().into_iter().filter(|d| d.connected) { known.insert(d.id.clone(), Device { quiet: false, also: None, ..d.clone() }); }
        keep(memory, "known", known);
        problems
    }
    /// Everything that was found, also what is not on the grid.
    pub fn all(&self) -> &[Device] { &self.found }
    fn split(&self) -> (Vec<&Device>, Vec<&Device>) {
        // The user's own choice by device id.
        let shown: HashMap<String, bool> = load(&self.services.memory, "shown");
        self.found.iter().partition(|d| shown.get(&d.id).copied().unwrap_or(!d.quiet))
    }
    /// What goes on the grid.
    pub fn shown(&self) -> Vec<&Device> { self.split().0 }
    /// Found, but not on the grid.
    pub fn others(&self) -> Vec<&Device> { self.split().1 }
    /// `#rrggbb`
    pub fn color(&self, id: &str) -> &str { self.colors.get(id).map_or("#6E94DB", |c| c) }
    pub fn show(&mut self, id: &str, on: bool) {
        let memory = &self.services.memory;
        let mut shown: BTreeMap<String, bool> = load(memory, "shown");
        shown.insert(id.into(), on);
        keep(memory, "shown", shown);
        if !on {
            let mut known: BTreeMap<String, Device> = load(memory, "known");
            known.remove(id);
            keep(memory, "known", known);
        }
        self.paint();
    }
    /// The looks by device id. Again whenever the user chose another finish or model.
    pub fn dress(&mut self, looks: HashMap<String, Colors>) { self.looks = looks; self.paint(); }
    fn paint(&mut self) {
        let memory = &self.services.memory;
        let mut saved = load(memory, "card-colors");
        let (shown, others) = self.split();
        let list: Vec<_> = shown.into_iter().chain(others).map(|d| { let (body, accents) = self.looks.get(&d.id).cloned().unwrap_or_default(); (d.id.clone(), d.kind.clone(), body, accents) }).collect();
        let colors = card_colors(&list, &mut saved);
        keep(memory, "card-colors", saved);
        self.colors = colors;
    }
    pub fn open(&self, d: &Device, cx: &mut Cx) -> Box<dyn Page> {
        match self.sources.get(d.source) { Some(s) if d.connected => s.open(d, cx), _ => Box::new(kit::page::Away) }
    }
    /// The tray panel starts with the device the user had open last. `opened` remembers it.
    pub fn last(&self) -> Option<&Device> {
        let (id, shown) = (self.services.memory.get("lastDevice"), self.shown());
        shown.iter().find(|d| id == d.id.as_str()).or(shown.first()).copied()
    }
    pub fn opened(&self, id: &str) { self.services.memory.set("lastDevice", id); }
}
