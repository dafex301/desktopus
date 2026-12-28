//! A made-up computer: outputs, a camera, a microphone and OBS. Nothing here touches a real one.
#![allow(dead_code)]
use desktopus_core::engine::Engine;
use desktopus_core::hid::{Bus, Channel, Interface};
use desktopus_core::sound::{self, Attached, Output, Sound};
use desktopus_core::store::Store;
use desktopus_core::studio::camera::{self, Control};
use desktopus_core::studio::microphone::{self, Level};
use desktopus_core::studio::obs::{Applied, Effects, Status};
use desktopus_core::studio::keyboard::{Change, Glow, State};
use desktopus_core::studio::{Device, Kind, Mac};
use kit::item::Item;
use kit::page::Page;
use kit::preview::Desk;
use kit::store::Memory;
use kit::{Kind as K, Result, Services};
use pages_media::live::{Ear, Pictures, System};
use pages_media::looks::Picture;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct NoBus;
impl Bus for NoBus {
    fn list(&self) -> Result<Vec<Interface>> { Ok(vec![]) }
    fn open(&self, _: &Interface) -> Result<Box<dyn Channel>> { Err("nothing here".into()) }
}
pub fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("pages-media-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}
pub fn desk(name: &str) -> Desk { Desk::new(Services::new(Engine::new(Box::new(NoBus), Store::new(folder(name))), Memory::empty())) }

/// Finds an item, also a nested one.
pub fn find(items: &[Item], id: &str) -> Option<Item> {
    items.iter().find_map(|i| if i.id == id { Some(i.clone()) } else { match &i.kind { K::Select { items, .. } | K::Fold { items, .. } | K::Switch { items, .. } => find(items, id), _ => None } })
}
pub fn item(page: &dyn Page, tab: &str, id: &str) -> Option<Item> { find(&page.items(tab), id) }
pub fn value(page: &dyn Page, tab: &str, id: &str) -> f64 { let Some(K::Slider { value, .. }) = item(page, tab, id).map(|i| i.kind) else { panic!("{id} is no slider") }; value }
pub fn labels(page: &dyn Page, tab: &str, id: &str) -> Vec<String> { let Some(K::Actions(a)) = item(page, tab, id).map(|i| i.kind) else { return vec![] }; a.into_iter().map(|a| a.label).collect() }

// ---- outputs ----

pub const SPEAKERS: &str = "{0.0.0.00000000}.{11111111-2222-3333-4444-555555555555}";
pub struct Outputs { pub apo: Option<PathBuf>, pub volumes: Arc<Mutex<Vec<f32>>>, pub fails: bool }
impl sound::System for Outputs {
    fn config_folder(&self) -> Option<PathBuf> { self.apo.clone() }
    fn outputs(&self) -> Result<Vec<Output>> {
        let make = |id: &str, name: &str, default| Output { id: id.into(), name: name.into(), default, attached: Attached::Yes, volume: Some(62.0), muted: false };
        Ok(vec![make(SPEAKERS, "Speakers (Example USB Audio)", true), make("{0.0.0.00000000}.{aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee}", "Headphones (Example Headset)", false)])
    }
    fn set_volume(&self, _: &str, v: f32) -> Result<()> { if self.fails { return Err("Windows audio: no".into()); } self.volumes.lock().unwrap().push(v); Ok(()) }
    fn set_muted(&self, _: &str, _: bool) -> Result<()> { Ok(()) }
}
/// Equalizer APO's folder with this config.txt, and the equalizer that works on it.
pub fn sound(name: &str, config: &str) -> (PathBuf, Sound) {
    let root = folder(name);
    let apo = root.join("apo");
    std::fs::create_dir_all(&apo).unwrap();
    std::fs::write(apo.join("config.txt"), config).unwrap();
    std::fs::write(apo.join("Mine.peace"), "[General]\r\nPreAmp=-2\r\n[Frequencies]\r\nFrequency1=100\r\n[Qualities]\r\nQuality1=1\r\n[Gains]\r\nGain1=2\r\n").unwrap();
    (apo.clone(), Sound::new(Some(Box::new(Outputs { apo: Some(apo), volumes: Arc::default(), fails: false })), &root.join("home")))
}

// ---- cameras, microphones and OBS ----

#[derive(Default)]
pub struct Computer {
    pub calls: Mutex<Vec<String>>,
    pub controls: Mutex<Vec<Control>>,
    pub level: Mutex<Option<Level>>,
    pub obs: Mutex<Option<BTreeMap<String, Effects>>>,
    pub camera_on: Arc<AtomicBool>,
    pub microphone_on: Arc<AtomicBool>,
    pub listening: Arc<AtomicBool>,
    pub pictures: Arc<AtomicUsize>,
    /// Pulls the plug.
    pub unplugged: Arc<AtomicBool>,
    pub busy: AtomicBool,
    /// Set: the computer is a MacBook with this light under its keys.
    pub light: Mutex<Option<Glow>>,
}
pub fn computer() -> Arc<Computer> {
    let c = |id: &str, name: &str, min, max, step, value, auto: Option<bool>| Control { id: id.into(), name: name.into(), min, max, step, default: value, value, auto: auto == Some(true), can_auto: auto.is_some(), can_manual: true };
    let controls = vec![c("exposure", "Exposure", -13, -2, 1, -5, Some(false)), c("gain", "Gain", 1, 64, 1, 64, None), c("white_balance", "White balance", 2000, 10000, 100, 5000, Some(true)), c("brightness", "Brightness", 0, 100, 1, 50, None), c("zoom", "Zoom", 0, 100, 1, 0, None)];
    Arc::new(Computer { controls: Mutex::new(controls), level: Mutex::new(Some(Level { percent: 70, muted: false })), ..Default::default() })
}
impl Computer {
    fn call(&self, s: impl Into<String>) { self.calls.lock().unwrap().push(s.into()); }
    pub fn said(&self) -> Vec<String> { self.calls.lock().unwrap().clone() }
    fn camera(&self) -> Result<camera::State> { Ok(camera::State { controls: self.controls.lock().unwrap().clone(), saved: self.said().iter().any(|c| c.starts_with("camera_set")) }) }
    fn microphone(&self) -> Result<microphone::State> { let level = self.level.lock().unwrap().ok_or("It is gone")?; Ok(microphone::State { level, saved: self.said().iter().any(|c| c.starts_with("microphone_set")) }) }
    fn status(&self) -> Status { Status { version: "31.0.0 (sample)".into(), cameras: vec!["Webcam".into(), "Capture card".into()], microphones: vec!["Mic/Aux".into()], virtual_camera: Some(false) } }
}
struct On(Arc<AtomicBool>, Arc<AtomicUsize>, Arc<AtomicBool>);
impl Drop for On { fn drop(&mut self) { self.0.store(false, SeqCst); } }
impl Pictures for On {
    fn next(&mut self) -> Result<Option<Picture>> {
        std::thread::sleep(Duration::from_millis(10));
        if self.2.load(SeqCst) { return Err("The camera is no longer connected".into()); }
        self.1.fetch_add(1, SeqCst);
        Ok(Some(Picture(Picture::test().0.clone())))
    }
}
struct Hears(On, Arc<AtomicBool>);
impl Ear for Hears {
    fn peak(&self) -> f32 { 0.25 }
    fn listen(&mut self, on: bool) -> Result<()> { self.1.store(on, SeqCst); Ok(()) }
    fn gone(&self) -> bool { self.0.2.load(SeqCst) }
}
impl System for Computer {
    fn devices(&self) -> Result<Vec<Device>> {
        self.call("devices");
        let make = |key: &str, name: &str, kind, hardware| Device { key: key.into(), name: name.into(), kind, hardware, built_in: false, quiet: false, path: String::new() };
        if self.macbook().is_some() {
            let own = |d: Device| Device { built_in: true, ..d };
            return Ok(vec![own(make("camera:1", "MacBook Pro Camera", Kind::Camera, false)), Device { quiet: true, ..make("camera:2", "A phone", Kind::Camera, false) }, own(make("microphone:1", "MacBook Pro Microphone", Kind::Microphone, true))]);
        }
        Ok(vec![make("camera:1", "Demo Stream Camera", Kind::Camera, true), make("microphone:1", "Desktop Microphone (Mini)", Kind::Microphone, true), make("camera:2", "OBS Virtual Camera", Kind::Camera, true), make("microphone:any", "Microphone", Kind::Microphone, false)])
    }
    fn has_peak(&self) -> bool { self.macbook().is_none() }
    fn macbook(&self) -> Option<Mac> { self.light.lock().unwrap().map(|_| Mac { name: "MacBook Pro".into(), detail: "14-inch, Nov 2024".into() }) }
    fn has_light(&self) -> bool { self.macbook().is_some() }
    fn light_read(&self) -> Result<State> { Ok(State { glow: self.light.lock().unwrap().ok_or("It is gone")?, bright_room: false, saved: self.said().iter().any(|c| c.starts_with("light_set")) }) }
    fn light_set(&self, c: Change) -> Result<State> {
        self.call(format!("light_set {c:?}"));
        if let Some(g) = self.light.lock().unwrap().as_mut() { match c { Change::Percent(p) => g.percent = p, Change::Auto(on) => g.auto = on, Change::Rest(s) => g.rest = s } }
        self.light_read()
    }
    fn light_restore(&self) -> Result<State> { self.call("light_restore"); self.light_read() }
    fn camera_read(&self, _: &str) -> Result<camera::State> { self.call("camera_read"); self.camera() }
    fn camera_set(&self, _: &str, id: &str, value: i32, auto: bool) -> Result<camera::State> {
        self.call(format!("camera_set {id} {value} {auto}"));
        for c in self.controls.lock().unwrap().iter_mut().filter(|c| c.id == id) { (c.value, c.auto) = (value, auto); }
        self.camera()
    }
    fn camera_restore(&self, _: &str) -> Result<camera::State> { self.call("camera_restore"); self.camera() }
    fn microphone_read(&self, _: &str) -> Result<microphone::State> { self.call("microphone_read"); self.microphone() }
    fn microphone_set(&self, _: &str, l: Level) -> Result<microphone::State> {
        self.call(format!("microphone_set {} {}", l.percent, l.muted));
        *self.level.lock().unwrap() = Some(l);
        self.microphone()
    }
    fn microphone_restore(&self, _: &str) -> Result<microphone::State> { self.call("microphone_restore"); self.microphone() }
    fn microphone_peak(&self, _: &str) -> Result<f32> { self.call("microphone_peak"); Ok(0.1) }
    fn obs_connect(&self, port: u16, password: &str) -> Result<Status> {
        self.call(format!("obs_connect {port}"));
        if password == "no" { return Err("OBS did not accept the password".into()); }
        *self.obs.lock().unwrap() = Some(BTreeMap::new());
        Ok(self.status())
    }
    fn obs_status(&self) -> Result<Status> { self.call("obs_status"); self.obs.lock().unwrap().as_ref().map(|_| self.status()).ok_or("Connect to OBS first".into()) }
    fn obs_disconnect(&self) { *self.obs.lock().unwrap() = None; }
    fn obs_read(&self, _: Kind, source: &str) -> Result<Applied> {
        self.call(format!("obs_read {source}"));
        let effects = self.obs.lock().unwrap().as_ref().ok_or("Connect to OBS first")?.get(source).cloned().unwrap_or_default();
        Ok(Applied { lut: effects.contains_key("lut").then(|| "cinema.demo.cube".into()), effects, others: 1 })
    }
    fn obs_apply(&self, kind: Kind, source: &str, effects: &Effects, lut: Option<(String, String)>) -> Result<Applied> {
        self.call(format!("obs_apply {source} {}", lut.map_or("-".into(), |l| format!("{} {}", l.0, l.1.lines().count()))));
        self.obs.lock().unwrap().as_mut().ok_or("The connection to OBS was lost")?.insert(source.into(), effects.clone());
        self.obs_read(kind, source)
    }
    fn obs_create_source(&self, _: Kind, _: &str) -> Result<Status> { Ok(self.status()) }
    fn obs_virtual_camera(&self, on: bool) -> Result<Status> { Ok(Status { virtual_camera: Some(on), ..self.status() }) }
    fn open_camera(&self, _: &str) -> Result<Box<dyn Pictures>> {
        if self.busy.load(SeqCst) { return Err("The camera is busy. Close it in other programs, such as OBS, and try again.".into()); }
        assert!(!self.camera_on.swap(true, SeqCst), "two at once");
        Ok(Box::new(On(self.camera_on.clone(), self.pictures.clone(), self.unplugged.clone())))
    }
    fn open_microphone(&self, _: &str) -> Result<Box<dyn Ear>> {
        self.microphone_on.store(true, SeqCst);
        Ok(Box::new(Hears(On(self.microphone_on.clone(), self.pictures.clone(), self.unplugged.clone()), self.listening.clone())))
    }
}
