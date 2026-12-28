//! What is known about each device, also while its page is closed, and the threads that talk to it. A session writes what
//! waits by itself; pages only look at it. Locks are always taken in the order engine, session.
use crate::changes::{Name, Queue, back, is_away, put};
use crate::macros::Recorder;
use crate::parts::Undo;
use desktopus_core::definition::{Definition, Family, Kind};
use desktopus_core::engine::Engine;
use desktopus_core::families::bitdo_input::Input;
use desktopus_core::live;
use desktopus_core::model::{Change, DeviceState, Feature};
use desktopus_core::scan::{Found, Status};
use kit::{Device, Post, Result, Services};
use serde_json::{Value, json};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

const RETRY: Duration = Duration::from_millis(1500);
const OTHER: &str = "Another device is connected now, so the last changes were not made.";

pub fn now() -> u64 {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);
    START.elapsed().as_millis() as u64
}

/// What the user looks at. It stays while the page is closed and goes when another device takes the place.
#[derive(Default)]
pub struct Ui {
    pub stage: Option<usize>,
    /// A number in the field of the DPI that is not finished.
    pub typed: Option<String>,
    pub key: Option<String>,
    pub layer: usize,
    pub profile: Option<usize>,
    pub right: bool,
    pub macro_at: usize,
    pub pauses: bool,
    pub loading: bool,
    pub take: Option<Recorder>,
    /// In tabs a protocol describes by itself: the open part, and the chosen key or light.
    pub picked: HashMap<String, String>,
}

/// What a page has to do after it let go of the session.
pub enum Want { Read, Macros, Active, Report, /** The text for an AI assistant. */ Copy, Import(String), Tab(&'static str), Item(String) }
/// What a session tells its pages.
pub enum Note { Changed, Toast(String), Refresh }
pub struct View { pub id: u64, pub post: Post, pub open: bool, /** A `Changed` is on its way. */ pub told: Arc<AtomicBool> }
enum Job { Macros, Restore(String) }

pub struct Session {
    pub d: Found,
    /// It could be changed when it was last awake.
    usual: bool,
    pub about: Option<Definition>,
    /// All keys, also the maker's own.
    pub names: Vec<Name>,
    /// What the device holds.
    pub state: Option<DeviceState>,
    /// What it held when the page was opened.
    pub base: Option<DeviceState>,
    now: DeviceState,
    diff: Vec<Change>,
    pub ui: Ui,
    pub input: Option<Input>,
    pub queue: Queue,
    pub problem: Option<String>,
    pub gave_up: bool,
    pub wants: Vec<Want>,
    pub views: Vec<View>,
    /// The user was told that it sleeps.
    told: bool,
    /// Counts reads: only the newest one goes on.
    visit: u64,
    /// Counts devices in this place: answers for the one before are dropped.
    epoch: u64,
    touched: bool,
    job: Option<Job>,
    alarm: Option<u64>,
    services: Arc<Services>,
}

impl Session {
    fn new(d: Found, services: &Arc<Services>) -> Self {
        Self { d, usual: false, about: None, names: vec![], state: None, base: None, now: DeviceState::default(), diff: vec![], ui: Ui::default(), input: None, queue: Queue::default(), problem: None, gave_up: false,
            wants: vec![], views: vec![], told: false, visit: 0, epoch: 0, touched: false, job: None, alarm: None, services: services.clone() }
    }
    /// The state with all waiting changes in it. Empty while nothing is known.
    pub fn now(&self) -> &DeviceState { &self.now }
    /// What is different from when the page was opened, as the changes that go back.
    pub fn diff(&self) -> &[Change] { &self.diff }
    pub fn family(&self) -> Option<Family> { self.about.as_ref().map(|a| a.family) }
    pub fn writable(&self) -> bool { self.d.status == Status::Ready || (self.d.status == Status::Asleep && self.usual) }
    pub fn readable(&self) -> bool { matches!(self.d.status, Status::Ready | Status::ReadOnly | Status::Asleep) }
    pub fn recall(&self, what: &str) -> Value { self.services.memory.get(&self.memory_key(what)) }
    pub fn keep(&self, what: &str, value: Value) { self.services.memory.set(&self.memory_key(what), value); }
    fn memory_key(&self, what: &str) -> String { format!("{what}:{}", self.d.definition.as_deref().unwrap_or("undefined")) }
    /// For a file the user added, the agreement is for what is in it now. The program for AI assistants asks `Store::agreed`.
    fn word(&self) -> &str { self.d.own.as_deref().unwrap_or("yes") }
    pub fn allowed(&self) -> bool { self.recall("untested") == self.word() }
    pub fn allow(&self, on: bool) { self.keep("untested", (if on { self.word() } else { "no" }).into()); }
    pub fn can(&self, f: Feature) -> bool {
        self.state.as_ref().is_some_and(|s| !s.locked.contains(&f)) && self.writable() && (self.allowed() || (self.d.write_tested && !self.d.untried.contains(&f)))
    }
    pub fn set(&mut self, changes: impl IntoIterator<Item = Change>) {
        let Some(state) = &self.state else { return };
        self.touched = true;
        for c in changes {
            // The mouse can move to another stage with its own button, so that one is always sent.
            let same = !matches!(c, Change::ActiveStage { .. }) && { let mut with = state.clone(); put(&mut with, &c); with == *state };
            self.queue.set(c, same, now());
        }
        self.refresh();
    }
    pub fn undo(&self, test: impl Fn(&Change) -> bool) -> Option<Undo> {
        let changes: Vec<_> = self.diff.iter().filter(|c| test(c)).cloned().collect();
        self.writable().then(|| Undo { label: "Undo changes".into(), disabled: changes.is_empty(), changes })
    }
    /// Shows a tab, and one of its items.
    pub fn go_to(&mut self, tab: &'static str, item: Option<String>) { self.wants.push(Want::Tab(tab)); self.wants.extend(item.map(Want::Item)); }
    /// Works out what the pages show. Needed after every change of the state or the queue.
    fn refresh(&mut self) {
        self.now = self.state.clone().unwrap_or_default();
        if self.state.is_some() { for c in self.queue.list() { put(&mut self.now, c); } }
        self.diff = match (&self.state, &self.base) { (Some(_), Some(base)) => back(&self.now, base), _ => vec![] };
    }
    fn tell(&mut self) {
        self.refresh();
        for v in &self.views { if !v.told.swap(true, SeqCst) { v.post.send(Note::Changed); } }
    }
    fn say(&self, note: Note) { if let Some(v) = self.views.iter().find(|v| v.open).or(self.views.first()) { v.post.send(note); } }
    pub fn toast(&self, text: impl Into<String>) { self.say(Note::Toast(text.into())); }
    fn looked_at(&self) -> bool { self.views.iter().any(|v| v.open) }
    /// What still waits is written now, or as soon as the device wakes up.
    fn hurry(&mut self) {
        self.queue.store(self.now.lighting, now());
        self.queue.flush(now());
    }

    pub fn device(&self) -> Device {
        let (d, about) = (&self.d, self.about.as_ref());
        let look = about.and_then(|a| a.controller).or(d.look);
        let buttons = match (&self.state, self.family()) {
            (Some(DeviceState { controller: Some(c), .. }), _) => Some(c.button_names.len()),
            (_, Some(Family::Bitdo | Family::BitdoWireless)) => Some(22),
            (_, Some(Family::Gamesir)) => Some(20),
            _ => None,
        };
        let mut model = json!({ "keys": about.and_then(|a| a.keyboard.as_ref()).map(|k| &k.keys), "labels": look.map(|l| l.labels), "sticks": look.map(|l| l.sticks), "buttons": buttons });
        model.as_object_mut().unwrap().retain(|_, v| !v.is_null());
        Device {
            id: d.key.clone(), kind: kind_of(d), name: d.name.clone(), maker: d.vendor.clone(), connection: connection(d, self.family()),
            battery: d.battery.clone().or_else(|| self.state.as_ref()?.battery.clone()), connected: true, quiet: d.status == Status::Unknown, definition: d.definition.clone(),
            model3d: about.and_then(|a| a.model3d.clone()), model, ..Default::default()
        }
    }
}

/// Only what is sure. A name or a USB id often says nothing about the way a device is connected.
pub fn connection(d: &Found, family: Option<Family>) -> String {
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric());
    // PeriHub adds the id of the device behind a receiver.
    let behind = || d.definition.as_deref().and_then(|i| i.strip_prefix("perihub-")).is_some_and(|i| i.split('-').count() == 3 && i.split('-').all(word));
    match d.connection {
        _ if d.status == Status::Bluetooth || d.key.starts_with("bluetooth:") => "Bluetooth".into(),
        Some(c) => json!(c).as_str().unwrap_or_default().into(),
        None if family == Some(Family::Beken1d57) || d.hint.contains("2.4 GHz") || d.hint.contains("2.4GHz") => "2.4 GHz receiver".into(),
        None if behind() || d.name.to_lowercase().contains("receiver") => "Wireless receiver".into(),
        None if family == Some(Family::Bitdo) && d.status == Status::Ready => "USB".into(),
        None => "Connected".into(),
    }
}
/// Bluetooth devices only come with a name.
pub fn kind_of(d: &Found) -> String {
    let name = d.name.to_lowercase();
    let has = |any: &[&str]| any.iter().any(|w| name.contains(w));
    match d.kind {
        Some(Kind::Mouse) => "mouse",
        Some(Kind::Keyboard) => "keyboard",
        Some(Kind::Controller) => "controller",
        None if has(&["headset", "headphone", "earbud", "airpods"]) || name.split(|c: char| !c.is_alphanumeric()).any(|w| w == "buds") => "headset",
        None if has(&["speaker", "soundbar"]) => "speaker",
        None if has(&["keyboard"]) => "keyboard",
        None if has(&["mouse"]) => "mouse",
        None if has(&["controller", "gamepad"]) => "controller",
        None => "other",
    }
    .into()
}

/// All devices, and the one watcher of live input.
pub struct Hub { pub services: Arc<Services>, pub all: Mutex<HashMap<String, Arc<Mutex<Session>>>>, watching: AtomicU64, views: AtomicU64 }
impl Hub {
    pub fn new(services: &Arc<Services>) -> Arc<Self> { Arc::new(Self { services: services.clone(), all: Mutex::default(), watching: AtomicU64::new(0), views: AtomicU64::new(0) }) }
    pub fn get(self: &Arc<Self>, key: &str) -> Option<One> { Some(One { hub: self.clone(), at: self.all.lock().unwrap().get(key)?.clone() }) }
    pub fn list(self: &Arc<Self>) -> Result<Vec<Device>> {
        let engine = self.services.engine();
        let found = engine.scan()?;
        Ok(self.met(&engine, found))
    }
    /// What answers at once.
    pub fn list_quick(self: &Arc<Self>) -> Result<Vec<Device>> {
        let engine = self.services.engine();
        let found = engine.quick_scan()?;
        Ok(self.met(&engine, found))
    }
    /// The mice that take seconds. Pages of other devices go on meanwhile.
    pub fn list_slow(self: &Arc<Self>) -> Result<Vec<Device>> {
        let look = self.services.engine().slow_scan();
        let found = look()?;
        Ok(self.met(&self.services.engine(), found))
    }
    fn met(self: &Arc<Self>, engine: &Engine, found: Vec<Found>) -> Vec<Device> {
        found.into_iter().map(|raw| {
            let one = One { hub: self.clone(), at: self.all.lock().unwrap().entry(raw.key.clone()).or_insert_with(|| Arc::new(Mutex::new(Session::new(raw.clone(), &self.services)))).clone() };
            one.meet(engine, raw);
            one.lock().device()
        }).collect()
    }
    /// The program ends: a change from the last moment still goes out.
    pub fn settle(self: &Arc<Self>) {
        let all: Vec<_> = self.all.lock().unwrap().values().map(|at| One { hub: self.clone(), at: at.clone() }).collect();
        for one in &all { one.lock().hurry(); one.drive(); }
        let end = Instant::now() + Duration::from_secs(5);
        while Instant::now() < end && all.iter().any(|o| { let s = o.lock(); s.queue.unsaved() && s.queue.away().is_none() }) { std::thread::sleep(Duration::from_millis(30)); }
    }
}

/// One device.
#[derive(Clone)]
pub struct One { pub hub: Arc<Hub>, at: Arc<Mutex<Session>> }
impl One {
    pub fn lock(&self) -> MutexGuard<'_, Session> { self.at.lock().unwrap_or_else(|e| e.into_inner()) }
    fn work(&self, job: impl FnOnce(One) + Send + 'static) { let me = self.clone(); std::thread::spawn(move || job(me)); }

    /// Takes over what a scan found.
    fn meet(&self, engine: &Engine, mut d: Found) {
        // A sleeping device does not say what it is, so its last answer fills the gaps.
        let memory = &self.hub.services.memory;
        let mut last = memory.get("hid:last");
        let mut usual = false;
        if d.status == Status::Asleep {
            if let Some(l) = last.get(&d.key) {
                let text = |k: &str| l[k].as_str().map(str::to_string);
                (d.name, d.vendor) = (text("name").unwrap_or(d.name), text("vendor").unwrap_or(d.vendor));
                d.kind = serde_json::from_value(l["kind"].clone()).unwrap_or(d.kind);
                d.definition = text("definition").or(d.definition);
                (d.read_tested, d.write_tested) = (l["read_tested"] == true, l["write_tested"] == true);
                d.untried = serde_json::from_value(l["untried"].clone()).unwrap_or_default();
                d.own = text("own");
                usual = l["status"] == "ready";
            }
        } else if d.definition.is_some() {
            last[&d.key] = json!({ "name": d.name, "vendor": d.vendor, "kind": d.kind, "status": d.status, "definition": d.definition, "read_tested": d.read_tested, "write_tested": d.write_tested, "untried": d.untried, "own": d.own });
            memory.set("hid:last", last);
        }
        let about = d.definition.as_deref().and_then(|id| engine.definition(id));
        let special = about.iter().filter_map(|a| a.keyboard.as_ref()).flat_map(|k| &k.special_keys);
        let mut names: Vec<Name> = special.filter_map(|k| Some(Name { code: u16::from_str_radix(&k.code, 16).ok()?, name: k.name.clone(), group: "This keyboard".into() })).collect();
        let usual_names = desktopus_core::keycodes::all().into_iter().filter(|k| !names.iter().any(|n| n.code == k.code)).map(|k| Name { code: k.code, name: k.name, group: k.group.into() }).collect::<Vec<_>>();
        names.splice(0..0, usual_names);

        let mut s = self.lock();
        let other = (&d.definition, &d.own) != (&s.d.definition, &s.d.own);
        (s.d, s.usual, s.about, s.names) = (d, usual, about, names);
        if other {
            // It must not get what was meant for the one before.
            if s.queue.unsaved() { s.toast(OTHER); }
            (s.queue, s.job, s.state, s.base, s.ui, s.touched) = (Queue::default(), None, None, None, Ui::default(), false);
            s.epoch += 1;
            s.visit += 1;
        }
        s.tell();
        let read = other && s.looked_at() && s.readable();
        drop(s);
        if read { self.read(false); }
    }

    /// Starts everything that is due. Called after every change and by its own alarm.
    pub fn drive(&self) {
        let mut s = self.lock();
        let t = now();
        if s.queue.rested(t) { let light = s.now.lighting; s.queue.store(light, t); }
        if s.job.is_some() && s.queue.hold() { let job = s.job.take().unwrap(); let epoch = s.epoch; self.work(move |me| me.do_job(job, epoch)); }
        if let Some((changes, again)) = s.queue.start(t) { let epoch = s.epoch; self.work(move |me| me.write(changes, again, epoch)); }
        if s.alarm.is_some_and(|a| a <= t) { s.alarm = None; }
        if let Some(due) = s.queue.due() && s.alarm.is_none_or(|a| a > due) {
            s.alarm = Some(due);
            let me = self.clone();
            kit::page::later(Duration::from_millis(due.saturating_sub(t)), move || me.drive());
        }
        if s.queue.away().is_none() { s.told = false; } else if !s.looked_at() && !s.told {
            s.told = true;
            s.toast(format!("{} is asleep. Your last changes apply when it wakes", s.d.name));
        }
        s.tell();
    }

    fn write(self, changes: Vec<Change>, again: bool, epoch: u64) {
        let key = self.lock().d.key.clone();
        let got = {
            let engine = self.hub.services.engine();
            let checked = if again { self.check(&engine, &key) } else { Ok(()) };
            // Asked for only now: another device may have been found while this waited for the engine.
            let (definition, allowed, same) = { let s = self.lock(); (s.d.definition.clone(), s.allowed(), s.epoch == epoch) };
            if !same { return; }
            checked.and_then(|_| engine.apply_to(&key, definition.as_deref(), &changes, allowed))
        };
        let refused = {
            let mut s = self.lock();
            if s.epoch != epoch { return; }
            match got {
                Ok(state) => { s.state = Some(state); s.queue.done(now()); false }
                Err(e) => { let refused = s.queue.failed(&e, now()); if refused { s.toast(e); } refused }
            }
        };
        if refused {
            let real = self.hub.services.engine().read_gently(&key);
            let mut s = self.lock();
            if s.epoch != epoch { return; }
            // Without an answer the last known values stay.
            if let Ok(state) = real { s.state = Some(state); }
            s.queue.release(false, now());
        }
        self.drive();
    }
    /// After a sleep another device can sit behind the same receiver. It must not get these changes.
    fn check(&self, engine: &Engine, key: &str) -> Result<()> {
        let found = engine.find(key)?.ok_or("The device is no longer connected")?;
        if found.status == Status::Asleep { return Err("Asleep: wake it up".into()); }
        self.meet(engine, found);
        Ok(())
    }

    /// Reads the settings. Wireless devices sleep, so it keeps asking for a while.
    pub fn read(&self, fresh: bool) {
        let mine = { let mut s = self.lock(); s.visit += 1; (s.problem, s.gave_up) = (None, false); s.tell(); s.visit };
        self.work(move |me| {
            let (key, definition, empty) = { let s = me.lock(); (s.d.key.clone(), s.d.definition.clone(), s.state.is_none()) };
            if empty && let Some(id) = definition {
                let last = me.hub.services.engine().last(&key, &id);
                let mut s = me.lock();
                if s.visit != mine { return; }
                if last.is_some() && s.state.is_none() { (s.state, s.base) = (last.clone(), last); s.tell(); }
            }
            for _ in 0..40 {
                let got = {
                    let engine = me.hub.services.engine();
                    // Reading takes seconds. The user may have moved on while this waited for its turn.
                    if me.lock().visit != mine { return; }
                    if fresh { engine.read(&key) } else { engine.read_gently(&key) }
                };
                let mut s = me.lock();
                if s.visit != mine { return; }
                match got {
                    Ok(state) => {
                        if !s.touched { s.base = Some(state.clone()); }
                        // A write that runs now brings newer values itself.
                        if !s.queue.writing() { s.state = Some(state); }
                        s.problem = None;
                        if s.d.status == Status::Asleep { s.say(Note::Refresh); }
                        return s.tell();
                    }
                    Err(e) => { s.problem = Some(e); s.tell(); }
                }
                drop(s);
                std::thread::sleep(RETRY);
            }
            let mut s = me.lock();
            if s.visit == mine { s.gave_up = true; s.tell(); }
        });
    }

    fn ask(&self, job: Job) {
        let mut s = self.lock();
        if s.queue.want() { s.job = Some(job); } else { s.ui.loading = false; s.toast("Wait until the last change is written."); }
        drop(s);
        self.drive();
    }
    pub fn load_macros(&self) { self.lock().ui.loading = true; self.ask(Job::Macros); }
    pub fn restore(&self, file: &str) { self.ask(Job::Restore(file.into())); }
    fn do_job(self, job: Job, epoch: u64) {
        let (key, definition, allowed) = { let s = self.lock(); (s.d.key.clone(), s.d.definition.clone(), s.allowed()) };
        let got = { let e = self.hub.services.engine(); match &job { Job::Macros => e.load_macros(&key), Job::Restore(file) => e.restore_to(&key, definition.as_deref(), file, allowed) } };
        let mut s = self.lock();
        if s.epoch != epoch { return; }
        s.ui.loading = false;
        let restored = matches!(job, Job::Restore(_)) && got.is_ok();
        match got {
            Ok(state) => {
                if restored { s.queue.forget_light(); s.touched = true; s.toast("Backup restored"); }
                else if let Some(b) = &mut s.base { (b.macros, b.macros_unread, b.actions) = (state.macros.clone(), false, state.actions.clone()); }
                s.state = Some(state);
            }
            Err(e) => s.toast(e),
        }
        s.queue.release(restored, now());
        drop(s);
        self.drive();
    }
    /// Asks which profile the controller uses now.
    pub fn look_again(&self) {
        self.work(|me| {
            let key = me.lock().d.key.clone();
            let got = me.hub.services.engine().active_profile(&key);
            let mut s = me.lock();
            let active = match got { Ok(a) => a, Err(e) => return s.toast(e) };
            let Some(c) = s.state.as_mut().and_then(|s| s.controller.as_mut()) else { return };
            let news = std::mem::replace(&mut c.active, active) != active;
            // A profile that was closed can be read now.
            let open = active.is_some_and(|a| c.always_on && c.profiles.get(a).is_some_and(|p| !p.enabled));
            if news && active.is_some() { s.ui.profile = active; }
            s.tell();
            drop(s);
            if open { me.read(true); }
        });
    }
    /// Saves the report in Desktopus's folder and says where it went.
    pub fn report(&self) {
        self.work(|me| {
            let key = me.lock().d.key.clone();
            let save = || -> Result<String> {
                let engine = me.hub.services.engine();
                let text = serde_json::to_string_pretty(&engine.report(&key)?).map_err(|e| e.to_string())?;
                let dir = engine.store.home().join("reports");
                let path = dir.join(format!("{}.json", key.replace(':', "-")));
                std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, text)).map_err(|e| e.to_string())?;
                Ok(path.display().to_string())
            };
            let words = save().map_or_else(|e| e, |path| format!("Report saved to {path}"));
            me.lock().toast(words);
        });
    }
    /// Adds the maker's file for a keyboard.
    pub fn import(&self, text: String) {
        self.work(move |me| {
            let got = me.hub.services.engine().store.import(&text);
            let s = me.lock();
            match got { Ok(d) => { s.toast(format!("Added {}", d.name)); s.say(Note::Refresh); } Err(e) => s.toast(e) }
        });
    }

    /// Opens a page: its number, and the flag that lets another `Changed` through.
    pub fn enter(&self, post: Post) -> (u64, Arc<AtomicBool>) {
        let (id, told) = (self.hub.views.fetch_add(1, SeqCst) + 1, Arc::new(AtomicBool::new(false)));
        let mut s = self.lock();
        let first = !s.looked_at();
        // While changes still wait, "Undo changes" keeps the values from before them.
        if first && !s.queue.busy() { (s.base, s.touched) = (s.state.clone(), false); }
        if first { s.input = None; }
        s.views.push(View { id, post, open: true, told: told.clone() });
        s.refresh();
        let read = s.readable() && (first || s.state.is_none());
        drop(s);
        if read { self.read(false); }
        (id, told)
    }
    /// The user left the page. It still hears what becomes of the last changes.
    pub fn leave(&self, view: u64) {
        let mut s = self.lock();
        if let Some(v) = s.views.iter_mut().find(|v| v.id == view) { v.open = false; }
        if !s.looked_at() { s.visit += 1; s.ui.take = None; }
        s.hurry();
        drop(s);
        self.drive();
    }
    pub fn forget(&self, view: u64) { self.lock().views.retain(|v| v.id != view); }

    /// Follows what a controller sends until `unwatch`. There is one watcher for all pages.
    pub fn watch(&self) -> u64 {
        let mine = self.hub.watching.fetch_add(1, SeqCst) + 1;
        self.work(move |me| {
            let key = me.lock().d.key.clone();
            let bus = me.hub.services.engine().bus();
            live::watch(&*bus, &key, || me.hub.watching.load(SeqCst) == mine, |input| {
                let mut s = me.lock();
                s.input = input;
                for v in &s.views { if !v.told.swap(true, SeqCst) { v.post.send(Note::Changed); } }
            });
        });
        mine
    }
    pub fn unwatch(&self, mine: u64) { let _ = self.hub.watching.compare_exchange(mine, mine + 1, SeqCst, SeqCst); }
}

/// Reading failed because it sleeps, not for another reason.
pub fn asleep(s: &Session) -> bool { s.d.status == Status::Asleep || s.problem.as_deref().is_some_and(is_away) }

#[cfg(test)]
pub fn pretend(services: &Arc<Services>, d: Found, about: Option<Definition>, state: Option<DeviceState>) -> (Arc<Hub>, One) {
    let hub = Hub::new(services);
    let mut s = Session::new(d, services);
    (s.about, s.state, s.base) = (about, state.clone(), state);
    s.names = desktopus_core::keycodes::all().into_iter().map(|k| Name { code: k.code, name: k.name, group: k.group.into() }).collect();
    s.refresh();
    let key = s.d.key.clone();
    hub.all.lock().unwrap().insert(key.clone(), Arc::new(Mutex::new(s)));
    let one = hub.get(&key).unwrap();
    (hub, one)
}
