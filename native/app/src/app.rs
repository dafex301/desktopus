//! What is open, and what happens.
use crate::artist::{Artist, Card, Got, Job, Place};
use crate::panel::Panel;
use crate::stage::{Stage, StageMsg};
use desk::gather::{Desk, List};
use desk::place::Clicks;
use crate::news::{NewsMsg, Updates};
use desk::settings::{Do, Settings};
use iced::futures::channel::mpsc;
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::{Element, Size, Subscription, Task, keyboard, theme, window};
use kit::iced;
use kit::page::{Ask, Mail, Page};
use kit::{Cx, Device, Event, Post, Result, Services, Source, Theme, draw};
use scene::Look;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

/// Something that is handed over once. Messages have to be `Clone`, what is in them does not.
pub struct Parcel<T>(Arc<Mutex<Option<T>>>);
impl<T> Parcel<T> { pub fn new(t: T) -> Self { Self(Arc::new(Mutex::new(Some(t)))) } pub fn take(&self) -> Option<T> { self.0.lock().unwrap().take() } }
impl<T> Clone for Parcel<T> { fn clone(&self) -> Self { Self(self.0.clone()) } }
impl<T> std::fmt::Debug for Parcel<T> { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str("Parcel") } }

/// Whose panel an item was on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side { Stage, Tray, Settings }
#[derive(Clone, Debug)]
pub enum Msg {
    /// Shows the window, on this device if there is one.
    Show(Option<String>),
    Frame(Instant), /** A frame of a window nobody looks at closely. */ Slow, /** It moved there, or its button went up. */ Pointer(window::Id, Option<iced::Point>), /** The artist has something. */ Drawn, Window(window::Id, window::Event), Scale(window::Id, f32), System(theme::Mode), /** A key no field used. */ Key(window::Id, keyboard::Event),
    Mail(u64, Parcel<Mail>), Listed(usize, Parcel<List>),
    News(NewsMsg), /** A file with all settings was taken in. */ Moved(std::result::Result<String, String>), Refresh, /** Something was plugged in or out. */ Plugged, /** It has moved or changed its size, and fills the screen or not. */ Placed(bool), Dark, /** What the settings say now, and a sentence about it. */ Set(Settings, Option<String>), /** A file was taken in, or a model removed. */ Taken(std::result::Result<Option<desk::share::Opened>, String>), Over(Option<Over>), Add(String), /** A file waits for the user's word. */ Which(desk::share::Question, Parcel<Vec<u8>>), /** They want that file. */ Use,
    Home(crate::home::HomeMsg), Stage(StageMsg), Tray(crate::panel::TrayMsg),
    Item(Side, draw::Msg),
    /// The user picked a file for an item. Nothing when they changed their mind.
    File(Side, String, Option<(String, Parcel<Vec<u8>>)>),
    Full(Event), Toast(String), Untoast(u64), Undo,
    History(Parcel<Result<Vec<kit::Backup>>>), Icon(desk::tray::Event), Tray0, Tooltip(String), Quit, Bye,
}
/// What lies over the grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Over { Add, Settings, News, /** A file for a device that is known already: see `asking`. */ Which }

static MAILBOX: LazyLock<(mpsc::UnboundedSender<Msg>, Mutex<Option<mpsc::UnboundedReceiver<Msg>>>)> = LazyLock::new(|| { let (tx, rx) = mpsc::unbounded(); (tx, Mutex::new(Some(rx))) });
/// Sends a message to the window from any thread.
pub fn post(m: Msg) { let _ = MAILBOX.0.unbounded_send(m); }
fn mailbox() -> impl Stream<Item = Msg> {
    iced::stream::channel(100, async |mut out: mpsc::Sender<Msg>| {
        let Some(mut rx) = MAILBOX.1.lock().unwrap().take() else { return };
        while let Some(m) = rx.next().await { if out.send(m).await.is_err() { return; } }
    })
}

/// A page that is open somewhere, or that still has something to write.
pub struct Client { pub page: Box<dyn Page>, quick: bool, leaving: bool }
pub struct Win { pub id: window::Id, pub size: Size, /** Real pixels in a point. */ pub q: f32 }
/// The picture of one card, and how far it is turned.
#[derive(Default)]
pub struct Tile { pub picture: Option<iced::widget::image::Handle>, pub now: [f32; 2], pub to: [f32; 2], asked: Option<(String, [f32; 2], [usize; 2], [u8; 3], bool)> }
#[derive(Clone)]
pub enum Offer { /** Bring back a device that was taken away. */ Undo(String), Report }
impl Offer { pub fn words(&self) -> &'static str { match self { Self::Undo(_) => "Undo", Self::Report => "Save a report" } } }
pub struct Toast { pub text: String, pub offer: Option<Offer>, number: u64 }

pub struct App {
    pub services: Arc<Services>, pub desk: Desk, pub looks: HashMap<String, Look>, pub settings: Settings,
    pub dark: bool, system: theme::Mode, pub artist: Artist, waiting: usize, last: Instant, asked: Instant, /** The window has the keys. */ focused: bool, /** The window's place, for next time. */ place: desk::place::Last, spot: Option<iced::Point>, /** The user wants fewer animations. */ pub still: bool, pub news: Updates, pointed: Instant, /** A `Slow` is on its way. */ slow: bool,
    pub main: Option<Win>, pub panel: Panel, full: Option<(window::Id, u64)>, pub home: crate::home::Home, pub stage: Option<Stage>, pub over: Option<Over>, pub toast: Option<Toast>,
    pub clients: HashMap<u64, Client>, number: u64, pub tiles: HashMap<(Place, String), Tile>, pub scanning: bool, pub ready: bool, seen: Instant, pub wanted: Option<String>, opened: Option<desk::share::Opened>, pub asking: Option<(desk::share::Question, Parcel<Vec<u8>>)>, pub clicks: Clicks, /** Where the pointer is. */ pub at: iced::Point, tray: Option<desk::tray::Tray>, pub states: [draw::State; 2],
}

impl App {
    pub fn start(hidden: bool) -> (Self, Task<Msg>) {
        let services = Services::system();
        let [quick, slow] = pages_hid::sources(&services);
        let mut sources = vec![quick, pages_monitor::source(&services)];
        sources.extend(pages_media::sources(&services));
        sources.push(slow);
        let mut app = Self::new(services, sources, dirs());
        post(Msg::Tray0);
        load(app.services.clone(), None);
        std::thread::spawn(desk::startup::take_over);
        desk::battery::watch(|text| post(Msg::Tooltip(text)));
        desk::changes::watch(|| post(Msg::Plugged));
        crate::news::watch();
        // With a separate data folder somebody tries things out: this device opens at once.
        let first = desktopus_core::store::Store::elsewhere().and_then(|_| std::env::var("DESKTOPUS_OPEN").ok());
        app.greet();
        match first.as_deref() { Some("settings") => app.over = Some(Over::Settings), Some("news") => app.over = Some(Over::News), _ => {} }
        let show = if hidden { Task::none() } else { app.show(first) };
        #[cfg(target_os = "linux")]
        desk::changes::dark(|on| post(Msg::System(if on { theme::Mode::Dark } else { theme::Mode::Light })));
        let system = if cfg!(target_os = "linux") { Task::none() } else { iced::system::theme().map(Msg::System) };
        (app, Task::batch([show, system]))
    }
    /// Without anything of the system, so that it can be tested.
    pub fn new(services: Arc<Services>, sources: Vec<Arc<dyn Source>>, cache: Option<PathBuf>) -> Self {
        let now = Instant::now();
        let mut app = Self { desk: Desk::new(services.clone(), sources), settings: Settings::default(), looks: HashMap::new(), dark: false, system: theme::Mode::Light, artist: Artist::new(cache, || post(Msg::Drawn)), waiting: 0, last: now, asked: now, focused: true, place: Default::default(), spot: None, still: false, news: Updates::default(), pointed: now, slow: false,
            main: None, panel: Panel::default(), full: None, home: Default::default(), stage: None, over: None, toast: None, clients: HashMap::new(), number: 0, tiles: HashMap::new(), scanning: false, ready: false, seen: now, wanted: None, opened: None, asking: None, clicks: Clicks::default(), at: iced::Point::ORIGIN, tray: None, states: Default::default(), services };
        app.shade();
        app.dress();
        app
    }
    /// Light or dark: the user's choice, else like the system.
    pub fn shade(&mut self) { self.dark = desk::settings::mode(&self.services.memory).unwrap_or(self.system == theme::Mode::Dark); }
    pub fn look(&self, _: window::Id) -> Option<iced::Theme> { Some(if self.dark { iced::Theme::Dark } else { iced::Theme::Light }) }
    pub fn base(&self) -> Theme { Theme::app(self.dark) }
    pub fn color(&self, id: &str) -> Theme { Theme::device(self.desk.color(id), self.dark) }
    pub fn shown(&self) -> Vec<Device> { self.desk.shown().into_iter().cloned().collect() }
    pub fn others(&self) -> Vec<Device> { self.desk.others().into_iter().cloned().collect() }

    fn show(&mut self, device: Option<String>) -> Task<Msg> {
        let mut then = vec![];
        self.wanted = device;
        if let Some(w) = &self.main {
            then.extend([window::minimize(w.id, false), window::gain_focus(w.id)]);
            then.push(self.go());
        } else {
            let (size, position, maximized) = self.placed();
            self.still = desk::still();
            let (id, open) = window::open(window::Settings { size, maximized, min_size: Some(Size::new(720.0, 640.0).min(size)), position, exit_on_close_request: false, icon: window::icon::from_rgba(ICON.0.clone(), ICON.1, ICON.1).ok(), ..Default::default() });
            self.main = Some(Win { id, size, q: 1.0 });
            // Once, in the first window.
            static TOLD: std::sync::Once = std::sync::Once::new();
            TOLD.call_once(|| if desk::log::last_crash().is_some() {
                then.push(self.say("Desktopus closed unexpectedly last time."));
                if let Some(t) = &mut self.toast { t.offer = Some(Offer::Report); }
            });
            then.extend([open.discard(), window::scale_factor(id).map(move |q| Msg::Scale(id, q)), self.scan()]);
        }
        Task::batch(then)
    }
    /// Where the window was last time, if that is still on a screen. Otherwise in the middle, no larger than the screen.
    fn placed(&mut self) -> (Size, window::Position, bool) {
        use desk::place::{Last, first_scale, room, screen};
        let last: Last = serde_json::from_value(self.services.memory.get("window")).unwrap_or_default();
        self.place = last;
        let middle = [last.x + 200.0, last.y + 20.0, last.x + 200.0, last.y + 20.0];
        if let Some(s) = screen(middle).filter(|s| last.fits(s)) {
            let ([w, h], q) = (room([last.width, last.height], &s), first_scale());
            return (Size::new(w as f32, h as f32), window::Position::Specific(iced::Point::new((last.x / q) as f32, (last.y / q) as f32)), last.full);
        }
        let [w, h] = screen([0.0; 4]).map_or([1240.0, 820.0], |s| room([1240.0, 820.0], &s));
        (Size::new(w as f32, h as f32), window::Position::Centered, false)
    }
    /// Remembers it for next time.
    fn keep_place(&self) { if self.place.width > 0.0 { self.services.memory.set("window", serde_json::to_value(self.place).unwrap_or_default()); } }
    /// Opens the device that was asked for from outside.
    fn go(&mut self) -> Task<Msg> {
        // One that still waits is asked for again with every answer.
        if !self.ready && let Some(id) = &self.wanted && self.shown().iter().find(|d| d.id == *id || d.name == *id).is_none_or(|d| self.desk.waits(d)) { return Task::none(); }
        match self.wanted.take() { Some(id) if let Some(id) = self.shown().into_iter().find(|d| d.id == id || d.name == id).map(|d| d.id) && self.stage.as_ref().is_none_or(|s| s.device.id != id) => self.enter(&id), _ => Task::none() }
    }
    /// Lists everything again.
    pub fn scan(&mut self) -> Task<Msg> {
        if self.scanning { return Task::none(); }
        (self.scanning, self.seen) = (true, Instant::now());
        self.desk.begin();
        let sources = self.desk.sources.clone();
        std::thread::spawn(move || desk::gather::list(&sources, |n, l| post(Msg::Listed(n, Parcel::new(l)))));
        Task::none()
    }
    fn found(&mut self, source: usize, list: List) -> Task<Msg> {
        let (problem, last) = self.desk.take(source, list);
        if last { (self.scanning, self.ready) = (false, true); }
        desk::moving::arrived(&self.services.memory, self.desk.all());
        self.dress();
        let mut then = vec![];
        if let Some(p) = problem { then.push(self.say(p)); }
        if last && let Some(o) = self.opened.take() { let words = o.toast(&self.desk.shown()); then.push(self.say(words)); }
        // What was away may be back, or gone.
        if let Some(s) = &mut self.stage && let Some(d) = self.desk.shown().into_iter().find(|d| d.id == s.device.id) {
            let d = d.clone();
            let turned = d.connected != s.device.connected;
            s.device = d.clone();
            if turned { then.push(self.enter(&d.id)); } else { self.redraw(); }
        }
        then.push(self.listed());
        then.push(self.go());
        Task::batch(then)
    }
    /// Looks and colours again, after devices, finishes or models changed.
    pub fn dress(&mut self) {
        self.looks = self.desk.all().iter().map(|d| (d.id.clone(), scene::resolve(d, &self.services.memory))).collect();
        self.desk.dress(self.looks.iter().map(|(id, l)| (id.clone(), (l.body.clone(), l.accents.clone()))).collect());
    }

    // ---- pages ----

    pub fn open(&mut self, device: &Device, quick: bool) -> (u64, Task<Msg>) {
        self.number += 1;
        let id = self.number;
        let mut cx = Cx::new(&self.services, Post::new(id, Arc::new(|to, mail| post(Msg::Mail(to, Parcel::new(mail))))), quick);
        let page: Box<dyn Page> = if desktopus_core::store::Store::elsewhere().is_some() && std::env::var_os("DESKTOPUS_UNTOUCHED").is_some() { Box::new(kit::page::Away) } else { self.desk.open(device, &mut cx) };
        let asks = std::mem::take(&mut cx.asks);
        self.clients.insert(id, Client { page, quick, leaving: false });
        (id, self.answer(id, asks))
    }
    /// Lets a page do something, and shows what came of it.
    pub fn with(&mut self, id: u64, f: impl FnOnce(&mut dyn Page, &mut Cx)) -> Task<Msg> {
        let Some(c) = self.clients.get_mut(&id) else { return Task::none() };
        let mut cx = Cx::new(&self.services, Post::new(id, Arc::new(|to, mail| post(Msg::Mail(to, Parcel::new(mail))))), c.quick);
        f(&mut *c.page, &mut cx);
        let asks = std::mem::take(&mut cx.asks);
        if c.leaving && !c.page.unsaved() { self.clients.remove(&id); return self.answer(id, asks); }
        let then = self.answer(id, asks);
        if self.stage.as_ref().is_some_and(|s| s.page == id) { self.redraw(); }
        Task::batch([then, self.fullscreen(id), self.panel_changed(id)])
    }
    /// The user leaves a page. It stays until everything is written.
    pub fn leave(&mut self, id: u64) -> Task<Msg> {
        if let Some(c) = self.clients.get_mut(&id) { c.leaving = true; }
        self.with(id, |p, cx| p.leave(cx))
    }
    fn answer(&mut self, id: u64, asks: Vec<Ask>) -> Task<Msg> {
        let mine = self.stage.as_ref().is_some_and(|s| s.page == id);
        Task::batch(asks.into_iter().map(|a| match a {
            Ask::Toast(t) => self.say(t),
            Ask::Copy(t) => iced::clipboard::write(t),
            Ask::Refresh => self.scan(),
            Ask::Tab(t) if mine => self.tab(&t),
            Ask::Pick(i) if mine => self.pick(&i),
            Ask::Shake => { if mine { self.artist.send(Job::Shake); self.stage.as_mut().unwrap().moving = true; } Task::none() }
            _ => Task::none(),
        }).collect::<Vec<_>>())
    }
    /// Opens or closes the picture over the whole screen, as its page wants it.
    fn fullscreen(&mut self, id: u64) -> Task<Msg> {
        let wants = self.clients.get(&id).and_then(|c| c.page.full());
        match (&self.full, wants) {
            (None, Some(f)) => {
                let q = desk::place::first_scale() as f32;
                // Somewhere on the right screen. Fullscreen then covers all of it.
                let position = f.screen.map_or(window::Position::Centered, |[x, y, ..]| window::Position::Specific(iced::Point::new(x as f32 / q + 40.0, y as f32 / q + 40.0)));
                let (w, open) = window::open(window::Settings { position, size: Size::new(960.0, 600.0), decorations: false, exit_on_close_request: false, level: window::Level::AlwaysOnTop, ..Default::default() });
                self.full = Some((w, id));
                open.discard().chain(window::set_mode(w, window::Mode::Fullscreen)).chain(window::gain_focus(w))
            }
            (Some((w, i)), None) if *i == id => { let w = *w; self.full = None; window::close(w) }
            _ => Task::none(),
        }
    }

    /// One sentence at the bottom of the window.
    pub fn say(&mut self, text: impl Into<String>) -> Task<Msg> {
        self.number += 1;
        let number = self.number;
        self.toast = Some(Toast { text: text.into(), offer: None, number });
        kit::page::later(Duration::from_secs(6), move || post(Msg::Untoast(number)));
        Task::none()
    }

    // ---- pictures ----

    /// Asks for the picture of a card unless it is there already.
    pub fn paint(&mut self, place: Place, d: &Device, size: Size, q: f32, foot: f32, radius: f32, page: iced::Color) {
        let Some(look) = self.looks.get(&d.id) else { return };
        let t = Theme::device(self.desk.color(&d.id), self.dark);
        let tile = self.tiles.entry((place, d.id.clone())).or_default();
        let [w, h] = [size.width, size.height].map(|v| (v * q).round().max(8.0) as usize);
        let want = (look.key.clone(), tile.now, [w, h], bytes(t.tint), d.connected);
        if tile.asked.as_ref() == Some(&want) { return; }
        tile.asked = Some(want);
        self.waiting += 1;
        self.artist.send(Job::Card(Box::new(Card { place, look: look.clone(), device: d.clone(), w, h, foot: foot * q, turn: tile.now, ground: bytes(t.tint), page: bytes(page), radius: radius * q, away: !d.connected })));
    }
    pub fn ask_frame(&mut self, f: crate::artist::Frame) { self.waiting += 1; self.artist.send(Job::Frame(f)); }

    fn arrived(&mut self) -> Task<Msg> {
        let mut then = vec![];
        while let Ok(got) = self.artist.got.try_recv() {
            match got {
                Got::Card { place, id, w, h, pixels } => { self.waiting -= 1; if let Some(t) = self.tiles.get_mut(&(place, id)) { t.picture = Some(iced::widget::image::Handle::from_rgba(w as u32, h as u32, pixels)); } }
                Got::Stage { frame, pixels, moving, spots } => { self.waiting -= 1; self.drawn(frame, pixels, moving, spots); }
                Got::Parts(p) => { if let Some(s) = &mut self.stage { s.parts = p.into_iter().collect(); s.stale = true; } self.redraw(); }
                Got::Pick(on, click) => then.push(self.picked(on, click)),
                Got::Missed => self.waiting -= 1,
                Got::Problem(p, big) => { if big && let Some(s) = &mut self.stage { s.flat = true; } then.push(self.say(p)); }
            }
        }
        Task::batch(then)
    }
    /// The window is open, but the user is elsewhere, perhaps in a game. A controller they play with then moves on the
    /// screen 15 times a second, not 90.
    fn aside(&self) -> bool { !self.focused && self.pointed.elapsed() > Duration::from_secs(1) && self.panel.win.is_none() && self.stage.as_ref().is_none_or(|s| s.k == 1.0) }
    fn busy(&self) -> bool { self.waiting > 0 || self.home_moves() || self.stage_moves() || self.panel_moves() }

    fn frame(&mut self, now: Instant) -> Task<Msg> {
        let gap = now.duration_since(self.last).as_secs_f32() * 1000.0;
        self.last = now;
        // A long gap counts as one frame, or things would jump after a pause.
        let ms = if gap > 200.0 { 16.0 } else { gap.min(50.0) };
        let arrived = self.arrived();
        for t in self.tiles.values_mut() { for n in 0..2 { t.now[n] = crate::artist::towards(t.now[n], t.to[n], ms, 80.0); } }
        self.panel_step(ms);
        let staged = self.stage_step(ms);
        let scrolled = self.scroll_step(ms);
        Task::batch([arrived, staged, scrolled])
    }
    /// One round of pictures at a time, so that none is late.
    fn ask_pictures(&mut self) { self.ask_stage(); self.ask_cards(); self.ask_tiles(); }

    pub fn watch(&self) -> Subscription<Msg> {
        let mut all = vec![
            Subscription::run(mailbox), if cfg!(target_os = "linux") { Subscription::none() } else { iced::system::theme_changes().map(Msg::System) }, window::events().map(|(id, e)| Msg::Window(id, e)),
            iced::event::listen_with(|e, status, id| match e { iced::Event::Keyboard(k @ (keyboard::Event::KeyPressed { .. } | keyboard::Event::KeyReleased { .. })) if status == iced::event::Status::Ignored || matches!(k, keyboard::Event::KeyPressed { key: keyboard::Key::Named(keyboard::key::Named::Escape), .. }) => Some(Msg::Key(id, k)), _ => None }),
        ];
        // Where the pointer goes matters also beside the picture and outside the window, while the device is being turned.
        if self.main.is_some() {
            all.push(iced::event::listen_with(|e, _, id| match e {
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => often().then_some(Msg::Pointer(id, Some(position))),
                iced::Event::Mouse(iced::mouse::Event::CursorLeft) => INSIDE.swap(false, Relaxed).then_some(Msg::Pointer(id, Some(iced::Point::new(-1.0, -1.0)))),
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(iced::mouse::Button::Left)) => Some(Msg::Pointer(id, None)),
                _ => None,
            }));
        }
        if self.busy() && !self.aside() { all.push(window::frames().map(Msg::Frame)); }
        Subscription::batch(all)
    }

    pub fn update(&mut self, m: Msg) -> Task<Msg> {
        let then = self.handle(m);
        // Whatever it was may need another picture. Those that are there already cost nothing.
        // While something moves, 90 pictures a second look the same as 180 and leave half of the work to others.
        if self.waiting == 0 && (!self.busy() || self.asked.elapsed() >= Duration::from_millis(if self.aside() { 60 } else { 10 })) { self.asked = Instant::now(); self.ask_pictures(); }
        if self.busy() && self.aside() && !self.slow { self.slow = true; std::thread::spawn(|| { std::thread::sleep(Duration::from_millis(66)); post(Msg::Slow); }); }
        // Beside a device that is not being turned, only what lies under the pointer matters.
        PACE.store(if self.stage.as_ref().is_none_or(|s| s.grabbed()) { 7 } else { 60 }, Relaxed);
        then
    }
    fn handle(&mut self, m: Msg) -> Task<Msg> {
        match m {
            Msg::Frame(at) => self.frame(at),
            Msg::Slow => { self.slow = false; self.frame(Instant::now()) }
            Msg::Pointer(id, p) => if self.main.as_ref().is_some_and(|w| w.id == id) { self.pointed = Instant::now(); if let Some(p) = p { self.hover(p); } self.stage_msg(p.map_or(StageMsg::Up, StageMsg::Move)) } else { Task::none() },
            Msg::Drawn => self.arrived(),
            Msg::Show(d) => self.show(d),
            Msg::Mail(id, p) => match p.take() { Some(mail) => self.with(id, |page, cx| page.receive(mail, cx)), None => Task::none() },
            Msg::Listed(n, p) => p.take().map_or_else(Task::none, |l| self.found(n, l)),
            Msg::News(m) => self.news_msg(m),
            Msg::Refresh => self.scan(),
            // Without a window nobody needs to know: the next one looks anyway.
            Msg::Plugged => if self.main.is_none() && self.panel.win.is_none() { Task::none() } else if self.scanning { kit::page::later(Duration::from_millis(500), || post(Msg::Plugged)); Task::none() } else { self.scan() },
            Msg::Placed(full) => {
                // What it had before it filled the screen stays, so that it can go back to that.
                if let Some(w) = self.main.as_ref().filter(|_| !full) && let Some(at) = self.spot && w.size.width > 300.0 { self.place = desk::place::Last { x: f64::from(at.x * w.q), y: f64::from(at.y * w.q), width: w.size.width.into(), height: w.size.height.into(), full }; }
                self.place.full = full;
                Task::none()
            }
            Msg::Scale(id, q) => { self.scaled(id, q); Task::none() }
            Msg::Window(id, e) => self.window(id, e),
            Msg::System(m) => { self.system = m; self.shade(); self.recolor(); Task::none() }
            Msg::Dark => { desk::settings::set_mode(&self.services.memory, Some(!self.dark)); self.shade(); self.recolor(); Task::none() }
            Msg::Over(o) => { self.over = o; self.states[1].clear(); if o == Some(Over::Settings) { load(self.services.clone(), None); } Task::none() }
            Msg::Add(id) => { self.desk.show(&id, true); self.dress(); if self.desk.others().is_empty() { self.over = None; } Task::none() }
            Msg::Which(q, bytes) => { (self.asking, self.over) = (Some((q, bytes)), Some(Over::Which)); Task::none() }
            Msg::Use => {
                self.over = None;
                if let Some(bytes) = self.asking.take().and_then(|a| a.1.take()) { let services = self.services.clone(); std::thread::spawn(move || post(Msg::Taken(desk::share::open_file(&services, &Files, &bytes, true).map(Some)))); }
                Task::none()
            }
            Msg::Home(m) => self.home_msg(m),
            Msg::Stage(m) => self.stage_msg(m),
            Msg::Tray(m) => self.tray_msg(m),
            Msg::Item(side, m) => self.item(side, m),
            Msg::File(side, id, Some((name, bytes))) => bytes.take().map_or_else(Task::none, |b| self.item_event(side, id, Event::File(name, b))),
            Msg::File(..) => Task::none(),
            Msg::Full(e) => match self.full { Some((_, page)) => self.with(page, |p, cx| p.event("full", e, cx)), None => Task::none() },
            Msg::Key(id, k) => self.key(id, k),
            Msg::Toast(t) => self.say(t),
            Msg::Untoast(n) => { if self.toast.as_ref().is_some_and(|t| t.number == n) { self.toast = None; } Task::none() }
            Msg::Undo => match self.toast.take().and_then(|t| t.offer) { Some(Offer::Undo(id)) => { self.desk.show(&id, true); self.dress(); self.scan() } Some(Offer::Report) => self.settings_event("help-ask", Event::Pick("report".into())), None => Task::none() },
            Msg::History(p) => { if let Some(r) = p.take() { self.history(r) } else { Task::none() } }
            Msg::Icon(e) => self.icon(e),
            Msg::Tray0 => {
                desk::no_raw_input();
                // Its menu can only be made once the loop of the window system runs.
                self.tray = desk::tray::Tray::new(self.settings.start, |e| post(Msg::Icon(e))).map_err(|e| desk::log::note(format!("No tray icon: {e}"))).ok();
                Task::none()
            }
            Msg::Set(s, said) => {
                self.settings = Settings { about: std::mem::take(&mut self.settings.about), ..s };
                self.about();
                if let Some(t) = &self.tray { t.start(self.settings.start); }
                said.map_or_else(Task::none, |t| self.say(t))
            }
            Msg::Moved(r) => match r {
                Ok(words) => {
                    // An open page still holds the old values.
                    let left = match self.stage.take() { Some(s) => self.leave(s.page), None => Task::none() };
                    self.artist.send(Job::Leave);
                    self.shade();
                    load(self.services.clone(), None);
                    self.artist.send(Job::Fresh);
                    for t in self.tiles.values_mut() { t.asked = None; }
                    self.recolor();
                    Task::batch([left, self.scan(), self.say(words)])
                }
                Err(e) => self.say(e),
            },
            Msg::Taken(r) => {
                load(self.services.clone(), None);
                self.artist.send(Job::Fresh);
                // Another file under the same name looks different.
                for t in self.tiles.values_mut() { t.asked = None; }
                self.dress();
                self.again();
                match r {
                    Ok(Some(o)) => { self.over = self.over.filter(|o| *o != Over::Add); self.opened = Some(o); self.scan() }
                    Ok(None) => Task::none(),
                    Err(e) => self.say(e),
                }
            }
            Msg::Tooltip(t) => { if let Some(tray) = &self.tray { tray.tooltip(&t); } Task::none() }
            Msg::Quit => {
                self.keep_place();
                // What pages still hold is written first, but nobody waits longer than a moment for a device that sleeps.
                let ids: Vec<u64> = self.clients.keys().copied().collect();
                let then: Vec<_> = ids.into_iter().map(|id| self.leave(id)).collect();
                let sources = self.desk.sources.clone();
                std::thread::spawn(move || { for s in &sources { s.settle(); } post(Msg::Bye); });
                Task::batch(then)
            }
            Msg::Bye => {
                static SINCE: LazyLock<Instant> = LazyLock::new(Instant::now);
                if self.clients.is_empty() || SINCE.elapsed() > Duration::from_secs(3) {
                    if let Err(e) = self.last_step() {
                        // Then it goes on as it is. Its pages are closed already.
                        desk::log::note(format!("It goes on without that: {e}"));
                        self.stage = None;
                        self.artist.send(Job::Leave);
                        if matches!(self.news.find, crate::news::Find::Ready(_)) { self.news.find = crate::news::Find::Failed(e.clone()); }
                        self.about();
                        return self.say(e);
                    }
                    desk::log::end();
                    return iced::exit();
                }
                kit::page::later(Duration::from_millis(50), || post(Msg::Bye));
                Task::none()
            }
        }
    }
    fn scaled(&mut self, id: window::Id, q: f32) {
        if let Some(w) = &mut self.main && w.id == id { w.q = q; }
        if let Some(w) = &mut self.panel.win && w.id == id { w.q = q; }
        self.recolor();
    }
    /// Everything on screen again, in other colours or another size.
    pub fn recolor(&mut self) {
        if let Some(s) = &mut self.stage { s.stale = true; }
        self.redraw();
    }
    fn window(&mut self, id: window::Id, e: window::Event) -> Task<Msg> {
        let main = self.main.as_ref().is_some_and(|w| w.id == id);
        let tray = self.panel.win.as_ref().is_some_and(|w| w.id == id);
        if main { match e { window::Event::Focused | window::Event::Opened { .. } => self.focused = true, window::Event::Unfocused => self.focused = false, _ => {} } }
        if main && let window::Event::Opened { position: Some(p), .. } | window::Event::Moved(p) = e { self.spot = (p.x > -20000.0).then_some(p); }
        match e {
            window::Event::Moved(_) if main => window::is_maximized(id).map(Msg::Placed),
            // Windows makes a minimised window this small. Its camera and microphone go off, its layout stays.
            window::Event::Resized(size) if size.width < 1.0 || size.height < 1.0 => match &self.stage { Some(s) if main => { let page = s.page; self.with(page, |p, cx| p.hidden(cx)) } _ => Task::none() },
            window::Event::Opened { size, .. } | window::Event::Resized(size) => {
                for w in [&mut self.main, &mut self.panel.win].into_iter().flatten() { if w.id == id { w.size = size; } }
                self.fit();
                if main { self.recolor(); }
                let scale = window::scale_factor(id).map(move |q| Msg::Scale(id, q));
                if main { scale.chain(window::is_maximized(id).map(Msg::Placed)) } else { scale }
            }
            window::Event::Rescaled(q) => { self.scaled(id, q); Task::none() }
            window::Event::CloseRequested if self.full.is_some_and(|f| f.0 == id) => self.update(Msg::Full(Event::Pick("close".into()))),
            window::Event::CloseRequested if main => {
                self.keep_place();
                // The window goes at once. Pages that still write live on without it.
                let left = match self.stage.take() { Some(s) => self.leave(s.page), None => Task::none() };
                self.artist.send(Job::Leave);
                (self.main, self.over, self.toast) = (None, None, None);
                self.tiles.retain(|k, _| k.0 == Place::Tray);
                self.states[1].clear();
                let sources = self.desk.sources.clone();
                std::thread::spawn(move || for s in sources { s.settle(); });
                Task::batch([left, window::close(id)])
            }
            window::Event::Focused if main && self.stage.is_some() => { let page = self.stage.as_ref().unwrap().page; self.with(page, |p, cx| p.focus(cx)) }
            window::Event::Focused if main && self.stage.is_none() && self.seen.elapsed() > Duration::from_secs(10) => self.scan(),
            window::Event::Unfocused if main && self.stage.is_some() => { let page = self.stage.as_ref().unwrap().page; self.with(page, |p, cx| { p.key(None, cx); }) }
            window::Event::Unfocused if tray => self.hide_panel(),
            _ => Task::none(),
        }
    }
    fn key(&mut self, id: window::Id, k: keyboard::Event) -> Task<Msg> {
        use keyboard::key::{Named, Physical};
        // The open page first: it may be recording a macro.
        if let Some(page) = self.stage.as_ref().filter(|_| self.main.as_ref().is_some_and(|w| w.id == id)).map(|s| s.page) && let keyboard::Event::KeyPressed { physical_key: Physical::Code(c), .. } | keyboard::Event::KeyReleased { physical_key: Physical::Code(c), .. } = &k {
            let (code, down, mut took) = (*c, matches!(k, keyboard::Event::KeyPressed { .. }), false);
            let then = self.with(page, |p, cx| took = p.key(Some((code, down)), cx));
            if took { return then; }
        }
        let keyboard::Event::KeyPressed { key: keyboard::Key::Named(k), .. } = k else { return Task::none() };
        if self.full.is_some_and(|f| f.0 == id) {
            let word = match k { Named::Escape => "close", Named::ArrowLeft => "left", Named::ArrowRight => "right", Named::ArrowUp => "up", Named::ArrowDown => "down", Named::Enter | Named::Space => "enter", _ => return Task::none() };
            return self.update(Msg::Full(Event::Pick(word.into())));
        }
        if k != Named::Escape { return Task::none(); }
        if self.panel.win.as_ref().is_some_and(|w| w.id == id) { return self.hide_panel(); }
        if self.states[0].choosing() { return self.item(Side::Stage, draw::Msg::Choose(None)); }
        if self.over.take().is_some() || self.stage.is_none() { return Task::none(); }
        self.stage_msg(StageMsg::Close)
    }

    // ---- items ----

    fn item(&mut self, side: Side, m: draw::Msg) -> Task<Msg> {
        // A list that opens has a field to search in, which wants the keys at once.
        let focus = if matches!(m, draw::Msg::Choose(Some(_))) { iced::widget::operation::focus(iced::widget::Id::new("search")) } else { Task::none() };
        let out = match side {
            Side::Stage => { let Some(s) = &self.stage else { return Task::none() }; self.states[0].update(&s.items, m) }
            Side::Tray => self.panel.state.update(&self.panel.items, m),
            Side::Settings => { let items = self.settings.items(&self.services.memory, &self.desk.shown()); self.states[1].update(&items, m) },
        };
        match out {
            draw::Out::Nothing => focus,
            draw::Out::Event(id, e) => self.item_event(side, id, e),
            draw::Out::Pick(id) => self.pick(&id),
            draw::Out::File(id, ext) => Task::perform(async move {
                let f = rfd::AsyncFileDialog::new().add_filter("Files", &ext).pick_file().await?;
                Some((f.file_name(), Parcel::new(f.read().await)))
            }, move |f| Msg::File(side, id.clone(), f)),
        }
    }
    fn item_event(&mut self, side: Side, id: String, e: Event) -> Task<Msg> {
        match side {
            Side::Stage => match self.stage.as_ref().map(|s| (s.page, s.custom, s.history.is_some())) {
                Some((_, true, _)) => self.custom_event(&id),
                Some((_, _, true)) => self.history_event(&id, e),
                Some((page, ..)) => self.with(page, |p, cx| p.event(&id, e, cx)),
                None => Task::none(),
            },
            Side::Tray => { let Some(page) = self.panel.page else { return Task::none() }; self.panel.touched = true; self.with(page, |p, cx| p.event(&id, e, cx)) }
            Side::Settings => self.settings_event(&id, e),
        }
    }
    /// The open device in the look it has now.
    pub fn again(&mut self) {
        if let Some(s) = &self.stage && let Some(look) = self.looks.get(&s.device.id) { self.artist.send(Job::Enter { look: Box::new(look.clone()), device: Box::new(s.device.clone()), way: 0.0, turn: [0.0; 2] }); }
        self.recolor();
    }
    fn settings_event(&mut self, id: &str, e: Event) -> Task<Msg> {
        let services = self.services.clone();
        match self.settings.event(&services.memory, id, e) {
            Do::Nothing => {}
            Do::Mode => { self.shade(); self.recolor(); }
            Do::Dress => { self.dress(); self.again(); }
            Do::Start(on) => { self.settings.start = on; std::thread::spawn(move || { let r = desk::startup::set(on).err(); load(services, r); }); }
            Do::Alerts(on) => { self.settings.alerts = on; std::thread::spawn(move || { let r = desk::battery::set_alerts(on).err(); load(services, r); }); }
            Do::Open(bytes) if desk::moving::is_it(&bytes) => { std::thread::spawn(move || post(Msg::Moved(desk::moving::open(&services, &Files, &bytes).map(|o| o.toast())))); }
            Do::Open(bytes) => { std::thread::spawn(move || post(match desk::share::question(&services, &bytes) {
                Some(q) => Msg::Which(q, Parcel::new(bytes)),
                None => Msg::Taken(desk::share::open_file(&services, &Files, &bytes, false).map(Some)),
            })); }
            Do::Update => return self.news_button(),
            Do::Auto(on) => if on && self.news.leaving.is_none() { return self.news_msg(NewsMsg::Tick); },
            Do::News => self.over = Some(Over::News),
            Do::Issue => if let Err(e) = desk::visit(desk::settings::ISSUES) { return self.say(e); },
            Do::Licences => if let Err(e) = desk::visit(desk::settings::LICENCES) { return self.say(e); },
            // The engine may be busy with a device for a while.
            Do::Folder => { std::thread::spawn(move || { let home = services.engine().store.home().to_path_buf(); if let Err(e) = desk::reveal(&home) { load(services, Some(e)); } }); }
            Do::Report => { std::thread::spawn(move || saved(desk::report::write(&services, crate::news::VERSION), services)); }
            Do::Save => { std::thread::spawn(move || saved(desk::moving::save(&services), services)); }
            Do::Reset => { self.news.over = true; return self.update(Msg::Quit); }
            Do::Forget(id) => { std::thread::spawn(move || { let r = services.engine().store.remove_definition(&id); post(Msg::Taken(r.map(|_| None))); post(Msg::Refresh); }); }
            Do::Remove(id) => { std::thread::spawn(move || { let r = services.engine().store.remove_model(&id); post(Msg::Taken(r.map(|_| None))); }); }
        }
        Task::none()
    }
    fn icon(&mut self, e: desk::tray::Event) -> Task<Msg> {
        match e {
            desk::tray::Event::Open => self.show(None),
            desk::tray::Event::Start => { let services = self.services.clone(); std::thread::spawn(move || { let r = desk::startup::set(!desk::startup::on()).err(); load(services, r); }); Task::none() }
            desk::tray::Event::Quit => self.update(Msg::Quit),
            desk::tray::Event::Press => { self.clicks.press(self.panel.win.is_some()); Task::none() }
            desk::tray::Event::Click(icon) => if self.clicks.release() && self.panel.win.is_none() { self.show_panel(icon) } else { self.hide_panel() },
        }
    }

    pub fn view(&self, id: window::Id) -> Element<'_, Msg> {
        if let Some((w, page)) = &self.full && *w == id {
            let Some(f) = self.clients.get(page).and_then(|c| c.page.full()) else { return iced::widget::space().into() };
            return Element::<Event>::from(iced::widget::responsive(move |size| (f.view)(size))).map(Msg::Full);
        }
        if self.panel.win.as_ref().is_some_and(|w| w.id == id) { return self.view_panel(); }
        if self.main.as_ref().is_some_and(|w| w.id == id) { return self.view_main(); }
        iced::widget::space().into()
    }
    /// Ids that are on the grid, to forget pictures of others.
    fn listed(&mut self) -> Task<Msg> {
        let ids: HashSet<String> = self.desk.all().iter().map(|d| d.id.clone()).collect();
        self.tiles.retain(|k, _| ids.contains(&k.1));
        self.panel_listed()
    }
}
/// Some mice move a thousand times a second, and each move that gets through costs a new picture of the window.
/// Milliseconds between two that do.
static PACE: AtomicU64 = AtomicU64::new(7);
/// The last move that got through was in a window, so leaving it is news.
static INSIDE: AtomicBool = AtomicBool::new(false);
fn often() -> bool {
    static LAST: LazyLock<Mutex<Instant>> = LazyLock::new(|| Mutex::new(Instant::now()));
    let mut last = LAST.lock().unwrap();
    let yes = last.elapsed() >= Duration::from_millis(PACE.load(Relaxed));
    if yes { *last = Instant::now(); INSIDE.store(true, Relaxed); }
    yes
}
/// Reads the settings on a thread, and says something if there is something to say.
fn load(services: Arc<Services>, said: Option<String>) { std::thread::spawn(move || post(Msg::Set(Settings::load(&services), said))); }
/// Shows a file that was written, or says why there is none.
fn saved(file: Result<PathBuf>, services: Arc<Services>) {
    load(services, Some(match file { Ok(f) => { let _ = desk::reveal(&f); format!("Saved as {} in Downloads.", f.file_name().unwrap_or_default().to_string_lossy()) } Err(e) => e }));
}
/// The model files, for the part that shares them.
pub struct Files;
impl desk::share::Models for Files {
    fn file(&self, id: &str) -> Option<serde_json::Value> { scene::files::file(id) }
    fn shipped(&self, id: &str) -> Option<serde_json::Value> { scene::files::shipped(id) }
    fn check(&self, file: &serde_json::Value) -> Vec<String> { scene::files::check(file) }
    fn usable(&self, id: &str, of: &dyn Fn(&str) -> Option<serde_json::Value>, kind: &str) -> Result<()> { scene::files::usable(id, of, kind) }
}

pub fn bytes(c: iced::Color) -> [u8; 3] { let [r, g, b, _] = c.into_rgba8(); [r, g, b] }
fn dirs() -> Option<PathBuf> { Some(desktopus_core::store::Store::system().home().join("pictures")) }
static ICON: LazyLock<(Vec<u8>, u32)> = LazyLock::new(|| {
    let mut r = png::Decoder::new(std::io::Cursor::new(include_bytes!("../../../app/icons/128x128.png"))).read_info().expect("an icon");
    let mut px = vec![0; r.output_buffer_size()];
    let i = r.next_frame(&mut px).expect("an icon");
    (px, i.width)
});

#[cfg(test)]
mod tests;
