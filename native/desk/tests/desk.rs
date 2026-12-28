//! The list of devices and the settings.
use desk::gather::{Desk, gather, list, same};
use desk::settings::{Do, Settings, mode};
use desktopus_core::{engine::Engine, hid::{Bus, Channel, Interface}, store::Store};
use kit::page::Mail;
use kit::{Cx, Device, Event, Item, Kind, Page, Result, Services, Source, Tab, preview, store::Memory};
use serde_json::json;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{Arc, Mutex};

fn device(kind: &str, name: &str) -> Device { Device { id: name.into(), kind: kind.into(), name: name.into(), connected: true, ..Default::default() } }
fn names(list: &[&Device]) -> Vec<String> { list.iter().map(|d| d.name.clone()).collect() }

#[test]
fn one_product_gets_one_card() {
    let cam = device("webcam", "OBSBOT Meet 2");
    let sound = Device { also: Some("Focusrite USB Audio".into()), ..device("interface", "Scarlett Solo 3rd Gen") };
    let quiet = |mics: &[&str]| {
        let studio = [cam.clone()].into_iter().chain(mics.iter().map(|m| device("mic", m))).collect();
        let all = gather(vec![Some(vec![]), Some(vec![]), Some(vec![sound.clone()]), Some(studio)], &BTreeMap::new(), &[]);
        let mut out: Vec<String> = all.into_iter().filter(|d| d.quiet).map(|d| d.name).collect();
        out.sort();
        out
    };
    assert_eq!(quiet(&["OBSBOT Meet 2 Audio", "RØDE NT-USB Mini", "Focusrite USB Audio"]), ["Focusrite USB Audio", "OBSBOT Meet 2 Audio"]);
    // Without another microphone it is the one people look for.
    assert!(quiet(&["OBSBOT Meet 2 Audio"]).is_empty());
    assert_eq!(quiet(&["obsbot meet 2 stream camera Microphone", "Other"]), ["obsbot meet 2 stream camera Microphone"]);
    assert!(quiet(&["OBSBOT Meet 2 Audiophile", "Other"]).is_empty(), "only whole words");
}

#[test]
fn a_plain_usb_entry_of_a_microphone_is_left_out() {
    assert!(same("RØDE NT-USB Mini", "Microphone (RODE NT-USB Mini)") && !same("USB", "USB Mouse"));
    let usb = Device { quiet: true, ..device("other", "RODE NT-USB Mini") };
    let all = gather(vec![Some(vec![usb, device("mouse", "M")]), Some(vec![device("mic", "RØDE NT-USB Mini"), device("keyboard", "K")])], &BTreeMap::new(), &[]);
    assert_eq!(all.iter().map(|d| (d.name.as_str(), d.source)).collect::<Vec<_>>(), [("K", 1), ("M", 0), ("RØDE NT-USB Mini", 1)], "sorted by kind");
}

struct NoBus;
impl Bus for NoBus {
    fn list(&self) -> Result<Vec<Interface>> { Ok(vec![]) }
    fn open(&self, _: &Interface) -> Result<Box<dyn Channel>> { Err("there is nothing".into()) }
}
/// Lists whatever the test puts into it.
struct Fake(Mutex<Result<Vec<Device>>>);
impl Source for Fake {
    fn list(&self) -> Result<Vec<Device>> { self.0.lock().unwrap().clone() }
    fn open(&self, d: &Device, _: &mut Cx) -> Box<dyn Page> { Box::new(Shown(vec![Item::text("name", "Name", &d.name)])) }
}
struct Shown(Vec<Item>);
impl Page for Shown {
    fn tabs(&self) -> Vec<Tab> { vec![Tab::new("all", "All")] }
    fn items(&self, _: &str) -> Vec<Item> { self.0.clone() }
    fn event(&mut self, _: &str, _: Event, _: &mut Cx) {}
    fn receive(&mut self, _: Mail, _: &mut Cx) {}
}
fn services() -> Arc<Services> { Services::new(Engine::new(Box::new(NoBus), Store::new(std::env::temp_dir().join("desktopus-desk-none"))), Memory::empty()) }

/// One whole round. Gives what went wrong.
fn look(desk: &mut Desk) -> Vec<String> {
    let answers = Mutex::new(vec![]);
    list(&desk.sources, |n, l| answers.lock().unwrap().push((n, l)));
    desk.begin();
    answers.into_inner().unwrap().into_iter().filter_map(|(n, l)| desk.take(n, l).0).collect()
}
#[test]
fn remembered_devices_are_there_at_once_and_wait_for_their_source() {
    let (a, b) = (Arc::new(Fake(Mutex::new(Ok(vec![device("mouse", "Mouse")])))), Arc::new(Fake(Mutex::new(Ok(vec![device("monitor", "Screen")])))));
    let services = services();
    let state = |desk: &Desk| desk.shown().iter().map(|d| (d.name.clone(), d.connected, desk.waits(d))).collect::<Vec<_>>();
    let is = |name: &str, connected, waits| (name.to_string(), connected, waits);
    let mut desk = Desk::new(services.clone(), vec![a.clone(), b.clone()]);
    assert!(desk.shown().is_empty(), "nothing is known on the first day");
    look(&mut desk);

    let mut desk = Desk::new(services, vec![a, b]);
    assert_eq!(state(&desk), [is("Mouse", true, true), is("Screen", true, true)]);
    desk.begin();
    assert_eq!(desk.take(1, Ok(vec![])), (None, false));
    assert_eq!(state(&desk), [is("Mouse", true, true), is("Screen", false, false)]);
    assert_eq!(desk.take(0, Ok(vec![device("mouse", "Mouse")])), (None, true));
    assert_eq!(state(&desk), [is("Mouse", true, false), is("Screen", false, false)]);
}
#[test]
fn devices_stay_when_they_are_away_until_the_user_removes_them() {
    let [a, b] = [Ok(vec![device("mouse", "Mouse"), Device { quiet: true, ..device("other", "Thing") }]), Ok(vec![device("monitor", "Screen")])].map(|l| Arc::new(Fake(Mutex::new(l))));
    let services = services();
    let mut desk = Desk::new(services.clone(), vec![a.clone(), b.clone()]);
    assert!(look(&mut desk).is_empty());
    assert_eq!((names(&desk.shown()), names(&desk.others())), (vec!["Mouse".into(), "Screen".into()], vec!["Thing".to_string()]));

    desk.dress(HashMap::from([("Mouse".into(), ("#222222".into(), vec!["#ff7a4d".into()]))]));
    assert_eq!((desk.color("Mouse"), desk.color("Screen")), ("#ff7a4d", "#5FA88A"));
    assert_eq!(services.memory.get("card-colors"), json!({ "Screen": "Green", "Thing": "Blue" }));

    // One source fails and keeps its answer; the mouse is unplugged.
    *a.0.lock().unwrap() = Ok(vec![]);
    *b.0.lock().unwrap() = Err("No monitors today".into());
    assert_eq!(look(&mut desk), ["No monitors today"]);
    assert_eq!(desk.shown().iter().map(|d| (d.name.as_str(), d.connected)).collect::<Vec<_>>(), [("Mouse", false), ("Screen", true)]);
    let mut run = preview::Desk::new(services.clone());
    let (mouse, screen) = (desk.all()[0].clone(), desk.all()[1].clone());
    assert!(run.with(false, |cx| desk.open(&mouse, cx)).notice("").unwrap().text.starts_with("Not connected."));
    assert_eq!(run.with(false, |cx| desk.open(&screen, cx)).tabs().len(), 1);

    desk.opened("Screen");
    assert_eq!(desk.last().unwrap().name, "Screen");
    desk.show("Screen", false);
    desk.show("Mouse", false);
    assert!(desk.shown().is_empty() && desk.last().is_none());
    look(&mut desk);
    assert_eq!(names(&desk.others()), ["Screen"], "a removed device that is away is forgotten");
    desk.show("Screen", true);
    assert_eq!(names(&desk.shown()), ["Screen"]);
}

#[test]
fn a_device_the_user_added_stays_known() {
    let source = Arc::new(Fake(Mutex::new(Ok(vec![Device { quiet: true, ..device("other", "Thing") }]))));
    let services = services();
    let mut desk = Desk::new(services.clone(), vec![source.clone()]);
    look(&mut desk);
    desk.show("Thing", true);
    look(&mut desk);
    *source.0.lock().unwrap() = Ok(vec![]);
    // Also after a new start.
    let mut desk = Desk::new(services, vec![source]);
    look(&mut desk);
    assert_eq!(names(&desk.shown()), ["Thing"]);
}

fn options(items: &[Item], id: &str) -> (String, Vec<String>) {
    let Some(Kind::Select { value, options, .. }) = items.iter().find(|i| i.id == id).map(|i| &i.kind) else { panic!("{id}") };
    (value.clone(), options.iter().map(|o| o.id.clone()).collect())
}

#[test]
fn settings_choose_models_and_say_what_to_do() {
    let memory = Memory::empty();
    let (one, two, mic) = (device("mouse", "One"), device("mouse", "Two"), device("mic", "Mic"));
    let shown = [&one, &two, &mic];
    let mut s = Settings { start: true, alerts: false, models: vec![("my-mouse".into(), "mouse".into())], ..Default::default() };
    let now = |s: &Settings, memory: &Memory| options(&s.items(memory, &shown), "model-my-mouse");
    assert_eq!(now(&s, &memory), (String::new(), vec!["".into(), "One".into(), "Two".into()]));
    memory.set("models:name", json!({ "mouse:two": "my-mouse", "mouse:x": "other" }));
    assert_eq!(now(&s, &memory).0, "Two");
    assert_eq!(s.event(&memory, "model-my-mouse", Event::Pick("One".into())), Do::Dress);
    assert_eq!((memory.get("models:for"), memory.get("models:name")), (json!({ "One": "my-mouse" }), json!({ "mouse:x": "other" })));
    assert_eq!(now(&s, &memory).0, "One");
    assert_eq!(s.event(&memory, "model-my-mouse", Event::Pick(String::new())), Do::Dress);
    assert_eq!(now(&s, &memory).0, "");
    s.event(&memory, "model-my-mouse", Event::Pick("One".into()));
    assert_eq!(s.event(&memory, "drop-my-mouse", Event::Pick("drop".into())), Do::Remove("my-mouse".into()));
    assert_eq!(memory.get("models:for"), json!({}));

    for (word, dark) in [("dark", Some(true)), ("light", Some(false)), ("", None)] {
        assert_eq!(s.event(&memory, "mode", Event::Pick(word.into())), Do::Mode);
        assert_eq!(mode(&memory), dark);
    }
    assert_eq!(s.event(&memory, "start", Event::Toggle(false)), Do::Start(false));
    assert_eq!(s.event(&memory, "battery", Event::Toggle(true)), Do::Alerts(true));
    assert_eq!(s.event(&memory, "device", Event::File("a.json".into(), vec![1])), Do::Open(vec![1]));
}

#[test]
fn settings_look_right() {
    let memory = Memory::empty();
    memory.set("models:for", json!({ "Ignix F7": "my-mouse" }));
    let mouse = device("mouse", "Ignix F7");
    let s = Settings { start: true, alerts: true, models: vec![("my-mouse".into(), "mouse".into()), ("my-keyboard".into(), "keyboard".into())], files: vec![("my-board".into(), "My board".into())], about: desk::settings::About { version: "0.1.1".into(), line: "This is the newest version.".into(), act: "Check again".into(), itself: true, sure: true } };
    let page = Shown(s.items(&memory, &[&mouse]));
    assert_eq!(s.clone().event(&memory, "file-my-board", kit::Event::Pick("drop".into())), desk::settings::Do::Forget("my-board".into()));
    let help = Shown(page.0.iter().find_map(|i| match &i.kind { kit::item::Kind::Fold { items, .. } => Some(items.clone()), _ => None }).unwrap());
    if Path::new("D:/Project/desktopus-work").exists() { preview::save(Path::new("D:/Project/desktopus-work/shots/desk/help.png"), preview::panel(&help, "all", &Default::default(), "#50565F", true, 640.0)); }
    for dark in [false, true] {
        let file = format!("D:/Project/desktopus-work/shots/desk/settings-{}.png", if dark { "dark" } else { "light" });
        let picture = preview::panel(&page, "all", &Default::default(), "#50565F", dark, 920.0);
        if Path::new("D:/Project/desktopus-work").exists() { preview::save(Path::new(&file), picture); }
    }
}
#[test]
#[cfg(target_os = "macos")]
fn what_was_once_listed_from_inside_a_mac_does_not_stay_behind() {
    let old = |id: &str| (id.to_string(), kit::Device { id: id.into(), kind: "keyboard".into(), name: id.into(), ..Default::default() });
    let known = std::collections::BTreeMap::from(["0000:0000", "05ac:0000", "microphone:any", "camera:any", "05ac:029c"].map(old));
    assert_eq!(gather(vec![Some(vec![])], &known, &[]).into_iter().map(|d| d.id).collect::<Vec<_>>(), ["05ac:029c"]);
}
