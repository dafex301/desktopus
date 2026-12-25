//! A small client for obs-websocket 5, the remote control built into OBS Studio
//! 28 and newer. It only talks to this computer, and only ever changes filters
//! and sources that carry one of Desktopus's own names.
use super::Kind;
use crate::Result;
use base64::{engine::general_purpose::STANDARD, Engine};
use serde::Serialize;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::path::Path;
use std::time::Duration;
use tungstenite::{Message, WebSocket};

/// Effect id -> setting -> value, for example {"gate": {"open_threshold": -40}}.
pub type Effects = BTreeMap<String, BTreeMap<String, f64>>;

struct Effect {
    id: &'static str,
    /// The filter's name in OBS. Desktopus only touches filters with this name and kind.
    name: &'static str,
    kind: &'static str,
    /// Name, lowest and highest value, as OBS itself limits them.
    settings: &'static [(&'static str, f64, f64)],
}

// In the order the picture or sound goes through them.
const CAMERA: &[Effect] = &[
    Effect { id: "color", name: "Desktopus Colour", kind: "color_filter", settings: &[
        ("brightness", -1.0, 1.0), ("contrast", -4.0, 4.0), ("gamma", -3.0, 3.0), ("saturation", -1.0, 5.0), ("hue_shift", -180.0, 180.0)] },
    Effect { id: "lut", name: "Desktopus LUT", kind: "clut_filter", settings: &[("clut_amount", 0.0, 1.0)] },
    Effect { id: "sharpen", name: "Desktopus Sharpen", kind: "sharpness_filter", settings: &[("sharpness", 0.0, 1.0)] },
];
const MICROPHONE: &[Effect] = &[
    Effect { id: "suppress", name: "Desktopus Noise suppression", kind: "noise_suppress_filter", settings: &[] },
    Effect { id: "gate", name: "Desktopus Noise gate", kind: "noise_gate_filter", settings: &[
        ("open_threshold", -96.0, 0.0), ("close_threshold", -96.0, 0.0), ("attack_time", 0.0, 10000.0), ("hold_time", 0.0, 10000.0), ("release_time", 0.0, 10000.0)] },
    Effect { id: "eq", name: "Desktopus Equalizer", kind: "basic_eq_filter", settings: &[("low", -20.0, 20.0), ("mid", -20.0, 20.0), ("high", -20.0, 20.0)] },
    Effect { id: "compressor", name: "Desktopus Compressor", kind: "compressor_filter", settings: &[
        ("ratio", 1.0, 32.0), ("threshold", -60.0, 0.0), ("attack_time", 1.0, 500.0), ("release_time", 1.0, 1000.0), ("output_gain", -32.0, 32.0)] },
    Effect { id: "gain", name: "Desktopus Gain", kind: "gain_filter", settings: &[("db", -30.0, 30.0)] },
    Effect { id: "limiter", name: "Desktopus Limiter", kind: "limiter_filter", settings: &[("threshold", -60.0, 0.0), ("release_time", 1.0, 1000.0)] },
];

/// Kinds of OBS source on Windows, macOS and Linux, and the setting that picks the device.
const CAMERA_SOURCES: &[(&str, &str)] = &[
    ("dshow_input", "video_device_id"), ("macos-avcapture", "device"), ("av_capture_input", "device"),
    ("v4l2_input", "device_id"), ("pipewire-camera-source", "camera_id")];
const MICROPHONE_SOURCES: &[(&str, &str)] =
    &[("wasapi_input_capture", "device_id"), ("coreaudio_input_capture", "device_id"), ("pulse_input_capture", "device_id"), ("alsa_input_capture", "device_id")];

fn effects(kind: Kind) -> &'static [Effect] {
    if kind == Kind::Camera { CAMERA } else { MICROPHONE }
}

fn sources(kind: Kind) -> &'static [(&'static str, &'static str)] {
    if kind == Kind::Camera { CAMERA_SOURCES } else { MICROPHONE_SOURCES }
}

/// OBS marks newer versions of the same thing with an ending such as "_v2".
fn version(kind: &str, base: &str) -> Option<u32> {
    let rest = kind.strip_prefix(base)?;
    if rest.is_empty() { Some(1) } else { rest.strip_prefix("_v")?.parse().ok() }
}

#[derive(Debug, Serialize)]
pub struct Status {
    pub version: String,
    pub cameras: Vec<String>,
    pub microphones: Vec<String>,
    /// None when this OBS has no virtual camera.
    pub virtual_camera: Option<bool>,
}

/// What Desktopus's own filters on a source are set to.
#[derive(Debug, Serialize)]
pub struct Applied {
    pub effects: Effects,
    /// File name of the LUT, without folder.
    pub lut: Option<String>,
    /// Filters by the user or other programs. Desktopus leaves them alone.
    pub others: usize,
}

pub struct Obs {
    ws: WebSocket<TcpStream>,
    next: u64,
    /// False once the connection is lost. Connect again then.
    pub open: bool,
}

/// The answer to OBS's challenge, as the protocol document describes it.
pub fn answer(password: &str, salt: &str, challenge: &str) -> String {
    let hash = |a: &str, b: &str| STANDARD.encode(Sha256::digest(format!("{a}{b}")));
    hash(&hash(password, salt), challenge)
}

impl Obs {
    pub fn connect(port: u16, password: &str) -> Result<Obs> {
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let stream = TcpStream::connect_timeout(&address, Duration::from_secs(3)).map_err(|_| {
            format!("OBS does not answer on port {port}. Open OBS, then turn on Tools > WebSocket Server Settings > Enable WebSocket server.")
        })?;
        let limit = Some(Duration::from_secs(6));
        stream.set_read_timeout(limit).and_then(|_| stream.set_write_timeout(limit)).map_err(|e| e.to_string())?;
        let (ws, _) = tungstenite::client(format!("ws://127.0.0.1:{port}"), stream).map_err(|_| format!("The program on port {port} is not OBS"))?;
        let mut obs = Obs { ws, next: 0, open: true };

        let hello = obs.receive(0)?;
        // No events: Desktopus asks when it wants to know something.
        let mut identify = json!({ "rpcVersion": 1, "eventSubscriptions": 0 });
        if let Some(auth) = hello.get("authentication") {
            if password.is_empty() {
                return Err("OBS asks for a password. It is in OBS under Tools > WebSocket Server Settings > Show Connect Info.".into());
            }
            let part = |name: &str| auth[name].as_str().unwrap_or_default();
            identify["authentication"] = answer(password, part("salt"), part("challenge")).into();
        }
        obs.send(1, identify)?;
        obs.receive(2)?;
        Ok(obs)
    }

    fn send(&mut self, op: u8, data: Value) -> Result<()> {
        self.ws.send(Message::text(json!({ "op": op, "d": data }).to_string())).map_err(|_| {
            self.open = false;
            "The connection to OBS was lost".into()
        })
    }

    /// The next message of this kind. Others are skipped.
    fn receive(&mut self, op: u64) -> Result<Value> {
        // Assume the worst until a good answer is in.
        self.open = false;
        loop {
            match self.ws.read() {
                Ok(Message::Text(text)) => {
                    let mut message: Value = serde_json::from_str(&text).map_err(|_| "OBS sent something Desktopus does not understand")?;
                    if message["op"] == op {
                        self.open = true;
                        return Ok(message["d"].take());
                    }
                }
                Ok(Message::Close(frame)) => {
                    return Err(match frame.map(|f| u16::from(f.code)) {
                        Some(4009) => "OBS did not accept the password".into(),
                        Some(4010) => "This version of OBS is too old or too new for Desktopus".into(),
                        Some(4011) => "OBS ended the connection from its own window".into(),
                        _ => "OBS closed the connection".into(),
                    })
                }
                Ok(_) => {}
                Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                    return Err("OBS did not answer in time".into())
                }
                Err(_) => return Err("The connection to OBS was lost".into()),
            }
        }
    }

    fn call(&mut self, request: &str, data: Value) -> Result<Value> {
        self.next += 1;
        let id = self.next.to_string();
        self.send(6, json!({ "requestType": request, "requestId": id, "requestData": data }))?;
        loop {
            let mut reply = self.receive(7)?;
            if reply["requestId"] != id.as_str() {
                continue;
            }
            if reply["requestStatus"]["result"] == true {
                return Ok(reply["responseData"].take());
            }
            let status = &reply["requestStatus"];
            return Err(format!("OBS refused {request}: {}", status["comment"].as_str().map_or_else(|| format!("code {}", status["code"]), String::from)));
        }
    }

    pub fn status(&mut self) -> Result<Status> {
        let version = self.call("GetVersion", json!({}))?["obsVersion"].as_str().unwrap_or("").to_string();
        let virtual_camera = match self.call("GetVirtualCamStatus", json!({})) {
            Ok(v) => v["outputActive"].as_bool(),
            Err(e) if !self.open => return Err(e),
            Err(_) => None,
        };
        Ok(Status { version, cameras: self.names(Kind::Camera)?, microphones: self.names(Kind::Microphone)?, virtual_camera })
    }

    fn names(&mut self, kind: Kind) -> Result<Vec<String>> {
        let list = self.call("GetInputList", json!({}))?;
        let fits = |i: &&Value| sources(kind).iter().any(|(base, _)| version(i["inputKind"].as_str().unwrap_or(""), base).is_some());
        Ok(list["inputs"].as_array().into_iter().flatten().filter(fits).filter_map(|i| Some(i["inputName"].as_str()?.to_string())).collect())
    }

    fn filters(&mut self, source: &str) -> Result<Vec<Value>> {
        let mut list = self.call("GetSourceFilterList", json!({ "sourceName": source }))?["filters"].as_array().cloned().unwrap_or_default();
        list.sort_by_key(|f| f["filterIndex"].as_u64());
        Ok(list)
    }

    pub fn read(&mut self, kind: Kind, source: &str) -> Result<Applied> {
        let mut out = Applied { effects: Effects::new(), lut: None, others: 0 };
        for f in self.filters(source)? {
            let Some(e) = effects(kind).iter().find(|e| is_ours(&f, e)) else {
                out.others += 1;
                continue;
            };
            if f["filterEnabled"] == false {
                continue;
            }
            let values = &f["filterSettings"];
            if e.id == "lut" {
                let path = values["image_path"].as_str().unwrap_or("");
                out.lut = path.rsplit(['/', '\\']).next().filter(|n| !n.is_empty()).map(String::from);
            }
            out.effects.insert(e.id.into(), e.settings.iter().filter_map(|(k, ..)| Some((k.to_string(), values[*k].as_f64()?))).collect());
        }
        Ok(out)
    }

    /// Makes Desktopus's filters on this source match `wanted` and removes its other
    /// ones. An empty list removes all of them.
    pub fn apply(&mut self, kind: Kind, source: &str, wanted: &Effects, lut: Option<&Path>) -> Result<Applied> {
        // Check everything first, so a mistake does not leave half a change.
        if !self.names(kind)?.iter().any(|n| n == source) {
            return Err(format!("OBS has no {} called {source}", if kind == Kind::Camera { "camera source" } else { "microphone source" }));
        }
        for (id, values) in wanted {
            let e = effects(kind).iter().find(|e| e.id == id).ok_or_else(|| format!("Desktopus has no effect called {id}"))?;
            for (key, value) in values {
                let (_, low, high) = e.settings.iter().find(|s| s.0 == key).ok_or_else(|| format!("{} has no setting {key}", e.name))?;
                if !(*low..=*high).contains(value) {
                    return Err(format!("{}: {key} must be from {low} to {high}", e.name));
                }
            }
        }
        if wanted.contains_key("lut") && lut.is_none() {
            return Err("There is no LUT file to use".into());
        }
        let before = self.filters(source)?;
        let taken = |name: &str| before.iter().any(|f| f["filterName"] == name);
        if let Some(e) = effects(kind).iter().find(|e| before.iter().any(|f| f["filterName"] == e.name && !is_ours(f, e))) {
            return Err(format!("{source} already has another filter called {}. Rename it in OBS first.", e.name));
        }
        let kinds = self.call("GetSourceFilterKindList", json!({}))?["sourceFilterKinds"].take();
        let newest = |base: &str| {
            let list = kinds.as_array().into_iter().flatten().filter_map(Value::as_str);
            list.filter_map(|k| Some((version(k, base)?, k))).max().map(|(_, k)| k.to_string())
        };
        let mut steps = vec![];
        for e in effects(kind) {
            let exists = before.iter().any(|f| is_ours(f, e));
            match wanted.get(e.id) {
                Some(values) => steps.push((e, exists, Some(settings(e, values, lut)), newest(e.kind).ok_or_else(|| format!("This OBS has no filter for {}", e.name))?)),
                None if exists => steps.push((e, true, None, String::new())),
                None => {}
            }
        }

        // Filters from before the app was renamed get their new name, or go if there is a newer one.
        for e in effects(kind) {
            let old = json!({ "sourceName": source, "filterName": old_name(e), "newFilterName": e.name });
            if before.iter().any(|f| f["filterName"] == old["filterName"] && is_ours(f, e)) {
                self.call(if taken(e.name) { "RemoveSourceFilter" } else { "SetSourceFilterName" }, old)?;
            }
        }
        for (e, exists, values, newest) in &steps {
            let target = json!({ "sourceName": source, "filterName": e.name });
            let with = |more: Value| {
                let mut all = target.clone();
                all.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
                all
            };
            match values {
                None => self.call("RemoveSourceFilter", target)?,
                Some(v) if !exists => self.call("CreateSourceFilter", with(json!({ "filterKind": newest, "filterSettings": v })))?,
                Some(v) => {
                    self.call("SetSourceFilterSettings", with(json!({ "filterSettings": v, "overlay": true })))?;
                    self.call("SetSourceFilterEnabled", with(json!({ "filterEnabled": true })))?
                }
            };
        }
        self.sort(kind, source)?;

        let after = self.filters(source)?;
        for (e, _, values, _) in &steps {
            let now = after.iter().find(|f| is_ours(f, e));
            let good = match (values, now) {
                (None, None) => true,
                (Some(v), Some(f)) => f["filterEnabled"] == true && v.iter().all(|(k, v)| same(v, &f["filterSettings"][k])),
                _ => false,
            };
            if !good {
                return Err(format!("OBS did not keep the settings of {}", e.name));
            }
        }
        self.read(kind, source)
    }

    /// New filters land at the end. Puts Desktopus's own in their right order and
    /// keeps everyone else's order as it is.
    fn sort(&mut self, kind: Kind, source: &str) -> Result<()> {
        let mut last: Option<&Effect> = None;
        for e in effects(kind) {
            let list = self.filters(source)?;
            let place = |e: &Effect| list.iter().position(|f| is_ours(f, e));
            let Some(here) = place(e) else { continue };
            if let Some(before) = last.and_then(place).filter(|b| *b > here) {
                self.call("SetSourceFilterIndex", json!({ "sourceName": source, "filterName": e.name, "filterIndex": before }))?;
            }
            last = Some(e);
        }
        Ok(())
    }

    /// Adds a source for this device to the scene on air. Only on the user's click.
    pub fn create_source(&mut self, kind: Kind, device: &str) -> Result<Status> {
        let name = if kind == Kind::Camera { "Desktopus Camera" } else { "Desktopus Microphone" };
        let known = self.call("GetInputKindList", json!({}))?["inputKinds"].take();
        let known: Vec<&str> = known.as_array().into_iter().flatten().filter_map(Value::as_str).collect();
        let (input, property) = sources(kind)
            .iter()
            .find_map(|(base, property)| Some((known.iter().filter_map(|k| Some((version(k, base)?, *k))).max()?.1, *property)))
            .ok_or("This OBS has no source for this kind of device")?;
        let scene = self.call("GetCurrentProgramScene", json!({}))?;
        let scene = scene["sceneName"].as_str().or(scene["currentProgramSceneName"].as_str()).ok_or("OBS has no scene")?;
        self.call("CreateInput", json!({ "sceneName": scene, "inputName": name, "inputKind": input, "inputSettings": {}, "sceneItemEnabled": true }))?;
        let result = self.choose_device(name, property, device);
        if result.is_err() && self.open {
            // It is Desktopus's own source, made a moment ago.
            let _ = self.call("RemoveInput", json!({ "inputName": name }));
        }
        result?;
        self.status()
    }

    fn choose_device(&mut self, input: &str, property: &str, device: &str) -> Result<()> {
        let items = self.call("GetInputPropertiesListPropertyItems", json!({ "inputName": input, "propertyName": property }))?["propertyItems"].take();
        let item = items.as_array().into_iter().flatten().find(|i| i["itemName"].as_str().is_some_and(|n| n.trim() == device));
        let value = item.map(|i| i["itemValue"].clone()).ok_or_else(|| format!("OBS does not list {device}. Add it in OBS yourself, then choose it here."))?;
        self.call("SetInputSettings", json!({ "inputName": input, "inputSettings": { property: value }, "overlay": true }))?;
        Ok(())
    }

    pub fn virtual_camera(&mut self, on: bool) -> Result<Status> {
        let active = |obs: &mut Obs| Ok::<_, String>(obs.call("GetVirtualCamStatus", json!({}))?["outputActive"] == true);
        if active(self)? != on {
            self.call(if on { "StartVirtualCam" } else { "StopVirtualCam" }, json!({}))?;
            for _ in 0..20 {
                if active(self)? == on {
                    return self.status();
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            return Err(format!("OBS did not {} its virtual camera", if on { "start" } else { "stop" }));
        }
        self.status()
    }
}

/// What this filter was called before the app was renamed.
fn old_name(e: &Effect) -> String {
    e.name.replacen("Desktopus", "Setel", 1)
}

fn is_ours(filter: &Value, e: &Effect) -> bool {
    (filter["filterName"] == e.name || filter["filterName"] == old_name(e)) && version(filter["filterKind"].as_str().unwrap_or(""), e.kind).is_some()
}

fn settings(e: &Effect, values: &BTreeMap<String, f64>, lut: Option<&Path>) -> Map<String, Value> {
    // OBS keeps times as whole numbers.
    let number = |k: &str, v: f64| if k.ends_with("_time") { json!(v.round() as i64) } else { json!(v) };
    let mut out: Map<String, Value> = values.iter().map(|(k, v)| (k.clone(), number(k, *v))).collect();
    match e.id {
        "suppress" => drop(out.insert("method".into(), "rnnoise".into())),
        "lut" => drop(out.insert("image_path".into(), lut.map(|p| p.to_string_lossy().replace('\\', "/")).into())),
        _ => {}
    }
    out
}

fn same(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(a), Some(b)) => (a - b).abs() < 1e-4,
        _ => a == b,
    }
}
