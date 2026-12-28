//! What is built into a MacBook, on one page: its camera and its microphone. They are the same pages as for one on a cable.
use crate::studio::{Camera, Info, Microphone, Shared};
use kit::page::Mail;
use kit::{Cx, Device, Event, Item, Kind, Page, Scene, Tab};
use serde_json::Value;
use std::any::Any;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
enum Part { Camera, Microphone }
/// Mail for one of the pages inside.
struct Inner(Part, Mail);

const CAMERA: &str = "camera:";
const MICROPHONE: &str = "microphone:";
/// Its tab. The others are those of the camera.
const SOUND: &str = "microphone";

pub struct Laptop { camera: Option<Camera>, microphone: Option<Microphone> }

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

impl Laptop {
    pub fn new(d: &Device, shared: Arc<Shared>, cx: &mut Cx) -> Self {
        let info = |v: &Value| Some(Info { key: v["key"].as_str()?.into(), title: v["name"].as_str()?.into(), name: v["name"].as_str()?.into(), hardware: v["hardware"] == true });
        // The tray has nothing to show for a camera.
        let camera = info(&d.data["camera"]).filter(|_| !cx.quick).map(|i| inside(Part::Camera, cx, |cx| Camera::new(i, shared.clone(), cx)));
        let microphone = info(&d.data["microphone"]).map(|i| inside(Part::Microphone, cx, |cx| Microphone::new(i, shared, cx)));
        Self { camera, microphone }
    }
}

impl Page for Laptop {
    fn tabs(&self) -> Vec<Tab> {
        let mut out = self.camera.as_ref().map_or(vec![], |c| c.tabs());
        for t in &mut out { if t.id == "obs" { t.label = "Use in apps".into(); } }
        if let Some(m) = &self.microphone { out.push(Tab { id: SOUND, label: "Microphone".into(), camera: None, reset: m.tabs().remove(0).reset }); }
        out
    }
    fn items(&self, tab: &str) -> Vec<Item> {
        if tab == SOUND {
            let Some(m) = &self.microphone else { return vec![] };
            let mut out = m.items("input");
            out.push(Item::fold("effects", "Effects for OBS", m.items("effects").into_iter().filter(|i| i.id != "where" && i.id != "go").collect()));
            out.push(Item::fold("obs", "Send the effects to OBS", m.items("obs")));
            return named(out, MICROPHONE);
        }
        let Some(c) = &self.camera else { return vec![] };
        let mut out = named(c.items(tab), CAMERA);
        if tab == "obs" { out.insert(0, Item::sentence("way", "Zoom, Meet, Discord and others get this picture through OBS Studio, a free app. Connect it here, put the look in OBS, then choose OBS Virtual Camera as the camera in those apps.")); }
        if tab == "look" { out.push(Item::sentence("macos", "macOS sets exposure, focus and white balance by itself. Center Stage, Portrait and Studio Light belong to each app: while it uses the camera, open the video menu in the menu bar.")); }
        out
    }
    fn event(&mut self, item: &str, e: Event, cx: &mut Cx) {
        if let Some((c, i)) = self.camera.as_mut().zip(item.strip_prefix(CAMERA)) { inside(Part::Camera, cx, |cx| c.event(i, e, cx)); }
        else if let Some((m, i)) = self.microphone.as_mut().zip(item.strip_prefix(MICROPHONE)) { inside(Part::Microphone, cx, |cx| m.event(i, e, cx)); }
    }
    fn receive(&mut self, data: Box<dyn Any + Send>, cx: &mut Cx) {
        let Ok(i) = data.downcast::<Inner>() else { return };
        match (i.0, &mut self.camera, &mut self.microphone) {
            (Part::Camera, Some(c), _) => inside(Part::Camera, cx, |cx| c.receive(i.1, cx)),
            (Part::Microphone, _, Some(m)) => inside(Part::Microphone, cx, |cx| m.receive(i.1, cx)),
            _ => {}
        }
    }
    fn quick(&self) -> Vec<Item> { self.microphone.as_ref().map_or(vec![], |m| named(m.quick(), MICROPHONE)) }
    fn reset(&mut self, tab: &str, cx: &mut Cx) {
        if tab == SOUND { if let Some(m) = &mut self.microphone { inside(Part::Microphone, cx, |cx| m.reset("input", cx)); } }
        else if let Some(c) = &mut self.camera { inside(Part::Camera, cx, |cx| c.reset(tab, cx)); }
    }
    fn scene(&self) -> Scene { Scene { on: Some(self.camera.as_ref().is_some_and(|c| c.scene().on == Some(true))), ..Default::default() } }
    fn unsaved(&self) -> bool { self.camera.as_ref().is_some_and(|c| c.unsaved()) || self.microphone.as_ref().is_some_and(|m| m.unsaved()) }
    fn leave(&mut self, cx: &mut Cx) { self.hidden(cx); }
    /// The system's settings may have changed something.
    fn focus(&mut self, _: &mut Cx) { if let Some(m) = &self.microphone { m.read(); } }
    fn hidden(&mut self, cx: &mut Cx) {
        if let Some(c) = &mut self.camera { c.hidden(cx); }
        if let Some(m) = &mut self.microphone { m.hidden(cx); }
    }
}
