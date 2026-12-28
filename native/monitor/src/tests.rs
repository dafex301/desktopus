//! The pages against simulated monitors, made like those in core/tests/monitors.rs. No real monitor is asked anything.
use crate::page::{Monitor, Open};
use crate::{All, Pages, about, view, with};
use desktopus_core::engine::Engine;
use desktopus_core::hid::SystemBus;
use desktopus_core::monitor::{Fault, Feature::{self, *}, Info, Monitors, Screen, Screens};
use desktopus_core::store::Store;
use kit::iced::Size;
use kit::item::Kind;
use kit::page::{Ask, Page};
use kit::preview::{self, Desk};
use kit::store::Memory;
use kit::{Event, Item, Result, Services, Source, draw::State};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LIST: &str = "(prot(monitor)type(LCD)vcp(02 10 12 14(01 05 06 08 0B) 16 18 1A 60(0F 11 ) 62 87 8D)mccs_ver(2.2))";
struct Sim { info: Info, values: BTreeMap<Feature, (u16, u16)>, held: Vec<Feature>, broken: bool, silent: bool, /** After HDR is switched it gives no answer for this long. */ dark: Duration, until: Option<Instant>, writes: Vec<(Feature, u16)>, /** The gains of each preset. */ gains: BTreeMap<u16, [u16; 3]> }
type Shared = Arc<Mutex<Sim>>;
struct Table(Vec<Shared>);
struct Wire(Shared);
impl Screens for Table { fn list(&self) -> Result<Vec<Box<dyn Screen>>> { Ok(self.0.iter().map(|s| Box::new(Wire(s.clone())) as Box<dyn Screen>).collect()) } }
impl Screen for Wire {
    fn info(&self) -> Info { self.0.lock().unwrap().info.clone() }
    fn set_hdr(&mut self, on: bool) -> Result<()> { let mut s = self.0.lock().unwrap(); s.info.hdr = on; s.until = Some(Instant::now() + s.dark); s.values.insert(Brightness, (if on { 100 } else { 77 }, 100)); Ok(()) }
    fn capabilities(&mut self) -> std::result::Result<String, Fault> { Ok(LIST.into()) }
    fn get(&mut self, f: Feature) -> std::result::Result<(u16, u16), Fault> {
        let s = self.0.lock().unwrap();
        if s.silent || s.until.is_some_and(|t| Instant::now() < t) { return Err(Fault::Failed("no answer".into())); }
        s.values.get(&f).copied().ok_or(Fault::Unsupported)
    }
    fn set(&mut self, f: Feature, v: u16) -> std::result::Result<(), Fault> {
        let mut s = self.0.lock().unwrap();
        if s.silent || s.broken { return Err(Fault::Failed("The monitor does not answer".into())); }
        s.writes.push((f, v));
        if s.held.contains(&f) { return Ok(()); }
        s.values.get_mut(&f).ok_or(Fault::Unsupported)?.0 = v;
        // Each preset has its own gains, and changing one moves to the user preset.
        if f == Preset { if let Some(g) = s.gains.get(&v).copied() { for (f, v) in Feature::GAINS.into_iter().zip(g) { s.values.insert(f, (v, 100)); } } }
        if let Some(i) = Feature::GAINS.iter().position(|g| *g == f) {
            s.values.insert(Preset, (11, 11));
            let now = Feature::GAINS.map(|f| s.values[&f].0);
            s.gains.insert(11, now);
            debug_assert_eq!(now[i], v);
        }
        Ok(())
    }
}
fn sim(key: &str, name: &str, all: bool, area: [i32; 4]) -> Shared {
    let mut values = BTreeMap::from([(Brightness, (50, 100)), (Contrast, (40, 100))]);
    if all { values.extend([(Red, (50, 100)), (Green, (44, 100)), (Blue, (41, 100)), (Sharpness, (50, 100)), (Volume, (50, 100)), (Preset, (5, 11)), (Mute, (2, 2)), (Input, (15, 3))]); }
    let info = Info { key: key.into(), name: name.into(), maker: "AOC".into(), connection: "HDMI".into(), hdr: false, hdr_ready: false, built_in: false, in_use: true, area: Some(area) };
    Arc::new(Mutex::new(Sim { info, values, held: vec![], broken: false, silent: false, dark: Duration::ZERO, until: None, writes: vec![], gains: BTreeMap::from([(1, [48; 3]), (5, [50, 44, 41]), (11, [60, 61, 62])]) }))
}
const FULL_HD: [i32; 4] = [0, 0, 1920, 1080];

struct Room { desk: Desk, all: Arc<All>, sims: Vec<Shared> }
fn room(name: &str, sims: &[Shared]) -> Room {
    let home = PathBuf::from(format!("D:/Project/desktopus-work/tmp/monitor-{}-{name}", std::process::id()));
    let home = if home.parent().unwrap().exists() { home } else { std::env::temp_dir().join(home.file_name().unwrap()) };
    let _ = std::fs::remove_dir_all(&home);
    let services = Services::new(Engine::new(Box::new(SystemBus), Store::new(home.clone())), Memory::empty());
    let mut m = Monitors::new(Box::new(Table(sims.to_vec())), &Store::new(home));
    m.pause = Duration::ZERO;
    Room { desk: Desk::new(services.clone()), all: with(&services, m, Duration::from_millis(300), Duration::from_millis(20)), sims: sims.to_vec() }
}
impl Room {
    fn open(&mut self) -> Monitor {
        self.all.list().unwrap();
        let info = self.all.info(&self.sims[0].lock().unwrap().info.key).unwrap();
        let all = self.all.clone();
        // The window gives nothing of an old page to the next one.
        let asks = std::mem::take(&mut self.desk.asks);
        self.desk = Desk::new(self.all.services.clone());
        self.desk.asks = asks;
        let mut p = self.desk.with(false, |cx| Monitor::new(all, info, cx));
        assert!(self.desk.until(&mut p, 3000, |p| p.items("picture").iter().all(|i| i.id != "reading")));
        p
    }
    fn until(&mut self, p: &mut Monitor, done: impl Fn(&dyn Page) -> bool) { assert!(self.desk.until(p, 4000, done), "never"); }
    /// Until all jobs of this monitor are done and their answers arrived.
    fn calm(&mut self, p: &mut Monitor) {
        for _ in 0..4 { let key = self.sims[0].lock().unwrap().info.key.clone(); self.all.queue(&key).idle(); self.desk.until(p, 15, |_| false); }
    }
    fn act(&mut self, p: &mut Monitor, item: &str, e: Event) { self.desk.event(p, item, e); }
    fn press(&mut self, p: &mut Monitor, what: &str) { self.act(p, "full", Event::Own(what.into(), vec![])); }
    fn move_to(&mut self, p: &mut Monitor, what: &str, v: f32) { self.act(p, "full", Event::Own(what.into(), vec![v])); }
    fn now(&self, f: Feature) -> u16 { self.sims[0].lock().unwrap().values[&f].0 }
    fn writes(&self) -> Vec<(Feature, u16)> { self.sims[0].lock().unwrap().writes.clone() }
    fn toasts(&self) -> Vec<String> { self.desk.asks.iter().filter_map(|a| if let Ask::Toast(t) = a { Some(t.clone()) } else { None }).collect() }
}
fn item(p: &dyn Page, tab: &str, id: &str) -> Option<Item> { p.items(tab).into_iter().find(|i| i.id == id) }
fn value(p: &dyn Page, id: &str) -> f64 { match item(p, "picture", id).unwrap().kind { Kind::Slider { value, .. } => value, _ => panic!("no slider") } }
fn title(p: &Monitor) -> String { p.card().unwrap().1.title }
fn pick(s: &str) -> Event { Event::Pick(s.into()) }
fn labels(i: &Item) -> Vec<String> { match &i.kind { Kind::Actions(a) => a.iter().map(|a| a.label.clone()).collect(), Kind::Segmented { options, .. } | Kind::Select { options, .. } => options.iter().map(|o| o.label.clone()).collect(), _ => vec![] } }

// ---- the page, as in tests/media.test.mjs ----
#[test]
fn a_slider_shows_every_value_but_sends_few() {
    let mut r = room("few", &[sim("a", "A", false, FULL_HD)]);
    let mut p = r.open();
    for v in 51..=90 { r.act(&mut p, "brightness", Event::Slide(v as f64)); assert_eq!(value(&p, "brightness"), v as f64); }
    r.act(&mut p, "brightness", Event::Release(90.0));
    r.act(&mut p, "contrast", Event::Slide(30.0));
    r.calm(&mut p);
    assert_eq!(r.writes(), [(Brightness, 90), (Contrast, 30)]);
}
#[test]
fn hdr_turns_off_from_the_page_and_the_settings_are_read_again() {
    let s = sim("a", "A", true, FULL_HD);
    { let mut s = s.lock().unwrap(); s.info.hdr = true; s.info.hdr_ready = true; }
    let mut r = room("hdr", &[s]);
    let mut p = r.open();
    assert!(matches!(item(&p, "picture", "hdr").unwrap().kind, Kind::Toggle(true)));
    assert_eq!(p.notice("picture").unwrap().action.unwrap(), "Turn HDR off");
    assert_eq!(p.status().unwrap(), "HDMI, HDR on");
    r.desk.with(false, |cx| p.agree("picture", cx));
    r.until(&mut p, |p| p.notice("picture").is_none() && value(p, "brightness") == 77.0);
    assert!(matches!(item(&p, "picture", "hdr").unwrap().kind, Kind::Toggle(false)));
    assert!(r.toasts().contains(&"HDR is off.".into()) && r.desk.asks.contains(&Ask::Refresh));
}
fn hdr(on: bool) -> Shared { let s = sim("a", "A", true, FULL_HD); { let i = &mut s.lock().unwrap().info; (i.hdr, i.hdr_ready) = (on, true); } s }
#[test]
fn a_screen_that_is_dark_while_hdr_changes_is_waited_for() {
    let mut r = room("dark", &[hdr(false)]);
    let mut p = r.open();
    r.sims[0].lock().unwrap().dark = Duration::from_millis(120);
    r.act(&mut p, "hdr", Event::Toggle(true));
    let adjusting = |p: &dyn Page| p.notice("picture").is_some_and(|n| n.action.is_none() && n.text.starts_with("The monitor is adjusting"));
    r.until(&mut p, adjusting);
    // Nothing can be moved meanwhile, also on a page that opens now.
    assert!(item(&p, "picture", "hdr").unwrap().disabled && p.quick_notice().is_some());
    let (all, info) = (r.all.clone(), r.all.info("a").unwrap());
    let mut late = r.desk.with(true, |cx| Monitor::new(all, info, cx));
    assert!(r.desk.until(&mut late, 3000, |p| p.quick().len() == 2), "never");
    drop(late);
    let mut p = r.open();
    assert!(!adjusting(&p) && p.status().unwrap().ends_with("HDR on"));
    // One that stays silent is told so in the end.
    r.sims[0].lock().unwrap().dark = Duration::from_secs(60);
    r.act(&mut p, "hdr", Event::Toggle(false));
    r.until(&mut p, |p| p.notice("picture").is_some_and(|n| n.action.as_deref() == Some("Try again")));
}
#[test]
fn what_hdr_locks_cannot_be_moved() {
    let mut r = room("locked", &[hdr(true)]);
    let mut p = r.open();
    let off = |p: &Monitor, tab, id| item(p, tab, id).unwrap().disabled;
    assert!(["brightness", "contrast", "scene"].iter().all(|i| off(&p, "picture", i)) && off(&p, "color", "red") && !off(&p, "picture", "hdr") && !off(&p, "sound", "volume"));
    r.act(&mut p, "brightness", Event::Slide(20.0));
    r.act(&mut p, "scene", pick("Night"));
    r.calm(&mut p);
    assert!(r.writes().is_empty());
    assert_eq!(p.quick().iter().map(|i| (i.id.as_str(), i.disabled)).collect::<Vec<_>>(), [("scene", true), ("hdr", false)]);
    // Another maker's monitor stays free until it shows that it keeps its value.
    let s = hdr(true);
    { let mut s = s.lock().unwrap(); s.info.maker = "Other".into(); s.held = vec![Brightness]; }
    let mut r = room("locked-other", &[s]);
    let mut p = r.open();
    assert!(!off(&p, "picture", "brightness"));
    r.act(&mut p, "contrast", Event::Slide(60.0));
    r.act(&mut p, "brightness", Event::Slide(20.0));
    r.calm(&mut p);
    assert!(off(&p, "picture", "brightness") && !off(&p, "picture", "contrast"));
    assert_eq!((r.now(Contrast), value(&p, "brightness")), (60, 50.0));
}
#[test]
fn a_failed_write_goes_back_to_what_the_monitor_holds() {
    let mut r = room("failed", &[sim("a", "A", false, FULL_HD)]);
    let mut p = r.open();
    r.sims[0].lock().unwrap().silent = true;
    r.act(&mut p, "brightness", Event::Slide(80.0));
    assert_eq!(value(&p, "brightness"), 80.0);
    r.until(&mut p, |p| value(p, "brightness") == 50.0);
    assert_eq!(r.toasts().len(), 1);
    r.calm(&mut p);
    assert_eq!(r.toasts().len(), 2, "the monitor was read again, and still does not answer");
}
#[test]
fn a_value_the_monitor_keeps_is_shown_with_the_reason() {
    let mut r = room("kept", &[sim("a", "A", false, FULL_HD)]);
    r.sims[0].lock().unwrap().held = vec![Contrast];
    let mut p = r.open();
    r.act(&mut p, "contrast", Event::Slide(90.0));
    r.until(&mut p, |p| !item(p, "picture", "contrast").unwrap().note.is_empty());
    assert_eq!(value(&p, "contrast"), 40.0);
    assert!(item(&p, "picture", "contrast").unwrap().note.starts_with("The monitor kept 40%. Its picture mode"));
}
#[test]
fn leaving_in_the_middle_of_show_before_brings_the_users_values_back() {
    let mut r = room("leave", &[sim("a", "A", false, FULL_HD)]);
    let mut p = r.open();
    r.act(&mut p, "brightness", Event::Slide(70.0));
    r.calm(&mut p);
    assert_eq!(r.now(Brightness), 70);
    r.act(&mut p, "compare", pick("compare"));
    drop(p);
    r.all.queue("a").idle();
    assert_eq!(r.writes(), [(Brightness, 70), (Brightness, 50), (Brightness, 70)]);
    // The next page starts from there, and "Show before" still knows the first values.
    let mut p = r.open();
    assert_eq!(value(&p, "brightness"), 70.0);
    r.act(&mut p, "compare", pick("compare"));
    r.until(&mut p, |p| value(p, "brightness") == 50.0);
    assert_eq!(labels(&item(&p, "picture", "compare").unwrap()), ["Back to your changes"]);
    // The program ends while the page is open.
    Pages(r.all.clone()).settle();
    assert_eq!(r.now(Brightness), 70);
}
#[test]
fn scenes_are_picked_saved_and_removed() {
    let mut r = room("scenes", &[sim("a", "A", true, FULL_HD)]);
    let mut p = r.open();
    r.act(&mut p, "scene", pick("Night"));
    assert!(item(&p, "picture", "brightness").unwrap().disabled);
    r.calm(&mut p);
    assert_eq!((r.now(Brightness), value(&p, "brightness")), (15, 15.0));
    let chosen = |p: &dyn Page| match item(p, "picture", "scene").unwrap().kind { Kind::Looks { value, options } => (value, options.len()), _ => panic!() };
    assert_eq!(chosen(&p), ("Night".into(), 5));
    r.act(&mut p, "save", Event::Submit("night".into()));
    r.calm(&mut p);
    assert_eq!(r.toasts(), ["A ready-made scene already has this name"]);
    r.act(&mut p, "save", Event::Submit("Late work".into()));
    r.calm(&mut p);
    assert_eq!(chosen(&p), ("Late work".into(), 6));
    // In the tray all are one click away, the user's own first.
    assert_eq!(p.quick().iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["scene"]);
    assert_eq!(labels(&p.quick()[0])[..2], ["Late work", "Day"]);
    assert!(matches!(&p.quick()[0].kind, Kind::Segmented { value, .. } if value == "Late work"));
    r.act(&mut p, "contrast", Event::Slide(60.0));
    assert_eq!(chosen(&p).0, "");
    assert!(matches!(&p.quick()[0].kind, Kind::Segmented { value, .. } if value.is_empty()));
    r.act(&mut p, "remove", pick("Late work"));
    r.until(&mut p, |p| matches!(item(p, "picture", "scene").unwrap().kind, Kind::Looks { options, .. } if options.len() == 5));
    r.calm(&mut p);
    r.desk.with(false, |cx| p.reset("picture", cx));
    r.calm(&mut p);
    assert_eq!([Brightness, Contrast, Preset, Red].map(|f| r.now(f)), [50, 40, 5, 50]);
    assert_eq!(r.toasts().last().unwrap(), "Original values restored.");
}
#[test]
fn a_preset_brings_its_own_gains() {
    let mut r = room("preset", &[sim("a", "A", true, FULL_HD)]);
    let mut p = r.open();
    r.act(&mut p, "preset", pick("11"));
    r.calm(&mut p);
    let red = |p: &dyn Page| match item(p, "color", "red").unwrap().kind { Kind::Slider { value, .. } => value, _ => panic!() };
    assert_eq!(red(&p), 60.0);
}
#[test]
fn brightness_goes_to_all_monitors_together_but_not_from_the_guide() {
    let (a, b) = (sim("a", "A", false, FULL_HD), sim("b", "B", false, FULL_HD));
    b.lock().unwrap().values.insert(Brightness, (10, 200));
    let mut r = room("together", &[a, b.clone()]);
    let mut p = r.open();
    r.act(&mut p, "together", Event::Toggle(true));
    r.act(&mut p, "brightness", Event::Slide(30.0));
    r.calm(&mut p);
    assert_eq!((r.now(Brightness), b.lock().unwrap().values[&Brightness].0), (30, 60));
    b.lock().unwrap().held = vec![Brightness];
    r.act(&mut p, "brightness", Event::Slide(40.0));
    r.calm(&mut p);
    assert_eq!(r.toasts(), ["B did not take the new brightness."]);
    b.lock().unwrap().held.clear();
    r.act(&mut p, "guide", pick("start"));
    r.press(&mut p, "next");
    r.move_to(&mut p, "brightness", 70.0);
    r.calm(&mut p);
    assert_eq!((r.now(Brightness), b.lock().unwrap().values[&Brightness].0), (70, 60));
}
#[test]
fn the_input_goes_back_unless_it_is_kept() {
    let mut r = room("input", &[sim("a", "A", true, FULL_HD)]);
    let mut p = r.open();
    assert_eq!(p.tabs().iter().map(|t| t.id).collect::<Vec<_>>(), ["picture", "color", "sound", "input", "calibrate"]);
    r.act(&mut p, "input", pick("17"));
    assert_eq!(labels(&item(&p, "input", "switch").unwrap()), ["Switch to HDMI 1", "Cancel"]);
    r.act(&mut p, "switch", pick("no"));
    assert!(item(&p, "input", "switch").is_none() && r.writes().is_empty());
    let go = |r: &mut Room, p: &mut Monitor| { r.act(p, "input", pick("17")); r.act(p, "switch", pick("yes")); r.until(p, |p| p.tabs().len() == 1); };
    go(&mut r, &mut p);
    assert_eq!((p.items("input")[0].id.as_str(), r.now(Input)), ("waiting", 17));
    r.until(&mut p, |p| p.tabs().len() == 5);
    assert_eq!(r.now(Input), 15);
    assert_eq!(r.toasts(), ["Nobody confirmed the new input, so Desktopus switched back."]);
    go(&mut r, &mut p);
    r.act(&mut p, "waiting", pick("keep"));
    r.until(&mut p, |p| p.tabs().len() == 5);
    std::thread::sleep(Duration::from_millis(400));
    r.calm(&mut p);
    assert_eq!((r.now(Input), r.toasts().last().unwrap().as_str()), (17, "HDMI 1 stays on."));
    // The program ends before the clock does.
    r.act(&mut p, "input", pick("15"));
    r.act(&mut p, "switch", pick("yes"));
    r.until(&mut p, |p| p.tabs().len() == 1);
    Pages(r.all.clone()).settle();
    assert_eq!(r.now(Input), 17);
}
#[test]
fn the_list_and_a_monitor_that_does_not_answer() {
    let (a, b) = (sim("a", "24G4", true, FULL_HD), sim("b", "Something", false, FULL_HD));
    { let mut b = b.lock().unwrap(); b.info.maker = String::new(); b.info.in_use = false; }
    a.lock().unwrap().silent = true;
    let mut r = room("list", &[a.clone(), b.clone()]);
    let list = Pages(r.all.clone()).list().unwrap();
    assert_eq!(list.iter().map(|d| (d.id.as_str(), d.words.as_deref(), d.connection.as_str(), d.model3d.as_deref())).collect::<Vec<_>>(), [("monitor:a", Some("AOC"), "HDMI", Some("aoc-24g4")), ("monitor:b", Some("Something"), "Not in use", None)]);
    let mut p = r.open();
    assert!(p.notice("picture").unwrap().text.contains("DDC/CI") && p.items("picture").is_empty());
    // Test pictures need no answer, the guide does.
    assert_eq!(p.items("calibrate").iter().map(|i| i.id.as_str()).collect::<Vec<_>>(), ["tests"]);
    a.lock().unwrap().silent = false;
    r.desk.with(false, |cx| p.agree("picture", cx));
    r.until(&mut p, |p| item(p, "picture", "brightness").is_some());
    assert_eq!(value(&p, "brightness"), 50.0);
    let built_in = Info { connection: String::new(), ..a.lock().unwrap().info.clone() };
    assert_eq!(about(&built_in), "Built in");
}

// ---- the guide ----
#[test]
fn the_guide_puts_everything_back_even_after_a_crash() {
    let mut r = room("back", &[sim("a", "A", true, FULL_HD)]);
    let first = r.sims[0].lock().unwrap().values.clone();
    let gains = r.sims[0].lock().unwrap().gains.clone();
    let mut p = r.open();
    assert!(p.full().is_none());
    r.act(&mut p, "guide", pick("start"));
    assert_eq!((title(&p).as_str(), p.full().unwrap().screen), ("Before you start", Some(FULL_HD)));
    assert!(r.writes().is_empty() && r.all.services.memory.get("calibrate:a").is_null());
    r.act(&mut p, "full", pick("right"));
    r.press(&mut p, "dark");
    r.calm(&mut p);
    assert_eq!((title(&p).as_str(), r.now(Brightness)), ("Brightness", 20));
    let kept = r.all.services.memory.get("calibrate:a");
    assert_eq!(kept["values"][0]["brightness"], 50);
    // Settings of the guide's memory do not grow with later changes, and the slider sends its last value.
    for v in 21..=35 { r.move_to(&mut p, "brightness", v as f32); }
    r.calm(&mut p);
    assert_eq!((r.now(Brightness), r.writes().len()), (35, 2));
    assert_eq!(r.all.services.memory.get("calibrate:a"), kept);
    for _ in 0..2 { r.act(&mut p, "full", pick("right")); }
    assert_eq!(title(&p), "White");
    r.press(&mut p, "preset 11");
    r.calm(&mut p);
    r.move_to(&mut p, "green", 55.0);
    r.calm(&mut p);
    // Escape: nothing is asked, and the way back stays, also for a page after a crash.
    r.act(&mut p, "full", pick("close"));
    assert!(p.full().is_none());
    drop(p);
    let mut p = r.open();
    let left = item(&p, "calibrate", "unfinished").unwrap();
    assert_eq!(left.note, "Color preset: 6500 K, normal to User 1\nBrightness: 50% to 35%\nRed: 50% to 60%\nGreen: 44% to 55%\nBlue: 41% to 62%");
    r.act(&mut p, "unfinished", pick("back"));
    r.calm(&mut p);
    assert!(item(&p, "calibrate", "unfinished").is_none() && r.all.services.memory.get("calibrate:a").is_null());
    assert_eq!(r.sims[0].lock().unwrap().values, first);
    assert_eq!(r.sims[0].lock().unwrap().gains, gains, "also the gains of the user preset");
    assert!(r.writes().iter().all(|w| crate::guide::TOUCHED.contains(&w.0)));
}
#[test]
fn a_skipped_step_changes_nothing_and_the_end_keeps_or_saves() {
    let mut r = room("skip", &[sim("a", "A", false, FULL_HD)]);
    let mut p = r.open();
    r.act(&mut p, "guide", pick("start"));
    r.act(&mut p, "full", pick("right"));
    r.move_to(&mut p, "brightness", 80.0);
    r.press(&mut p, "skip");
    assert_eq!(title(&p), "Black level");
    r.calm(&mut p);
    assert_eq!(r.now(Brightness), 50);
    r.press(&mut p, "patches light");
    assert_eq!(title(&p), "Contrast");
    r.move_to(&mut p, "contrast", 65.0);
    r.calm(&mut p);
    for _ in 0..9 { r.act(&mut p, "full", pick("right")); }
    let (_, card) = p.card().unwrap();
    assert_eq!((card.title.as_str(), card.lines, card.step + 1), ("Finished", vec!["Contrast: 40% to 65%".to_string()], card.steps));
    r.press(&mut p, "name day");
    r.press(&mut p, "save");
    r.calm(&mut p);
    assert_eq!(p.card().unwrap().1.word, "A ready-made scene already has this name");
    r.press(&mut p, "name My desk");
    r.press(&mut p, "save");
    r.calm(&mut p);
    assert!(p.open.is_none() && r.toasts().contains(&"Saved as My desk.".into()));
    assert!(item(&p, "calibrate", "unfinished").is_none() && r.now(Contrast) == 65);
}
#[test]
fn the_guide_turns_hdr_off_first_and_on_again() {
    let s = sim("a", "A", true, FULL_HD);
    { let mut s = s.lock().unwrap(); s.info.hdr = true; s.info.hdr_ready = true; }
    let mut r = room("guide-hdr", &[s]);
    let mut p = r.open();
    r.act(&mut p, "guide", pick("start"));
    assert_eq!((title(&p).as_str(), p.card().unwrap().1.choices[0].label.as_str()), ("HDR is on", "Turn HDR off"));
    r.press(&mut p, "hdr");
    r.calm(&mut p);
    assert_eq!(title(&p), "Before you start");
    r.press(&mut p, "next");
    r.move_to(&mut p, "brightness", 30.0);
    r.calm(&mut p);
    assert_eq!(item(&p, "calibrate", "unfinished").unwrap().note, "Brightness: 77% to 30%\nHDR: on to off");
    r.press(&mut p, "back");
    r.calm(&mut p);
    assert!(r.writes().ends_with(&[(Brightness, 77)]));
    assert!(r.sims[0].lock().unwrap().info.hdr && r.all.services.memory.get("calibrate:a").is_null());
}
#[test]
fn the_other_monitor_shows_its_values_and_can_be_copied() {
    let (a, b) = (sim("a", "A", true, FULL_HD), sim("b", "B", true, FULL_HD));
    b.lock().unwrap().values.insert(Brightness, (30, 200));
    let mut r = room("match", &[a, b.clone()]);
    let mut p = r.open();
    r.act(&mut p, "guide", pick("start"));
    for _ in 0..7 { r.press(&mut p, "next"); }
    assert_eq!(title(&p), "Match your monitors");
    r.all.queue("b").idle();
    r.calm(&mut p);
    assert_eq!(p.card().unwrap().1.lines, ["B: brightness 15%, red 50%, green 44%, blue 41%"]);
    r.press(&mut p, "copy b");
    r.calm(&mut p);
    assert_eq!(r.now(Brightness), 15);
    assert!(b.lock().unwrap().writes.is_empty());
}
#[test]
fn test_pictures_go_on_with_a_click_and_the_hint_fades() {
    let mut r = room("tests", &[sim("a", "A", false, FULL_HD)]);
    let mut p = r.open();
    r.act(&mut p, "tests", pick("tests"));
    let at = |p: &Monitor| match p.open { Some(Open::Test { at, hint, .. }) => Some((at, hint > 0.0)), _ => None };
    assert_eq!(at(&p), Some((0, true)));
    r.press(&mut p, "next");
    r.act(&mut p, "full", pick("right"));
    r.act(&mut p, "full", pick("left"));
    assert_eq!(at(&p), Some((1, true)));
    // About five seconds, and more on a slow computer.
    for _ in 0..40 { if at(&p) == Some((1, false)) { break; } r.desk.until(&mut p, 500, |_| false); }
    assert_eq!(at(&p), Some((1, false)));
    for _ in 0..20 { r.press(&mut p, "next"); }
    assert!(p.full().is_none() && r.writes().is_empty());
}

// ---- pictures to look at ----
fn shot(name: &str, picture: (u32, u32, Vec<u8>)) { preview::save(&PathBuf::from("D:/Project/desktopus-work/shots/pages-monitor").join(format!("{name}.png")), picture); }
fn covers(p: &Monitor, w: u32, h: u32, scale: f32) -> (u32, u32, Vec<u8>) {
    let size = Size::new(w as f32 / scale, h as f32 / scale);
    preview::pixels((p.full().unwrap().view)(size), size, scale, kit::iced::Color::BLACK)
}
#[test]
fn draws_every_tab() {
    if !PathBuf::from("D:/Project/desktopus-work/shots").exists() { return; }
    let (a, b) = (sim("a", "24G4", true, FULL_HD), sim("b", "U27G4XM", true, FULL_HD));
    let mut r = room("draw", &[a, b]);
    let mut p = r.open();
    r.act(&mut p, "contrast", Event::Slide(55.0));
    r.calm(&mut p);
    r.act(&mut p, "guide", pick("start"));
    r.press(&mut p, "next");
    r.press(&mut p, "bright");
    r.act(&mut p, "full", pick("close"));
    r.calm(&mut p);
    r.act(&mut p, "input", pick("17"));
    for dark in [false, true] {
        let mode = if dark { "dark" } else { "light" };
        for t in p.tabs() { shot(&format!("{}-{mode}", t.id), preview::panel(&p, t.id, &State::default(), "#5FA88A", dark, if t.id == "picture" { 1240.0 } else { 700.0 })); }
        let ask = view::countdown("Do you see the picture from HDMI 1?".into(), 9.4);
        let t = kit::Theme::device("#5FA88A", dark);
        shot(&format!("countdown-{mode}"), preview::pixels(kit::draw::items(t, &[ask], &State::default(), 408.0), Size::new(440.0, 200.0), 1.5, t.panel));
    }
}
#[test]
fn draws_every_step() {
    if !PathBuf::from("D:/Project/desktopus-work/shots").exists() { return; }
    for (kind, all) in [("all", true), ("few", false)] {
        for (w, h, scale) in [(1920, 1080, 1.0), (2560, 1440, 1.25)] {
            let area = [0, 0, w as i32, h as i32];
            let mut sims = vec![sim("a", "24G4", all, area)];
            if all { sims.push(sim("b", "U27G4XM", true, FULL_HD)); }
            let mut r = room(&format!("steps-{kind}-{h}"), &sims);
            let mut p = r.open();
            r.act(&mut p, "guide", pick("start"));
            let mut n = 0;
            loop {
                r.calm(&mut p);
                if all { r.all.queue("b").idle(); r.calm(&mut p); }
                let name = title(&p).to_lowercase().replace(' ', "-");
                shot(&format!("{kind}-{h}-{n}-{name}"), covers(&p, w, h, scale));
                if name == "gamma" { lines_are_exact(&covers(&p, w, h, scale)); }
                if name == "brightness" { r.move_to(&mut p, "brightness", 33.0); r.calm(&mut p); }
                if name == "black-level" { r.press(&mut p, "patches light"); shot(&format!("{kind}-{h}-{n}-contrast"), covers(&p, w, h, scale)); }
                if name == "white" { r.press(&mut p, "preset 11"); r.calm(&mut p); r.move_to(&mut p, "red", 58.0); }
                if name == "finished" { break; }
                r.press(&mut p, "next");
                n += 1;
            }
            assert_eq!(n + 1, p.card().unwrap().1.steps);
            r.act(&mut p, "full", pick("close"));
            if all && h == 1080 {
                r.act(&mut p, "tests", pick("tests"));
                for i in 0..crate::picture::TESTS.len() { shot(&format!("test-{i:02}"), covers(&p, w, h, scale)); r.press(&mut p, "next"); }
            }
        }
    }
}
/// Also after the renderer: rows of real pixels take turns between black and white without anything between.
fn lines_are_exact((w, h, px): &(u32, u32, Vec<u8>)) {
    let at = |x: u32, y: u32| px[((y * w + x) * 4) as usize];
    let x = (w - (w * 86 / 100).min(if *w > 2000 { 1875 } else { 1500 })) / 2 + 20;
    let runs = (0..h - 40).filter(|y| (0..40).all(|i| at(x, y + i) == if i % 2 == 0 { 0 } else { 255 })).count();
    assert!(runs > 20, "{runs}");
}
