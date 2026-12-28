//! All settings in one file, back to the start, and the report. Nothing here reaches a real device or the user's own folder.
use desk::share::Models;
use desk::{moving, report};
use desktopus_core::sound::{Settings, Sound, Tuning, preset::{Band, Kind, Preset}};
use desktopus_core::{engine::Engine, hid::{Bus, Channel, Interface}, store::Store};
use kit::{Device, Result, Services, store::Memory};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

struct NoBus;
impl Bus for NoBus {
    fn list(&self) -> Result<Vec<Interface>> { Ok(vec![]) }
    fn open(&self, _: &Interface) -> Result<Box<dyn Channel>> { Err("there is nothing".into()) }
}
/// As strict about models as these tests need. "shipped" comes with the app.
struct Files;
impl Models for Files {
    fn file(&self, id: &str) -> Option<Value> { self.shipped(id) }
    fn shipped(&self, id: &str) -> Option<Value> { (id == "shipped").then(|| json!({ "id": "shipped", "kind": "mouse" })) }
    fn check(&self, f: &Value) -> Vec<String> { if f["id"].is_string() && f["kind"].is_string() { vec![] } else { vec!["id is missing".into()] } }
    fn usable(&self, id: &str, of: &dyn Fn(&str) -> Option<Value>, _: &str) -> Result<()> {
        let f = of(id).ok_or(format!("{id}.json is missing"))?;
        f["extends"].as_str().map_or(Ok(()), |next| of(next).map(drop).ok_or(format!("{next}.json is missing")))
    }
}
fn desk(name: &str) -> (Arc<Services>, PathBuf) {
    let home = std::env::temp_dir().join(format!("desktopus-moving-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    let store = Store::new(home.clone());
    let memory = Memory::of(&store);
    (Services::new(Engine::new(Box::new(NoBus), store), memory), home)
}
fn curve(name: &str, gain: f64) -> Preset { Preset { name: name.into(), bands: vec![Band::new(Kind::Peak, 100.0, gain, 1.0)], ..Default::default() } }
fn definition(name: &str) -> String {
    let mut d: Value = serde_json::from_str(&fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../core/devices/wobkey-rainy-75.json")).unwrap()).unwrap();
    (d["id"], d["name"]) = ("my-board".into(), name.into());
    for m in d["match"].as_array_mut().unwrap() { m["vid"] = "fff1".into(); }
    d.to_string()
}
fn scene(name: &str, percent: u8) -> Value { json!({ "name": name, "why": "Your own", "own": true, "percent": { "brightness": percent }, "tint": null, "preset": 5 }) }
fn device(kind: &str, name: &str) -> Value { json!(Device { kind: kind.into(), name: name.into(), ..Default::default() }) }
const CAMERA: &str = "camera:a1b2c3d4e5f6";
const SPEAKER: &str = "sound:{0.0.0.00000000}.{4d1e55b2-f16f-11cf-88cb-001111000030}";
const SCREEN: &str = "monitor:AOC-7-32042ff5-0-UID264";

/// A desk with everything somebody can have.
fn full(name: &str) -> (Arc<Services>, PathBuf) {
    let (s, home) = desk(name);
    let m = &s.memory;
    m.set("theme", "dark");
    m.set("monitors:together", true);
    m.set("window", json!({ "x": 4321 }));
    m.set("obs-port", 4456);
    m.set(&format!("camera-ok:{CAMERA}"), "yes");
    m.set("untested:my-board", "yes");
    m.set("known", json!({ "1d57:fa60": device("mouse", "Ignix F7"), CAMERA: device("webcam", "Meet 2"), SPEAKER: device("headset", "Anna's AirPods"), SCREEN: device("monitor", "AOC B401") }));
    m.set("shown", json!({ "320f:5088": false, SCREEN: true }));
    m.set("card-colors", json!({ "1d57:fa60": "Coral", SCREEN: "Green", SPEAKER: "Pink" }));
    m.set("model-colors", json!({ "1d57:fa60": "Black" }));
    m.set("models:for", json!({ "1d57:fa60": "my-mouse" }));
    m.set("models:name", json!({ "mouse:other": "my-mouse" }));
    m.set(&format!("look:{CAMERA}"), json!({ "id": "cinema", "amount": 0.5, "color": { "gamma": 0.1 }, "sharpness": 0.0 }));
    m.set("looks:my-board", json!([{ "name": "Red", "light": { "effect": 1, "brightness": 2, "speed": 3, "hue": 0, "saturation": 255 } }]));
    s.engine().store.import(&definition("My board")).unwrap();
    s.engine().store.save_model("my-mouse", r#"{"id":"my-mouse","kind":"mouse","extends":"shipped"}"#).unwrap();
    fs::create_dir_all(home.join("monitors")).unwrap();
    fs::write(home.join("monitors/own.scenes.json"), json!([scene("Work", 60)]).to_string()).unwrap();
    fs::write(home.join("monitors/AOC-7-32042ff5-0-UID264.json"), r#"{"name":"AOC","saved_at":1,"values":{},"balance":{}}"#).unwrap();
    let outputs = [(SPEAKER.to_string(), Tuning { on: true, preset: curve("Loud", 6.0) })].into();
    fs::write(home.join("sound.json"), json!(Settings { outputs, presets: vec![curve("Soft", 1.0)], backup: Some("equalizer.txt".into()) }).to_string()).unwrap();
    fs::write(home.join("no-battery-alerts.txt"), "").unwrap();
    (s, home)
}
fn saved(s: &Services, home: &Path) -> Vec<u8> { fs::read(moving::save_in(s, home).unwrap()).unwrap() }
fn presets(home: &Path) -> Vec<Preset> { Sound::new(None, home).state().unwrap().settings.presets }

#[test]
fn everything_arrives_on_another_computer() {
    let (here, home) = full("from");
    let file = saved(&here, &home);
    let text = String::from_utf8(file.clone()).unwrap();
    for own in ["UID264", "4d1e55b2", "a1b2c3d4", "Anna", "4321", "4456", "camera-ok", "untested", "equalizer.txt"] { assert!(!text.contains(own), "{own} is in {text}"); }
    assert!(moving::is_it(&file) && moving::is_it(&[b"\xef\xbb\xbf", &file[..]].concat()));
    // A version that does not know these files yet says so.
    assert!(desk::share::unpack(&text).unwrap_err().contains("newer"));

    let (there, new) = desk("to");
    there.memory.set("known", json!({ "monitor:other-port": device("monitor", "AOC B401") }));
    there.memory.set("card-colors", json!({ "monitor:other-port": "Blue" }));
    let opened = moving::open(&there, &Files, &file).unwrap();
    assert_eq!((opened.kept.len(), opened.waiting), (0, 1), "{opened:?}");
    assert_eq!(opened.toast(), "Your settings are here. Some of them wait until you connect their device.");
    let m = &there.memory;
    assert_eq!((m.get("theme"), m.get("monitors:together")), (json!("dark"), json!(true)));
    assert_eq!(m.get("shown"), json!({ "320f:5088": false, "monitor:other-port": true }));
    assert_eq!(m.get("card-colors"), json!({ "1d57:fa60": "Coral", "monitor:other-port": "Green" }));
    assert_eq!((m.get("model-colors"), m.get("models:for")), (json!({ "1d57:fa60": "Black" }), json!({ "1d57:fa60": "my-mouse" })));
    for key in ["models:name", "looks:my-board"] { assert_eq!(m.get(key), here.memory.get(key)); }
    assert_eq!(desk::share::own_models(&there), desk::share::own_models(&here));
    assert_eq!(there.engine().store.own_definitions(), here.engine().store.own_definitions());
    assert_eq!(there.engine().store.own_scenes().unwrap(), here.engine().store.own_scenes().unwrap());
    assert_eq!(presets(&new).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Loud", "Soft"], "also the curve that only played");
    assert!(new.join("no-battery-alerts.txt").exists());

    // The camera is plugged in later, and has another id here.
    let camera = Device { id: "camera:elsewhere".into(), kind: "webcam".into(), name: "Meet 2".into(), ..Default::default() };
    assert!(!moving::arrived(m, &[]));
    assert!(moving::arrived(m, std::slice::from_ref(&camera)));
    assert_eq!(m.get("look:camera:elsewhere"), here.memory.get(&format!("look:{CAMERA}")));
    assert!(m.get("moved").is_null() && !moving::arrived(m, &[camera.clone()]));

    // Once more changes nothing.
    m.set("known", json!({ "monitor:other-port": device("monitor", "AOC B401"), "camera:elsewhere": camera }));
    let before = (m.everything(), presets(&new));
    assert_eq!(moving::open(&there, &Files, &file).unwrap().toast(), "You already have everything in this file.");
    assert_eq!((m.everything(), presets(&new)), before);
}

#[test]
fn what_is_here_already_stays() {
    let (here, home) = full("other");
    let file = saved(&here, &home);
    let (there, new) = desk("mine");
    let m = &there.memory;
    m.set("theme", "light");
    m.set("shown", json!({ "320f:5088": true }));
    m.set("looks:my-board", json!([{ "name": "red", "light": { "effect": 9, "brightness": 2, "speed": 3, "hue": 0, "saturation": 255 } }]));
    {
        let engine = there.engine();
        let store = &engine.store;
        store.import(&definition("My own board")).unwrap();
        store.save_model("my-mouse", r#"{"id":"my-mouse","kind":"mouse","size":3}"#).unwrap();
        store.save_own_scenes(&[serde_json::from_value(scene("work", 10)).unwrap()]).unwrap();
    }
    Sound::new(None, &new).keep_preset(curve("Soft", 9.0)).unwrap();
    let opened = moving::open(&there, &Files, &file).unwrap();
    assert_eq!(opened.kept, ["my-mouse", "My own board"]);
    assert!(opened.toast().contains("2 things were here already"));
    assert_eq!((m.get("theme"), m.get("shown")["320f:5088"].clone()), (json!("light"), json!(true)));
    assert_eq!(m.get("looks:my-board").as_array().unwrap().iter().map(|l| l["name"].as_str().unwrap()).collect::<Vec<_>>(), ["red", "Red 2"]);
    assert_eq!(there.engine().store.own_definitions()[0].name, "My own board");
    assert!(there.engine().store.models()[0].text.contains("size"));
    assert_eq!(there.engine().store.own_scenes().unwrap().iter().map(|s| s.name.clone()).collect::<Vec<_>>(), ["work", "Work 2"]);
    assert_eq!(presets(&new).iter().map(|p| (p.name.as_str(), p.bands[0].gain)).collect::<Vec<_>>(), [("Loud", 6.0), ("Soft", 9.0), ("Soft 2", 1.0)]);
}

#[test]
fn a_device_file_among_the_settings_takes_no_place_of_another() {
    let (here, home) = full("place");
    let mut all: Value = serde_json::from_slice(&saved(&here, &home)).unwrap();
    all["definitions"][0]["match"][0]["vid"] = "320f".into();
    let (there, _) = desk("place-to");
    assert_eq!(moving::open(&there, &Files, all.to_string().as_bytes()).unwrap().kept, ["My board"]);
    assert!(there.engine().store.own_definitions().is_empty());
}

#[test]
fn nothing_is_kept_of_a_bad_file() {
    let (here, home) = full("good");
    let good: Value = serde_json::from_slice(&saved(&here, &home)).unwrap();
    let (there, new) = desk("bad");
    let bad = |at: &str, v: Value| {
        let mut f = good.clone();
        match f.pointer_mut(at) { Some(p) => *p = v, None => { f.as_object_mut().unwrap().insert(at[1..].into(), v); } }
        moving::open(&there, &Files, f.to_string().as_bytes()).unwrap_err()
    };
    assert!(bad("/version", json!(2)).contains("newer"));
    for (at, v) in [("/surprise", json!(1)), ("/choices/theme", json!("pink")), ("/devices/0", json!({ "id": "../x", "shown": true })), ("/devices/0", json!({ "id": "1d57:fa60", "card": "#123456" })),
        ("/devices/0", json!({ "id": "1d57:fa60", "look": { "a": { "b": { "c": 1 } } } })), ("/devices/0", json!({ "id": "1d57:fa60", "effects": { "a": { "b": 1e9 } } })),
        ("/models/0", json!({ "id": "x" })), ("/models/0/id", json!("../x")), ("/models/0/extends", json!("gone")), ("/definitions/0", json!({ "schema": 1 })), ("/model_names", json!({ "mouse:a": "../b" })), ("/lights/my-board/0/name", json!("")),
        ("/presets/0/bands/0/gain", json!(99)), ("/presets/0/name", json!("x".repeat(61))), ("/scenes/0/percent", json!({ "input": 5 })), ("/scenes/0/percent", json!({ "red": 101 })), ("/scenes/0/own", json!(false))] {
        assert!(!bad(at, v.clone()).is_empty(), "{at} {v}");
    }
    assert!(there.memory.everything().is_empty());
    assert_eq!(fs::read_dir(&new).unwrap().count(), 0);
    for other in ["", "{", "[]", "null", r#"{"kind":"mouse","id":"a"}"#, r#"{"desktopus":1,"kind":"mouse","version":1}"#, r#"{"kind":"everything"}"#] {
        assert!(!moving::is_it(other.as_bytes()) && moving::open(&there, &Files, other.as_bytes()).is_err(), "{other}");
    }
}

#[test]
fn starting_over_forgets_choices_and_keeps_backups() {
    let (s, home) = full("over");
    fs::create_dir_all(home.join("backups")).unwrap();
    fs::write(home.join("backups/a.json"), "{}").unwrap();
    let before = saved(&s, &home);
    moving::reset(&s).unwrap();
    assert!(s.memory.everything().is_empty() && presets(&home).is_empty());
    { let e = s.engine(); assert!(e.store.models().is_empty() && e.store.own_scenes().unwrap().is_empty()); }
    assert!(home.join("backups/a.json").exists() && home.join("monitors/AOC-7-32042ff5-0-UID264.json").exists() && !home.join("no-battery-alerts.txt").exists());
    assert_eq!(Sound::new(None, &home).state().unwrap().settings.backup.as_deref(), Some("equalizer.txt"), "the equalizer can still be undone");
    assert!(home.join("before-reset/window.json").exists());
    // A new start finds nothing old, and the file brings it back.
    let store = Store::new(home.clone());
    store.prepare("9.9.9");
    assert!(Memory::of(&store).everything().is_empty());
    moving::open(&s, &Files, &before).unwrap();
    assert_eq!((s.memory.get("theme"), presets(&home).len()), (json!("dark"), 2));
}

#[test]
fn the_report_helps_and_tells_nothing_personal() {
    let (s, home) = full("report");
    fs::create_dir_all(home.join("log")).unwrap();
    fs::write(home.join("log/desktopus.log"), (0..300).map(|n| format!("line {n}\n")).collect::<String>()).unwrap();
    let path = report::write_in(&s, "1.2.3", &home).unwrap();
    let text = fs::read_to_string(&path).unwrap();
    assert_eq!(path.file_name().unwrap(), "desktopus-report.txt");
    for part in ["Version: 1.2.3", "System: ", "Ignix F7, mouse, 1d57:fa60", "AOC B401, monitor", "(a device with a personal name), headset", "line 299", "line 100"] { assert!(text.contains(part), "{part} is missing in {text}"); }
    let user = dirs::home_dir().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
    for own in ["line 99\n", "UID264", "4d1e55b2", "a1b2c3d4", "Anna", "Coral", "cinema", "dark", "4456"] { assert!(!text.contains(own), "{own} is in {text}"); }
    assert!(!text.to_lowercase().contains(&user) && !text.contains(&*home.to_string_lossy()));
}
