//! Cameras, microphones and OBS, all simulated. Nothing here opens a real one.
use serde_json::{json, Value};
use desktopus_core::studio::camera::{self, Camera, Control};
use desktopus_core::studio::microphone::{self, Level, Microphone};
use desktopus_core::studio::obs::{answer, Effects, Obs};
use desktopus_core::studio::{look, Kind};
use std::cell::{Cell, RefCell};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tungstenite::protocol::{frame::coding::CloseCode, CloseFrame};
use tungstenite::Message;

fn home(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("desktopus-studio-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

// ---- camera ----

struct FakeCamera {
    controls: RefCell<Vec<Control>>,
    /// Keeps this value whatever it is told.
    stuck: Option<&'static str>,
    sets: Cell<usize>,
}

/// Ranges as an OBSBOT Meet 2 reports them.
fn fake_camera() -> FakeCamera {
    let c = |id: &str, min, max, step, value, auto| Control {
        id: id.into(), name: id.into(), min, max, step, default: value, value, auto, can_auto: auto, can_manual: true };
    FakeCamera {
        controls: RefCell::new(vec![c("exposure", -13, -2, 1, -5, true), c("gain", 1, 64, 1, 64, false), c("white_balance", 2000, 10000, 100, 5000, true), c("brightness", 0, 100, 1, 50, false)]),
        stuck: None,
        sets: Cell::new(0),
    }
}

impl Camera for FakeCamera {
    fn controls(&self) -> desktopus_core::Result<Vec<Control>> {
        Ok(self.controls.borrow().clone())
    }
    fn set(&self, id: &str, value: i32, auto: bool) -> desktopus_core::Result<()> {
        self.sets.set(self.sets.get() + 1);
        if self.stuck != Some(id) {
            let mut list = self.controls.borrow_mut();
            let auto_exposure = list[0].auto;
            let c = list.iter_mut().find(|c| c.id == id).unwrap();
            c.auto = auto;
            // On automatic the camera goes its own way.
            c.value = if auto || id == "gain" && auto_exposure { c.min } else { value };
        }
        Ok(())
    }
}

#[test]
fn camera_keeps_the_first_values_and_puts_them_back() {
    let (cam, home) = (fake_camera(), home("camera"));
    let first = cam.controls().unwrap();
    let state = camera::change(&cam, &home, "camera:1", "brightness", 70, false).unwrap();
    assert!(state.saved);
    camera::change(&cam, &home, "camera:1", "brightness", 20, false).unwrap();
    camera::change(&cam, &home, "camera:1", "white_balance", 4000, false).unwrap();
    camera::change(&cam, &home, "camera:1", "exposure", -7, false).unwrap();
    camera::change(&cam, &home, "camera:1", "gain", 8, false).unwrap();
    let back = camera::restore(&cam, &home, "camera:1").unwrap().controls;
    for (a, b) in first.iter().zip(&back) {
        assert_eq!(a.auto, b.auto, "{}", a.id);
        // Automatic exposure moves its own value and the gain.
        assert!(a.auto || a.id == "gain" || a.value == b.value, "{}", a.id);
    }
}

#[test]
fn camera_refuses_bad_values_before_sending() {
    let (cam, home) = (fake_camera(), home("camera-bad"));
    for (id, value, auto) in [("brightness", 101, false), ("brightness", 50, true), ("white_balance", 4050, false), ("firmware", 1, false)] {
        assert!(camera::change(&cam, &home, "camera:1", id, value, auto).is_err(), "{id} {value}");
    }
    assert!(camera::restore(&cam, &home, "camera:1").is_err());
    // Asking for what it already does sends nothing and needs no copy.
    assert!(!camera::change(&cam, &home, "camera:1", "brightness", 50, false).unwrap().saved);
    assert_eq!(cam.sets.get(), 0);
}

#[test]
fn camera_that_ignores_a_change_is_reported() {
    let cam = FakeCamera { stuck: Some("brightness"), ..fake_camera() };
    let e = camera::change(&cam, &home("camera-stuck"), "camera:1", "brightness", 60, false).unwrap_err();
    assert!(e.contains("did not keep"), "{e}");
}

#[test]
fn unreadable_copy_stops_every_change() {
    let (cam, home) = (fake_camera(), home("camera-broken"));
    std::fs::create_dir_all(home.join("studio")).unwrap();
    std::fs::write(home.join("studio/camera-1.json"), "{").unwrap();
    assert!(camera::change(&cam, &home, "camera:1", "brightness", 60, false).is_err());
    assert_eq!(cam.sets.get(), 0);
}

// ---- microphone ----

struct FakeMicrophone(Cell<Level>, bool);

impl Microphone for FakeMicrophone {
    fn level(&self) -> desktopus_core::Result<Level> {
        Ok(self.0.get())
    }
    fn set_percent(&self, percent: u8) -> desktopus_core::Result<()> {
        if self.1 {
            self.0.set(Level { percent, ..self.0.get() });
        }
        Ok(())
    }
    fn set_muted(&self, muted: bool) -> desktopus_core::Result<()> {
        self.0.set(Level { muted, ..self.0.get() });
        Ok(())
    }
    fn peak(&self) -> desktopus_core::Result<f32> {
        Ok(0.0)
    }
}

#[test]
fn microphone_changes_and_goes_back() {
    let first = Level { percent: 78, muted: false };
    let (mic, home) = (FakeMicrophone(Cell::new(first), true), home("mic"));
    microphone::change(&mic, &home, "microphone:1", Level { percent: 50, muted: true }).unwrap();
    microphone::change(&mic, &home, "microphone:1", Level { percent: 90, muted: false }).unwrap();
    assert_eq!(microphone::restore(&mic, &home, "microphone:1").unwrap().level, first);
    assert!(microphone::change(&mic, &home, "microphone:1", Level { percent: 101, muted: false }).is_err());
    let deaf = FakeMicrophone(Cell::new(first), false);
    assert!(microphone::change(&deaf, &home, "microphone:2", Level { percent: 10, muted: false }).is_err());
}

// ---- LUT files ----

const CUBE: &str = "TITLE \"x\"\n# note\nLUT_3D_SIZE 2\nDOMAIN_MIN 0 0 0\nDOMAIN_MAX 1.0 1.0 1.0\n0 0 0\n1 0 0\n0 1 0\n1 1 0\n0 0 1\n1 0 1\n0 1 1\n1 1 1\n";

#[test]
fn luts_are_checked_and_written_again() {
    let home = home("look");
    let path = look::save(&home, "My ../Look", CUBE).unwrap();
    assert!(path.is_absolute());
    assert!(path.starts_with(std::path::absolute(home.join("looks")).unwrap()));
    assert!(path.file_name().unwrap().to_string_lossy().starts_with("mylook."));
    assert_eq!(look::parse(&std::fs::read_to_string(&path).unwrap()).unwrap(), look::parse(CUBE).unwrap());
    assert_eq!(look::save(&home, "My ../Look", CUBE).unwrap(), path);
    for bad in [
        "", "LUT_3D_SIZE 2\n0 0 0\n", "LUT_1D_SIZE 2\n0 0 0\n1 1 1\n", "LUT_3D_SIZE 500\n",
        &CUBE.replace("1 1 1", "1 nan 1"), &CUBE.replace("1.0 1.0 1.0", "2 2 2"), &CUBE.replace("0 1 1", "0 1"),
    ] {
        assert!(look::parse(bad).is_err(), "{bad}");
    }
}

// ---- OBS ----

#[derive(Default)]
struct Fake {
    password: Option<&'static str>,
    inputs: Vec<(String, String, Value)>,
    filters: Vec<Value>,
    virtual_camera: bool,
    /// Forgets changes to filter settings, to test the check afterwards.
    forgetful: bool,
    /// Every request that changes something.
    log: Vec<String>,
}

const SALT: &str = "lM1GncleQOaCu9lT1yeUZhFYnqhsLLP1G5lAGo3ixaI=";
const CHALLENGE: &str = "+IxH4CnCiqpX1rM9scsNynZzbOe4KhDeYcTNS3PDaeY=";

/// A stand-in for OBS that follows the protocol document. Returns its port.
fn serve(fake: Fake) -> (u16, Arc<Mutex<Fake>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let fake = Arc::new(Mutex::new(fake));
    let shared = fake.clone();
    std::thread::spawn(move || {
        let mut ws = tungstenite::accept(listener.accept().unwrap().0).unwrap();
        let mut hello = json!({ "obsWebSocketVersion": "5.5.2", "rpcVersion": 1 });
        let password = shared.lock().unwrap().password;
        if password.is_some() {
            hello["authentication"] = json!({ "challenge": CHALLENGE, "salt": SALT });
        }
        ws.send(Message::text(json!({ "op": 0, "d": hello }).to_string())).unwrap();
        while let Ok(Message::Text(text)) = ws.read() {
            let m: Value = serde_json::from_str(&text).unwrap();
            if m["op"] == 1 {
                assert_eq!(m["d"]["rpcVersion"], 1);
                if password.is_some_and(|p| m["d"]["authentication"] != answer(p, SALT, CHALLENGE)) {
                    ws.close(Some(CloseFrame { code: CloseCode::from(4009), reason: "Authentication failed.".into() })).unwrap();
                    continue;
                }
                ws.send(Message::text(json!({ "op": 2, "d": { "negotiatedRpcVersion": 1 } }).to_string())).unwrap();
                continue;
            }
            assert_eq!(m["op"], 6);
            let (kind, data) = (m["d"]["requestType"].as_str().unwrap(), &m["d"]["requestData"]);
            // Real OBS may send events in between.
            ws.send(Message::text(json!({ "op": 5, "d": { "eventType": "Something" } }).to_string())).unwrap();
            let (status, reply) = match shared.lock().unwrap().handle(kind, data) {
                Ok(reply) => (json!({ "result": true, "code": 100 }), reply),
                Err(comment) => (json!({ "result": false, "code": 600, "comment": comment }), Value::Null),
            };
            let d = json!({ "requestType": kind, "requestId": m["d"]["requestId"], "requestStatus": status, "responseData": reply });
            ws.send(Message::text(json!({ "op": 7, "d": d }).to_string())).unwrap();
        }
    });
    (port, fake)
}

impl Fake {
    fn handle(&mut self, kind: &str, d: &Value) -> Result<Value, String> {
        if !kind.starts_with("Get") {
            self.log.push(format!("{kind} {}", d["filterName"].as_str().or(d["inputName"].as_str()).unwrap_or("")).trim().to_string());
        }
        let here = self.filters.iter().position(|f| f["filterName"] == d["filterName"]);
        let found = here.ok_or("No filter was found by that name.".to_string());
        match kind {
            "GetVersion" => return Ok(json!({ "obsVersion": "31.0.0" })),
            "GetInputList" => return Ok(json!({ "inputs": self.inputs.iter().map(|(n, k, _)| json!({ "inputName": n, "inputKind": k })).collect::<Vec<_>>() })),
            "GetInputKindList" => return Ok(json!({ "inputKinds": ["image_source", "dshow_input", "wasapi_input_capture"] })),
            "GetCurrentProgramScene" => return Ok(json!({ "sceneName": "Scene" })),
            "GetInputPropertiesListPropertyItems" => return Ok(json!({ "propertyItems": [{ "itemName": "Test Cam", "itemValue": "Test Cam:id" }] })),
            "GetVirtualCamStatus" => return Ok(json!({ "outputActive": self.virtual_camera })),
            "GetSourceFilterKindList" => {
                return Ok(json!({ "sourceFilterKinds": ["color_filter", "color_filter_v2", "clut_filter", "sharpness_filter_v2", "noise_suppress_filter_v2",
                    "noise_gate_filter", "basic_eq_filter", "compressor_filter", "gain_filter", "limiter_filter"] }))
            }
            "GetSourceFilterList" => {
                let list: Vec<Value> = self.filters.iter().enumerate().map(|(i, f)| {
                    let mut f = f.clone();
                    f["filterIndex"] = i.into();
                    f
                }).collect();
                return Ok(json!({ "filters": list }));
            }
            "CreateInput" => self.inputs.push((d["inputName"].as_str().unwrap().into(), d["inputKind"].as_str().unwrap().into(), json!({}))),
            "SetInputSettings" => self.inputs.iter_mut().find(|i| i.0 == d["inputName"]).unwrap().2 = d["inputSettings"].clone(),
            "RemoveInput" => self.inputs.retain(|i| i.0 != d["inputName"]),
            "StartVirtualCam" => self.virtual_camera = true,
            "StopVirtualCam" => self.virtual_camera = false,
            "CreateSourceFilter" if here.is_some() => return Err("A source filter already exists by that name.".into()),
            "CreateSourceFilter" => self.filters.push(json!({ "filterName": d["filterName"], "filterKind": d["filterKind"], "filterEnabled": true, "filterSettings": d["filterSettings"] })),
            "SetSourceFilterSettings" => {
                let at = found?;
                if !self.forgetful {
                    let settings = self.filters[at]["filterSettings"].as_object_mut().unwrap();
                    settings.extend(d["filterSettings"].as_object().unwrap().clone());
                }
            }
            "SetSourceFilterName" => self.filters[found?]["filterName"] = d["newFilterName"].clone(),
            "SetSourceFilterEnabled" => self.filters[found?]["filterEnabled"] = d["filterEnabled"].clone(),
            "SetSourceFilterIndex" => {
                let f = self.filters.remove(found?);
                self.filters.insert(d["filterIndex"].as_u64().unwrap() as usize, f);
            }
            "RemoveSourceFilter" => drop(self.filters.remove(found?)),
            _ => return Err(format!("unexpected request {kind}")),
        }
        Ok(Value::Null)
    }

    fn names(&self) -> Vec<&str> {
        self.filters.iter().map(|f| f["filterName"].as_str().unwrap()).collect()
    }
}

fn filter(name: &str, kind: &str) -> Value {
    json!({ "filterName": name, "filterKind": kind, "filterEnabled": true, "filterSettings": { "db": 3.0 } })
}

fn with_sources() -> Fake {
    let input = |n: &str, k: &str| (n.to_string(), k.to_string(), json!({}));
    Fake { inputs: vec![input("Webcam", "dshow_input"), input("Mic/Aux", "wasapi_input_capture"), input("Desktop", "wasapi_output_capture")], ..Default::default() }
}

fn wanted(list: Value) -> Effects {
    serde_json::from_value(list).unwrap()
}

/// Salt, challenge and password are the examples in the protocol document. The
/// result was worked out separately from its written steps with Python's hashlib.
#[test]
fn password_answer_follows_the_protocol_document() {
    assert_eq!(answer("supersecretpassword", SALT, CHALLENGE), "1Ct943GAT+6YQUUX47Ia/ncufilbe6+oD6lY+5kaCu4=");
}

#[test]
fn obs_password_is_checked() {
    let protected = || serve(Fake { password: Some("secret"), ..with_sources() }).0;
    assert_eq!(Obs::connect(protected(), "secret").unwrap().status().unwrap().version, "31.0.0");
    assert!(Obs::connect(protected(), "").err().unwrap().contains("asks for a password"));
    let e = Obs::connect(protected(), "wrong one").err().unwrap();
    assert!(e.contains("did not accept") && !e.contains("wrong one"), "{e}");
}

#[test]
fn obs_lists_only_fitting_sources() {
    let mut obs = Obs::connect(serve(with_sources()).0, "").unwrap();
    let s = obs.status().unwrap();
    assert_eq!((s.cameras, s.microphones, s.virtual_camera), (vec!["Webcam".to_string()], vec!["Mic/Aux".to_string()], Some(false)));
}

#[test]
fn a_look_is_applied_changed_and_removed_without_touching_other_filters() {
    let (port, fake) = serve(Fake { filters: vec![filter("Mine", "gain_filter"), filter("Crop", "crop_filter")], ..with_sources() });
    let mut obs = Obs::connect(port, "").unwrap();
    let lut = look::save(&home("obs-look"), "warm", CUBE).unwrap();

    obs.apply(Kind::Camera, "Webcam", &wanted(json!({ "sharpen": { "sharpness": 0.1 } })), None).unwrap();
    let all = wanted(json!({ "color": { "contrast": 0.2, "gamma": 0.0 }, "lut": { "clut_amount": 0.7 }, "sharpen": { "sharpness": 0.2 } }));
    let now = obs.apply(Kind::Camera, "Webcam", &all, Some(&lut)).unwrap();
    assert_eq!((now.effects, now.others), (all, 2));
    assert_eq!(now.lut.unwrap(), lut.file_name().unwrap().to_string_lossy());
    {
        let f = fake.lock().unwrap();
        // Right order, although sharpening was there first.
        assert_eq!(f.names(), ["Mine", "Crop", "Desktopus Colour", "Desktopus LUT", "Desktopus Sharpen"]);
        assert_eq!(f.filters[2]["filterKind"], "color_filter_v2");
    }
    obs.apply(Kind::Camera, "Webcam", &Effects::new(), None).unwrap();
    let f = fake.lock().unwrap();
    assert_eq!(f.filters, [filter("Mine", "gain_filter"), filter("Crop", "crop_filter")]);
    assert!(f.log.iter().all(|l| l.contains("Desktopus ")), "{:?}", f.log);
}

#[test]
fn filters_with_the_old_name_are_taken_over() {
    let sharp = |name: &str| json!({ "filterName": name, "filterKind": "sharpness_filter_v2", "filterEnabled": true, "filterSettings": { "sharpness": 0.3 } });
    let start = |filters| serve(Fake { filters, ..with_sources() });
    let want = wanted(json!({ "sharpen": { "sharpness": 0.2 } }));

    let (port, fake) = start(vec![filter("Mine", "gain_filter"), sharp("Setel Sharpen"), filter("Setel LUT", "gain_filter")]);
    let mut obs = Obs::connect(port, "").unwrap();
    let now = obs.read(Kind::Camera, "Webcam").unwrap();
    assert_eq!((now.effects["sharpen"]["sharpness"], now.others), (0.3, 2));
    assert_eq!(obs.apply(Kind::Camera, "Webcam", &want, None).unwrap().effects, want);
    assert_eq!(fake.lock().unwrap().names(), ["Mine", "Desktopus Sharpen", "Setel LUT"]);

    let (port, fake) = start(vec![sharp("Setel Sharpen"), sharp("Desktopus Sharpen")]);
    let mut obs = Obs::connect(port, "").unwrap();
    obs.apply(Kind::Camera, "Webcam", &want, None).unwrap();
    assert_eq!(fake.lock().unwrap().names(), ["Desktopus Sharpen"]);

    let (port, fake) = start(vec![sharp("Setel Sharpen")]);
    Obs::connect(port, "").unwrap().apply(Kind::Camera, "Webcam", &Effects::new(), None).unwrap();
    assert!(fake.lock().unwrap().filters.is_empty());
}

#[test]
fn microphone_effects_use_the_settings_obs_expects() {
    let (port, fake) = serve(with_sources());
    let mut obs = Obs::connect(port, "").unwrap();
    let all = wanted(json!({ "suppress": {}, "gate": { "open_threshold": -40, "attack_time": 25.4 }, "eq": { "low": 1 }, "compressor": { "ratio": 3 }, "gain": { "db": 2 }, "limiter": { "threshold": -3 } }));
    // OBS keeps times in whole milliseconds.
    assert_eq!(obs.apply(Kind::Microphone, "Mic/Aux", &all, None).unwrap().effects["gate"]["attack_time"], 25.0);
    let f = fake.lock().unwrap();
    assert_eq!(f.filters[0]["filterSettings"], json!({ "method": "rnnoise" }));
    assert_eq!(f.filters[1]["filterSettings"]["attack_time"], json!(25));
}

#[test]
fn bad_requests_change_nothing_in_obs() {
    // The user has a different filter with one of Desktopus's names.
    let (port, fake) = serve(Fake { filters: vec![filter("Desktopus LUT", "gain_filter")], ..with_sources() });
    let mut obs = Obs::connect(port, "").unwrap();
    let mut refuse = |kind, source: &str, what: Value| obs.apply(kind, source, &wanted(what), None).unwrap_err();
    refuse(Kind::Camera, "Webcam", json!({ "color": { "contrast": 0.1 } }));
    refuse(Kind::Camera, "Mic/Aux", json!({}));
    refuse(Kind::Microphone, "Desktop", json!({}));
    refuse(Kind::Microphone, "Mic/Aux", json!({ "gain": { "db": 31 } }));
    refuse(Kind::Microphone, "Mic/Aux", json!({ "gain": { "image_path": 1 } }));
    refuse(Kind::Microphone, "Mic/Aux", json!({ "reverb": {} }));
    assert!(fake.lock().unwrap().log.is_empty());
}

#[test]
fn a_change_obs_forgets_is_reported() {
    let (port, _fake) = serve(Fake { filters: vec![filter("Desktopus Gain", "gain_filter")], forgetful: true, ..with_sources() });
    let mut obs = Obs::connect(port, "").unwrap();
    assert!(obs.apply(Kind::Microphone, "Mic/Aux", &wanted(json!({ "gain": { "db": 5 } })), None).unwrap_err().contains("did not keep"));
}

#[test]
fn a_new_source_picks_the_device_or_leaves_nothing_behind() {
    let (port, fake) = serve(Fake::default());
    let mut obs = Obs::connect(port, "").unwrap();
    assert!(obs.create_source(Kind::Camera, "Other Cam").is_err());
    assert!(fake.lock().unwrap().inputs.is_empty());
    assert_eq!(obs.create_source(Kind::Camera, "Test Cam").unwrap().cameras, ["Desktopus Camera"]);
    assert_eq!(fake.lock().unwrap().inputs[0].2, json!({ "video_device_id": "Test Cam:id" }));
}

#[test]
fn virtual_camera_starts_and_stops() {
    let (port, fake) = serve(with_sources());
    let mut obs = Obs::connect(port, "").unwrap();
    assert_eq!(obs.virtual_camera(true).unwrap().virtual_camera, Some(true));
    obs.virtual_camera(true).unwrap();
    assert_eq!(obs.virtual_camera(false).unwrap().virtual_camera, Some(false));
    assert_eq!(fake.lock().unwrap().log, ["StartVirtualCam", "StopVirtualCam"]);
}

#[test]
fn a_lost_connection_is_noticed() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let mut ws = tungstenite::accept(listener.accept().unwrap().0).unwrap();
        ws.send(Message::text(json!({ "op": 0, "d": { "rpcVersion": 1 } }).to_string())).unwrap();
        ws.read().unwrap();
        ws.send(Message::text(json!({ "op": 2, "d": {} }).to_string())).unwrap();
        // Gone without a word, as when OBS crashes.
    });
    let mut obs = Obs::connect(port, "").unwrap();
    assert!(obs.status().is_err());
    assert!(!obs.open);
}
