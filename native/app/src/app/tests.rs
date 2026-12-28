//! The whole window without a window: made-up devices, real pictures. They land in `target/tmp/window-*.png`.
use super::*;
use desktopus_core::{engine::Engine, hid::{Bus, Channel, Interface}, store::Store};
use kit::item::Item;
use kit::page::{Notice, Tab};
use kit::store::Memory;
use iced::Point;

struct NoBus;
impl Bus for NoBus {
    fn list(&self) -> Result<Vec<Interface>> { Ok(vec![]) }
    fn open(&self, _: &Interface) -> Result<Box<dyn Channel>> { Err("none".into()) }
}
struct Fake;
impl Source for Fake {
    fn list(&self) -> Result<Vec<Device>> {
        let d = |id: &str, kind: &str, name: &str, connection: &str, battery: Option<u8>, connected, quiet| Device { id: id.into(), kind: kind.into(), name: name.into(), connection: connection.into(), battery: battery.map(|percent| desktopus_core::model::Battery { percent, charging: false }), connected, quiet, ..Default::default() };
        Ok(vec![d("k", "keyboard", "Wooden 75", "USB cable", None, true, false), d("m", "mouse", "Swift F1", "2.4 GHz receiver", Some(34), true, false), d("c", "controller", "Round Pad", "Bluetooth", Some(80), true, false), d("s", "monitor", "Wide 27", "DisplayPort", None, false, false), d("w", "camera", "Little Eye", "USB cable", None, true, true)])
    }
    fn open(&self, _: &Device, _: &mut Cx) -> Box<dyn Page> { Box::new(Pretend(1600.0, false)) }
}
/// Real devices, but nobody talks to them.
struct Untouched(Arc<dyn Source>);
impl Source for Untouched {
    fn list(&self) -> Result<Vec<Device>> { self.0.list() }
    fn open(&self, _: &Device, _: &mut Cx) -> Box<dyn Page> { Box::new(Pretend(1600.0, false)) }
}
struct Pretend(f64, bool);
impl Page for Pretend {
    fn tabs(&self) -> Vec<Tab> { vec![Tab::new("a", "Settings").reset("Undo all", self.0 == 1600.0), Tab::new("b", "Lights").camera(0.4, 0.3)] }
    fn items(&self, tab: &str) -> Vec<Item> {
        if tab == "b" { return vec![Item::toggle("on", "Light", self.1)]; }
        vec![Item::slider("dpi", "Speed", self.0, 100.0..=12000.0, 50.0), Item::toggle("on", "Ripple control", self.1).note("Smooths the way at high speed.")]
    }
    fn quick(&self) -> Vec<Item> { self.items("a") }
    fn notice(&self, tab: &str) -> Option<Notice> { (tab == "b").then(|| Notice { text: "Only a cable can change this.".into(), action: Some("I know".into()) }) }
    fn event(&mut self, item: &str, e: Event, cx: &mut Cx) { match e { Event::Release(v) | Event::Slide(v) => self.0 = v, Event::Toggle(v) => { self.1 = v; cx.toast("Saved"); } _ => panic!("{item}") } }
    fn receive(&mut self, _: Mail, _: &mut Cx) {}
    fn unsaved(&self) -> bool { self.0 == 5.0 }
}

struct Test { app: App, mail: mpsc::UnboundedReceiver<Msg>, at: Instant }
impl Test {
    /// Runs until nothing moves and nobody owes an answer.
    fn settle(&mut self) {
        let end = Instant::now() + Duration::from_secs(60);
        let mut still = 0;
        while still < 6 {
            assert!(Instant::now() < end, "it never comes to rest");
            while let Ok(m) = self.mail.try_recv() { if !matches!(m, Msg::Untoast(_)) { let _ = self.app.update(m); } }
            self.at += Duration::from_millis(16);
            if self.app.busy() { let _ = self.app.update(Msg::Frame(self.at)); }
            still = if self.app.busy() || self.app.scanning { 0 } else { still + 1 };
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    fn picture(&mut self, name: &str) {
        self.settle();
        for (k, x) in &self.app.tiles { assert!(k.0 != Place::Home || self.app.stage.is_some() || x.picture.is_some(), "{} has no picture in {name}", k.1); }
        let w = self.app.main.as_ref().unwrap();
        self.shot(name, w.id, w.size);
    }
    fn shot(&self, name: &str, id: window::Id, size: Size) { kit::preview::save(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../../../desktopus-work/shots/window/{name}.png")), kit::preview::pixels(self.app.view(id), size, 1.5, iced::Color::WHITE)); }
    fn size(&mut self, w: f32, h: f32) { let id = self.app.main.as_ref().unwrap().id; let _ = self.app.update(Msg::Window(id, window::Event::Resized(Size::new(w, h)))); self.app.main.as_mut().unwrap().q = 1.5; }
    fn stage(&mut self, m: StageMsg) { let _ = self.app.update(Msg::Stage(m)); }
}

#[test]
fn the_window_from_start_to_end() {
    let mail = MAILBOX.1.lock().unwrap().take().unwrap();
    let dir = std::env::temp_dir().join(format!("desktopus-window-{}", std::process::id()));
    let services = Services::new(Engine::new(Box::new(NoBus), Store::new(dir.clone())), Memory::empty());
    let mut t = Test { app: App::new(services, vec![Arc::new(Fake)], None), mail, at: Instant::now() };
    let _ = t.app.show(None);
    t.size(1240.0, 820.0);
    t.picture("home-light");
    assert_eq!(t.app.shown().len(), 4);
    let _ = t.app.update(Msg::Dark);
    t.picture("home-dark");
    let _ = t.app.update(Msg::Over(Some(Over::Settings)));
    t.picture("settings");
    // A file for a device the app knows waits for a word, and can be taken away again.
    let mut f: serde_json::Value = serde_json::from_str(include_str!("../../../../core/devices/vortexseries-ignix-f7.json")).unwrap();
    (f["id"], f["name"]) = ("better-f7".into(), "Better F7".into());
    let own = |a: &App| a.services.engine().store.own_definitions().len();
    let until = |t: &mut Test, done: &dyn Fn(&App) -> bool| for _ in 0..500 { t.settle(); if done(&t.app) { return; } std::thread::sleep(Duration::from_millis(10)); };
    let _ = t.app.settings_event("device", Event::File("f.json".into(), f.to_string().into_bytes()));
    until(&mut t, &|a| a.over == Some(Over::Which));
    t.picture("which");
    assert_eq!(own(&t.app), 0, "nothing is taken before the answer");
    let _ = t.app.update(Msg::Use);
    until(&mut t, &|a| a.settings.files.len() == 1);
    assert!(own(&t.app) == 1 && t.app.over.is_none());
    let _ = t.app.settings_event("file-better-f7", Event::Pick("drop".into()));
    until(&mut t, &|a| a.settings.files.is_empty());
    assert_eq!(own(&t.app), 0);
    t.app.toast = None;
    let _ = t.app.update(Msg::Over(Some(Over::Add)));
    t.picture("add");
    let _ = t.app.update(Msg::Add("w".into()));
    assert!(t.app.over.is_none() && t.app.shown().len() == 5);
    let _ = t.app.update(Msg::Dark);

    // A device opens out of its card.
    let _ = t.app.update(Msg::Home(crate::home::HomeMsg::Open("m".into())));
    for _ in 0..400 { t.at += Duration::from_millis(16); let _ = t.app.update(Msg::Frame(t.at)); if t.app.stage.as_ref().unwrap().k > 0.4 { break; } std::thread::sleep(Duration::from_millis(8)); }
    let w = t.app.main.as_ref().unwrap();
    t.shot("opening", w.id, w.size);
    t.picture("stage-light");
    let page = t.app.stage.as_ref().unwrap().page;
    let _ = t.app.update(Msg::Item(Side::Stage, draw::Msg::Slide("dpi".into(), 3200.0)));
    let _ = t.app.update(Msg::Item(Side::Stage, draw::Msg::Release("dpi".into())));
    t.stage(StageMsg::Custom);
    t.picture("stage-customize");
    assert!(t.app.stage.as_ref().unwrap().items.iter().any(|i| i.id == "ai"));
    let _ = t.app.update(Msg::Item(Side::Stage, draw::Msg::Did("ai".into(), Event::Pick("copy".into()))));
    assert_eq!(t.app.toast.as_ref().unwrap().text, "Copied. Paste it to your AI assistant.");
    t.app.toast = None;
    t.stage(StageMsg::Tab("b".into()));
    assert!(!t.app.stage.as_ref().unwrap().custom, "a tab leads back to the settings");
    t.picture("stage-notice");
    t.stage(StageMsg::Step(1));
    t.picture("stage-next");
    assert!(!t.app.clients.contains_key(&page), "a page without unsaved work ends");
    let _ = t.app.update(Msg::Dark);
    t.size(760.0, 900.0);
    t.picture("stage-small");
    t.stage(StageMsg::Custom);
    t.picture("stage-small-customize");
    t.stage(StageMsg::Custom);
    t.size(1240.0, 820.0);
    t.stage(StageMsg::Close);
    t.settle();
    assert!(t.app.stage.is_none() && t.app.clients.is_empty());
    // One that is not connected opens too, and can be taken away and brought back.
    let _ = t.app.enter("s");
    let _ = t.app.update(Msg::Refresh);
    t.picture("stage-away");
    t.stage(StageMsg::Remove);
    t.picture("removed");
    assert_eq!(t.app.shown().len(), 4);
    let _ = t.app.update(Msg::Undo);
    assert_eq!(t.app.shown().len(), 5);
    let _ = t.app.update(Msg::Dark);

    // The panel over the tray icon.
    let _ = t.app.update(Msg::Icon(desk::tray::Event::Press));
    let _ = t.app.update(Msg::Icon(desk::tray::Event::Click([1700.0, 1040.0, 1724.0, 1080.0])));
    t.app.panel.win.as_mut().unwrap().q = 1.5;
    t.settle();
    let (id, _) = t.app.panel.win.as_ref().map(|w| (w.id, w.size)).unwrap();
    t.shot("tray", id, Size::new(416.0, 640.0));
    assert!(t.app.panel.page.is_some());
    // Another device changes what is in the panel, never how high it is.
    let high = t.app.panel.high;
    for (d, name) in [("m", "tray-mouse"), ("s", "tray-away"), ("k", "tray-keyboard")] {
        let _ = t.app.update(Msg::Tray(crate::panel::TrayMsg::Select(d.into())));
        assert!(t.app.busy(), "the settings appear softly");
        t.settle();
        assert_eq!(t.app.panel.high, high);
        t.shot(name, id, Size::new(416.0, high));
    }
    // The next press closes it, whatever the focus does.
    let _ = t.app.update(Msg::Icon(desk::tray::Event::Press));
    let _ = t.app.update(Msg::Window(id, window::Event::Unfocused));
    let _ = t.app.update(Msg::Icon(desk::tray::Event::Click([1700.0, 1040.0, 1724.0, 1080.0])));
    assert!(t.app.panel.win.is_none());

    // What a page still has to write outlives the window.
    let _ = t.app.enter("k");
    t.settle();
    let page = t.app.stage.as_ref().unwrap().page;
    let _ = t.app.with(page, |p, cx| p.event("dpi", Event::Release(5.0), cx));
    let main = t.app.main.as_ref().unwrap().id;
    let _ = t.app.update(Msg::Window(main, window::Event::CloseRequested));
    assert!(t.app.main.is_none() && t.app.clients.contains_key(&page));
    let _ = t.app.with(page, |p, cx| p.event("dpi", Event::Release(6.0), cx));
    assert!(t.app.clients.is_empty());
    let _ = std::fs::remove_dir_all(dir);
}

/// The devices of this computer, only looked at: `SHOW="U27G4XM,RØDE NT-USB Mini" DESKTOPUS_HOME=… cargo test -p desktopus-native real -- --ignored --nocapture`
/// The data folder should be a copy of the real one: an unknown mouse has to be read, and it stands still while it answers.
#[test]
#[ignore = "needs real devices"]
fn real_devices() {
    assert!(Store::elsewhere().is_some(), "DESKTOPUS_HOME must be a separate folder");
    let wanted = std::env::var("SHOW").unwrap_or_default();
    let mail = MAILBOX.1.lock().unwrap().take().unwrap();
    let services = Services::system();
    let [quick, slow] = pages_hid::sources(&services);
    let mut sources = vec![quick, pages_monitor::source(&services)];
    sources.extend(pages_media::sources(&services));
    sources.push(slow);
    if std::env::var_os("ONLY_LOOK").is_some() { sources = sources.into_iter().map(|s| Arc::new(Untouched(s)) as Arc<dyn Source>).collect(); }
    let mut t = Test { app: App::new(services, sources, None), mail, at: Instant::now() };
    let _ = t.app.show(None);
    t.size(1240.0, 820.0);
    t.settle();
    for d in t.app.shown() {
        println!("{} | {} | {} | connected {}", d.kind, d.name, d.connection, d.connected);
        if !wanted.split(',').any(|w| w == d.name) { continue; }
        let _ = t.app.enter(&d.id);
        let name = d.name.replace(' ', "-");
        // What it reads may take a while.
        let end = Instant::now() + Duration::from_secs(9);
        let (mut mails, mut frames) = (0, 0);
        while Instant::now() < end {
            let late = end - Instant::now() < Duration::from_secs(4);
            while let Ok(m) = t.mail.try_recv() { if late && matches!(m, Msg::Mail(..)) { mails += 1; } if !matches!(m, Msg::Untoast(_)) { let _ = t.app.update(m); } }
            t.at += Duration::from_millis(16);
            if t.app.busy() { frames += i32::from(late); let _ = t.app.update(Msg::Frame(t.at)); }
            std::thread::sleep(Duration::from_millis(8));
        }
        let s = t.app.stage.as_ref().unwrap();
        println!("  in its last 4 seconds: {mails} messages, {frames} frames");
        println!("  at rest: {} (waiting {}, stale {}, moving {}, k {}, home {})", !t.app.busy(), t.app.waiting, s.stale, s.moving, s.k, t.app.home_moves());
        let tabs: Vec<String> = t.app.clients[&s.page].page.tabs().iter().map(|x| x.id.to_string()).collect();
        for tab in tabs {
            let _ = t.app.tab(&tab);
            for _ in 0..90 { t.at += Duration::from_millis(16); let _ = t.app.update(Msg::Frame(t.at)); std::thread::sleep(Duration::from_millis(8)); }
            let w = t.app.main.as_ref().unwrap();
            t.shot(&format!("real-{name}-{tab}"), w.id, w.size);
        }
        t.stage(StageMsg::Close);
    }
    // The panel over the tray icon, for all but the mouse, which sticks while its settings are read.
    if wanted == "tray" {
        let _ = t.app.update(Msg::Icon(desk::tray::Event::Press));
        let _ = t.app.show_panel([1700.0, 1040.0, 1724.0, 1080.0]);
        let id = { let w = t.app.panel.win.as_mut().unwrap(); w.q = 1.5; w.id };
        let high = t.app.panel.high;
        for d in t.app.shown().into_iter().filter(|d| d.kind != "mouse") {
            let _ = t.app.update(Msg::Tray(crate::panel::TrayMsg::Select(d.id.clone())));
            let end = Instant::now() + Duration::from_secs(3);
            while Instant::now() < end {
                while let Ok(m) = t.mail.try_recv() { if !matches!(m, Msg::Untoast(_)) { let _ = t.app.update(m); } }
                t.at += Duration::from_millis(16);
                if t.app.busy() { let _ = t.app.update(Msg::Frame(t.at)); }
                std::thread::sleep(Duration::from_millis(8));
            }
            assert_eq!(t.app.panel.high, high);
            println!("  tray: {} settings", t.app.panel.items.len());
            t.shot(&format!("tray-real-{}", d.name.replace(' ', "-")), id, Size::new(416.0, high));
        }
    }
    for s in &t.app.desk.sources { s.settle(); }
}

/// How long the window needs for one move of the pointer and for one picture of itself.
#[test]
#[ignore = "measures, on a quiet computer"]
fn speed() {
    use iced::advanced::renderer::{Headless, Style};
    use iced_runtime::user_interface::{Cache, UserInterface};
    let mail = MAILBOX.1.lock().unwrap().take().unwrap();
    let services = Services::new(Engine::new(Box::new(NoBus), Store::new(std::env::temp_dir().join("desktopus-speed"))), Memory::empty());
    let mut t = Test { app: App::new(services, vec![Arc::new(Fake)], None), mail, at: Instant::now() };
    let _ = t.app.show(None);
    t.size(1240.0, 820.0);
    for name in ["home", "stage"] {
        t.settle();
        t.picture("speed");
        let w = t.app.main.as_ref().unwrap();
        let (id, size) = (w.id, w.size);
        let mut r = iced::futures::executor::block_on(<iced::Renderer as Headless>::new(kit::MEDIUM, 16.0.into(), None)).unwrap();
        let mut cache = Cache::default();
        let (mut build, mut moves, mut draw) = (0.0, 0.0, 0.0);
        const N: u32 = 100;
        for n in 0..N {
            let at = Instant::now();
            let mut ui = UserInterface::build(t.app.view(id), size, std::mem::take(&mut cache), &mut r);
            build += at.elapsed().as_secs_f64();
            let at = Instant::now();
            let p = Point::new(400.0 + n as f32, 460.0);
            let mut out = vec![];
            let _ = ui.update(&[iced::Event::Mouse(iced::mouse::Event::CursorMoved { position: p })], iced::mouse::Cursor::Available(p), &mut r, &mut iced::advanced::clipboard::Null, &mut out);
            moves += at.elapsed().as_secs_f64();
            let at = Instant::now();
            ui.draw(&mut r, &iced::Theme::Light, &Style { text_color: iced::Color::BLACK }, iced::mouse::Cursor::Available(p));
            draw += at.elapsed().as_secs_f64();
            cache = ui.into_cache();
        }
        println!("{name}: layout {:.2} ms, one move {:.3} ms, collecting shapes {:.2} ms", build * 1000.0 / f64::from(N), moves * 1000.0 / f64::from(N), draw * 1000.0 / f64::from(N));
        let _ = t.app.enter("k");
    }
}
