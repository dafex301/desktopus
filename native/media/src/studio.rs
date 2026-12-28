//! Cameras and microphones. Nothing here turns one on without a click.
use crate::controls;
use crate::effects::{self, EFFECTS, PRESETS};
use crate::live::{self, Heard, Hold, News, Real, Running, System, Turn, Watch, lock};
use crate::looks::{COLOR, LOOKS, Look, Lut, Painter, Picture, Rgb, Wish, grade};
use crate::obs::{Answer, Obs};
use desktopus_core::studio::obs::{Effects, Status};
use crate::laptop::Laptop;
use desktopus_core::studio::{self, Kind, camera, microphone};
use kit::iced::Color;
use kit::iced::widget::image::Handle;
use kit::item::{action, choices, plain};
use kit::latest::Latest;
use kit::names::{made, model_of, names};
use kit::page::Away;
use kit::{Cx, Device, Event, Item, LookCard, Notice, Page, Post, Result, Scene, Source, Tab};
use serde_json::json;
use std::any::Any;
use std::collections::HashMap;
use std::sync::atomic::Ordering::SeqCst;
use std::sync::{Arc, Mutex};

/// A LUT the user opened, until the app closes.
struct OwnLook { id: String, name: String, swatch: Vec<Color> }
pub struct Shared {
    pub system: Arc<dyn System>,
    /// The last known state of OBS, or nothing while not connected.
    pub status: Mutex<Option<Arc<Status>>>,
    own: Mutex<Vec<OwnLook>>,
    luts: Mutex<HashMap<String, Arc<Lut>>>,
    /// One after the other, so a slow camera is never asked two things at once.
    pub(crate) queue: Latest,
    running: Arc<Running>,
}
impl Shared {
    fn lut(&self, id: &str) -> Option<Arc<Lut>> {
        let mut all = lock(&self.luts);
        if let Some(l) = all.get(id) { return Some(l.clone()); }
        let made = Arc::new(Lut::make(LOOKS.iter().find(|l| l.id == id)?.make, 33));
        all.insert(id.into(), made.clone());
        Some(made)
    }
    fn known(&self, id: &str) -> bool { LOOKS.iter().any(|l| l.id == id) || lock(&self.luts).contains_key(id) }
}

pub struct Studio(Arc<Shared>);
impl Studio {
    pub fn system() -> Self { Self::new(Arc::new(Real::new())) }
    pub fn new(system: Arc<dyn System>) -> Self {
        Self(Arc::new(Shared { system, status: Mutex::default(), own: Mutex::default(), luts: Mutex::default(), queue: Latest::new(0, 100), running: Arc::default() }))
    }
}
impl Source for Studio {
    /// Lists cameras and microphones. Turns nothing on.
    fn list(&self) -> Result<Vec<Device>> {
        let mut all = self.0.system.devices()?;
        // A MacBook is one thing on the desk, not a camera and a microphone.
        let own = self.0.system.macbook().map(|mac| {
            let mut take = |kind| all.iter().position(|d| d.built_in && d.kind == kind).map(|i| all.remove(i));
            let part = |d: studio::Device| json!({ "key": d.key, "name": d.name, "hardware": d.hardware });
            Device {
                id: "macbook".into(), kind: "laptop".into(), model3d: model_of("laptop", &format!("{} {}", mac.name, mac.detail)).map(Into::into), name: mac.name, maker: "Apple".into(), connected: true,
                connection: mac.detail.split(',').next().filter(|d| !d.is_empty()).unwrap_or("Built in").into(),
                data: json!({ "light": self.0.system.has_light(), "camera": take(Kind::Camera).map(part), "microphone": take(Kind::Microphone).map(part) }), ..Default::default()
            }
        });
        Ok(own.into_iter().chain(all.into_iter().map(|d| {
            let (title, detail) = names(&d.name);
            let camera = d.kind == Kind::Camera;
            let short = [" stream camera", " streamcamera"].iter().find_map(|e| title.to_lowercase().ends_with(e).then(|| title.chars().take(title.chars().count() - e.len()).collect::<String>()));
            let (kind, name) = if camera { ("webcam", short.unwrap_or(title)) } else { ("mic", title) };
            Device {
                id: d.key, kind: kind.into(), model3d: model_of(kind, &name).map(Into::into), name, connected: true, quiet: d.quiet || made(&d.name),
                connection: if !detail.is_empty() { detail } else if camera { "Camera".into() } else { "Microphone".into() },
                data: json!({ "name": d.name, "hardware": d.hardware }), ..Default::default()
            }
        })).collect())
    }
    fn open(&self, d: &Device, cx: &mut Cx) -> Box<dyn Page> {
        if d.kind == "laptop" { return Box::new(Laptop::new(d, self.0.clone(), cx)); }
        let Some(name) = d.data["name"].as_str() else { return Box::new(Away) };
        let info = Info { key: d.id.clone(), title: d.name.clone(), name: name.into(), hardware: d.data["hardware"] == true };
        if d.kind != "webcam" { return Box::new(Microphone::new(info, self.0.clone(), cx)); }
        // The tray has nothing to show for a camera.
        if cx.quick { Box::new(Nothing) } else { Box::new(Camera::new(info, self.0.clone(), cx)) }
    }
    fn settle(&self) { self.0.running.stop(); }
}
struct Nothing;
impl Page for Nothing {
    fn tabs(&self) -> Vec<Tab> { vec![] }
    fn items(&self, _: &str) -> Vec<Item> { vec![] }
    fn event(&mut self, _: &str, _: Event, _: &mut Cx) {}
    fn receive(&mut self, _: Box<dyn Any + Send>, _: &mut Cx) {}
}

pub(crate) struct Info { pub key: String, /** As people know it. */ pub title: String, /** As the system calls it. */ pub name: String, pub hardware: bool }

fn percent(v: f64) -> String { format!("{}%", (v * 100.0).round() + 0.0) }
fn plus(v: f64) -> String { format!("{}{}", if v > 0.0 { "+" } else { "" }, (v * 100.0).round() + 0.0) }
fn shutter(v: f64) -> String { if v < 0.0 { format!("1/{} s", 2f64.powf(-v)) } else { format!("{} s", 2f64.powf(v)) } }
/// A few typical colors, sent through the look, tell more than a name.
fn strip(change: impl Fn(Rgb) -> Rgb) -> Vec<Color> {
    [[0.12, 0.13, 0.16], [0.35, 0.45, 0.28], [0.8, 0.58, 0.45], [0.45, 0.65, 0.85], [0.95, 0.94, 0.92]].into_iter().map(|c| { let [r, g, b] = change(c).map(|v| v.clamp(0.0, 1.0) as f32); Color::from_rgb(r, g, b) }).collect()
}

enum Msg {
    Camera(Result<camera::State>, /** Said when it worked. */ Option<&'static str>, /** Read again after a failure. */ bool),
    Still(Handle),
    /// A `.cube` file was opened under this id.
    Cube(Result<String>),
    Level(Result<microphone::State>, Option<&'static str>, /** Read again after a failure. */ bool, /** No newer value waits. */ bool),
    Peak(Option<f32>),
}

// ---- cameras ----

pub(crate) struct Camera {
    info: Info, shared: Arc<Shared>, post: Post, consent: String,
    look: Look,
    hardware: Option<camera::State>, problem: String, allowed: bool,
    before: bool, starting: bool,
    /// While the camera is on, or about to be.
    live: Option<Hold>, turn: u32, screen: Arc<Watch>, picture: Option<Handle>,
    /// The test picture is being painted, and the look changed since.
    painting: bool, stale: bool,
    obs: Obs,
}
impl Camera {
    pub(crate) fn new(info: Info, shared: Arc<Shared>, cx: &mut Cx) -> Self {
        let consent = format!("camera-ok:{}", info.key);
        let mut look: Look = serde_json::from_value(cx.services.memory.get(&format!("look:{}", info.key))).unwrap_or_default();
        // An own LUT is gone after a restart.
        look.id = look.id.filter(|id| shared.known(id));
        let obs = Obs::new(Kind::Camera, info.title.clone(), info.name.clone(), info.hardware, shared.clone(), cx);
        let mut me = Self { allowed: cx.services.memory.get(&consent) == "yes", consent, look, hardware: None, problem: String::new(), before: false, starting: false, live: None, turn: 0,
            screen: Arc::new(Watch { wish: Mutex::default(), newest: Mutex::default() }), picture: None, painting: false, stale: false, obs, post: cx.post.clone(), info, shared };
        me.show();
        if me.info.hardware { me.read(); }
        me
    }
    fn on(&self) -> bool { self.live.is_some() && !self.starting }
    /// Brings the preview up to date with the look.
    fn show(&mut self) {
        let wish = Wish { look: self.look.clone(), lut: self.look.id.as_deref().and_then(|id| self.shared.lut(id)), before: self.before };
        *lock(&self.screen.wish) = wish.clone();
        if self.on() { return; }
        self.stale = std::mem::replace(&mut self.painting, true);
        if self.stale { return; }
        let post = self.post.clone();
        std::thread::spawn(move || post.send(Msg::Still(Painter::default().paint(Picture::test(), &wish))));
    }
    fn keep(&self, cx: &Cx) { cx.services.memory.set(&format!("look:{}", self.info.key), json!(self.look)); }
    fn update(&mut self, cx: &Cx) { self.show(); self.keep(cx); }
    fn start(&mut self) {
        self.turn += 1;
        self.starting = true;
        *lock(&self.screen.newest) = None;
        self.live = Some(live::watch(self.shared.system.clone(), self.shared.running.clone(), self.info.key.clone(), self.screen.clone(), self.post.clone(), self.turn));
    }
    fn stop(&mut self) {
        if self.live.take().is_none() { return; }
        self.turn += 1;
        self.starting = false;
        self.show();
    }
    fn news(&mut self, news: News, cx: &mut Cx) {
        match news {
            News::On(Ok(())) => self.starting = false,
            News::On(Err(e)) => { cx.toast(e); self.stop(); }
            News::Picture => if let Some(p) = lock(&self.screen.newest).take() { self.picture = Some(p); },
            News::Deaf(_) => {}
            News::Off => self.stop(),
        }
    }

    // ---- the camera's own settings ----
    fn send(&self, id: &str, done: Option<&'static str>, again: bool, job: impl FnOnce(&dyn System, &str) -> Result<camera::State> + Send + 'static) {
        let (system, key, post) = (self.shared.system.clone(), self.info.key.clone(), self.post.clone());
        self.shared.queue.put(format!("{key} {id}"), move |_| post.send(Msg::Camera(job(&*system, &key), done, again)));
    }
    fn read(&self) { self.send("read", None, false, |s, key| s.camera_read(key)); }
    fn change(&mut self, id: &str, value: Option<i32>, auto: bool) {
        let Some(c) = self.hardware.iter_mut().flat_map(|h| &mut h.controls).find(|c| c.id == id).filter(|_| self.allowed) else { return };
        (c.value, c.auto) = (value.unwrap_or(c.value), auto);
        let (id, value) = (c.id.clone(), c.value);
        self.send(&id.clone(), None, true, move |s, key| s.camera_set(key, &id, value, auto));
    }
    fn take(&mut self, mut got: camera::State) {
        // Leave alone what still waits to be sent.
        for c in &mut got.controls {
            if self.shared.queue.has(&format!("{} {}", self.info.key, c.id)) && let Some(old) = self.hardware.iter().flat_map(|h| &h.controls).find(|o| o.id == c.id) { *c = old.clone(); }
        }
        (self.hardware, self.problem) = (Some(got), String::new());
    }

    // ---- what is on screen ----
    fn preview(&self, compare: bool) -> Vec<Item> {
        let (picture, on) = (self.picture.clone(), self.on());
        let words = if on { "Live, nothing is recorded" } else { "Test picture" };
        let mut buttons = vec![];
        if on { buttons.push(action("stop", "Stop the camera")); } else if self.shared.system.has_preview() { buttons.push(action("start", "Show my camera").primary().disabled(self.starting)); }
        if compare { buttons.push(action("before", "Show before").pressed(self.before)); }
        let mut out = vec![Item::own("preview", move |t, w| controls::preview(t, w, picture.clone(), words))];
        if !buttons.is_empty() { out.push(Item::actions("camera", "", buttons)); }
        if !self.shared.system.has_preview() { out.push(Item::sentence("windows", "Desktopus shows the live picture on Windows and macOS only for now. The test picture shows the look.")); }
        out
    }
    fn look_tab(&self) -> Vec<Item> {
        let id = self.look.id.as_deref().unwrap_or("");
        let card = |id: &str, label: &str, swatch| LookCard { id: id.into(), label: label.into(), swatch, ..Default::default() };
        let mut cards = vec![card("", "No look", strip(|c| c))];
        cards.extend(LOOKS.iter().map(|l| card(l.id, l.name, strip(l.make))));
        cards.extend(lock(&self.shared.own).iter().map(|o| card(&o.id, &o.name, o.swatch.clone())));
        let mut out = self.preview(true);
        out.push(Item::looks("looks", "Look", id, cards).note(LOOKS.iter().find(|l| l.id == id).map_or("", |l| l.note)));
        if !id.is_empty() { out.push(Item::slider("amount", "Strength", self.look.amount, 0.0..=1.0, 0.01).show(percent)); }
        out.extend([
            Item::file("file", "Your own look", &["cube"], "Open a .cube file").note("Any 3D LUT, until Desktopus closes."),
            Item::sentence("where", "Apps see the look through OBS."),
            Item::actions("go", "", vec![action("go", "Send it to OBS")]),
        ]);
        out
    }
    fn color_tab(&self) -> Vec<Item> {
        let mut out = self.preview(true);
        out.extend(COLOR.iter().map(|(id, label, min, max)| {
            let turn = *id == "hue_shift";
            Item::slider(*id, *label, self.look.color.get(*id).copied().unwrap_or(0.0), *min..=*max, if turn { 1.0 } else { 0.01 }).show(if turn { |v| format!("{}°", plain(v)) } else { plus })
        }));
        out.push(Item::slider("sharpness", "Sharpen", self.look.sharpness, 0.0..=0.5, 0.01).show(percent));
        out
    }
    fn camera_tab(&self) -> Vec<Item> {
        // The camera's own settings have no earlier look to compare with.
        let mut out = self.preview(false);
        match &self.hardware {
            None if !self.problem.is_empty() => out.push(Item::actions("problem", "The camera does not answer", vec![action("again", "Try again")]).note(&*self.problem)),
            None => out.push(Item::sentence("reading", "Reading settings…")),
            Some(h) if h.controls.is_empty() => out.push(Item::sentence("none", "This camera has no settings of its own.")),
            Some(h) => for c in &h.controls {
                let off = !self.allowed || !c.can_manual;
                if c.can_auto { out.push(Item::toggle(format!("auto:{}", c.id), format!("Automatic {}", c.name.to_lowercase()), c.auto).disabled(off)); }
                if c.auto { continue; }
                let mut i = Item::slider(format!("own:{}", c.id), &*c.name, c.value.into(), c.min.into()..=c.max.into(), c.step.into()).disabled(off);
                // Only Windows counts exposure in powers of two, and those stay small.
                if c.id == "exposure" && c.min >= -20 && c.max <= 10 { i = i.show(shutter); } else if c.id == "white_balance" { i = i.unit("K"); }
                out.push(if c.id == "zoom" { i.part("lens") } else { i });
            },
        }
        out
    }
    fn wanted(&self) -> (Effects, Option<(String, String)>) {
        let mut effects = Effects::new();
        if self.look.color.values().any(|v| *v != 0.0) { effects.insert("color".into(), COLOR.iter().map(|c| (c.0.into(), self.look.color.get(c.0).copied().unwrap_or(0.0))).collect()); }
        let lut = self.look.id.as_deref().and_then(|id| Some((id.to_string(), self.shared.lut(id)?.text())));
        if lut.is_some() { effects.insert("lut".into(), [("clut_amount".into(), self.look.amount)].into()); }
        if self.look.sharpness != 0.0 { effects.insert("sharpen".into(), [("sharpness".into(), self.look.sharpness)].into()); }
        (effects, lut)
    }
    /// Takes over what OBS already has.
    fn found(&mut self, cx: &mut Cx) {
        let Some(a) = &self.obs.applied else { return };
        let get = |effect: &str, key: &str| a.effects.get(effect).and_then(|e| e.get(key)).copied();
        let id = a.lut.as_deref().and_then(|l| l.split('.').next()).map(String::from);
        let known = id.clone().filter(|id| self.shared.known(id));
        if id.is_some() && known.is_none() { cx.toast("OBS uses a LUT that is no longer open here. Open its .cube file again."); }
        self.look = Look { id: known, amount: get("lut", "clut_amount").unwrap_or(1.0), color: a.effects.get("color").cloned().unwrap_or_default(), sharpness: get("sharpen", "sharpness").unwrap_or(0.0) };
        self.update(cx);
    }
    fn cube(&self, name: String, bytes: Vec<u8>, cx: &mut Cx) {
        if bytes.len() > 16_000_000 { return cx.toast("This file is too large for a LUT"); }
        let shared = self.shared.clone();
        cx.work(move || Msg::Cube((|| {
            let lut = Lut::parse(&String::from_utf8_lossy(&bytes))?;
            let label = if name.to_lowercase().ends_with(".cube") { &name[..name.len() - 5] } else { &name };
            let mut id = String::from("own-");
            for c in label.to_lowercase().chars() { if c.is_ascii_alphanumeric() { id.push(c); } else if !id.ends_with('-') || id == "own-" { id.push('-'); } }
            let swatch = strip(|c| grade(c, &Look::default(), Some(&lut)));
            lock(&shared.luts).insert(id.clone(), Arc::new(lut));
            let mut own = lock(&shared.own);
            match own.iter_mut().find(|o| o.id == id) { Some(o) => (o.name, o.swatch) = (label.into(), swatch), None => own.push(OwnLook { id: id.clone(), name: label.into(), swatch }) }
            Ok(id)
        })()));
    }
}

impl Page for Camera {
    fn tabs(&self) -> Vec<Tab> {
        let recolored = self.look.color.values().any(|v| *v != 0.0) || self.look.sharpness > 0.0;
        let mut out = vec![Tab::new("look", "Look").reset("Reset look", self.look.id.is_none() && self.look.amount == 1.0), Tab::new("color", "Color").reset("Reset color", !recolored)];
        if self.info.hardware { out.push(Tab::new("camera", "Camera").reset("Restore original settings", !self.allowed || !self.hardware.as_ref().is_some_and(|h| h.saved))); }
        out.push(Tab::new("obs", "OBS"));
        out
    }
    fn items(&self, tab: &str) -> Vec<Item> {
        match tab {
            "look" => self.look_tab(),
            "color" => self.color_tab(),
            "camera" => self.camera_tab(),
            _ => self.obs.items("Put this look in OBS", self.on().then(|| Item::actions("camera", "", vec![action("stop", "Stop the camera")]).note("Two programs often cannot use one camera, so stop the preview before OBS opens it."))),
        }
    }
    fn event(&mut self, item: &str, e: Event, cx: &mut Cx) {
        match (item, e) {
            ("camera", Event::Pick(p)) => match &*p {
                "start" if self.live.is_none() => self.start(),
                "stop" => self.stop(),
                "before" => { self.before = !self.before; self.show(); }
                _ => {}
            },
            ("looks", Event::Pick(id)) => { self.look.id = Some(id).filter(|i| !i.is_empty()); self.update(cx); }
            // While a slider moves only the picture follows. The file is written when it is let go.
            (_, Event::Slide(v)) if item == "amount" => { self.look.amount = v; self.show(); }
            (_, Event::Slide(v)) if item == "sharpness" => { self.look.sharpness = v; self.show(); }
            (_, Event::Slide(v)) if COLOR.iter().any(|c| c.0 == item) => { self.look.color.insert(item.into(), v); self.show(); }
            ("file", Event::File(name, bytes)) => self.cube(name, bytes, cx),
            ("go", _) => cx.go_tab("obs"),
            ("problem", _) => { self.problem.clear(); self.read(); }
            (_, Event::Toggle(on)) if item.starts_with("auto:") => self.change(&item[5..], None, on),
            (_, Event::Release(v)) => match item.strip_prefix("own:") { Some(id) => self.change(id, Some(v.round() as i32), false), None => self.keep(cx) },
            (_, e) => {
                let wanted = if item == "apply" { self.wanted() } else { Default::default() };
                if self.obs.event(item, e, || wanted, cx) { self.found(cx); }
            }
        }
    }
    fn receive(&mut self, data: Box<dyn Any + Send>, cx: &mut Cx) {
        let data = match data.downcast::<Turn>() { Ok(t) => { if t.0 == self.turn { self.news(t.1, cx); } return; } Err(d) => d };
        let data = match data.downcast::<Answer>() { Ok(a) => return self.obs.receive(*a, cx), Err(d) => d };
        let Ok(msg) = data.downcast::<Msg>() else { return };
        match *msg {
            Msg::Camera(Ok(got), done, _) => { self.take(got); if let Some(t) = done { cx.toast(t); } }
            Msg::Camera(Err(e), _, true) => { cx.toast(e); self.read(); }
            Msg::Camera(Err(e), ..) => (self.hardware, self.problem) = (None, e),
            Msg::Still(p) => {
                self.painting = false;
                if !self.on() { self.picture = Some(p); }
                if std::mem::take(&mut self.stale) { self.show(); }
            }
            Msg::Cube(Ok(id)) => { self.look.id = Some(id); self.update(cx); }
            Msg::Cube(Err(e)) => cx.toast(e),
            _ => {}
        }
    }
    fn notice(&self, tab: &str) -> Option<Notice> {
        (tab == "camera" && !self.allowed && self.hardware.as_ref().is_some_and(|h| !h.controls.is_empty()))
            .then(|| Notice { text: "Desktopus saves the current settings first, before it changes anything in this camera.".into(), action: Some("Allow changes".into()) })
    }
    fn agree(&mut self, _: &str, cx: &mut Cx) { self.allowed = true; cx.services.memory.set(&self.consent, "yes"); }
    fn reset(&mut self, tab: &str, cx: &mut Cx) {
        match tab {
            "look" => (self.look.id, self.look.amount) = (None, 1.0),
            "color" => { self.look.color.clear(); self.look.sharpness = 0.0; }
            _ => { if self.allowed { self.send("restore", Some("The camera is back to how it was."), true, |s, key| s.camera_restore(key)); } return; }
        }
        self.update(cx);
    }
    fn scene(&self) -> Scene { Scene { on: Some(self.on()), ..Default::default() } }
    fn unsaved(&self) -> bool { self.shared.queue.busy() || self.obs.busy }
    fn leave(&mut self, _: &mut Cx) { self.stop(); }
    fn hidden(&mut self, _: &mut Cx) { self.stop(); }
}

// ---- microphones ----

pub(crate) struct Microphone {
    info: Info, shared: Arc<Shared>, post: Post,
    level: Option<microphone::State>, problem: String,
    effects: Effects,
    starting: bool, listening: bool,
    live: Option<Hold>, turn: u32, heard: Arc<Heard>,
    /// What the meter shows, and whether the system is being asked for more.
    peak: f32, asking: bool,
    obs: Obs,
}
impl Microphone {
    pub(crate) fn new(info: Info, shared: Arc<Shared>, cx: &mut Cx) -> Self {
        let saved = cx.services.memory.get(&format!("effects:{}", info.key));
        let obs = Obs::new(Kind::Microphone, info.title.clone(), info.name.clone(), info.hardware, shared.clone(), cx);
        let me = Self { level: None, problem: String::new(), effects: serde_json::from_value(saved).unwrap_or_else(|_| PRESETS[1].effects()), starting: false, listening: false, live: None, turn: 0, heard: Arc::default(), peak: 0.0, asking: false, obs, post: cx.post.clone(), info, shared };
        if me.info.hardware { me.read(); }
        me
    }
    fn on(&self) -> bool { self.live.is_some() && !self.starting }
    fn stop(&mut self) {
        if self.live.take().is_none() { return; }
        self.turn += 1;
        (self.starting, self.listening, self.peak) = (false, false, 0.0);
    }
    fn send(&self, id: &str, done: Option<&'static str>, again: bool, job: impl FnOnce(&dyn System, &str) -> Result<microphone::State> + Send + 'static) {
        let (system, key, post) = (self.shared.system.clone(), self.info.key.clone(), self.post.clone());
        self.shared.queue.put(format!("{key} {id}"), move |newest| { let got = job(&*system, &key); post.send(Msg::Level(got, done, again, newest())); });
    }
    pub(crate) fn read(&self) { if !self.info.hardware { return; } self.send("read", None, false, |s, key| s.microphone_read(key)); }
    fn change(&mut self, change: impl FnOnce(&mut microphone::Level)) {
        let Some(l) = &mut self.level else { return };
        change(&mut l.level);
        let level = l.level;
        self.send("level", None, true, move |s, key| s.microphone_set(key, level));
    }
    fn level_items(&self) -> Vec<Item> {
        self.level.iter().flat_map(|l| [Item::slider("level", "Input level", l.level.percent.into(), 0.0..=100.0, 1.0).unit("%").part("knob"), Item::toggle("mute", "Mute in every app", l.level.muted).part("led")]).collect()
    }
    /// The meter moves without turning the microphone on.
    fn passive(&self) -> bool { self.info.hardware && self.shared.system.has_peak() }
    fn set(&mut self, effects: Effects, cx: &Cx) { self.effects = effects; self.keep(cx); }
    fn keep(&self, cx: &Cx) { cx.services.memory.set(&format!("effects:{}", self.info.key), json!(self.effects)); }
    fn slide(&mut self, effect: &str, id: &str, v: f64) {
        let Some(now) = self.effects.get_mut(effect) else { return };
        now.insert(id.into(), v);
        // The gate must close below the point where it opens.
        if effect == "gate" && now["close_threshold"] > now["open_threshold"] { let other = now[if id == "close_threshold" { "open_threshold" } else { "close_threshold" }]; now.insert(id.into(), other); }
    }
    fn input_tab(&self) -> Vec<Item> {
        let (on, peak) = (self.on(), self.peak);
        let mut out = vec![
            Item::own("meter", move |t, _| controls::meter(t, "Level now", peak, on)).note(if on { "Live, nothing is recorded." } else if self.passive() { "Moves when an app uses the microphone." } else { "The microphone is off." }),
            Item::actions("test", "", vec![if on { action("stop", "Stop the microphone") } else { action("start", "Test my microphone").primary().disabled(self.starting) }]),
        ];
        if on { out.push(Item::toggle("listen", "Hear myself", self.listening).note("Without the effects. Put on headphones first, or the speakers will howl.")); }
        out.extend(self.level_items());
        if !self.problem.is_empty() { out.push(Item::actions("problem", "The microphone does not answer", vec![action("again", "Try again")]).note(&*self.problem)); }
        if !self.info.hardware { out.push(Item::sentence("elsewhere", "Change the level in the system's sound settings.")); }
        out
    }
    fn effects_tab(&self) -> Vec<Item> {
        let mut out = vec![Item::segmented("presets", "", effects::preset_of(&self.effects).unwrap_or(""), choices(PRESETS.iter().map(|p| (p.id, p.name))))];
        out.extend(EFFECTS.iter().map(|e| {
            let values = self.effects.get(e.id);
            let items = values.into_iter().flat_map(|v| e.sliders.iter().map(move |(id, label, min, max, step, unit, usual)| {
                Item::slider(format!("{}.{id}", e.id), *label, v.get(*id).copied().unwrap_or(*usual), *min..=*max, *step).show(move |v| format!("{} {unit}", plain(v)).replace(" :", ":"))
            })).collect();
            Item::new(e.id, e.name, kit::Kind::Switch { on: values.is_some(), items }).note(e.note)
        }));
        out.push(Item::sentence("where", "OBS applies these, in its recordings and streams. Other apps still get the plain microphone."));
        out.push(Item::actions("go", "", vec![action("go", "Send them to OBS")]));
        out
    }
}
impl Page for Microphone {
    fn tabs(&self) -> Vec<Tab> {
        let input = Tab::new("input", "Input");
        vec![if self.info.hardware { input.reset("Restore original level", !self.level.as_ref().is_some_and(|l| l.saved)) } else { input }, Tab::new("effects", "Effects"), Tab::new("obs", "OBS")]
    }
    fn items(&self, tab: &str) -> Vec<Item> { match tab { "input" => self.input_tab(), "effects" => self.effects_tab(), _ => self.obs.items("Put these effects in OBS", None) } }
    /// The presets work through OBS, so in the tray there is only what works everywhere.
    fn quick(&self) -> Vec<Item> { self.level_items().into_iter().filter(|i| i.id == "mute").map(|i| Item { part: None, ..i }).collect() }
    fn event(&mut self, item: &str, e: Event, cx: &mut Cx) {
        match (item, e) {
            ("meter", _) => {
                if self.on() { self.peak = self.heard.peak(); } else if self.passive() && !std::mem::replace(&mut self.asking, true) {
                    let (system, key) = (self.shared.system.clone(), self.info.key.clone());
                    cx.work(move || Msg::Peak(system.microphone_peak(&key).ok()));
                }
            }
            ("test", Event::Pick(p)) => if p == "stop" { self.stop(); } else if self.live.is_none() {
                self.turn += 1;
                self.starting = true;
                self.heard = Arc::default();
                self.live = Some(live::hear(self.shared.system.clone(), self.shared.running.clone(), self.info.key.clone(), self.heard.clone(), self.post.clone(), self.turn));
            },
            ("listen", Event::Toggle(on)) => { self.listening = on; self.heard.listen.store(on, SeqCst); }
            ("level", Event::Release(v)) => self.change(|l| l.percent = v.round() as u8),
            ("mute", Event::Toggle(on)) => self.change(|l| l.muted = on),
            ("problem", _) => { self.problem.clear(); self.read(); }
            ("presets", Event::Pick(id)) => if let Some(p) = PRESETS.iter().find(|p| p.id == id) { self.set(p.effects(), cx); },
            ("go", _) => cx.go_tab("obs"),
            (_, Event::Toggle(on)) if EFFECTS.iter().any(|e| e.id == item) => {
                if on { self.effects.insert(item.into(), effects::usual(item, &[])); } else { self.effects.remove(item); }
                self.keep(cx);
            }
            (_, Event::Slide(v)) => if let Some((effect, id)) = item.split_once('.') { self.slide(effect, id, v); },
            (_, Event::Release(_)) => self.keep(cx),
            (_, e) => {
                let effects = self.effects.clone();
                if self.obs.event(item, e, || (effects, None), cx) && let Some(a) = &self.obs.applied {
                    let found = a.effects.iter().map(|(id, v)| { let v: Vec<_> = v.iter().map(|(k, v)| (&**k, *v)).collect(); (id.clone(), effects::usual(id, &v)) }).collect();
                    self.set(found, cx);
                }
            }
        }
    }
    fn receive(&mut self, data: Box<dyn Any + Send>, cx: &mut Cx) {
        let data = match data.downcast::<Turn>() {
            Ok(t) => {
                if t.0 == self.turn { match t.1 {
                    News::On(Ok(())) => self.starting = false,
                    News::On(Err(e)) => { cx.toast(e); self.stop(); }
                    News::Deaf(e) => { cx.toast(e); self.listening = false; }
                    News::Off => self.stop(),
                    News::Picture => {}
                } }
                return;
            }
            Err(d) => d,
        };
        let data = match data.downcast::<Answer>() { Ok(a) => return self.obs.receive(*a, cx), Err(d) => d };
        let Ok(msg) = data.downcast::<Msg>() else { return };
        match *msg {
            Msg::Level(Ok(got), done, _, newest) => {
                // An answer to an older question is not what the user sees any more.
                if newest && !self.shared.queue.has(&format!("{} level", self.info.key)) { (self.level, self.problem) = (Some(got), String::new()); }
                if let Some(t) = done { cx.toast(t); }
            }
            Msg::Level(Err(e), _, true, _) => { cx.toast(e); self.read(); }
            Msg::Level(Err(e), ..) => (self.level, self.problem) = (None, e),
            Msg::Peak(p) => { self.asking = false; if let Some(p) = p && !self.on() { self.peak = p; } }
            _ => {}
        }
    }
    fn reset(&mut self, _: &str, _: &mut Cx) { self.send("restore", Some("The level is back to how it was."), true, |s, key| s.microphone_restore(key)); }
    fn scene(&self) -> Scene { Scene { on: Some(!self.level.as_ref().is_some_and(|l| l.level.muted)), level: self.level.as_ref().map(|l| l.level.percent.into()), ..Default::default() } }
    fn unsaved(&self) -> bool { self.shared.queue.busy() || self.obs.busy }
    fn leave(&mut self, _: &mut Cx) { self.stop(); }
    fn hidden(&mut self, _: &mut Cx) { self.stop(); }
}
