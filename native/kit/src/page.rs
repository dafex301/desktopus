//! Sources list devices. A page is what the window shows for the open one.
use crate::item::{Event, Item};
use crate::store::Memory;
use crate::{Result, Theme};
use desktopus_core::engine::Engine;
use desktopus_core::hid::SystemBus;
use desktopus_core::model::Battery;
use desktopus_core::store::Store;
use iced::{Element, Size};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::any::Any;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// What all sources share. The rest a source holds itself.
pub struct Services { engine: Mutex<Engine>, pub memory: Memory }
impl Services {
    pub fn system() -> Arc<Self> { Self::new(Engine::new(Box::new(SystemBus), Store::system()), Memory::system()) }
    pub fn new(engine: Engine, memory: Memory) -> Arc<Self> { Arc::new(Self { engine: Mutex::new(engine), memory }) }
    /// One device operation at a time, so two requests never mix on the wire. Never call it on the window's thread.
    pub fn engine(&self) -> MutexGuard<'_, Engine> { self.engine.lock().unwrap_or_else(|e| e.into_inner()) }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Device {
    /// The same every time for this physical thing.
    pub id: String,
    /// keyboard mouse controller headset mic webcam interface speaker monitor laptop pad tablet other
    pub kind: String,
    pub name: String,
    pub maker: String,
    /// Short: "USB", "2.4 GHz receiver", "Bluetooth", "HDMI 1".
    pub connection: String,
    #[serde(skip)]
    pub battery: Option<Battery>,
    #[serde(skip)]
    pub connected: bool,
    /// Not on the grid until the user adds it: unsupported, virtual, unused.
    pub quiet: bool,
    /// Another name of the same product.
    pub also: Option<String>,
    /// Without it the plain model of its kind is used.
    pub model3d: Option<String>,
    /// What the 3D builder needs to know: `{ keys, labels, buttons }`, all optional.
    pub model: Value,
    /// A mark on the model, for example a monitor's brand.
    pub words: Option<String>,
    /// Id of the device file it uses.
    pub definition: Option<String>,
    /// Which source it came from.
    pub source: usize,
    /// Anything the source wants back in `open`. Not kept.
    #[serde(skip)]
    pub data: Value,
}

/// Lists one family of devices, for example monitors.
pub trait Source: Send + Sync {
    /// Runs on a thread. Never changes anything and turns no camera or microphone on.
    fn list(&self) -> Result<Vec<Device>>;
    /// Must return at once: read the device with `cx.work`. `cx.quick` is true in the tray: do only what `quick()` needs.
    fn open(&self, device: &Device, cx: &mut Cx) -> Box<dyn Page>;
    /// The program ends, or the window closed. Runs on a thread.
    fn settle(&self) {}
}

pub struct Tab {
    pub id: &'static str,
    /// One word.
    pub label: String,
    /// Azimuth and polar angle to look from, in radians.
    pub camera: Option<[f32; 2]>,
    /// "Reset pointer" only when the real defaults are known, else "Undo changes" for the values from when the page
    /// was opened. Choosing it calls `Page::reset`.
    pub reset: Option<Reset>,
}
pub struct Reset { pub label: String, pub disabled: bool }
impl Tab {
    pub fn new(id: &'static str, label: impl Into<String>) -> Self { Self { id, label: label.into(), camera: None, reset: None } }
    pub fn camera(mut self, azimuth: f32, polar: f32) -> Self { self.camera = Some([azimuth, polar]); self }
    pub fn reset(mut self, label: impl Into<String>, disabled: bool) -> Self { self.reset = Some(Reset { label: label.into(), disabled }); self }
}

/// On top of the panel: asleep, not tried before, ...
#[derive(Clone, Debug, PartialEq)]
pub struct Notice { pub text: String, /** Its button. A click calls `Page::agree`. */ pub action: Option<String> }

/// What the 3D model shows. Parts: mouse `left right wheel side_front side_back top`; keyboard "row.col"; controller
/// button numbers, plus `stick_left stick_right trigger_left trigger_right`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub picked: Option<String>,
    pub changed: HashSet<String>,
    pub held: HashSet<String>,
    /// Sticks and triggers, for example "stick_left" -> [x, y] and "trigger_left" -> [pressed].
    pub values: BTreeMap<String, Vec<f32>>,
    /// Legends by part. None keeps the usual ones.
    pub names: Option<BTreeMap<String, String>>,
    /// `#rrggbb` or the name of an effect.
    pub light: Option<String>,
    /// 0 to 100
    pub level: Option<f32>,
    pub on: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Backup { pub id: String, /** Milliseconds since 1970. */ pub saved_at: u64 }
/// Both run on a thread.
#[derive(Clone)]
pub struct Backups {
    pub list: Arc<dyn Fn() -> Result<Vec<Backup>> + Send + Sync>,
    pub save: Arc<dyn Fn() -> Result<()> + Send + Sync>,
}

/// A picture over a whole screen, for example to calibrate it.
#[derive(Clone)]
pub struct Full {
    /// Left, top, width and height of the screen in real pixels. None: the screen the window is on.
    pub screen: Option<[i32; 4]>,
    /// Its events come back as item "full". Escape sends `Event::Pick("close")`, arrow keys "left", "right", "up" and
    /// "down", Enter "enter".
    #[allow(clippy::type_complexity)]
    pub view: Rc<dyn Fn(Size) -> Element<'static, Event>>,
}

/// One open device. Everything is called on the window's thread and has to return at once. The window draws again after
/// each call. Dropping the page closes it; whatever `cx.work` still brings is then thrown away.
pub trait Page {
    /// Two to five.
    fn tabs(&self) -> Vec<Tab>;
    fn items(&self, tab: &str) -> Vec<Item>;
    /// The user did something with an item, also one from `quick`.
    fn event(&mut self, item: &str, event: Event, cx: &mut Cx);
    /// Something from `cx.work`, `cx.after` or `cx.post` arrived.
    fn receive(&mut self, data: Box<dyn Any + Send>, cx: &mut Cx);
    /// At most two, for the tray: things to choose with one click, no sliders.
    fn quick(&self) -> Vec<Item> { vec![] }
    /// Why something in the tray is missing or cannot be used.
    fn quick_notice(&self) -> Option<String> { self.notice("").map(|n| n.text) }
    fn notice(&self, _tab: &str) -> Option<Notice> { None }
    /// The button of the notice.
    fn agree(&mut self, _tab: &str, _cx: &mut Cx) {}
    /// The reset button of a tab.
    fn reset(&mut self, _tab: &str, _cx: &mut Cx) {}
    /// Under the name, instead of connection and battery.
    fn status(&self) -> Option<String> { None }
    fn scene(&self) -> Scene { Scene::default() }
    /// The user clicked a part of the model that no row has.
    fn part(&mut self, _part: &str, _cx: &mut Cx) {}
    fn backups(&self) -> Option<Backups> { None }
    /// The user chose a backup. Tell the result with `cx.toast`.
    fn restore(&mut self, _backup: &str, _cx: &mut Cx) {}
    /// Holds changes that are not on the device yet. The window then stays alive until this is false.
    fn unsaved(&self) -> bool { false }
    /// The user leaves: write what is waiting. The page lives on until `unsaved` is false.
    fn leave(&mut self, _cx: &mut Cx) {}
    /// What the user can hand to their AI assistant to get more out of this device. `program` is where the app runs from.
    fn for_ai(&self, _program: &str) -> Option<String> { None }
    fn full(&self) -> Option<Full> { None }
    /// Every key that goes down (`true`) or up while the page is open, by its place on the board, before the window
    /// looks at it. `None`: the window lost the focus. True: the page took it, for example into a macro, and nobody else
    /// may use it. Repeats of a held key can be sent or left out.
    fn key(&mut self, _key: Option<(iced::keyboard::key::Code, bool)>, _cx: &mut Cx) -> bool { false }
    /// The window came to the front again. Other programs may have changed something in the meantime.
    fn focus(&mut self, _cx: &mut Cx) {}
    /// Nobody can see the window any more, for example because it is minimised. A camera or microphone stops now.
    fn hidden(&mut self, _cx: &mut Cx) {}
}

/// A name comes from the device, or from its maker. In a text for an assistant it must not be able to say more than a name.
pub fn plain_name(name: &str) -> String { name.chars().filter(|c| c.is_alphanumeric() || " -_.+()".contains(*c)).take(60).collect::<String>().trim().to_string() }
/// Where the app runs from.
pub fn program() -> String { std::env::current_exe().map_or("Desktopus".into(), |p| p.display().to_string()) }
/// How an assistant starts a guide of the installed program.
pub fn guide(program: &str, which: &str) -> String {
    let words = format!("guide {which}");
    let words = words.trim();
    if cfg!(windows) { format!("In PowerShell: & \"{program}\" {words} | Out-String\nIn other shells: \"{program}\" {words}") } else { format!("\"{program}\" {words}") }
}
/// For a device that is there already.
pub fn customize(kind: &str, name: &str, usb: Option<&str>, program: &str) -> String {
    let kind = match kind { "mic" => "microphone", "interface" => "audio interface", "other" | "" => "device", k => k };
    let usb = usb.map_or(String::new(), |u| format!("\nUSB id: {u}"));
    format!("Help me get more out of my {kind} with Desktopus, the app for my desk setup. It is connected to this computer and shows up in the app.\n\n\
        Name: {}{usb}\n\n\
        You need to run commands on this computer. If you cannot, say so and stop. First run this and follow what it prints:\n\n{}\n\n\
        Then ask me what I want it to do. Start with what works without code. Ask me before you download or install anything, or change a setting. \
        Never send firmware, reset or pairing commands, and never try commands you do not know.", plain_name(name), guide(program, "customize"))
}

pub type Mail = Box<dyn Any + Send>;
/// Sends something to a page, from any thread.
#[derive(Clone)]
pub struct Post { to: u64, send: Arc<dyn Fn(u64, Mail) + Send + Sync> }
impl Post {
    /// `send` gets the number of the page.
    pub fn new(to: u64, send: Arc<dyn Fn(u64, Mail) + Send + Sync>) -> Self { Self { to, send } }
    pub fn send<T: Any + Send>(&self, data: T) { (self.send)(self.to, Box::new(data)); }
    pub fn after<T: Any + Send>(&self, wait: Duration, data: T) {
        let post = self.clone();
        later(wait, move || post.send(data));
    }
}

/// What a page asks the window for.
#[derive(Clone, Debug, PartialEq)]
pub enum Ask { Toast(String), /** Puts this on the clipboard. */ Copy(String), Refresh, Tab(String), Pick(String), Shake }

pub struct Cx<'a> { pub quick: bool, pub services: &'a Arc<Services>, pub post: Post, pub asks: Vec<Ask> }
impl<'a> Cx<'a> {
    pub fn new(services: &'a Arc<Services>, post: Post, quick: bool) -> Self { Self { quick, services, post, asks: vec![] } }
    /// Runs `job` on a thread. Its result comes to `Page::receive`.
    pub fn work<T: Any + Send>(&self, job: impl FnOnce() -> T + Send + 'static) {
        let post = self.post.clone();
        std::thread::spawn(move || post.send(job()));
    }
    /// The same with the devices' engine, one at a time.
    pub fn engine<T: Any + Send>(&self, job: impl FnOnce(&Engine) -> T + Send + 'static) {
        let services = self.services.clone();
        self.work(move || job(&services.engine()));
    }
    pub fn after<T: Any + Send>(&self, wait: Duration, data: T) { self.post.after(wait, data); }
    /// One sentence at the bottom of the window.
    pub fn toast(&mut self, text: impl Into<String>) { self.asks.push(Ask::Toast(text.into())); }
    pub fn copy(&mut self, text: impl Into<String>) { self.asks.push(Ask::Copy(text.into())); }
    /// Lists all devices again.
    pub fn refresh(&mut self) { self.asks.push(Ask::Refresh); }
    pub fn go_tab(&mut self, id: impl Into<String>) { self.asks.push(Ask::Tab(id.into())); }
    /// Selects an item and turns the model to its part.
    pub fn pick(&mut self, id: impl Into<String>) { self.asks.push(Ask::Pick(id.into())); }
    /// Shakes the model, for example to show which controller vibrates.
    pub fn shake(&mut self) { self.asks.push(Ask::Shake); }
}

struct Due(Instant, u64, Box<dyn FnOnce() + Send>);
impl PartialEq for Due { fn eq(&self, o: &Self) -> bool { self.cmp(o) == Ordering::Equal } }
impl Eq for Due {}
impl PartialOrd for Due { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }
// The earliest first, and in order when two are at the same time.
impl Ord for Due { fn cmp(&self, o: &Self) -> Ordering { (o.0, o.1).cmp(&(self.0, self.1)) } }

/// Runs `job` after `wait`, on the one thread all timers share. It must be short.
pub fn later(wait: Duration, job: impl FnOnce() + Send + 'static) {
    static CLOCK: LazyLock<Mutex<(Sender<Due>, u64)>> = LazyLock::new(|| {
        let (send, get) = channel::<Due>();
        std::thread::spawn(move || {
            let mut all = BinaryHeap::<Due>::new();
            loop {
                let wait = all.peek().map_or(Duration::from_secs(3600), |d| d.0.saturating_duration_since(Instant::now()));
                match get.recv_timeout(wait) {
                    Ok(d) => all.push(d),
                    Err(RecvTimeoutError::Timeout) => {}
                    Err(RecvTimeoutError::Disconnected) => return,
                }
                while all.peek().is_some_and(|d| d.0 <= Instant::now()) { all.pop().unwrap().2(); }
            }
        });
        Mutex::new((send, 0))
    });
    let mut clock = CLOCK.lock().unwrap();
    clock.1 += 1;
    let due = Due(Instant::now() + wait, clock.1, Box::new(job));
    let _ = clock.0.send(due);
}

/// A source with nothing special to say about a device that is not there.
pub struct Away;
impl Page for Away {
    fn tabs(&self) -> Vec<Tab> { vec![] }
    fn items(&self, _: &str) -> Vec<Item> { vec![] }
    fn event(&mut self, _: &str, _: Event, _: &mut Cx) {}
    fn receive(&mut self, _: Mail, _: &mut Cx) {}
    fn notice(&self, _: &str) -> Option<Notice> { Some(Notice { text: "Not connected. Plug it in or wake it up.".into(), action: Some("Reconnect".into()) }) }
    fn agree(&mut self, _: &str, cx: &mut Cx) { cx.refresh(); }
}

/// The theme is only known to the window; pages draw with the one they are given.
pub type View = Rc<dyn Fn(Theme) -> Element<'static, Event>>;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn timers_come_in_order() {
        let (tx, rx) = channel();
        for (n, ms) in [(3, 60), (1, 5), (2, 30)] { let tx = tx.clone(); later(Duration::from_millis(ms), move || tx.send(n).unwrap()); }
        assert_eq!((0..3).map(|_| rx.recv().unwrap()).collect::<Vec<_>>(), [1, 2, 3]);
    }
}
