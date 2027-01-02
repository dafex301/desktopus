//! One list of everything on the desk, from all sources, with a colour for each.
use kit::store::Memory;
use kit::theme::card_colors;
use kit::{Cx, Device, Page, Result, Services, Source};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, HashMap};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::time::Instant;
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
const ORDER: [&str; 13] = ["laptop", "keyboard", "mouse", "controller", "headset", "mic", "webcam", "interface", "speaker", "monitor", "pad", "tablet", "other"];

/// What older versions listed on a Mac, before a MacBook was one device: parts of the computer itself, and a camera and a
/// microphone that stood for all of them. They are no longer something that could be connected again.
fn was_inside(id: &str) -> bool { cfg!(target_os = "macos") && ["camera:any", "microphone:any", "0000:0000", "05ac:0000", "05ac:8104"].contains(&id) }

fn alike(a: &Device, b: &Device) -> bool { a.name == b.name && a.maker == b.maker && a.kind == b.kind }

/// Adds what was here before and is not now, and leaves out what is listed twice.
/// `lists` holds one list for each source, or None for one that failed just now or has not answered yet.
pub fn gather(lists: Vec<Option<Vec<Device>>>, known: &BTreeMap<String, Device>, before: &[Device]) -> Vec<Device> {
    // Another source may list it now, for example in a newer version of the program.
    let listed: std::collections::HashSet<String> = lists.iter().flatten().flatten().map(|d| d.id.clone()).collect();
    let now: Vec<Device> = lists.into_iter().enumerate().flat_map(|(source, l)| match l {
        Some(l) => l.into_iter().map(|d| Device { source, ..d }).collect(),
        None => before.iter().filter(|d| d.source == source && !listed.contains(&d.id)).cloned().collect::<Vec<_>>(),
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
    for k in known.values().filter(|k| !was_inside(&k.id)) {
        // The same product can have another id, for example on its cable and on its receiver.
        if !all.iter().any(|d| d.id == k.id || alike(d, k)) {
            all.push(Device { battery: None, connected: false, ..k.clone() });
        }
    }
    all.sort_by_key(|d| ORDER.iter().position(|k| *k == d.kind).map_or(-1, |p| p as i32));
    all
}

fn load<T: DeserializeOwned + Default>(memory: &Memory, key: &str) -> T { serde_json::from_value(memory.get(key)).unwrap_or_default() }
fn keep(memory: &Memory, key: &str, value: impl Serialize) { memory.set(key, serde_json::to_value(value).unwrap_or_default()); }

pub type List = Result<Vec<Device>>;
/// Asks all sources at the same time and tells each answer as soon as it is there, with the number of its source.
/// Some take seconds: call it on a thread, and give the answers to `Desk::take`.
pub fn list(sources: &[Arc<dyn Source>], tell: impl Fn(usize, List) + Sync) {
    std::thread::scope(|s| for (n, x) in sources.iter().enumerate() {
        let tell = &tell;
        s.spawn(move || {
            let start = Instant::now();
            // Without an answer the window would wait forever.
            let found = catch_unwind(AssertUnwindSafe(|| x.list())).unwrap_or_else(|_| Err("Looking for devices failed.".into()));
            if start.elapsed().as_secs() >= 2 { crate::log::note(format!("Source {n} took {:.1} s to list its devices", start.elapsed().as_secs_f32())); }
            tell(n, found);
        });
    });
}

/// What stands out on a device: the colour of its body and its other colours, `#rrggbb`.
pub type Colors = (String, Vec<String>);

/// Lives on the window's thread. Nothing in it is slow.
pub struct Desk { pub services: Arc<Services>, pub sources: Vec<Arc<dyn Source>>, found: Vec<Device>, /** The answers of this round. */ round: Vec<Option<List>>, /** Which sources have ever answered. */ heard: Vec<bool>, looks: HashMap<String, Colors>, colors: HashMap<String, String> }
impl Desk {
    /// Starts with what was on the grid last time, as if it were there: nearly always it is.
    pub fn new(services: Arc<Services>, sources: Vec<Arc<dyn Source>>) -> Self {
        let known: BTreeMap<String, Device> = load(&services.memory, "known");
        let mut before: Vec<Device> = vec![];
        // The same product can have another id, for example on its cable and on its receiver.
        for d in known.into_values().filter(|d| d.source < sources.len() && !was_inside(&d.id)) { if !before.iter().any(|b| alike(b, &d)) { before.push(Device { connected: true, ..d }); } }
        let n = sources.len();
        let mut desk = Self { services, sources, found: vec![], round: vec![], heard: vec![false; n], looks: HashMap::new(), colors: HashMap::new() };
        desk.found = gather(vec![None; n], &BTreeMap::new(), &before);
        desk
    }
    /// It is only remembered, and cannot be opened before its source has answered.
    pub fn waits(&self, d: &Device) -> bool { self.heard.get(d.source) == Some(&false) }
    /// Before each `list`.
    pub fn begin(&mut self) { self.round = self.sources.iter().map(|_| None).collect(); }
    /// One answer. Sources that failed keep their last one, and what they said comes back. True when it was the last of this
    /// round. Call `dress` with the looks of `all()` right after it.
    pub fn take(&mut self, source: usize, list: List) -> (Option<String>, bool) {
        let memory = &self.services.memory;
        let problem = list.as_ref().err().cloned();
        (self.round[source], self.heard[source]) = (Some(list), true);
        let mut known: BTreeMap<String, Device> = load(memory, "known");
        self.found = gather(self.round.iter().map(|l| l.as_ref().and_then(|l| l.as_ref().ok().cloned())).collect(), &known, &self.found);
        let last = self.round.iter().all(Option::is_some);
        // Not earlier: until all have answered, one product can be there twice.
        if last {
            // Only the way it is connected now, so that it is not there twice at the next start.
            known.retain(|id, k| !was_inside(id) && !self.shown().iter().any(|d| d.connected && d.id != *id && alike(d, k)));
            for d in self.shown().into_iter().filter(|d| d.connected) { known.insert(d.id.clone(), Device { quiet: false, also: None, ..d.clone() }); }
            keep(memory, "known", known);
        }
        (problem, last)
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
