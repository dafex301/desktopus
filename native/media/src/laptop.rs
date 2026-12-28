//! What is built into a MacBook, on one page: the light under its keys, its camera and its microphone.
//! The camera and the microphone are the same pages as for one on a cable, each behind a tab.
use crate::studio::{Camera, Info, Microphone, Shared};
use desktopus_core::studio::keyboard::{Change, State};
use kit::item::choices;
use kit::page::Mail;
use kit::{Cx, Device, Event, Item, Kind, Notice, Page, Post, Result, Scene, Tab};
use serde_json::Value;
use std::any::Any;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq)]
enum Part { Camera, Microphone }
/// Mail for one of the pages inside.
struct Inner(Part, Mail);
enum Msg { Light(Result<State>, /** Said when it worked. */ Option<&'static str>, /** Read again after a failure. */ bool), /** macOS had time to choose its own brightness. */ Again }

const CAMERA: &str = "camera:";
const MICROPHONE: &str = "microphone:";
const CONSENT: &str = "light-ok";
/// Seconds without a key until the light goes out.
const RESTS: [(u32, &str); 6] = [(5, "5 seconds"), (10, "10 seconds"), (30, "30 seconds"), (60, "1 minute"), (300, "5 minutes"), (0, "Never")];
const STEPS: [(&str, &str, u8); 4] = [("0", "Off", 0), ("25", "Low", 25), ("55", "Medium", 55), ("100", "Bright", 100)];

pub struct Laptop {
    shared: Arc<Shared>, post: Post,
    camera: Option<Camera>, microphone: Option<Microphone>,
    has_light: bool, light: Option<State>, problem: String, allowed: bool,
}

/// Runs something of a page inside, with a post of its own.
fn inside<T>(part: Part, cx: &mut Cx, job: impl FnOnce(&mut Cx) -> T) -> T {
    let mut own = Cx::new(cx.services, cx.post.inside(move |m| Box::new(Inner(part, m))), cx.quick);
    let out = job(&mut own);
    cx.asks.append(&mut own.asks);
    out
}
/// Two pages use the same names for their rows, so each gets its own in front. Parts of the model have other names here too.
fn named(items: Vec<Item>, front: &str) -> Vec<Item> {
    items.into_iter().map(|i| Item {
        id: format!("{front}{}", i.id), part: i.part.filter(|p| p == "knob").map(|_| "mics".into()),
        kind: match i.kind { Kind::Select { value, options, items } => Kind::Select { value, options, items: named(items, front) }, Kind::Switch { on, items } => Kind::Switch { on, items: named(items, front) }, Kind::Fold { open, items } => Kind::Fold { open, items: named(items, front) }, k => k },
        ..i
    }).collect()
}
fn without(items: Vec<Item>, ids: &[&str]) -> Vec<Item> { items.into_iter().filter(|i| !ids.contains(&&*i.id)).collect() }

impl Laptop {
    pub fn new(d: &Device, shared: Arc<Shared>, cx: &mut Cx) -> Self {
        let info = |v: &Value| Some(Info { key: v["key"].as_str()?.into(), title: v["name"].as_str()?.into(), name: v["name"].as_str()?.into(), hardware: v["hardware"] == true });
        // The tray has nothing to show for a camera.
        let camera = info(&d.data["camera"]).filter(|_| !cx.quick).map(|i| inside(Part::Camera, cx, |cx| Camera::new(i, shared.clone(), cx)));
        let microphone = info(&d.data["microphone"]).map(|i| inside(Part::Microphone, cx, |cx| Microphone::new(i, shared.clone(), cx)));
        let me = Self { has_light: d.data["light"] == true, light: None, problem: String::new(), allowed: cx.services.memory.get(CONSENT) == "yes", camera, microphone, post: cx.post.clone(), shared };
        me.read();
        me
    }
    fn send(&self, id: &str, done: Option<&'static str>, again: bool, job: impl FnOnce(&dyn crate::live::System) -> Result<State> + Send + 'static) {
        let (system, post) = (self.shared.system.clone(), self.post.clone());
        self.shared.queue.put(format!("light {id}"), move |_| post.send(Msg::Light(job(&*system), done, again)));
    }
    fn read(&self) { if self.has_light { self.send("read", None, false, |s| s.light_read()); } }
    fn change(&mut self, change: Change) {
        let Some(l) = self.light.as_mut().filter(|_| self.allowed) else { return };
        let id = match change { Change::Percent(p) => { l.glow.percent = p; "percent" } Change::Auto(on) => { l.glow.auto = on; "auto" } Change::Rest(s) => { l.glow.rest = s; "rest" } };
        self.send(id, None, true, move |s| s.light_set(change));
    }
    fn keyboard_tab(&self) -> Vec<Item> {
        let Some(l) = &self.light else {
            return vec![if self.problem.is_empty() { Item::sentence("reading", "Reading settings…") } else { Item::actions("problem", "The keyboard light does not answer", vec![kit::item::action("again", "Try again")]).note(&*self.problem) }];
        };
        let (g, off) = (l.glow, !self.allowed);
        let mut rests: Vec<(String, String)> = RESTS.iter().map(|(s, n)| (s.to_string(), n.to_string())).collect();
        if RESTS.iter().all(|r| r.0 != g.rest) { rests.insert(0, (g.rest.to_string(), format!("{} seconds", g.rest))); }
        vec![
            Item::slider("light", "Keyboard light", g.percent.into(), 0.0..=100.0, 1.0).unit("%").disabled(off).part("keys").note(if l.bright_room { "The room is bright, so macOS keeps the light off for now." } else { "" }),
            Item::toggle("auto", "Adjust it to the room", g.auto).disabled(off).note(if g.auto { "macOS then moves the brightness by itself." } else { "" }),
            Item::select("rest", "Turn it off after", g.rest.to_string(), choices(rests)).disabled(off).note("When no key is pressed."),
        ]
    }
}

impl Page for Laptop {
    fn tabs(&self) -> Vec<Tab> {
        let mut out = vec![];
        if self.has_light { out.push(Tab::new("keyboard", "Keyboard").reset("Restore original light", !self.allowed || !self.light.is_some_and(|l| l.saved))); }
        if let Some(c) = &self.camera { let still = c.tabs().iter().all(|t| t.reset.as_ref().is_none_or(|r| r.disabled)); out.push(Tab::new("camera", "Camera").reset("Reset look and color", still)); }
        if let Some(m) = &self.microphone { out.push(Tab { id: "microphone", label: "Microphone".into(), camera: None, reset: m.tabs().remove(0).reset }); }
        out
    }
    fn items(&self, tab: &str) -> Vec<Item> {
        match tab {
            "keyboard" => self.keyboard_tab(),
            "camera" => {
                let Some(c) = &self.camera else { return vec![] };
                let mut out = without(c.items("look"), &["where", "go"]);
                out.push(Item::fold("color", "Color", without(c.items("color"), &["preview", "camera", "windows"])));
                out.push(Item::fold("obs", "Use it in other apps, through OBS", without(c.items("obs"), &["camera"])));
                let mut out = named(out, CAMERA);
                for i in &mut out { if i.id == "camera:camera" { i.part = Some("camera".into()); } }
                out.push(Item::sentence("macos", "macOS sets exposure, focus and white balance by itself. Center Stage, Portrait and Studio Light belong to each app: while it uses the camera, open the video menu in the menu bar."));
                out
            }
            _ => {
                let Some(m) = &self.microphone else { return vec![] };
                let mut out = m.items("input");
                out.push(Item::fold("effects", "Effects for OBS", without(m.items("effects"), &["where", "go"])));
                out.push(Item::fold("obs", "Send the effects to OBS", m.items("obs")));
                named(out, MICROPHONE)
            }
        }
    }
    fn event(&mut self, item: &str, e: Event, cx: &mut Cx) {
        if let Some((c, i)) = self.camera.as_mut().zip(item.strip_prefix(CAMERA)) { return inside(Part::Camera, cx, |cx| c.event(i, e, cx)); }
        if let Some((m, i)) = self.microphone.as_mut().zip(item.strip_prefix(MICROPHONE)) { return inside(Part::Microphone, cx, |cx| m.event(i, e, cx)); }
        match (item, e) {
            ("light", Event::Slide(v) | Event::Release(v)) => self.change(Change::Percent(v.round().clamp(0.0, 100.0) as u8)),
            ("steps", Event::Pick(p)) => if let Ok(p) = p.parse() { self.change(Change::Percent(p)); },
            ("auto", Event::Toggle(on)) => { self.change(Change::Auto(on)); cx.after(Duration::from_millis(1500), Msg::Again); }
            ("rest", Event::Pick(s)) => if let Ok(s) = s.parse() { self.change(Change::Rest(s)); },
            ("problem", _) => { self.problem.clear(); self.read(); }
            _ => {}
        }
    }
    fn receive(&mut self, data: Box<dyn Any + Send>, cx: &mut Cx) {
        let data = match data.downcast::<Inner>() {
            Ok(i) => return match (i.0, &mut self.camera, &mut self.microphone) {
                (Part::Camera, Some(c), _) => inside(Part::Camera, cx, |cx| c.receive(i.1, cx)),
                (Part::Microphone, _, Some(m)) => inside(Part::Microphone, cx, |cx| m.receive(i.1, cx)),
                _ => {}
            },
            Err(d) => d,
        };
        let Ok(msg) = data.downcast::<Msg>() else { return };
        match *msg {
            Msg::Light(Ok(mut got), done, _) => {
                // Leave alone what still waits to be sent.
                if let Some(old) = &self.light {
                    let waits = |id: &str| self.shared.queue.has(&format!("light {id}"));
                    if waits("percent") { got.glow.percent = old.glow.percent; }
                    if waits("auto") { got.glow.auto = old.glow.auto; }
                    if waits("rest") { got.glow.rest = old.glow.rest; }
                }
                (self.light, self.problem) = (Some(got), String::new());
                if let Some(t) = done { cx.toast(t); }
            }
            Msg::Light(Err(e), _, true) => { cx.toast(e); self.read(); }
            Msg::Light(Err(e), ..) => (self.light, self.problem) = (None, e),
            Msg::Again => self.read(),
        }
    }
    fn quick(&self) -> Vec<Item> {
        let mut out = vec![];
        if let Some(l) = self.light.as_ref().filter(|_| self.allowed) {
            let now = STEPS.iter().find(|s| s.2.abs_diff(l.glow.percent) <= 3).map_or("", |s| s.0);
            out.push(Item::segmented("steps", "Keyboard light", now, choices(STEPS.iter().map(|s| (s.0, s.1)))));
        }
        if let Some(m) = &self.microphone { out.extend(named(m.quick(), MICROPHONE)); }
        out
    }
    fn notice(&self, tab: &str) -> Option<Notice> {
        (tab == "keyboard" && !self.allowed && self.light.is_some()).then(|| Notice {
            text: "Apple has no official way for apps to change this light, so an update of macOS can break it. Your current settings are saved first.".into(),
            action: Some("Allow changes".into()),
        })
    }
    fn agree(&mut self, _: &str, cx: &mut Cx) { self.allowed = true; cx.services.memory.set(CONSENT, "yes"); }
    fn reset(&mut self, tab: &str, cx: &mut Cx) {
        match tab {
            "keyboard" => if self.allowed { self.send("restore", Some("The keyboard light is back to how it was."), true, |s| s.light_restore()); },
            "camera" => if let Some(c) = &mut self.camera { inside(Part::Camera, cx, |cx| { c.reset("look", cx); c.reset("color", cx); }); },
            _ => if let Some(m) = &mut self.microphone { inside(Part::Microphone, cx, |cx| m.reset("input", cx)); },
        }
    }
    fn scene(&self) -> Scene { Scene { on: Some(self.camera.as_ref().is_some_and(|c| c.scene().on == Some(true))), level: self.light.map(|l| if l.bright_room { 0.0 } else { l.glow.percent.into() }), ..Default::default() } }
    fn unsaved(&self) -> bool { self.shared.queue.busy() || self.camera.as_ref().is_some_and(|c| c.unsaved()) || self.microphone.as_ref().is_some_and(|m| m.unsaved()) }
    fn leave(&mut self, cx: &mut Cx) { self.hidden(cx); }
    /// Control Center or the system's settings may have changed something.
    fn focus(&mut self, _: &mut Cx) { self.read(); if let Some(m) = &self.microphone { m.read(); } }
    fn hidden(&mut self, cx: &mut Cx) {
        if let Some(c) = &mut self.camera { c.hidden(cx); }
        if let Some(m) = &mut self.microphone { m.hidden(cx); }
    }
}
