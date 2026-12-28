//! What is built into a MacBook and useful to set in every app: its microphone. It is the page of any microphone, without what only OBS hears.
//! The built-in camera has nothing here: macOS lets nobody change it, and a look would only reach OBS.
use crate::studio::{Info, Microphone, Shared};
use kit::{Cx, Device, Event, Item, Page, Scene, Tab};
use std::any::Any;
use std::sync::Arc;

pub struct Laptop(Microphone);
impl Laptop {
    /// None without a microphone.
    pub fn new(d: &Device, shared: Arc<Shared>, cx: &mut Cx) -> Option<Self> {
        let m = &d.data["microphone"];
        let name = m["name"].as_str()?;
        Some(Self(Microphone::new(Info { key: m["key"].as_str()?.into(), title: name.into(), name: name.into(), hardware: m["hardware"] == true }, shared, cx)))
    }
}
impl Page for Laptop {
    fn tabs(&self) -> Vec<Tab> { self.0.tabs().into_iter().take(1).map(|t| Tab { label: "Microphone".into(), ..t }).collect() }
    /// The part of the model has another name than on a microphone.
    fn items(&self, _: &str) -> Vec<Item> { self.0.items("input").into_iter().map(|i| Item { part: i.part.filter(|p| p == "knob").map(|_| "mics".into()), ..i }).collect() }
    fn event(&mut self, item: &str, e: Event, cx: &mut Cx) { self.0.event(item, e, cx); }
    fn receive(&mut self, data: Box<dyn Any + Send>, cx: &mut Cx) { self.0.receive(data, cx); }
    fn quick(&self) -> Vec<Item> { self.0.quick() }
    fn reset(&mut self, tab: &str, cx: &mut Cx) { self.0.reset(tab, cx); }
    fn scene(&self) -> Scene { Scene::default() }
    fn unsaved(&self) -> bool { self.0.unsaved() }
    fn leave(&mut self, cx: &mut Cx) { self.0.leave(cx); }
    /// The system's settings may have changed something.
    fn focus(&mut self, _: &mut Cx) { self.0.read(); }
    fn hidden(&mut self, cx: &mut Cx) { self.0.hidden(cx); }
}
