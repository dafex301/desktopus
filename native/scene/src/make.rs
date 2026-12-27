//! A model while it is put together, and later what moves and changes on it.
use crate::geo::Geo;
use crate::solid::{Solid, hit};
use glam::{Affine3A, Mat3, Quat, Vec3, vec3};
use kit::page::Scene;
use rayon::prelude::*;
use serde_json::Value;
use soft::{Kind, Material, Model, Print, Thing, hex};

/// Reads the numbers of a model file, which are known to be right.
pub trait Read { fn n(&self, k: &str) -> f32; fn xy(&self, k: &str) -> [f32; 2]; fn some(&self, k: &str) -> Option<&Value>; fn all(&self, k: &str) -> &[Value]; fn yes(&self, k: &str) -> bool; }
impl Read for Value {
    fn n(&self, k: &str) -> f32 { self[k].as_f64().unwrap_or(0.0) as f32 }
    fn xy(&self, k: &str) -> [f32; 2] { pair(&self[k]) }
    fn some(&self, k: &str) -> Option<&Value> { self.get(k).filter(|v| !v.is_null()) }
    fn all(&self, k: &str) -> &[Value] { self[k].as_array().map_or(&[], |v| v) }
    fn yes(&self, k: &str) -> bool { self[k].as_bool().unwrap_or(false) }
}
pub fn pair(v: &Value) -> [f32; 2] { [0, 1].map(|i| v[i].as_f64().unwrap_or(0.0) as f32) }

pub fn mat(color: &str, rough: f32, metal: f32) -> Material { Material { color: hex(color).unwrap_or(Vec3::ONE), rough, metal, ..Default::default() } }
pub fn varnish(m: Material, cc: f32, ccr: f32) -> Material { Material { cc, ccr, ..m } }
pub fn gloss(color: &str) -> Material { varnish(mat(color, 0.35, 0.0), 1.0, 0.06) }
pub fn lamp() -> Material { Material { kind: Kind::Lamp, color: Vec3::ONE, ..Default::default() } }
/// The material for a colour of a finish: "#1c1c1c" or { color, roughness, metalness, gloss }.
pub fn matter(paint: &Value, rough: f32) -> Material {
    let n = |k: &str| paint[k].as_f64().map(|v| v as f32);
    let m = mat(color(paint), rough, n("metalness").unwrap_or(0.0));
    if paint.yes("gloss") { varnish(Material { rough: n("roughness").unwrap_or(0.35), ..m }, 1.0, 0.06) } else { Material { rough: n("roughness").unwrap_or(rough), ..m } }
}
pub fn color(paint: &Value) -> &str { paint.as_str().or(paint["color"].as_str()).unwrap_or("#ffffff") }

pub struct Node { up: usize, pub pos: Vec3, pub rot: Quat, pub scale: Vec3, pub shown: bool, pub flat: bool, shape: Option<(usize, u16)>, /** The material while it is marked. */ wear: Option<u16>, part: Option<u16>, /** Where its things are, and how many. */ things: (usize, usize) }
/// What lights up, moves and can be picked.
pub struct Part { pub id: String, pub nodes: Vec<usize>, pub at: Option<Vec3>, pub normal: Vec3, /** How far it comes up when it is picked. */ pub lift: f32, base: f32, up: (f32, f32) }
/// The print on one key.
pub struct Legend { pub part: usize, pub node: usize, pub print: usize, pub mat: u16, pub ink: Vec3, pub size: [f32; 2], name: String }
#[derive(Default)]
pub struct Make { pub nodes: Vec<Node>, geos: Vec<Geo>, pub model: Model, pub parts: Vec<Part>, pub legends: Vec<Legend>, plain: usize, moved: bool, own: Vec<u16> }
/// How far everything is moved, by name: `p` and the part for buttons, `lx`, `ly`, `rx`, `ry` for sticks.
#[derive(Default)]
pub struct Pose(pub Vec<(String, f32, f32)>);
impl Pose { pub fn at(&self, name: &str) -> f32 { self.0.iter().find(|p| p.0 == name).map_or(0.0, |p| p.1) } }

pub const ROOT: usize = 0;
impl Make {
    pub fn new() -> Self { let mut m = Self::default(); m.group(ROOT, [0.0; 3]); m }
    /// A material like another one is the same one.
    pub fn mat(&mut self, m: Material) -> u16 { let (all, own) = (&mut self.model.mats, &self.own); all.iter().enumerate().position(|(i, o)| *o == m && !own.contains(&(i as u16))).unwrap_or_else(|| { all.push(m); all.len() - 1 }) as u16 }
    /// One that changes later.
    pub fn own(&mut self, m: Material) -> u16 { self.model.mats.push(m); self.own.push(self.model.mats.len() as u16 - 1); self.own[self.own.len() - 1] }
    pub fn print(&mut self, p: Print) -> u16 { self.model.prints.push(p); self.model.prints.len() as u16 - 1 }
    pub fn group(&mut self, up: usize, at: [f32; 3]) -> usize {
        self.nodes.push(Node { up, pos: at.into(), rot: Quat::IDENTITY, scale: Vec3::ONE, shown: true, flat: false, shape: None, wear: None, part: None, things: (0, 0) });
        self.nodes.len() - 1
    }
    pub fn geo(&mut self, g: Geo) -> usize { self.geos.push(g); self.geos.len() - 1 }
    pub fn again(&mut self, up: usize, geo: usize, mat: u16, at: [f32; 3]) -> usize { let n = self.group(up, at); self.nodes[n].shape = Some((geo, mat)); n }
    pub fn add(&mut self, up: usize, geo: Geo, mat: u16, at: [f32; 3]) -> usize { let g = self.geo(geo); self.again(up, g, mat, at) }
    /// No shadow falls from it or on it.
    pub fn flat(&mut self, up: usize, geo: Geo, mat: u16, at: [f32; 3]) -> usize { let n = self.add(up, geo, mat, at); self.nodes[n].flat = true; n }
    /// A flat print: it casts nothing and cannot be picked.
    pub fn stick(&mut self, up: usize, geo: Geo, print: Print, color: &str, at: [f32; 3]) -> usize {
        let map = Some(self.print(print));
        let m = self.mat(Material { kind: Kind::Print, map, ..mat(color, 0.6, 0.0) });
        self.flat(up, geo, m, at)
    }
    pub fn part(&mut self, id: impl Into<String>, at: Option<[f32; 3]>, normal: [f32; 3], nodes: Vec<usize>) -> usize {
        self.parts.push(Part { id: id.into(), nodes, at: at.map(Vec3::from), normal: Vec3::from(normal).normalize(), lift: 0.0, base: 0.0, up: (0.0, 0.0) });
        self.parts.len() - 1
    }
    /// The part comes up by `lift` when it is picked, and goes down when it is held.
    pub fn lifts(&mut self, part: usize, lift: f32) { let p = &mut self.parts[part]; (p.lift, p.base) = (lift, self.nodes[p.nodes[0]].pos.y); }
    /// Room for the print on a key, `size` pixels large, that can say something else later.
    #[allow(clippy::too_many_arguments)]
    pub fn legend(&mut self, part: usize, up: usize, geo: usize, at: [f32; 3], kind: Kind, ink: &str, size: [f32; 2]) {
        let map = self.print(Print::ink(1, 1, vec![0]));
        let ink = hex(ink).unwrap_or(Vec3::ZERO);
        let m = self.own(Material { kind, map: Some(map), color: ink, rough: 0.6, ..Default::default() });
        let node = self.again(up, geo, m, at);
        self.nodes[node].shown = false;
        self.legends.push(Legend { part, node, print: map as usize, mat: m, ink, size, name: String::new() });
    }
    /// Prints these names, and nothing on the keys that are not in the map.
    pub fn name(&mut self, names: &std::collections::BTreeMap<String, String>, letter: Letter) {
        for i in 0..self.legends.len() {
            let l = &self.legends[i];
            let name = names.get(&self.parts[l.part].id).map_or("", |n| n);
            if name == l.name { continue; }
            let (node, print, size, name) = (l.node, l.print, l.size, name.to_string());
            self.model.prints[print] = if name.is_empty() { Print::ink(1, 1, vec![0]) } else { letter(&name, size[0], size[1]) };
            self.node(node).shown = !name.is_empty();
            self.legends[i].name = name;
        }
    }
    pub fn color(&mut self, mat: u16, color: Vec3) { self.model.mats[mat as usize].color = color; }
    pub fn node(&mut self, n: usize) -> &mut Node { self.moved = true; &mut self.nodes[n] }

    fn places(&self) -> Vec<(Affine3A, bool)> {
        let mut out: Vec<(Affine3A, bool)> = Vec::with_capacity(self.nodes.len());
        for (i, n) in self.nodes.iter().enumerate() {
            let own = Affine3A::from_scale_rotation_translation(n.scale, n.rot, n.pos);
            out.push(if i == ROOT { (own, n.shown) } else { (out[n.up].0 * own, out[n.up].1 && n.shown) });
        }
        out
    }
    /// The box around all shapes for which `which` is true, as the camera library of the first design worked it out: around the box of each shape.
    fn bounds(&self, which: impl Fn(usize) -> bool) -> (Vec3, Vec3) {
        let at = self.places();
        self.boxes().filter(|(n, _)| which(*n)).fold((Vec3::MAX, Vec3::MIN), |b, (n, c)| c.iter().fold(b, |(a, b), p| { let p = at[n].0.transform_point3(*p); (a.min(p), b.max(p)) }))
    }
    /// The corners of the box around each shape, in its own space.
    fn boxes(&self) -> impl Iterator<Item = (usize, [Vec3; 8])> {
        let own: Vec<_> = self.geos.iter().map(Geo::bounds).collect();
        self.nodes.iter().enumerate().filter_map(move |(i, n)| { let (a, b) = own[n.shape?.0]; (a.x <= b.x).then_some((i, std::array::from_fn(|i| vec3(if i & 1 > 0 { b.x } else { a.x }, if i & 2 > 0 { b.y } else { a.y }, if i & 4 > 0 { b.z } else { a.z })))) })
    }
    fn over(&self, n: usize) -> bool { self.nodes[n].shape.is_some_and(|s| self.model.mats[s.1 as usize].over()) }

    /// Stands a real model on the floor, in the size of the plain ones, and darkens it.
    pub fn stand(&mut self, size: [f32; 2]) {
        let (a, b) = self.bounds(|_| true);
        let k = (size[0] / (b.x - a.x)).min(size[1] / (b.z - a.z));
        let root = &mut self.nodes[ROOT];
        root.scale *= k;
        root.pos = vec3(-(a.x + b.x) / 2.0, -a.y, -(a.z + b.z) / 2.0) * k;
        // Dark products stay dark in this bright room. The colours of model files were chosen as they look, not as they are.
        for m in &mut self.model.mats { if !m.over() && m.map.is_none() { m.color *= 0.42 + 0.58 * (light(m.color) / 0.45).min(1.0); } }
    }
    /// What the camera needs to know, when the maker of the model did not say: what it sees of each piece from the usual side.
    pub fn frame(&mut self, home: [f32; 2], known: Option<([f32; 2], [f32; 3])>, exact: bool, wide: bool) {
        let (min, max) = self.bounds(|_| true);
        let (size, middle) = (max - min, (max + min) / 2.0);
        let (fit, center) = known.map(|(f, c)| (f, c.into())).unwrap_or_else(|| {
            let center = middle * vec3(1.0, 0.7, 1.0);
            let ((sa, ca), (sp, cp)) = (home[0].sin_cos(), home[1].sin_cos());
            let (right, up) = (vec3(ca, 0.0, -sa), vec3(-cp * sa, sp, -cp * ca));
            let (at, mut far) = (self.places(), [0f32; 2]);
            for (n, c) in self.boxes() { if !self.over(n) { for p in c { let v = at[n].0.transform_point3(p) - center; far = [far[0].max(v.dot(right).abs()), far[1].max(v.dot(up).abs())]; } } }
            ([(far[0] * 0.95).max(size.x / 2.0).max(size.z / 2.0), (far[1] * if exact { 0.92 } else { 1.02 }).max(size.z / 2.4)], center)
        });
        self.model.frame = soft::Frame { wide, fit, center, min, max };
    }
    /// The shapes as they are drawn. After this none can be added.
    pub fn finish(&mut self) {
        let at = self.places();
        let geos = std::mem::take(&mut self.geos);
        // How large each shape is drawn, and whether it needs its places in a picture.
        let mut uses = vec![(0f32, false, false); geos.len()];
        for (i, n) in self.nodes.iter().enumerate() {
            let Some((g, m)) = n.shape else { continue };
            let m = &self.model.mats[m as usize];
            let k = Mat3::from(at[i].0.matrix3);
            uses[g].0 = uses[g].0.max(k.x_axis.length().max(k.y_axis.length()).max(k.z_axis.length()));
            uses[g].1 |= m.map.is_some();
            uses[g].2 |= m.rise.is_some();
        }
        // Less than this cannot be seen, in units.
        const SLACK: f32 = 0.0006;
        let made: Vec<Vec<soft::Mesh>> = geos.into_par_iter().zip(uses).map(|(g, (k, map, rise))| soft::Mesh::new(&g.pos, &g.nrm, if map || rise { &g.uv } else { &[] }, &g.idx, if map { 0.0 } else { SLACK / k.max(1e-9) })).collect();
        let mut first = vec![];
        for m in made { let from = self.model.meshes.len(); self.model.meshes.extend(m); first.push(from..self.model.meshes.len()); }
        for n in &mut self.nodes {
            let Some((g, mat)) = n.shape else { continue };
            n.things = (self.model.things.len(), first[g].len());
            for mesh in first[g].clone() { self.model.things.push(Thing { mesh: mesh as u16, mat, at: Affine3A::IDENTITY, shown: true, flat: n.flat }); }
        }
        for i in 0..self.parts.len() { for n in self.parts[i].nodes.clone() { for n in self.below(n) { self.nodes[n].part.get_or_insert(i as u16); } } }
        self.plain = self.model.mats.len();
        self.moved = true;
        self.place();
        // Where each part is touched by a line from outside.
        for i in 0..self.parts.len() {
            if self.parts[i].at.is_some() { continue; }
            let own: Vec<usize> = self.parts[i].nodes.iter().flat_map(|n| self.below(*n)).filter(|n| !self.over(*n)).flat_map(|n| { let (a, b) = self.nodes[n].things; a..a + b }).collect();
            let (a, b) = self.model.around(&own);
            let (mid, normal) = ((a + b) / 2.0, self.parts[i].normal);
            let from = mid + normal * 4.0;
            self.parts[i].at = Some(self.model.meet(from, -normal, |t| own.contains(&t)).map_or(mid, |(_, k)| from - normal * k));
        }
    }
    /// A node and everything on it.
    fn below(&self, n: usize) -> Vec<usize> {
        let mut out = vec![n];
        for i in n + 1..self.nodes.len() { if out.contains(&self.nodes[i].up) { out.push(i); } }
        out
    }
    /// Brings what is drawn up to date with the nodes.
    pub fn place(&mut self) {
        if !std::mem::take(&mut self.moved) { return; }
        for ((at, shown), n) in self.places().into_iter().zip(&self.nodes) { for t in &mut self.model.things[n.things.0..n.things.0 + n.things.1] { (t.at, t.shown) = (at, shown); } }
        self.model.stamp = soft::stamp();
    }
    pub fn part_of(&self, thing: usize) -> Option<&str> { self.nodes.iter().find(|n| (n.things.0..n.things.0 + n.things.1).contains(&thing)).and_then(|n| n.part).map(|p| self.parts[p as usize].id.as_str()) }

    /// A lit, picked or changed part wears another version of its material. `marks` holds "held", "picked" or "changed" for each part.
    pub fn mark(&mut self, marks: &[Option<Mark>], accent: Vec3) {
        self.model.mats.truncate(self.plain);
        for n in &mut self.nodes { n.wear = None; }
        for (i, mark) in marks.iter().enumerate() {
            let on = mark.filter(|m| *m != Mark::Changed).map(|_| if light(accent) > 0.3 { hex("#14161A").unwrap() } else { Vec3::ONE });
            for l in self.legends.iter().filter(|l| l.part == i) { self.model.mats[l.mat as usize].color = on.unwrap_or(l.ink); }
            let Some(mark) = mark else { continue };
            let (mixed, shine) = match mark { Mark::Held => (0.8, 0.35), Mark::Picked => (1.0, 0.0), Mark::Changed => (0.55, 0.0) };
            for n in self.parts[i].nodes.clone().into_iter().flat_map(|n| self.below(n)).collect::<Vec<_>>() {
                if self.over(n) { continue; }
                let Some((_, base)) = self.nodes[n].shape else { continue };
                let mut m = self.model.mats[base as usize];
                // Letters printed on a part stay readable: it gets the colour from the glow.
                if m.map.is_some() { if m.kind != Kind::Lamp { m.glow = accent * (0.25 + shine); m.rise = None; } } else {
                    m.color = m.color.lerp(accent, mixed);
                    if shine > 0.0 && m.kind != Kind::Lamp { m.glow = accent * shine; }
                    if *mark == Mark::Picked { (m.metal, m.rough) = (0.0, 0.4); }
                }
                let from = self.plain;
                let same = self.model.mats[from..].iter().position(|o| *o == m).map(|i| i + from).unwrap_or_else(|| { self.model.mats.push(m); self.model.mats.len() - 1 });
                self.nodes[n].wear = Some(same as u16);
            }
        }
        for n in &self.nodes { if let Some((_, mat)) = n.shape { for t in &mut self.model.things[n.things.0..n.things.0 + n.things.1] { t.mat = n.wear.unwrap_or(mat); } } }
        for (p, mark) in self.parts.iter_mut().zip(marks) { p.up.1 = match mark { Some(Mark::Held) => -0.4, Some(Mark::Picked) => 1.0, _ => 0.0 }; }
    }
    /// Moves lifted parts on. True while one still moves.
    pub fn lift(&mut self, go: impl Fn(f32, f32) -> f32) -> bool {
        let mut busy = false;
        for i in 0..self.parts.len() {
            let p = &mut self.parts[i];
            let next = go(p.up.0, p.up.1);
            if p.lift == 0.0 || next == p.up.0 { continue; }
            p.up.0 = next;
            busy |= next != p.up.1;
            let (n, y) = (p.nodes[0], p.base + next * p.lift);
            self.node(n).pos.y = y;
        }
        busy
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mark { Held, Picked, Changed }
pub fn light(c: Vec3) -> f32 { c.dot(vec3(0.2126, 0.7152, 0.0722)) }

/// What a builder returns beside the shapes.
pub struct Made {
    pub make: Make, pub home: [f32; 2], pub fit: Option<([f32; 2], [f32; 3])>,
    /// Lights and turned knobs.
    pub show: Act<Scene>,
    pub rest: Vec<String>, pub pose: Act<Pose>,
    /// The usual names of the keys, and how one is printed on a key of so many pixels.
    pub usual: std::collections::BTreeMap<String, String>, pub letter: Option<Letter>,
}
pub type Act<T> = Box<dyn Fn(&mut Make, &T) + Send>;
pub type Letter = fn(&str, f32, f32) -> Print;
impl Made { pub fn new(make: Make, home: [f32; 2]) -> Self { Self { make, home, fit: None, show: Box::new(|_, _| {}), rest: vec![], pose: Box::new(|_, _| {}), usual: Default::default(), letter: None } } }

/// Where the small extra pieces of one side of a model lie: the solid, where to look for it, from which direction, and what is up.
pub struct Side<'a> { pub name: &'a str, pub solid: &'a (dyn Fn(f32, f32, f32) -> f32 + Sync), pub from: fn(f32, f32) -> Vec3, pub into: Vec3, pub up: Vec3 }
/// The small extra pieces of a model file.
pub fn details(m: &mut Make, list: &[Value], sides: &[Side], paints: &Value, root: usize) {
    fn solid(f: &(dyn Fn(f32, f32, f32) -> f32 + Sync)) -> impl Solid { move |x, y, z| f(x, y, z) }
    for d in list {
        let Some(s) = sides.iter().find(|s| d["on"] == s.name) else { continue };
        let ([x, y], [w, h]) = (d.xy("at"), d.xy("size"));
        let Some(p) = hit(solid(s.solid), (s.from)(x, y), s.into, 200.0) else { continue }; // beside the body
        let paint = d["paint"].as_str().and_then(|n| paints.get(n)).unwrap_or(&d["paint"]);
        let mat = m.mat(matter(paint, 0.55));
        let n = m.add(root, crate::geo::tile(w, h, d.n("corner"), d.n("height")), mat, p.to_array());
        let slope = |v: Vec3| (s.solid)(p.x + v.x, p.y + v.y, p.z + v.z) - (s.solid)(p.x - v.x, p.y - v.y, p.z - v.z);
        let z = (vec3(slope(Vec3::X * 0.4), slope(Vec3::Y * 0.4), slope(Vec3::Z * 0.4))).normalize_or(-s.into);
        let x = s.up.cross(z).normalize_or(Vec3::X);
        m.nodes[n].rot = Quat::from_mat3(&Mat3::from_cols(x, z.cross(x), z));
    }
}
