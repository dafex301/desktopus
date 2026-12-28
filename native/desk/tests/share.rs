//! Sharing a device as a file, and opening one. Nothing here reaches a real device or the user's own folder.
use desk::share::{Models, chain, choices, name_key, open_file, pack, question, share, unpack};
use desktopus_core::{engine::Engine, hid::{Bus, Channel, Interface}, store::Store};
use kit::{Device, Result, Services, store::Memory};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

struct NoBus;
impl Bus for NoBus {
    fn list(&self) -> Result<Vec<Interface>> { Ok(vec![]) }
    fn open(&self, _: &Interface) -> Result<Box<dyn Channel>> { Err("there is nothing".into()) }
}
fn read(path: &str) -> Value { serde_json::from_str(&fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(path)).unwrap()).unwrap() }

/// The files of the app, and those of the user in `home`. As strict about them as these tests need.
struct Files { home: PathBuf }
impl Models for Files {
    fn file(&self, id: &str) -> Option<Value> { fs::read_to_string(self.home.join(format!("models/{id}.json"))).ok().map(|t| serde_json::from_str(&t).unwrap()).or_else(|| self.shipped(id)) }
    fn shipped(&self, id: &str) -> Option<Value> { Some(id).filter(|id| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../ui/models/{id}.json")).exists()).map(|id| read(&format!("ui/models/{id}.json"))) }
    fn check(&self, f: &Value) -> Vec<String> { if f["id"].is_string() && f["kind"].is_string() { vec![] } else { vec!["id is missing".into()] } }
    fn usable(&self, id: &str, of: &dyn Fn(&str) -> Option<Value>, kind: &str) -> Result<()> {
        let mut next = Some(id.to_string());
        while let Some(id) = next.filter(|n| !["mouse", "keyboard", "controller-offset", "controller-symmetric"].contains(&n.as_str())) {
            let f = of(&id).ok_or(format!("{id}.json is missing"))?;
            if f["kind"] != kind { return Err(format!("{id} is a {}, not a {kind}", f["kind"].as_str().unwrap())); }
            next = f["extends"].as_str().map(String::from);
        }
        Ok(())
    }
}
fn desk(name: &str) -> (Arc<Services>, Files) {
    let home = std::env::temp_dir().join(format!("desktopus-share-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(&home).unwrap();
    (Services::new(Engine::new(Box::new(NoBus), Store::new(home.clone())), Memory::empty()), Files { home })
}

#[test]
fn a_shared_device_comes_back_as_it_was() {
    let (_, files) = desk("back");
    let definition = read("core/devices/vortexseries-ignix-f7.json");
    let id = definition["model3d"].as_str().unwrap();
    let models = chain(&files, id, "mouse").unwrap();
    assert_eq!(models[0]["id"], id);
    let got = unpack(&pack("Ignix F7", "mouse", Some(&definition), &models).unwrap()).unwrap();
    assert_eq!((got.name.as_deref(), got.kind.as_str(), got.definition, got.models), (Some("Ignix F7"), "mouse", Some(definition), models));
}

#[test]
fn every_model_of_the_app_can_be_shared() {
    let (_, files) = desk("every");
    for f in fs::read_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ui/models")).unwrap().flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|x| x == "json")) {
        let m = read(&format!("ui/models/{}", f.file_name().unwrap().to_str().unwrap()));
        let kind = m["kind"].as_str().unwrap();
        let models = chain(&files, m["id"].as_str().unwrap(), kind).unwrap();
        assert_eq!(unpack(&pack("x", kind, None, &models).unwrap()).unwrap().models[0], m);
    }
}

#[test]
fn other_files_are_told_apart_and_bad_ones_refused() {
    assert!(unpack(&read("core/devices/wobkey-rainy-75.json").to_string()).unwrap().definition.is_some());
    assert!(unpack("\u{feff}{\"name\":\"K\",\"matrix\":{},\"layouts\":{}}").unwrap().definition.is_some());
    assert_eq!(unpack(r#"{"id":"a","kind":"mouse"}"#).unwrap().models.len(), 1);
    assert!(pack("x", "mouse", None, &[]).unwrap_err().contains("report"));
    let long = "x".repeat(2_000_000);
    for (bad, why) in [("", "not a Desktopus file"), ("{", "not a"), ("[]", "not a"), ("null", "not a"), ("3", "not a"), (r#"{"desktopus":2}"#, "newer"), (r#"{"desktopus":1,"name":"x","kind":"mouse"}"#, "not complete"),
        (r#"{"desktopus":1,"models":[{}],"kind":"mouse"}"#, "not complete"), (r#"{"desktopus":1,"models":null,"definition":{},"kind":"mouse","name":"x"}"#, "not complete"), (long.as_str(), "too large")] {
        assert!(unpack(bad).unwrap_err().contains(why), "{:.40}", bad);
    }
    assert_eq!(name_key("mic", "NT-USB Mini"), "mic:nt-usb mini");
}

#[test]
fn a_file_goes_out_on_one_desk_and_into_another() {
    let (here, files) = desk("out");
    let device = Device { id: "hid:1d57:fa60:secret".into(), kind: "mouse".into(), name: "Ignix F7".into(), definition: Some("vortexseries-ignix-f7".into()), ..Default::default() };
    let model = read("core/devices/vortexseries-ignix-f7.json")["model3d"].as_str().unwrap().to_string();
    assert_eq!(share(&here, &files, &device, Some(&model), &files.home).unwrap(), "Saved in Downloads as ignix-f7.desktopus.json. Anyone can open it in Desktopus.");
    let text = fs::read(files.home.join("ignix-f7.desktopus.json")).unwrap();
    assert!(!String::from_utf8_lossy(&text).contains("secret"));
    assert!(share(&here, &files, &Device { definition: Some("perihub-x".into()), ..device.clone() }, None, &files.home).unwrap_err().contains("report"));

    let (there, own) = desk("in");
    let opened = open_file(&there, &own, &text, false).unwrap();
    assert_eq!(opened.toast(&[&device]), "Added Ignix F7");
    assert_eq!(opened.toast(&[]), "Added Ignix F7. It appears when you connect it.");
    assert!(!own.home.join("models").exists() && !own.home.join("devices").exists(), "the app has all of it already");
    assert!(choices(&there.memory, "models:name").is_empty(), "the device file names the model itself");
}

#[test]
fn a_shared_model_waits_for_its_device_and_replaces_nothing() {
    let (services, files) = desk("models");
    let file = |size: f64| json!({ "desktopus": 1, "name": "My Mouse", "kind": "mouse", "models": [{ "id": "my-mouse", "kind": "mouse", "size": size }] }).to_string();
    open_file(&services, &files, file(1.0).as_bytes(), false).unwrap();
    assert_eq!(choices(&services.memory, "models:name")["mouse:my mouse"], "my-mouse");
    open_file(&services, &files, file(1.0).replace("1.0", "1").as_bytes(), false).unwrap();
    assert_eq!(open_file(&services, &files, file(2.0).as_bytes(), false).unwrap_err(), "You already have another 3D model called my-mouse. Remove it in the settings first.");
    // On its own it is the user's work on that very model.
    let opened = open_file(&services, &files, br#"{"id":"my-mouse","kind":"mouse","size":3}"#, false).unwrap();
    assert_eq!(opened.toast(&[]), "Model added. Choose its device in the settings.");
    assert_eq!(desk::share::own_models(&services), BTreeMap::from([("my-mouse".into(), json!({ "id": "my-mouse", "kind": "mouse", "size": 3 }))]));
}

#[test]
fn nothing_is_kept_of_a_bad_file() {
    let (services, files) = desk("bad");
    let bad = |models: Value, definition: Value| open_file(&services, &files, json!({ "desktopus": 1, "name": "x", "kind": "mouse", "models": models, "definition": definition }).to_string().as_bytes(), false).unwrap_err();
    let good = json!({ "id": "new", "kind": "mouse" });
    assert_eq!(bad(json!([good, {}]), Value::Null), "Its 3D model cannot be used: id is missing");
    assert!(bad(json!([{ "id": "new", "kind": "mic" }]), Value::Null).contains("not a mouse"));
    assert!(bad(json!([{ "id": "new", "kind": "mouse", "extends": "gone" }]), Value::Null).contains("gone"));
    bad(json!([good]), json!({ "schema": 1 }));
    assert!(open_file(&services, &files, &[b' '; 1_500_001], false).unwrap_err().contains("too large"));
    assert!(!files.home.join("models").exists() && !files.home.join("devices").exists());
    assert!(services.memory.get("models:name").is_null());
}

#[test]
fn a_known_device_is_replaced_only_after_a_question() {
    let (services, files) = desk("which");
    let mut other = read("core/devices/vortexseries-ignix-f7.json");
    (other["id"], other["name"]) = ("stranger".into(), "Better F7".into());
    let file = pack("Better F7", "mouse", Some(&other), &[]).unwrap();
    let q = question(&services, file.as_bytes()).unwrap();
    assert_eq!((q.name.as_str(), q.here.as_str(), q.own), ("Better F7", "Ignix F7", false));
    assert!(open_file(&services, &files, file.as_bytes(), false).unwrap_err().contains("already have Ignix F7"));
    assert!(services.engine().store.own_definitions().is_empty());
    open_file(&services, &files, file.as_bytes(), true).unwrap();
    assert_eq!(services.engine().store.own_definitions()[0].name, "Better F7");
    assert_eq!(question(&services, file.as_bytes()), None, "it is here now");
    // The app's own file, a bad one and a model need no question.
    for text in [r#"{"id":"m","kind":"mouse"}"#, "{", "[]"] { assert_eq!(question(&services, text.as_bytes()), None); }
}
