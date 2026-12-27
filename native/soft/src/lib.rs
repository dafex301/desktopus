//! Draws a product in 3D with the processor alone: the light, shadow and materials of the old view, without a graphics card.
use glam::{Affine3A, Mat3, Quat, Vec2, Vec3, Vec4, vec3};
use rayon::prelude::*;
use std::sync::LazyLock;

/// How a material meets the light.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind { #[default] Solid, /** Shines by itself, the same from everywhere. */ Lamp, /** Lies on something and is seen through where its picture is. */ Print, /** The same, but shines by itself. */ Ink, /** Adds its light to what is below it. */ Halo }
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Material {
    pub kind: Kind, pub color: Vec3, pub rough: f32, pub metal: f32,
    /// A layer of clear varnish, and how rough that is.
    pub cc: f32, pub ccr: f32,
    pub map: Option<u16>, /** The picture repeats. */ pub again: bool,
    /// Light of its own on top, times the picture `rise` when there is one.
    pub glow: Vec3, pub rise: Option<u16>,
}
impl Material {
    /// Lies on something: casts no shadow and cannot be picked.
    pub fn over(&self) -> bool { matches!(self.kind, Kind::Print | Kind::Ink | Kind::Halo) }
}

/// A shape, packed small. Many things may share it.
pub struct Mesh { low: Vec3, step: Vec3, pos: Vec<[u16; 3]>, nrm: Vec<[i16; 2]>, uvs: Vec<[f32; 2]>, tris: Vec<[u16; 3]> }
impl Mesh {
    /// Leaves out triangles that change the surface by less than `slack`. Without `idx` every three points are a triangle.
    /// Very large shapes come back in several pieces.
    pub fn new(pos: &[Vec3], nrm: &[Vec3], uvs: &[[f32; 2]], idx: &[u32], slack: f32) -> Vec<Self> {
        let low = pos.iter().fold(Vec3::MAX, |a, b| a.min(*b));
        let size = (pos.iter().fold(Vec3::MIN, |a, b| a.max(*b)) - low).max(Vec3::splat(1e-6));
        let step = size / 65535.0;
        let small: Vec<[u16; 3]> = pos.iter().map(|p| ((*p - low) / step + 0.5).to_array().map(|v| v as u16)).collect();
        let sides: Vec<[i16; 2]> = nrm.iter().map(|n| pack(*n)).collect();
        let mut own = Vec::new();
        if idx.is_empty() {
            // Corners at the same place that look the same way become one point.
            let mut seen = std::collections::HashMap::with_capacity(pos.len());
            own = (0..pos.len()).map(|i| *seen.entry((small[i], sides[i], uvs.get(i).map(|u| u.map(f32::to_bits)))).or_insert(i as u32)).collect();
            own = own.as_chunks::<3>().0.iter().filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).flatten().copied().collect();
        }
        let idx = if idx.is_empty() { &own } else { idx };
        let mut less = Vec::new();
        if slack > 0.0 && idx.len() >= 90 {
            let bytes: Vec<u8> = pos.iter().flat_map(|p| p.to_array()).flat_map(f32::to_le_bytes).collect();
            let points = meshopt::VertexDataAdapter::new(&bytes, 12, 0).unwrap();
            let sides: Vec<[f32; 3]> = nrm.iter().map(|n| n.to_array()).collect();
            less = meshopt::simplify_with_attributes_and_locks(idx, &points, sides.as_flattened(), &[0.25; 3], 12, &vec![false; pos.len()], 0, slack / size.max_element(), meshopt::SimplifyOptions::None, None);
        }
        let idx = if less.is_empty() { idx } else { &less };
        // Only the points that are still used.
        let mut out = Vec::new();
        let mut rest = idx.as_chunks::<3>().0;
        while !rest.is_empty() {
            let mut to = vec![u32::MAX; pos.len()];
            let mut m = Self { low, step, pos: vec![], nrm: vec![], uvs: vec![], tris: vec![] };
            let mut n = 0;
            while n < rest.len() && m.pos.len() < 65533 {
                m.tris.push(rest[n].map(|i| {
                    let (t, i) = (&mut to[i as usize], i as usize);
                    if *t == u32::MAX { *t = m.pos.len() as u32; m.pos.push(small[i]); m.nrm.push(sides[i]); if let Some(u) = uvs.get(i) { m.uvs.push(*u); } }
                    *t as u16
                }));
                n += 1;
            }
            rest = &rest[n..];
            m.pos.shrink_to_fit(); m.nrm.shrink_to_fit(); m.uvs.shrink_to_fit(); m.tris.shrink_to_fit();
            out.push(m);
        }
        out
    }
    pub fn triangles(&self) -> usize { self.tris.len() }
    pub fn bytes(&self) -> usize { self.pos.len() * 10 + self.uvs.len() * 8 + self.tris.len() * 6 }
    fn point(&self, i: u16) -> Vec3 { let p = self.pos[i as usize]; self.low + self.step * vec3(p[0].into(), p[1].into(), p[2].into()) }
}

/// A shape somewhere in the model.
#[derive(Clone, Copy)]
pub struct Thing { pub mesh: u16, pub mat: u16, pub at: Affine3A, pub shown: bool, /** No shadow falls from it or on it. */ pub flat: bool }
/// What the camera and the floor need to know about a model at rest.
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame { pub wide: bool, /** Half of what has to be seen, across and up. */ pub fit: [f32; 2], pub center: Vec3, pub min: Vec3, pub max: Vec3 }
#[derive(Default)]
pub struct Model {
    pub meshes: Vec<Mesh>, pub mats: Vec<Material>, pub prints: Vec<Print>, pub things: Vec<Thing>, pub frame: Frame,
    /// Another number from `stamp` after something moved, came or went: the shadow is worked out again.
    pub stamp: u64,
}
pub fn stamp() -> u64 { static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1); LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed) }

/// A picture on a surface, in steps of half the size. The colour is already multiplied by alpha.
pub struct Print { steps: Vec<(usize, usize, Vec<[u8; 4]>)>, /** Only how much ink there is, a byte for each place. */ ink: Vec<(usize, usize, Vec<u8>)> }
impl Print {
    pub fn ink(w: usize, h: usize, first: Vec<u8>) -> Self {
        let mut ink = vec![(w, h, first)];
        while let Some((w, h, px)) = ink.last() && *w > 8 && *h > 8 {
            let (nw, nh) = (w / 2, h / 2);
            let next = (0..nw * nh).map(|i| { let at = i / nw * 2 * w + i % nw * 2; ((u32::from(px[at]) + u32::from(px[at + 1]) + u32::from(px[at + w]) + u32::from(px[at + w + 1]) + 2) / 4) as u8 }).collect();
            ink.push((nw, nh, next));
        }
        Self { steps: vec![], ink }
    }
    pub fn bytes(&self) -> usize { self.steps.iter().map(|s| s.2.len() * 4).sum::<usize>() + self.ink.iter().map(|s| s.2.len()).sum::<usize>() }
    fn size(&self) -> f32 { self.steps.first().map(|s| s.0 * s.1).or(self.ink.first().map(|s| s.0 * s.1)).unwrap_or(1) as f32 }
    pub fn new(w: usize, h: usize, first: Vec<[u8; 4]>) -> Self {
        let mut steps = vec![(w, h, first)];
        while steps.last().is_some_and(|(w, h, _)| *w > 8 && *h > 8) {
            let (w, h, px) = steps.last().unwrap();
            let (nw, nh) = (w / 2, h / 2);
            let next = (0..nw * nh).map(|i| { let at = i / nw * 2 * w + i % nw * 2; std::array::from_fn(|c| ((u32::from(px[at][c]) + u32::from(px[at + 1][c]) + u32::from(px[at + w][c]) + u32::from(px[at + w + 1][c]) + 2) / 4) as u8) }).collect();
            steps.push((nw, nh, next));
        }
        Self { steps, ink: vec![] }
    }
    /// The colour at a place, 0 to 1. `texels` is how much of the full picture falls on one pixel, as an area.
    fn at(&self, uv: Vec2, texels: f32, again: bool) -> Vec4 {
        let uv = if again { uv - uv.floor() } else { uv };
        let last = self.steps.len().max(self.ink.len()) - 1;
        let level = (0.5 * texels.max(1e-6).log2() - 0.4).clamp(0.0, last as f32);
        let one = |i: usize| {
            let (w, h) = self.steps.get(i).map(|s| (s.0, s.1)).unwrap_or_else(|| (self.ink[i].0, self.ink[i].1));
            let (x, y) = ((uv.x * w as f32 - 0.5).clamp(0.0, w as f32 - 1.01), ((1.0 - uv.y) * h as f32 - 0.5).clamp(0.0, h as f32 - 1.01));
            let (ix, iy) = (x as usize, y as usize);
            let (fx, fy) = (x - ix as f32, y - iy as f32);
            let (jx, jy) = ((ix + 1).min(w - 1), (iy + 1).min(h - 1));
            if let Some(s) = self.steps.get(i) {
                let g = |x: usize, y: usize| { let p = s.2[y * w + x]; Vec4::new(p[0].into(), p[1].into(), p[2].into(), p[3].into()) };
                g(ix, iy).lerp(g(jx, iy), fx).lerp(g(ix, jy).lerp(g(jx, jy), fx), fy) / 255.0
            } else {
                let g = |x: usize, y: usize| f32::from(self.ink[i].2[y * w + x]);
                Vec4::splat(((g(ix, iy) * (1.0 - fx) + g(jx, iy) * fx) * (1.0 - fy) + (g(ix, jy) * (1.0 - fx) + g(jx, jy) * fx) * fy) / 255.0)
            }
        };
        let i = level as usize;
        if i < last { one(i).lerp(one(i + 1), level - i as f32) } else { one(i) }
    }
}
/// From the numbers of a picture to light, and back.
pub fn decode(v: Vec3) -> Vec3 { v.to_array().map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }).into() }

pub fn hex(color: &str) -> Option<Vec3> {
    let n = u32::from_str_radix(color.strip_prefix('#').filter(|c| c.len() == 6)?, 16).ok()?;
    Some(decode(vec3((n >> 16) as f32, (n >> 8 & 255) as f32, (n & 255) as f32) / 255.0))
}

fn pack(n: Vec3) -> [i16; 2] {
    let n = n / (n.x.abs() + n.y.abs() + n.z.abs()).max(1e-9);
    let (x, y) = if n.z >= 0.0 { (n.x, n.y) } else { ((1.0 - n.y.abs()).copysign(n.x), (1.0 - n.x.abs()).copysign(n.y)) };
    [(x * 32767.0) as i16, (y * 32767.0) as i16]
}
#[inline(always)]
fn unpack(n: [i16; 2]) -> Vec3 {
    let (x, y) = (f32::from(n[0]) / 32767.0, f32::from(n[1]) / 32767.0);
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    let n = vec3(x - t.copysign(x), y - t.copysign(y), z);
    n * (1.0 / n.length_squared().sqrt())
}

// ---- light ----

const SUN: Vec3 = vec3(-3.2, 6.5, 2.6);
const SUN_COLOR: Vec3 = vec3(0.62, 0.62 * 0.98, 0.62 * 0.95); // times pi, which the diffuse part divides by again

/// How far the nearest thing towards the sun is, from 1 to 65535 for `deep.0` and up. 0 is nothing.
struct Shadow { side: Vec3, up: Vec3, to: Vec3, low: Vec2, scale: f32, deep: (f32, f32), map: Vec<u16> }
const SHADOW: usize = 640;
impl Shadow {
    fn new(model: &Model, turn: &Affine3A, mut map: Vec<u16>) -> Self {
        let to = SUN.normalize();
        let side = Vec3::Y.cross(to).normalize();
        let up = to.cross(side);
        let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
        for p in corners(model.frame.min, model.frame.max) {
            let p = turn.transform_point3(p);
            let q = vec3(p.dot(side), p.dot(up), p.dot(to));
            low = low.min(q);
            high = high.max(q);
        }
        low -= vec3(0.05, 0.05, 0.3);
        let scale = SHADOW as f32 / ((high - low).truncate().max_element() + 0.05);
        let deep = (low.z, 65535.0 / (high.z + 0.3 - low.z));
        map.clear();
        map.resize(SHADOW * SHADOW, 0);
        let solid: Vec<(&Mesh, Vec<Vec3>)> = model.things.par_iter().filter(|t| { let k = model.mats[t.mat as usize].kind; t.shown && !t.flat && k == Kind::Solid }).map(|t| {
            let mesh = &model.meshes[t.mesh as usize];
            let at = *turn * t.at;
            (mesh, (0..mesh.pos.len()).map(|i| { let p = at.transform_point3(mesh.point(i as u16)); vec3((p.dot(side) - low.x) * scale, (p.dot(up) - low.y) * scale, (p.dot(to) - deep.0) * deep.1) }).collect())
        }).collect();
        const BAND: usize = 64;
        map.par_chunks_mut(SHADOW * BAND).enumerate().for_each(|(band, map)| for (mesh, at) in &solid {
            let (top, end) = ((band * BAND) as f32, ((band + 1) * BAND) as f32);
            for t in &mesh.tris {
                let [a, b, c] = t.map(|i| at[i as usize]);
                let (y0, y1) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
                if y1 < top || y0 >= end { continue; }
                let area = (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x);
                if area < 1e-9 { continue; }
                let y0 = (y0.max(top) - top) as usize;
                let y1 = ((y1 - top).ceil() as usize).min(BAND - 1);
                let (ux, wx) = ((b.y - c.y) / area, (c.y - a.y) / area);
                for y in y0..=y1 {
                    // Each corner has its share, which changes evenly along a row: inside, all three are above 0.
                    let py = y as f32 + 0.5 + top;
                    let (u, w) = ((b.x * (c.y - py) - (b.y - py) * c.x) / area, (c.x * (a.y - py) - (c.y - py) * a.x) / area);
                    let (mut from, mut to) = (0.5, SHADOW as f32 - 0.5);
                    for (at, step) in [(u, ux), (w, wx), (1.0 - u - w, -ux - wx)] { if step > 0.0 { from = f32::max(from, -at / step); } else if step < 0.0 { to = f32::min(to, -at / step); } else if at < 0.0 { to = -1.0; } }
                    let (from, to) = ((from - 0.5).ceil() as usize, (to + 0.5).max(0.0) as usize);
                    let (z, step) = (c.z + u * (a.z - c.z) + w * (b.z - c.z), ux * (a.z - c.z) + wx * (b.z - c.z));
                    for x in from..to { let d = &mut map[y * SHADOW + x]; *d = (*d).max((z + step * (x as f32 + 0.5)) as u16); }
                }
            }
        });
        Self { side, up, to, low: low.truncate(), scale, deep, map }
    }
    /// How much of the sun arrives, softened over a small square.
    #[inline]
    fn lit(&self, p: Vec3) -> f32 {
        let q = (Vec2::new(p.dot(self.side), p.dot(self.up)) - self.low) * self.scale - 0.5;
        if q.min_element() < -20.0 || q.max_element() > SHADOW as f32 + 20.0 { return 1.0; }
        let d = ((p.dot(self.to) + 0.006 - self.deep.0) * self.deep.1).max(0.0) as i32; // 0 in the map is empty and never in the way
        let r = 0.0205 * self.scale / 2.0;
        let mut sum = 0.0;
        for (j, i) in [(-0.6f32, -0.6f32), (0.6, -0.6), (-0.6, 0.6), (0.6, 0.6)] {
            let at = (q + Vec2::new(j, i) * r + 64.0).max(Vec2::ZERO);
            let (x, y) = (at.x as i32, at.y as i32);
            let k = Vec2::new(at.x - x as f32, at.y - y as f32);
            let (x, y) = (x - 64, y - 64);
            let one = |x: i32, y: i32| if x < 0 || y < 0 || x >= SHADOW as i32 || y >= SHADOW as i32 || i32::from(self.map[y as usize * SHADOW + x as usize]) <= d { 1.0 } else { 0.0 };
            let top = one(x, y) * (1.0 - k.x) + one(x + 1, y) * k.x;
            let low = one(x, y + 1) * (1.0 - k.x) + one(x + 1, y + 1) * k.x;
            sum += top * (1.0 - k.y) + low * k.y;
        }
        sum / 4.0
    }
}

fn corners(min: Vec3, max: Vec3) -> [Vec3; 8] { std::array::from_fn(|i| vec3(if i & 1 > 0 { max.x } else { min.x }, if i & 2 > 0 { max.y } else { min.y }, if i & 4 > 0 { max.z } else { min.z })) }

/// How dark the floor is around the model: the shadow of the sun and a soft spot.
struct Floor { low: Vec2, scale: f32, map: Vec<u8> }
const FLOOR: usize = 256;
impl Floor {
    fn new(frame: &Frame, shadow: &Shadow) -> Self {
        let (size, middle) = (frame.max - frame.min, (frame.max + frame.min) / 2.0);
        let half = size.x.max(size.z) * 0.725 + size.y;
        let low = Vec2::new(middle.x, middle.z) - half;
        let scale = FLOOR as f32 / (2.0 * half);
        let map = (0..FLOOR * FLOOR).into_par_iter().map(|i| {
            let p = low + (Vec2::new((i % FLOOR) as f32, (i / FLOOR) as f32) + 0.5) / scale;
            let r = Vec2::new((p.x - middle.x) / size.x, (p.y - middle.z) / size.z).length() / 0.725;
            let spot = if r >= 1.0 { 0.0 } else if r < 0.45 { 0.36 - 0.17 * r / 0.45 } else { 0.19 * (1.0 - r) / 0.55 };
            ((1.0 - (1.0 - spot) * (1.0 - 0.2 * (1.0 - shadow.lit(vec3(p.x, 0.0, p.y))))) * 510.0 + 0.5) as u8 // never darker than one half
        }).collect();
        Self { low, scale, map }
    }
    #[inline]
    fn at(&self, x: f32, z: f32) -> f32 {
        let q = (Vec2::new(x, z) - self.low) * self.scale - 0.5;
        let end = FLOOR as f32 - 1.0;
        if !(q.x >= 0.0 && q.y >= 0.0 && q.x < end && q.y < end) { return 0.0; }
        let (ix, iy) = (q.x as usize, q.y as usize);
        let (fx, fy) = (q.x - ix as f32, q.y - iy as f32);
        let i = iy * FLOOR + ix;
        let g = |i: usize| f32::from(self.map[i]);
        ((g(i) * (1.0 - fx) + g(i + 1) * fx) * (1.0 - fy) + (g(i + FLOOR) * (1.0 - fx) + g(i + FLOOR + 1) * fx) * fy) / 510.0
    }
}

/// The room of soft boxes that gives even light and reflections, seen from the middle.
fn room(d: Vec3) -> Vec3 {
    const BOXES: [([f32; 3], [f32; 3], f32); 4] = [([9.0, 0.1, 6.0], [0.0, 8.6, 0.0], 3.0), ([0.1, 6.0, 7.0], [-9.0, 4.0, 3.0], 2.0), ([5.0, 6.0, 0.1], [8.0, 3.0, -7.0], 1.3), ([5.0, 3.0, 0.1], [3.0, 4.0, 9.5], 1.0)];
    let inv = d.recip();
    let (mut near, mut color) = (f32::MAX, vec3(0.36, 0.365, 0.38));
    for (size, at, level) in BOXES {
        let (h, c) = (Vec3::from(size) / 2.0, Vec3::from(at));
        let (a, b) = ((c - h) * inv, (c + h) * inv);
        let (t0, t1) = (a.min(b).max_element(), a.max(b).min_element());
        // Past the walls of the room nothing is seen.
        if t0 > 0.0 && t0 <= t1 && t0 < near { near = t0; color = Vec3::splat(level); }
    }
    color
}
const EDGE: usize = 24;
const LEVELS: usize = 8;
/// The room blurred for each roughness: LEVELS cubes with six sides of EDGE by EDGE.
static ROOM: LazyLock<Vec<Vec3>> = LazyLock::new(|| {
    (0..LEVELS * 6 * EDGE * EDGE).into_par_iter().map(|i| {
        let (level, face, y, x) = (i / (6 * EDGE * EDGE), i / (EDGE * EDGE) % 6, i / EDGE % EDGE, i % EDGE);
        let (u, v) = ((x as f32 + 0.5) / EDGE as f32 * 2.0 - 1.0, (y as f32 + 0.5) / EDGE as f32 * 2.0 - 1.0);
        let n = side(face, u, v).normalize();
        let a = (level as f32 / (LEVELS - 1) as f32).powi(2).max(0.002);
        let t = (if n.y.abs() < 0.9 { Vec3::Y } else { Vec3::X }).cross(n).normalize();
        let b = n.cross(t);
        let (mut sum, mut weight) = (Vec3::ZERO, 0.0);
        const N: u32 = 384;
        for k in 0..N {
            let (r, phi) = ((k as f32 + 0.5) / N as f32, (k.reverse_bits() as f32 / u32::MAX as f32) * std::f32::consts::TAU);
            let cos = ((1.0 - r) / (1.0 + (a * a - 1.0) * r)).sqrt();
            let sin = (1.0 - cos * cos).max(0.0).sqrt();
            let h = t * (sin * phi.cos()) + b * (sin * phi.sin()) + n * cos;
            let l = h * (2.0 * n.dot(h)) - n;
            let w = n.dot(l);
            if w > 0.0 { sum += room(l) * w; weight += w; }
        }
        sum / weight
    }).collect()
});
fn side(face: usize, u: f32, v: f32) -> Vec3 {
    match face { 0 => vec3(1.0, u, v), 1 => vec3(-1.0, u, v), 2 => vec3(u, 1.0, v), 3 => vec3(u, -1.0, v), 4 => vec3(u, v, 1.0), _ => vec3(u, v, -1.0) }
}
#[inline]
fn seen(map: &[Vec3], d: Vec3, rough: f32) -> Vec3 {
    let a = d.abs();
    let (face, m, u, v) = if a.x >= a.y && a.x >= a.z { (usize::from(d.x < 0.0), a.x, d.y, d.z) } else if a.y >= a.z { (2 + usize::from(d.y < 0.0), a.y, d.x, d.z) } else { (4 + usize::from(d.z < 0.0), a.z, d.x, d.y) };
    let e = EDGE as f32;
    let (x, y) = (((u / m + 1.0) * 0.5 * e - 0.5).clamp(0.0, e - 1.001), ((v / m + 1.0) * 0.5 * e - 0.5).clamp(0.0, e - 1.001));
    let (ix, iy) = (x as usize, y as usize);
    let (fx, fy) = (x - ix as f32, y - iy as f32);
    let l = (rough * (LEVELS - 1) as f32).clamp(0.0, LEVELS as f32 - 1.001);
    let get = |level: usize| {
        let at = (level * 6 + face) * EDGE * EDGE + iy * EDGE + ix;
        (map[at] * (1.0 - fx) + map[at + 1] * fx) * (1.0 - fy) + (map[at + EDGE] * (1.0 - fx) + map[at + EDGE + 1] * fx) * fy
    };
    let i = l as usize;
    if rough >= 1.0 { get(LEVELS - 1) } else { get(i).lerp(get(i + 1), l - i as f32) }
}

/// Very thin triangles are too fine for the numbers here, so a place never leaves its triangle.
#[inline(always)]
fn inside(u: f32, v: f32) -> (f32, f32) { let u = u.clamp(0.0, 1.0); (u, v.clamp(0.0, 1.0 - u)) }
#[inline]
fn dfg(rough: f32, nv: f32) -> (f32, f32) {
    let r = Vec4::new(-1.0, -0.0275, -0.572, 0.022) * rough + Vec4::new(1.0, 0.0425, 1.04, -0.04);
    let a = (r.x * r.x).min((-9.28 * nv).exp2()) * r.x + r.y;
    (-1.04 * a + r.z, 1.04 * a + r.w)
}
#[inline]
fn ggx(n: Vec3, v: Vec3, l: Vec3, f0: Vec3, rough: f32) -> Vec3 {
    let a2 = rough.powi(4);
    let h = (v + l).normalize();
    let (nl, nv, nh, vh) = (n.dot(l).clamp(0.0, 1.0), n.dot(v).clamp(0.0, 1.0), n.dot(h).clamp(0.0, 1.0), v.dot(h).clamp(0.0, 1.0));
    let f = (1.0 - vh).powi(5);
    let vis = 0.5 / (nl * (a2 + (1.0 - a2) * nv * nv).sqrt() + nv * (a2 + (1.0 - a2) * nl * nl).sqrt()).max(1e-6);
    let d = nh * nh * (a2 - 1.0) + 1.0;
    (f0 * (1.0 - f) + f) * (vis * a2 / (d * d)) // the pi of the sun's strength is already gone
}
fn shade(map: &[Vec3], m: &Material, n: Vec3, v: Vec3, lit: f32) -> Vec3 {
    let l = SUN.normalize();
    let color = m.color;
    let rough = m.rough.clamp(0.0525, 1.0);
    let (diffuse, f0) = (color * (1.0 - m.metal), Vec3::splat(0.04).lerp(color, m.metal));
    let nv = n.dot(v).clamp(0.0, 1.0);
    let sun = SUN_COLOR * (n.dot(l).max(0.0) * lit);
    let back = |rough: f32| { let r = n * (2.0 * n.dot(v)) - v; seen(map, r.lerp(n, rough * rough).normalize(), rough) };
    let even = seen(map, n, 1.0);
    let (a, b) = dfg(rough, nv);
    let single = f0 * a + b;
    let lost = 1.0 - (a + b);
    let avg = f0 + (1.0 - f0) * 0.047619;
    let many = single * avg / (1.0 - lost * avg) * lost;
    let mut out = sun * diffuse + sun * ggx(n, v, l, f0, rough) + back(rough) * single + many * even + diffuse * (1.0 - (single + many)) * even;
    if m.cc > 0.0 {
        let r = m.ccr.clamp(0.0525, 1.0);
        let (a, b) = dfg(r, nv);
        let f = 0.04 + 0.96 * (1.0 - nv).powi(5);
        out = out * (1.0 - m.cc * f) + (sun * ggx(n, v, l, Vec3::splat(0.04), r) + back(r) * (0.04 * a + b)) * m.cc;
    }
    out
}
/// Reflections of one material for every direction a surface can face, seen from the middle of the picture. A pixel that
/// looks from a little aside uses the entry with the same reflection, so nothing slides over the surface.
struct Shine { even: Vec<[f32; 6]> }
const SHINE: usize = 72;
impl Shine {
    fn new(map: &[Vec3], m: &Material, frame: [Vec3; 3]) -> Self {
        let color = m.color;
        let rough = m.rough.clamp(0.0525, 1.0);
        let f0 = Vec3::splat(0.04).lerp(color, m.metal);
        let (v, l) = (frame[2], SUN.normalize());
        let even = (0..SHINE * SHINE).map(|i| {
            let mut p = (Vec2::new((i % SHINE) as f32, (i / SHINE) as f32) / (SHINE - 1) as f32 * 2.0 - 1.0) * 1.04;
            let r = p.length();
            if r > 1.0 { p /= r; }
            let z = 1.0 - p.length_squared();
            let n = frame[0] * (p.x * (1.0 + z).sqrt()) + frame[1] * (p.y * (1.0 + z).sqrt()) + v * z;
            let n = n.normalize_or_zero();
            let nv = n.dot(v).clamp(0.0, 1.0);
            let (a, b) = dfg(rough, nv);
            let single = f0 * a + b;
            let lost = 1.0 - (a + b);
            let avg = f0 + (1.0 - f0) * 0.047619;
            let many = single * avg / (1.0 - lost * avg) * lost;
            let r = n * (2.0 * n.dot(v)) - v;
            let light = seen(map, n, 1.0);
            let back = seen(map, r.lerp(n, rough * rough).normalize(), rough) * single + many * light - color * (1.0 - m.metal) * (single + many) * light;
            let sun = SUN_COLOR * n.dot(l).max(0.0) * ggx(n, v, l, f0, rough);
            [back.x, back.y, back.z, sun.x, sun.y, sun.z]
        }).collect();
        Self { even }
    }
    #[inline]
    fn at(&self, frame: &[Vec3; 3], n: Vec3) -> (Vec3, Vec3) {
        let (x, y, z) = (n.dot(frame[0]), n.dot(frame[1]), n.dot(frame[2]).max(0.0));
        let k = 1.0 / (1.0 + z).sqrt() / 1.04;
        let half = (SHINE - 1) as f32 / 2.0;
        let (x, y) = (((x * k + 1.0) * half).clamp(0.0, half * 2.0 - 0.001), ((y * k + 1.0) * half).clamp(0.0, half * 2.0 - 0.001));
        let (ix, iy) = (x as usize, y as usize);
        let (fx, fy) = (x - ix as f32, y - iy as f32);
        let t = &self.even[iy * SHINE + ix..];
        let (a, b, c, d) = (&t[0], &t[1], &t[SHINE], &t[SHINE + 1]);
        let (wa, wb, wc, wd) = ((1.0 - fx) * (1.0 - fy), fx * (1.0 - fy), (1.0 - fx) * fy, fx * fy);
        let g = |i: usize| a[i] * wa + b[i] * wb + c[i] * wc + d[i] * wd;
        (vec3(g(0), g(1), g(2)), vec3(g(3), g(4), g(5)))
    }
}

#[inline]
pub fn encode(c: Vec3) -> Vec3 {
    let t = &*CURVE;
    c.clamp(Vec3::ZERO, Vec3::ONE).to_array().map(|v| { let x = v.sqrt() * 1023.0; let i = x as usize; t[i] + (t[i + 1] - t[i]) * (x - i as f32) }).into()
}
static CURVE: LazyLock<Vec<f32>> = LazyLock::new(|| (0..1025).map(|i| { let v = (i as f32 / 1023.0).powi(2); if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 } }).collect());

// ---- drawing ----

#[derive(Clone, Copy, Debug)]
pub struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
/// `over` 1 has the model rolled on its back.
#[derive(Clone, Copy, Debug)]
pub struct Look { pub azimuth: f32, pub polar: f32, pub over: f32, pub zoom: f32, pub pan: [f32; 2] }

/// Where the camera is for a picture, and how the model is rolled.
pub struct View { eye: Vec3, right: Vec3, up: Vec3, back: Vec3, /** Pixels for one unit at distance one. */ k: f32, mid: Vec2, pub turn: Affine3A }
impl View {
    pub fn new(frame: &Frame, rect: Rect, look: &Look) -> Self {
        let slope = (12f32).to_radians().tan();
        let reach = |aspect: f32| frame.fit[1].max(frame.fit[0] / aspect) * 1.12;
        // The camera keeps its distance and only zooms, so a model looks the same in every size.
        let usual = reach(if frame.wide { 2.3 } else { 1.12 });
        let away = usual / slope;
        let (size, middle) = (frame.max - frame.min, (frame.max + frame.min) / 2.0);
        let mut c = frame.center;
        c.y += (middle.y - c.y) * look.over;
        let ((sp, cp), (sa, ca)) = (look.polar.sin_cos(), look.azimuth.sin_cos());
        let back = vec3(sp * sa, cp, sp * ca);
        let right = Vec3::Y.cross(back).normalize();
        let zoom = look.zoom * usual / reach(rect.w / rect.h);
        // It rolls around its long side and keeps touching the floor.
        let (s, k) = (look.over * std::f32::consts::PI).sin_cos();
        let lift = (k.abs() * size.y + s.abs() * size.x) / 2.0;
        let to = vec3(middle.x - k * middle.x + s * middle.y, lift + frame.min.y - (s * middle.x + k * middle.y), 0.0);
        let turn = if look.over == 0.0 { Affine3A::IDENTITY } else { Affine3A::from_rotation_translation(Quat::from_rotation_z(look.over * std::f32::consts::PI), to) };
        Self { eye: c + away * back, right, up: back.cross(right), back, k: zoom / slope * rect.h / 2.0, mid: Vec2::new(rect.x + rect.w / 2.0 + look.pan[0], rect.y + rect.h / 2.0 + look.pan[1]), turn }
    }
    /// Pixels of a point of the model, and whether it is seen from the side that looks along `normal`.
    pub fn project(&self, p: Vec3, normal: Vec3) -> (Vec2, bool) {
        let p = self.turn.transform_point3(p) - self.eye;
        let z = -self.k / p.dot(self.back);
        (self.mid + Vec2::new(p.dot(self.right), -p.dot(self.up)) * z, -p.normalize().dot(self.turn.transform_vector3(normal)) > -0.05)
    }
    /// The thing under a pixel.
    pub fn pick(&self, model: &Model, x: f32, y: f32) -> Option<usize> {
        let along = self.right * ((x - self.mid.x) / self.k) + self.up * ((self.mid.y - y) / self.k) - self.back;
        let back = self.turn.inverse();
        model.meet(back.transform_point3(self.eye), back.transform_vector3(along), |_| true).map(|(thing, _)| thing)
    }
}
impl Model {
    /// The box around these things.
    pub fn around(&self, things: &[usize]) -> (Vec3, Vec3) {
        things.iter().map(|t| &self.things[*t]).flat_map(|t| { let m = &self.meshes[t.mesh as usize]; corners(m.low, m.low + m.step * 65535.0).map(|p| t.at.transform_point3(p)) }).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)))
    }
    /// The first thing a ray meets, and how many times `along` that is. Only sides that look at the ray count.
    pub fn meet(&self, from: Vec3, along: Vec3, which: impl Fn(usize) -> bool) -> Option<(usize, f32)> {
        let mut best: Option<(usize, f32)> = None;
        for (n, t) in self.things.iter().enumerate() {
            if !t.shown || self.mats[t.mat as usize].over() || !which(n) { continue; }
            let mesh = &self.meshes[t.mesh as usize];
            let back = t.at.inverse();
            let (o, d) = ((back.transform_point3(from) - mesh.low) / mesh.step, back.transform_vector3(along) / mesh.step);
            let (a, b) = (-o / d, (65535.0 - o) / d);
            if a.min(b).max_element() > a.max(b).min_element() { continue; }
            for tri in &mesh.tris {
                let [a, b, c] = tri.map(|i| { let p = mesh.pos[i as usize]; vec3(p[0].into(), p[1].into(), p[2].into()) });
                let (e, f) = (b - a, c - a);
                let p = d.cross(f);
                let det = e.dot(p);
                if det <= 0.0 { continue; }
                let s = o - a;
                let u = s.dot(p);
                if u < 0.0 || u > det { continue; }
                let q = s.cross(e);
                let v = d.dot(q);
                if v < 0.0 || u + v > det { continue; }
                let far = f.dot(q) / det;
                if far > 0.0 && best.is_none_or(|b| far < b.1) { best = Some((n, far)); }
            }
        }
        best
    }
}

const TILE: usize = 48;
const SPOTS: [[f32; 2]; 4] = [[0.375, 0.125], [0.875, 0.375], [0.125, 0.625], [0.625, 0.875]];
/// Steps in soft shadows are hidden by a small pattern, from -0.45 to 0.45.
const GRAIN: [f32; 64] = {
    let mut g = [0.0; 64];
    let mut i = 0;
    while i < 64 {
        let (x, y) = (i & 7, i >> 3);
        let (a, b) = (x ^ y, y);
        let order = ((a & 1) << 5) | ((b & 1) << 4) | ((a & 2) << 2) | ((b & 2) << 1) | ((a & 4) >> 1) | ((b & 4) >> 2);
        g[i] = (order as f32 + 0.5) / 64.0 * 0.9 - 0.45;
        i += 1;
    }
    g
};
const NONE: u32 = u32::MAX;
#[derive(Clone, Copy, Default)]
struct Corner { x: f32, y: f32, z: f32 }

/// Memory that is used again for every picture.
#[derive(Default)]
pub struct Room { light: Option<((u64, u32), Shadow, Floor)>, seen: Vec<Corner>, bins: Vec<Vec<u32>>, chunks: Vec<Vec<(u16, u32)>> }

/// One thing in a picture: where its points start, how its normals turn.
struct Placed<'a> { mesh: &'a Mesh, first: usize, side: Mat3, mat: usize, flat: bool }
/// A triangle in a picture: which thing, and which one of its shape.
const TRIS: u32 = 20;
/// Pieces of work for the threads.
const PART: usize = 8192;

/// Draws `w` by `h` pixels, blue green red alpha as windows want them, the colour already multiplied by alpha.
pub fn draw(room: &mut Room, model: &Model, w: usize, h: usize, rect: Rect, look: &Look, ground: Option<[u8; 3]>, out: &mut [u8]) {
    let view = View::new(&model.frame, rect, look);
    let View { eye, right, up, back, k, mid: Vec2 { x: mx, y: my }, turn } = view;
    let key = (model.stamp, look.over.to_bits());
    if room.light.as_ref().is_none_or(|l| l.0 != key) {
        let shadow = Shadow::new(model, &turn, room.light.take().map(|l| l.1.map).unwrap_or_default());
        let floor = Floor::new(&model.frame, &shadow);
        room.light = Some((key, shadow, floor));
    }
    let (_, shadow, dark) = room.light.as_ref().unwrap();

    let mut count = 0;
    let placed: Vec<(Placed, Affine3A)> = model.things.iter().filter(|t| t.shown).map(|t| {
        let mesh = &model.meshes[t.mesh as usize];
        let at = turn * t.at;
        let first = count;
        count += mesh.pos.len();
        (Placed { mesh, first, side: Mat3::from(at.matrix3).inverse().transpose(), mat: t.mat as usize, flat: t.flat }, at * Affine3A::from_scale_rotation_translation(mesh.step, Quat::IDENTITY, mesh.low))
    }).collect();
    room.seen.resize(count, Corner::default());
    let mut jobs = Vec::with_capacity(placed.len());
    let mut rest = &mut room.seen[..];
    for (p, at) in &placed { for part in p.mesh.pos.chunks(PART) { let (now, more) = rest.split_at_mut(part.len()); jobs.push((now, part, at)); rest = more; } }
    jobs.into_par_iter().for_each(|(to, from, at)| {
        let at = *at;
        let line = |v: Vec3| (at.matrix3.x_axis.dot(v.into()), at.matrix3.y_axis.dot(v.into()), at.matrix3.z_axis.dot(v.into()), Vec3::from(at.translation).dot(v) - v.dot(eye)).into();
        let (rx, ry, rz): (Vec4, Vec4, Vec4) = (line(right), line(up), line(back));
        for (t, p) in to.iter_mut().zip(from) {
            let q = Vec4::new(p[0].into(), p[1].into(), p[2].into(), 1.0);
            let z = -1.0 / rz.dot(q);
            *t = Corner { x: mx + rx.dot(q) * z * k, y: my - ry.dot(q) * z * k, z };
        }
    });
    let seen_at = &room.seen;
    let (tw, th) = (w.div_ceil(TILE), h.div_ceil(TILE));
    // Small shapes go together, so that a thread has enough to do.
    let mut works: Vec<(usize, Vec<(usize, usize, &[[u16; 3]])>)> = Vec::new();
    for (n, (p, _)) in placed.iter().enumerate() { for (i, part) in p.mesh.tris.chunks(PART).enumerate() {
        match works.last_mut() { Some(w) if w.0 + part.len() <= PART => { w.0 += part.len(); w.1.push((n, i * PART, part)); } _ => works.push((part.len(), vec![(n, i * PART, part)])) }
    } }
    room.chunks.resize(works.len(), Vec::new());
    room.chunks.par_iter_mut().zip(&works).for_each(|(list, (_, work))| {
        list.clear();
        for (n, from, tris) in work { let first = placed[*n].0.first; for (i, t) in tris.iter().enumerate() {
            let [a, b, c] = t.map(|i| seen_at[first + i as usize]);
            if (b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x) >= -1e-3 { continue; }
            let (x0, x1) = (a.x.min(b.x).min(c.x).max(0.0), a.x.max(b.x).max(c.x).min(w as f32 - 0.01));
            let (y0, y1) = (a.y.min(b.y).min(c.y).max(0.0), a.y.max(b.y).max(c.y).min(h as f32 - 0.01));
            if x0 > x1 || y0 > y1 { continue; }
            for ty in y0 as usize / TILE..=y1 as usize / TILE { for tx in x0 as usize / TILE..=x1 as usize / TILE { list.push(((ty * tw + tx) as u16, (*n as u32) << TRIS | (from + i) as u32)); } }
        } }
    });
    room.bins.resize(tw * th, Vec::new());
    for b in &mut room.bins { b.clear(); }
    for list in &room.chunks { for (tile, tri) in list { room.bins[*tile as usize].push(*tri); } }

    let map: &[Vec3] = &ROOM;
    let bins = &room.bins;
    let frame = [right, up, back];
    // Very glossy materials have details too fine for a table.
    let shines: Vec<Option<Shine>> = model.mats.par_iter().enumerate().map(|(i, m)| (m.kind == Kind::Solid && m.map.is_none() && m.cc == 0.0 && m.rough >= 0.3 && placed.iter().any(|p| p.0.mat == i)).then(|| Shine::new(map, m, frame))).collect();
    let ground = ground.map(|g| [g[2], g[1], g[0]]);
    let plain = ground.map(|g| [g[0], g[1], g[2], 255]).unwrap_or_default();
    let on_floor = |x: f32, y: f32| { let r = right * ((x - mx) / k) + up * ((my - y) / k) - back; if r.y > -1e-4 { None } else { let p = eye - r * (eye.y / r.y); Some(Vec2::new(p.x, p.z)) } };
    let sun = SUN.normalize();
    let which = |i: u32| { let p = &placed[(i >> TRIS) as usize].0; (p, p.mesh.tris[(i & ((1 << TRIS) - 1)) as usize]) };
    let spots = |i: u32| { let (p, t) = which(i); t.map(|i| seen_at[p.first + i as usize]) };
    // The colour of a picture on triangle `i`, where `u` and `v` say how near the first two corners are.
    let texel = |i: u32, print: u16, again: bool, u: f32, v: f32| {
        let (p, t) = which(i);
        let [a, b, c] = t.map(|i| Vec2::from(p.mesh.uvs[i as usize]));
        let [p, q, r] = spots(i);
        let print = &model.prints[print as usize];
        let texels = (b - a).perp_dot(c - a).abs() * print.size() / ((q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)).abs();
        // Straight lines stay straight when they go into the distance.
        let k = Vec3::new(u * p.z, v * q.z, (1.0 - u - v) * r.z);
        print.at((a * k.x + b * k.y + c * k.z) / (k.x + k.y + k.z), texels, again)
    };
    let normal = |i: u32, u: f32, v: f32| { let (p, t) = which(i); let n = t.map(|i| unpack(p.mesh.nrm[i as usize])); (p.side * (n[0] * u + n[1] * v + n[2] * (1.0 - u - v))).normalize_or_zero() };
    let paint = |n: Vec3, ray: Vec3, away: f32, i: u32, u: f32, v: f32| -> Vec3 {
        let p = &placed[(i >> TRIS) as usize].0;
        let m = &model.mats[p.mat];
        if m.kind == Kind::Lamp { return encode(m.map.map_or(m.color, |p| m.color * decode(texel(i, p, m.again, u, v).truncate()))); }
        let nl = n.dot(sun);
        let lit = if nl <= 0.0 { 0.0 } else if p.flat { 1.0 } else { shadow.lit(eye + ray * away + n * 0.025) };
        let glow = match m.rise { Some(p) if m.glow != Vec3::ZERO => m.glow * decode(texel(i, p, false, u, v).truncate()), _ => m.glow };
        if let Some(p) = m.map {
            let m = Material { color: m.color * decode(texel(i, p, m.again, u, v).truncate()), ..*m };
            return encode(glow + shade(map, &m, n, -ray, lit));
        }
        encode(glow + if let Some(shine) = &shines[p.mat] {
            let v = -ray;
            let same = (n * (2.0 * n.dot(v)) - v + frame[2]).normalize_or_zero();
            let (even, bright) = shine.at(&frame, same);
            m.color * (1.0 - m.metal) * (seen(map, n, 1.0) + SUN_COLOR * (nl.max(0.0) * lit)) + even + bright * lit
        } else { shade(map, m, n, -ray, lit) })
    };
    out.par_chunks_mut(w * 4 * TILE).enumerate().for_each(|(ty, strip)| {
        let rows = strip.len() / (w * 4);
        let strip = Strip(strip.as_mut_ptr());
        (0..tw).into_par_iter().for_each_init(|| (vec![[0f32; 4]; TILE * TILE], vec![[NONE; 4]; TILE * TILE], vec![(NONE, 0f32, 0f32); TILE * TILE]), |(depth, ids, over), tx| {
            let strip = &strip;
            let (left, top) = (tx * TILE, ty * TILE);
            let cols = TILE.min(w - left);
            if bins[ty * tw + tx].is_empty() {
                // Most tiles show neither the model nor its shadow.
                let (l, t, r, b) = (left as f32, top as f32, (left + cols) as f32, (top + rows) as f32);
                let ends = [on_floor(l, t), on_floor(r, t), on_floor(l, b), on_floor(r, b)];
                if ends.iter().all(Option::is_some) {
                    let e = ends.map(Option::unwrap);
                    let (lo, hi) = (e[0].min(e[1]).min(e[2]).min(e[3]), e[0].max(e[1]).max(e[2]).max(e[3]));
                    let f = dark;
                    let end = f.low + FLOOR as f32 / f.scale;
                    if hi.x < f.low.x || hi.y < f.low.y || lo.x > end.x || lo.y > end.y {
                        for y in 0..rows { for x in 0..cols {
                            // SAFETY: every tile writes only its own columns of this strip.
                            unsafe { strip.0.add((y * w + left + x) * 4).cast::<[u8; 4]>().write(plain) }
                        } }
                        return;
                    }
                }
            }
            depth.fill([0.0; 4]);
            ids.fill([NONE; 4]);
            let mut printed = false;
            let over_all = |i: u32| model.mats[placed[(i >> TRIS) as usize].0.mat].over();
            for &i in &bins[ty * tw + tx] {
                let [a, b, c] = spots(i).map(|c| { Corner { x: c.x - left as f32, y: c.y - top as f32, z: c.z } });
                let area = 1.0 / ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
                let x0 = a.x.min(b.x).min(c.x).max(0.0) as usize;
                let x1 = (a.x.max(b.x).max(c.x).max(0.0) as usize).min(cols - 1);
                let y0 = a.y.min(b.y).min(c.y).max(0.0) as usize;
                let y1 = (a.y.max(b.y).max(c.y).max(0.0) as usize).min(rows - 1);
                // Each side of the triangle as a plane over the picture, for four samples together.
                let (sxs, sys) = (Vec4::new(SPOTS[0][0], SPOTS[1][0], SPOTS[2][0], SPOTS[3][0]), Vec4::new(SPOTS[0][1], SPOTS[1][1], SPOTS[2][1], SPOTS[3][1]));
                let plane = |p: Corner, q: Corner| { let (dx, dy) = ((p.y - q.y) * area, (q.x - p.x) * area); (dx, dy, -(dx * q.x + dy * q.y)) };
                let ((ux, uy, u0), (vx, vy, v0)) = (plane(b, c), plane(c, a));
                if over_all(i) { printed = true; continue; }
                let (us, vs) = (sxs * ux + sys * uy + u0, sxs * vx + sys * vy + v0);
                let (za, zb) = (a.z - c.z, b.z - c.z);
                // Rounding would bring very thin triangles to the front.
                let (z_low, z_high) = (Vec4::splat(a.z.min(b.z).min(c.z)), Vec4::splat(a.z.max(b.z).max(c.z)));
                // Neighbours meet without a gap: a hair more than their own area.
                let slack = -(2e-3 * area.abs()).min(0.3);
                for y in y0..=y1 {
                    let (uy, vy) = (us + y as f32 * uy, vs + y as f32 * vy);
                    // The part of this row where a sample can be inside.
                    let (mut from, mut to) = (x0 as f32, x1 as f32);
                    for (e, step) in [(uy, ux), (vy, vx), (1.0 - uy - vy, -ux - vx)] {
                        let most = e.max_element() - slack;
                        if step > 0.0 { from = from.max(-most / step); } else if step < 0.0 { to = to.min(-most / step); } else if most < 0.0 { to = -1.0; }
                    }
                    if to < from { continue; }
                    for x in from as usize..=(to as usize).min(x1) {
                        let (u, v) = (uy + x as f32 * ux, vy + x as f32 * vx);
                        let hit = u.min(v).min(1.0 - u - v).cmpge(Vec4::splat(slack));
                        if !hit.any() { continue; }
                        let at = y * TILE + x;
                        let z = (u * za + v * zb + c.z).clamp(z_low, z_high);
                        let old = Vec4::from_array(depth[at]);
                        let new = hit & z.cmpgt(old);
                        depth[at] = Vec4::select(new, z, old).to_array();
                        let bits = new.bitmask();
                        if bits == 15 { ids[at] = [i; 4]; } else { for s in 0..4 { if bits & (1 << s) != 0 { ids[at][s] = i; } } }
                    }
                }
            }
            if printed {
                // Prints lie on top of what is there. Their own edges are soft, so one sample is enough.
                over.fill((NONE, 0.0, 0.0));
                for &i in &bins[ty * tw + tx] {
                    if !over_all(i) { continue; }
                    let [a, b, c] = spots(i).map(|c| { Corner { x: c.x - left as f32 - 0.5, y: c.y - top as f32 - 0.5, z: c.z } });
                    let area = 1.0 / ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
                    let x1 = (a.x.max(b.x).max(c.x).max(0.0) as usize).min(cols - 1);
                    let y1 = (a.y.max(b.y).max(c.y).max(0.0) as usize).min(rows - 1);
                    for y in a.y.min(b.y).min(c.y).max(0.0) as usize..=y1 { for x in a.x.min(b.x).min(c.x).max(0.0) as usize..=x1 {
                        let (px, py) = (x as f32, y as f32);
                        let u = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) * area;
                        let v = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) * area;
                        if u < 0.0 || v < 0.0 || u + v > 1.0 { continue; }
                        let z = u * a.z + v * b.z + (1.0 - u - v) * c.z;
                        let at = y * TILE + x;
                        let d = &depth[at];
                        if z <= over[at].1 { continue; }
                        let free = Vec4::splat(z * 1.0008).cmpge(Vec4::from_array(*d)).bitmask().count_ones();
                        if free > 0 { over[at] = (i, z, free as f32 / 4.0); }
                    } }
                }
            }
            for y in 0..rows { for x in 0..cols {
                let at = y * TILE + x;
                let (sx, sy) = ((left + x) as f32 + 0.5, (top + y) as f32 + 0.5);
                let line = right * ((sx - mx) / k) + up * ((my - sy) / k) - back;
                let id = ids[at];
                let grain = GRAIN[((top + y) & 7) * 8 + ((left + x) & 7)];
                if id == [NONE; 4] {
                    let mut px = plain;
                    if line.y < -1e-4 {
                        let t = eye.y / line.y;
                        let a = dark.at(eye.x - line.x * t, eye.z - line.z * t);
                        if a > 0.0 {
                            if ground.is_some() { for c in 0..3 { px[c] = (f32::from(px[c]) * (1.0 - a) + 0.5 + grain) as u8; } } else { px[3] = (a * 255.0 + 0.5 + grain) as u8; }
                        }
                    }
                    // SAFETY: every tile writes only its own columns of this strip.
                    unsafe { strip.0.add((y * w + left + x) * 4).cast::<[u8; 4]>().write(px) }
                    continue;
                }
                let long = line.length();
                let ray = line / long;
                let far = long;
                let mut color = Vec3::ZERO;
                let mut alpha = 0.0;
                let mut left_over = 0b1111u8;
                while left_over != 0 {
                    let first = left_over.trailing_zeros() as usize;
                    if id[first] == NONE { left_over &= !(1 << first); continue; }
                    let mat = placed[(id[first] >> TRIS) as usize].0.mat;
                    if alpha == 0.0 && first == 0 && id[1] == id[0] && id[2] == id[0] && id[3] == id[0] {
                        let [a, b, c] = spots(id[0]);
                        let area = 1.0 / ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
                        let u = ((b.x - sx) * (c.y - sy) - (b.y - sy) * (c.x - sx)) * area;
                        let v = ((c.x - sx) * (a.y - sy) - (c.y - sy) * (a.x - sx)) * area;
                        let (u, v) = inside(u, v);
                        let n = normal(id[0], u, v);
                        let z = u * a.z + v * b.z + (1.0 - u - v) * c.z;
                        color = paint(n, ray, far / z, id[0], u, v) * 4.0;
                        alpha = 4.0;
                        break;
                    }
                    // Samples of one material that look the same way are worked out together.
                    let (mut n, mut z, mut count, mut lead, mut place) = (Vec3::ZERO, 0.0, 0.0, Vec3::ZERO, (0.0, 0.0));
                    for s in first..4 {
                        if left_over & (1 << s) == 0 || id[s] == NONE || placed[(id[s] >> TRIS) as usize].0.mat != mat { continue; }
                        // Samples on the same triangle share one point in their middle.
                        let (mut px, mut py, mut same, mut bits, mut near) = (0.0, 0.0, 0.0, 0u8, 0.0);
                        for q in s..4 { if id[q] == id[s] && left_over & (1 << q) != 0 { px += SPOTS[q][0]; py += SPOTS[q][1]; near += depth[at][q]; same += 1.0; bits |= 1 << q; } }
                        let (px, py) = (sx - 0.5 + px / same, sy - 0.5 + py / same);
                        let [a, b, c] = spots(id[s]);
                        let area = 1.0 / ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
                        let u = ((b.x - px) * (c.y - py) - (b.y - py) * (c.x - px)) * area;
                        let v = ((c.x - px) * (a.y - py) - (c.y - py) * (a.x - px)) * area;
                        let (u, v) = inside(u, v);
                        let one = normal(id[s], u, v);
                        if count == 0.0 { lead = one; place = (u, v); } else if one.dot(lead) < 0.88 { continue; }
                        n += one * same;
                        z += near;
                        count += same;
                        left_over &= !bits;
                    }
                    let n = n.normalize_or_zero();
                    color += paint(n, ray, far * count / z, id[first], place.0, place.1) * count;
                    alpha += count;
                }
                if printed && over[at].0 != NONE {
                    let (i, near, free) = over[at];
                    let [a, b, c] = spots(i);
                    let area = 1.0 / ((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x));
                    let u = ((b.x - sx) * (c.y - sy) - (b.y - sy) * (c.x - sx)) * area;
                    let v = ((c.x - sx) * (a.y - sy) - (c.y - sy) * (a.x - sx)) * area;
                    let p = &placed[(i >> TRIS) as usize].0;
                    let m = &model.mats[p.mat];
                    let ink = m.map.map_or(Vec4::ONE, |p| texel(i, p, false, u, v));
                    if ink.w > 0.004 {
                        let own = m.color * decode((ink.truncate() / ink.w).min(Vec3::ONE));
                        let much = ink.w * free;
                        color = match m.kind {
                            Kind::Halo => color + encode(own) * (much * alpha),
                            Kind::Ink => color * (1.0 - much) + encode(own) * (much * alpha),
                            _ => {
                                let n = normal(i, u, v);
                                let lit = if n.dot(sun) <= 0.0 { 0.0 } else if p.flat { 1.0 } else { shadow.lit(eye + ray * (far / near) + n * 0.025) };
                                color * (1.0 - much) + encode(m.glow + shade(map, &Material { color: own, ..*m }, n, -ray, lit)) * (much * alpha)
                            }
                        };
                    }
                }
                // The floor only shows shadows: the one of the sun and a soft spot.
                let mut floor = 0.0;
                if alpha < 4.0 && ray.y < -0.001 {
                    let p = eye - ray * (eye.y / ray.y);
                    floor = dark.at(p.x, p.z);
                }
                let color = color / 4.0;
                let alpha = alpha / 4.0;
                let a = alpha + (1.0 - alpha) * floor;
                let px = [color.z, color.y, color.x, a].map(|v| (v * 255.0 + 0.5 + if a > 0.0 && alpha < 1.0 { grain } else { 0.0 }).clamp(0.0, 255.0) as u8);
                let mut px = [px[0].min(px[3]), px[1].min(px[3]), px[2].min(px[3]), px[3]];
                if let Some(g) = ground { let k = 255 - u32::from(px[3]); for c in 0..3 { px[c] += (u32::from(g[c]) * k / 255) as u8; } px[3] = 255; }
                // SAFETY: every tile writes only its own columns of this strip.
                unsafe { strip.0.add((y * w + left + x) * 4).cast::<[u8; 4]>().write(px) }
            } }
        });
    });
}
struct Strip(*mut u8);
// SAFETY: tiles never overlap.
unsafe impl Sync for Strip {}

/// Makes a smaller opaque picture as large as `to`, softly, on all cores.
pub fn enlarge(from: &[u8], (fw, fh): (usize, usize), to: &mut [u8], (w, h): (usize, usize)) {
    let step = |n: usize, f: usize, t: usize| { let v = ((n as f32 + 0.5) * f as f32 / t as f32 - 0.5).clamp(0.0, f as f32 - 1.001); (v as usize, ((v - v as usize as f32) * 256.0) as u32) };
    let cols: Vec<(usize, u32)> = (0..w).map(|x| step(x, fw, w)).collect();
    let px = |x: usize, y: usize| u32::from_le_bytes(from[(y * fw + x) * 4..][..4].try_into().unwrap());
    let mix = |a: u32, b: u32, k: u32| {
        let even = ((a & 0x00ff_00ff) * (256 - k) + (b & 0x00ff_00ff) * k) >> 8 & 0x00ff_00ff;
        let odd = ((a >> 8 & 0x00ff_00ff) * (256 - k) + (b >> 8 & 0x00ff_00ff) * k) & 0xff00_ff00;
        even | odd
    };
    to.par_chunks_exact_mut(w * 4).enumerate().for_each(|(y, row)| {
        let (iy, ky) = step(y, fh, h);
        for (out, &(ix, kx)) in row.chunks_exact_mut(4).zip(&cols) {
            let v = mix(mix(px(ix, iy), px(ix + 1, iy), kx), mix(px(ix, iy + 1), px(ix + 1, iy + 1), kx), ky);
            out.copy_from_slice(&v.to_le_bytes());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A cube with a side of 1 on the floor, and a thin print on its lid.
    fn model() -> Model {
        let mut pos = vec![];
        let mut nrm = vec![];
        for n in [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
            let u = n.any_orthonormal_vector();
            let v = n.cross(u);
            for (a, b) in [(-0.5, -0.5), (0.5, -0.5), (0.5, 0.5), (-0.5, -0.5), (0.5, 0.5), (-0.5, 0.5)] { pos.push(n * 0.5 + u * a + v * b); nrm.push(n); }
        }
        let lid = [vec3(-0.5, 0.0, 0.5), vec3(0.5, 0.0, 0.5), vec3(0.5, 0.0, -0.5), vec3(-0.5, 0.0, -0.5)];
        let mut meshes = Mesh::new(&pos, &nrm, &[], &[], 0.0);
        meshes.extend(Mesh::new(&lid, &[Vec3::Y; 4], &[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]], &[0, 1, 2, 0, 2, 3], 0.0));
        let thing = |mesh, mat, y| Thing { mesh, mat, at: Affine3A::from_translation(vec3(0.0, y, 0.0)), shown: true, flat: false };
        Model {
            meshes, mats: vec![Material { color: hex("#cc2020").unwrap(), rough: 0.6, ..Default::default() }, Material { kind: Kind::Ink, color: Vec3::ONE, map: Some(0), ..Default::default() }],
            prints: vec![Print::ink(16, 16, vec![255; 256])], things: vec![thing(0, 0, 0.5), thing(1, 1, 1.01)],
            frame: Frame { wide: false, fit: [1.0, 1.0], center: vec3(0.0, 0.5, 0.0), min: vec3(-0.5, 0.0, -0.5), max: vec3(0.5, 1.0, 0.5) }, stamp: stamp(),
        }
    }
    const RECT: Rect = Rect { x: 0.0, y: 0.0, w: 200.0, h: 200.0 };
    fn look(polar: f32) -> Look { Look { azimuth: 0.4, polar, over: 0.0, zoom: 1.0, pan: [0.0; 2] } }
    fn pixel(m: &Model, room: &mut Room, look: &Look, p: Vec3) -> [u8; 4] {
        let mut out = vec![0; 200 * 200 * 4];
        draw(room, m, 200, 200, RECT, look, Some([255; 3]), &mut out);
        let (at, _) = View::new(&m.frame, RECT, look).project(p, Vec3::Y);
        out.as_chunks::<4>().0[at.y as usize * 200 + at.x as usize]
    }

    #[test]
    fn prints_change_and_things_leave_without_a_new_model() {
        let (mut m, mut room, look) = (model(), Room::default(), look(0.8));
        let top = vec3(0.0, 1.01, 0.0);
        assert!(pixel(&m, &mut room, &look, top)[..3].iter().all(|v| *v > 250));
        m.prints[0] = Print::ink(16, 16, vec![0; 256]);
        let red = pixel(&m, &mut room, &look, top);
        assert!(red[2] > 150 && red[0] < 90, "{red:?}");
        m.mats[0].color = hex("#2020cc").unwrap();
        let blue = pixel(&m, &mut room, &look, top);
        assert!(blue[0] > 150 && blue[2] < 90, "{blue:?}");
        // Its shadow goes with it, and far away there is none.
        let ground = vec3(0.75, 0.0, -0.2);
        assert!(pixel(&m, &mut room, &look, ground)[0] < 215);
        for t in &mut m.things { t.shown = false; }
        m.stamp = stamp();
        assert!(pixel(&m, &mut room, &look, ground)[0] > 215);
    }
    #[test]
    fn the_floor_far_away_is_clean() {
        let (m, mut room) = (model(), Room::default());
        let mut out = vec![0; 200 * 200 * 4];
        draw(&mut room, &m, 200, 200, RECT, &Look { zoom: 0.3, ..look(1.1) }, Some([255; 3]), &mut out);
        assert!((0..200).all(|x| out[(10 * 200 + x) * 4] == 255 && out[(190 * 200 + x) * 4] == 255));
    }
    #[test]
    fn a_ray_meets_the_nearest_side() {
        let m = model();
        assert_eq!(m.meet(vec3(0.0, 0.5, 5.0), Vec3::NEG_Z, |_| true).map(|(t, k)| (t, (k * 1000.0).round())), Some((0, 4500.0)));
        assert_eq!(m.meet(vec3(0.0, 1.5, 5.0), Vec3::NEG_Z, |_| true), None);
        let view = View::new(&m.frame, RECT, &look(0.8));
        let (at, front) = view.project(vec3(0.0, 1.0, 0.0), Vec3::Y);
        assert!(front && view.pick(&m, at.x, at.y) == Some(0) && view.pick(&m, 1.0, 1.0).is_none());
        assert!(!view.project(vec3(0.0, 0.0, 0.0), Vec3::NEG_Y).1);
    }
}
