//! 3D models from their files, made while the program runs, and everything that moves on them.
//! `soft` draws them. docs/adding-a-3d-model.md explains the files.
use glam::Vec3;
use kit::Device;
use kit::page::Scene;
use kit::store::Memory;
use kit::theme::{BODY_COLORS, body_color, kind_color};
use make::{Made, Mark, Pose};
use plain::About;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::f32::consts::PI;

mod desk;
pub mod files;
mod geo;
mod ink;
mod keyboard;
mod laptop;
mod legend;
mod make;
mod mouse;
mod pad;
mod plain;
mod solid;

/// Goes up when pictures of the same look come out different, so that kept ones are made again.
pub const LOOKS: u32 = 1;

/// One finish of a real model, or a body colour of a plain one.
#[derive(Clone, Debug, PartialEq)]
pub struct Finish { pub id: String, pub name: String, /** `#rrggbb` */ pub color: String }
/// How a device looks. Cheap: nothing is built for it.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The same for everything that builds the same model in the same finish. Pictures are kept under it.
    pub key: String,
    pub kind: String,
    /// A real model exists, not only the plain one of its kind.
    pub exact: bool,
    /// Id of the model file.
    pub model: Option<String>,
    /// Colour of the body and what else stands out, `#rrggbb`: the card's colour comes from them.
    pub body: String,
    pub accents: Vec<String>,
    pub choice: String,
    pub choices: Vec<Finish>,
    /// The card takes two columns.
    pub wide: bool,
}
const KINDS: [&str; 13] = ["keyboard", "mouse", "controller", "headset", "mic", "webcam", "speaker", "interface", "pad", "tablet", "monitor", "laptop", "other"];
/// What people see first on a product, and its other colours.
fn shows(kind: &str) -> &'static [&'static str] {
    match kind { "mouse" => &["body", "side", "wheel", "rim", "accent"], "controller" => &["body", "key", "stick", "dpad", "face", "accent"], "keyboard" => &["cap", "frame", "modifier", "accent", "ink"], _ => &["body"] }
}
/// The real model of a device: the one the user chose, the one that came in a shared file, else the one its device file names.
fn exact(device: &Device, memory: &Memory) -> Option<Value> {
    let named = |key: &str, of: &str| memory.get(key)[of].as_str().map(String::from);
    [named("models:for", &device.id), named("models:name", &format!("{}:{}", device.kind, device.name.to_lowercase())), device.model3d.clone()].into_iter().flatten().filter(|id| !id.is_empty()).find_map(|id| files::load(&id, &files::file, Some(&device.kind)).ok())
}
fn finishes(model: Option<&Value>, kind: &str) -> Vec<Finish> {
    match model {
        Some(m) => m["finishes"].as_object().into_iter().flatten().map(|(n, f)| Finish { id: n.clone(), name: n.clone(), color: make::color(&f[shows(kind)[0]]).into() }).collect(),
        None => BODY_COLORS.iter().map(|(n, c)| Finish { id: n.to_string(), name: n.to_string(), color: c.to_string() }).collect(),
    }
}
/// The user's own models ("models:for", "models:name") and finishes ("model-colors") are kept in `memory`.
pub fn resolve(device: &Device, memory: &Memory) -> Look {
    let kind = if KINDS.contains(&device.kind.as_str()) { device.kind.as_str() } else { "other" };
    let model = exact(device, memory);
    let choices = finishes(model.as_ref(), kind);
    let wanted = memory.get("model-colors")[&device.id].as_str().map(String::from).filter(|w| choices.iter().any(|c| c.id == *w));
    let choice = wanted.unwrap_or_else(|| if model.is_some() { choices[0].id.clone() } else { kind_color(kind).into() });
    let body = choices.iter().find(|c| c.id == choice).map_or_else(String::new, |c| c.color.clone());
    let accents = model.as_ref().map_or_else(Vec::new, |m| shows(kind)[1..].iter().filter_map(|n| m["finishes"][&choice].get(n)).map(|p| make::color(p).to_string()).collect());
    let about = json!([model, if kind == "keyboard" { &device.model["keys"] } else { &Value::Null }, if kind == "controller" { json!([device.model["labels"], device.model["sticks"], device.model["buttons"]]) } else { Value::Null }, if kind == "monitor" { &device.words } else { &None }]).to_string();
    let hash = about.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100000001b3));
    let id = model.as_ref().and_then(|m| m["id"].as_str()).map(String::from);
    Look {
        key: format!("{}:{choice}:{hash:x}", id.clone().unwrap_or_else(|| format!("generic-{kind}"))),
        kind: kind.into(), exact: model.is_some(), model: id, body, accents, choice, choices, wide: matches!(kind, "keyboard" | "tablet"),
    }
}
/// Remembers the finish the user chose for this device.
pub fn choose(device: &Device, choice: &str, memory: &Memory) {
    let mut all = match memory.get("model-colors") { Value::Object(m) => m, _ => Default::default() };
    all.insert(device.id.clone(), choice.into());
    memory.set("model-colors", all);
}

/// Where the camera stands, in radians. `over` leans it over the model.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Angle { pub azimuth: f32, pub polar: f32, pub over: f32 }
/// The box in a picture of `w` x `h` real pixels the model sits in, and how it is seen.
#[derive(Clone, Copy, Debug)]
pub struct Shot { pub w: usize, pub h: usize, pub rect: soft::Rect, pub angle: Angle, pub zoom: f32, pub pan: [f32; 2] }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot { /** In pixels of the picture. */ pub x: f32, pub y: f32, /** False on the far side. */ pub front: bool }

/// A model that lives: built once, then dressed and moved. Belongs to the thread that draws.
pub struct Live { made: Made, kind: String, pose: Pose, aim: HashMap<String, f32> }
impl Live {
    /// Takes a while. Uses at most the rayon pool it is called in.
    pub fn build(look: &Look, device: &Device) -> Result<Self, String> {
        let kind = look.kind.as_str();
        let v = &device.model;
        let mut about = About {
            body: &look.body, keys: if kind == "keyboard" { legend::keys(&v["keys"]) } else { vec![] }, labels: v["labels"].as_str().unwrap_or("nintendo"),
            symmetric: v["sticks"].as_str().map(|s| s == "symmetric"), buttons: v["buttons"].as_u64().unwrap_or(18) as usize, words: device.words.as_deref(),
        };
        // A model file that became unusable gives way to the plain model.
        let model = look.model.as_ref().and_then(|id| files::load(id, &files::file, Some(kind)).ok()).filter(|m| m["finishes"].get(&look.choice).is_some());
        let real = model.is_some() && matches!(kind, "mouse" | "keyboard" | "controller");
        let mut made = match &model {
            Some(m) => {
                let paint = &m["finishes"][&look.choice];
                match kind {
                    "mouse" => mouse::build(m, paint),
                    "keyboard" => { if about.keys.is_empty() { about.keys = legend::board(); } keyboard::build(m, paint, &about.keys) }
                    "controller" => pad::build(m, paint, &about),
                    _ => desk::build(m, paint, about.words, None),
                }
            }
            None => { if look.exact { about.body = body_color(kind_color(kind)).unwrap_or_default(); } plain::build(kind, &about) }
        };
        made.make.frame(made.home, made.fit, real, look.wide);
        made.make.finish();
        let pose = Pose(made.rest.iter().map(|n| (n.clone(), 0.0, 0.0)).collect());
        let mut live = Self { made, kind: kind.into(), pose, aim: HashMap::new() };
        live.dress(&Scene::default(), [0x3e, 0x6f, 0xd0]);
        live.advance(f32::INFINITY);
        Ok(live)
    }
    /// How it rests.
    pub fn home(&self) -> Angle { Angle { azimuth: self.made.home[0], polar: self.made.home[1], over: 0.0 } }
    /// "Angle", "Front", "Side", "Back", "Top" or "Under".
    pub fn view(&self, name: &str) -> Angle {
        let (mut azimuth, polar, over) = match name { "Front" => (0.0, 1.35, 0.0), "Side" => (-PI / 2.0, 1.3, 0.0), "Back" => (PI, 1.2, 0.0), "Top" => (0.0, 0.04, 0.0), "Under" => (0.0, 0.5, 1.0), _ => return self.home() };
        // The front of a mouse is where its cable would be, away from you.
        if self.kind == "mouse" && matches!(name, "Front" | "Back") { azimuth += PI; }
        Angle { azimuth, polar, over }
    }
    fn part(&self, name: &str) -> Option<&make::Part> { let id = self.alias(name); self.made.make.parts.iter().find(|p| p.id == id) }
    /// Its own name, or the part that goes by this name too.
    fn alias<'a>(&self, name: &'a str) -> &'a str {
        if self.made.make.parts.iter().any(|p| p.id == name) { return name; }
        ALIAS.iter().find(|(kind, other, _)| *kind == self.kind && *other == name).map_or(name, |a| a.2)
    }
    /// Looks at a part.
    pub fn face(&self, part: &str) -> Option<Angle> {
        let n = self.part(part)?.normal;
        let home = self.home();
        Some(if n.y < -0.5 { Angle { azimuth: home.azimuth * 0.5, polar: 0.62, over: 1.0 } } else if n.x.abs() > 0.5 || n.z < -0.5 { Angle { azimuth: n.x.atan2(n.z) * 0.85, polar: 1.05, over: 0.0 } } else { Angle { azimuth: home.azimuth * 0.5, polar: home.polar.min(if n.y > 0.8 { 0.62 } else { 1.2 }), over: 0.0 } })
    }
    /// Names of the parts it has, with their aliases.
    pub fn parts(&self) -> Vec<String> {
        let own = &self.made.make.parts;
        own.iter().map(|p| p.id.clone()).chain(ALIAS.iter().filter(|(kind, name, id)| *kind == self.kind && own.iter().any(|p| p.id == *id) && own.iter().all(|p| p.id != *name)).map(|a| a.1.to_string())).collect()
    }
    /// What it shows from now on. `accent` marks the picked and changed parts.
    pub fn dress(&mut self, scene: &Scene, accent: [u8; 3]) {
        let held: HashSet<&str> = scene.held.iter().map(|p| self.alias(p)).collect();
        let changed: HashSet<&str> = scene.changed.iter().map(|p| self.alias(p)).collect();
        let picked = scene.picked.as_deref().map(|p| self.alias(p));
        let marks: Vec<_> = self.made.make.parts.iter().map(|p| {
            let id = p.id.as_str();
            if held.contains(id) { Some(Mark::Held) } else if picked == Some(id) { Some(Mark::Picked) } else if changed.contains(id) { Some(Mark::Changed) } else { None }
        }).collect();
        // How far everything is moved: right and down are more.
        let mut aim: HashMap<String, f32> = held.iter().map(|id| (format!("p{id}"), 1.0)).collect();
        for (name, to) in [("stick_left", ["lx", "ly"].as_slice()), ("stick_right", &["rx", "ry"]), ("trigger_left", &["p6"]), ("trigger_right", &["p7"])] {
            for (to, v) in to.iter().zip(scene.values.get(name).into_iter().flatten()) { aim.insert(to.to_string(), *v); }
        }
        self.aim = aim;
        let m = &mut self.made;
        if let Some(letter) = m.letter { m.make.name(scene.names.as_ref().unwrap_or(&m.usual), letter); }
        (m.show)(&mut m.make, scene);
        m.make.mark(&marks, soft::decode(Vec3::from(accent.map(f32::from)) / 255.0));
        m.make.place();
    }
    /// Moves keys, sticks and lights on by `ms`. True while something still moves, so that another picture is needed.
    pub fn advance(&mut self, ms: f32) -> bool {
        let go = |speed: f32| move |now: f32, to: f32| if ms == f32::INFINITY || (to - now).abs() < 0.004 { to } else { now + (to - now) * (1.0 - (-ms / speed).exp()) };
        let m = &mut self.made;
        let mut busy = m.make.lift(go(45.0));
        let mut moved = false;
        for (name, now, _) in &mut self.pose.0 {
            let to = self.aim.get(name).copied().unwrap_or(0.0);
            let next = go(28.0)(*now, to);
            moved |= next != *now;
            busy |= next != to;
            *now = next;
        }
        if moved { (m.pose)(&mut m.make, &self.pose); }
        m.make.place();
        busy
    }
    /// Draws into BGRA pixels, over `ground`.
    pub fn draw(&self, room: &mut soft::Room, shot: &Shot, ground: [u8; 3], out: &mut [u8]) { soft::draw(room, &self.made.make.model, shot.w, shot.h, shot.rect, &shot.look(), Some(ground), out); }
    /// The same with nothing behind it, for the website. The colours are multiplied by alpha.
    pub fn cut_out(&self, room: &mut soft::Room, shot: &Shot, out: &mut [u8]) { soft::draw(room, &self.made.make.model, shot.w, shot.h, shot.rect, &shot.look(), None, out); }
    fn seen(&self, shot: &Shot) -> soft::View { soft::View::new(&self.made.make.model.frame, shot.rect, &shot.look()) }
    pub fn spots(&self, shot: &Shot, parts: &[String]) -> Vec<Option<Spot>> {
        let view = self.seen(shot);
        parts.iter().map(|p| { let p = self.part(p)?; let (at, front) = view.project(p.at?, p.normal); Some(Spot { x: at.x, y: at.y, front }) }).collect()
    }
    /// None beside the model, `Some(None)` on it but on no part.
    pub fn pick(&self, shot: &Shot, x: f32, y: f32) -> Option<Option<String>> { self.seen(shot).pick(&self.made.make.model, x, y).map(|t| self.made.make.part_of(t).map(String::from)) }
    /// Bytes its shapes and pictures take.
    pub fn bytes(&self) -> usize { let m = &self.made.make.model; m.meshes.iter().map(soft::Mesh::bytes).sum::<usize>() + m.prints.iter().map(soft::Print::bytes).sum::<usize>() }
}
impl Shot { fn look(&self) -> soft::Look { let a = self.angle; soft::Look { azimuth: a.azimuth, polar: a.polar, over: a.over, zoom: self.zoom, pan: self.pan } } }
/// Other names for the same part: kind, name, part.
const ALIAS: [(&str, &str, &str); 6] = [("mouse", "wheel_up", "wheel"), ("mouse", "wheel_down", "wheel"), ("controller", "stick_left", "8"), ("controller", "stick_right", "9"), ("controller", "trigger_left", "6"), ("controller", "trigger_right", "7")];

#[cfg(test)]
mod tests;
