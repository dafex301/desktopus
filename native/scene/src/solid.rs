//! Turns formulas into smooth meshes. A solid is a function (x, y, z) that gives the distance to its surface in
//! millimetres, negative inside. That makes soft joints, even gaps and parts that follow the body easy.
use crate::geo::{Geo, sheet};
use glam::{Vec2, Vec3, Vec4, vec2, vec3};
use rayon::prelude::*;

pub trait Solid: Fn(f32, f32, f32) -> f32 + Sync {}
impl<T: Fn(f32, f32, f32) -> f32 + Sync> Solid for T {}

pub fn mix(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }
pub fn ease(a: f32, b: f32, v: f32) -> f32 { let t = ((v - a) / (b - a)).clamp(0.0, 1.0); t * t * (3.0 - 2.0 * t) }
/// Union and intersection with a joint rounded over k millimetres.
pub fn smin(a: f32, b: f32, k: f32) -> f32 { let h = (k - (a - b).abs()).max(0.0) / k; a.min(b) - h * h * k * 0.25 }
pub fn smax(a: f32, b: f32, k: f32) -> f32 { -smin(-a, -b, k) }
/// Distance to a flat rounded box around the origin.
pub fn box2(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let (a, b) = (x.abs() - w + r, y.abs() - h + r);
    vec2(a.max(0.0), b.max(0.0)).length() + a.max(b).min(0.0) - r
}
/// A soft curve through points, for profiles: x must go up.
pub fn curve(points: Vec<[f32; 2]>) -> impl Fn(f32) -> f32 + Sync {
    let n = points.len();
    let slope: Vec<f32> = (0..n).map(|i| { let (a, b) = (points[i.saturating_sub(1)], points[(i + 1).min(n - 1)]); (b[1] - a[1]) / (b[0] - a[0]) }).collect();
    move |x| {
        if x <= points[0][0] { return points[0][1]; }
        if x >= points[n - 1][0] { return points[n - 1][1]; }
        let mut i = 0;
        while x > points[i + 1][0] { i += 1; }
        let ([x0, y0], [x1, y1]) = (points[i], points[i + 1]);
        let w = x1 - x0;
        let t = (x - x0) / w;
        let (t2, t3) = (t * t, t * t * t);
        (2.0 * t3 - 3.0 * t2 + 1.0) * y0 + (t3 - 2.0 * t2 + t) * w * slope[i] + (3.0 * t2 - 2.0 * t3) * y1 + (t3 - t2) * w * slope[i + 1]
    }
}
/// A closed soft line through the points, as many short pieces.
pub fn soft_loop(points: &[[f32; 2]], pieces: usize) -> Vec<Vec2> {
    let n = points.len();
    let at = |i: usize| Vec2::from(points[i % n]);
    (0..n).flat_map(|i| {
        let (a, b, c, d) = (at(i + n - 1), at(i), at(i + 1), at(i + 2));
        (0..pieces).map(move |k| { let t = k as f32 / pieces as f32; 0.5 * (2.0 * b + (c - a) * t + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t + (3.0 * b - a - 3.0 * c + d) * t * t * t) })
    }).collect()
}
/// How far a point is inside a closed line; negative outside.
fn inside(line: &[Vec2], p: Vec2) -> f32 {
    let (mut best, mut odd) = (f32::MAX, false);
    let mut a = line[line.len() - 1];
    for b in line {
        let d = *b - a;
        best = best.min((p - a - d * ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0)).length_squared());
        if (a.y > p.y) != (b.y > p.y) && p.x < d.x * (p.y - a.y) / d.y + a.x { odd = !odd; }
        a = *b;
    }
    best.sqrt() * if odd { 1.0 } else { -1.0 }
}

type At<'a> = &'a (dyn Fn(f32, f32) -> f32 + Sync);
/// A flat outline puffed up to `top` and down to `bottom`, widest at `middle`. `round_top` and `round_bottom` say how
/// far from the edge the rounding starts, `full_top` and `full_bottom` how square it is (2 is an ellipse).
pub struct Puff<'a> { pub line: &'a [Vec2], pub top: At<'a>, pub bottom: At<'a>, pub middle: At<'a>, pub round_top: At<'a>, pub round_bottom: At<'a>, pub full_top: f32, pub full_bottom: f32, pub soft: usize }
pub struct Pillow { low: Vec2, nx: usize, ny: usize, /** edge, top, bottom, middle; round top, round bottom */ grid: Vec<[Vec4; 2]>, full: [f32; 2] }
impl Pillow {
    pub fn new(p: Puff) -> Self {
        const PAD: f32 = 14.0;
        let (low, high) = p.line.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), q| (a.min(*q), b.max(*q)));
        let low = low - PAD;
        let (nx, ny) = (((high.x + PAD - low.x).ceil() as usize) + 1, ((high.y + PAD - low.y).ceil() as usize) + 1);
        let at = |o: usize| low + vec2((o % nx) as f32, (o / nx) as f32);
        let mut edge: Vec<f32> = (0..nx * ny).into_par_iter().with_min_len(nx).map(|o| inside(p.line, at(o))).collect();
        // Blur the distance a little, or the middle of each grip shows a crease.
        for _ in 0..p.soft {
            let old = edge.clone();
            for j in 1..ny - 1 { for i in 1..nx - 1 { let o = j * nx + i; edge[o] = old[o] * 0.4 + (old[o - 1] + old[o + 1] + old[o - nx] + old[o + nx]) * 0.15; } }
        }
        let grid = (0..nx * ny).into_par_iter().with_min_len(nx).map(|o| { let Vec2 { x, y } = at(o); [Vec4::new(edge[o], (p.top)(x, y), (p.bottom)(x, y), (p.middle)(x, y)), Vec4::new((p.round_top)(x, y), (p.round_bottom)(x, y), 0.0, 0.0)] }).collect();
        Self { low, nx, ny, grid, full: [p.full_top, p.full_bottom] }
    }
    fn sample(&self, x: f32, y: f32) -> [Vec4; 2] {
        let u = (x - self.low.x).max(1.0).min(self.nx as f32 - 2.001);
        let w = (y - self.low.y).max(1.0).min(self.ny as f32 - 2.001);
        let (i, j) = ((u + 0.5) as usize, (w + 0.5) as usize);
        let weights = |p: f32| [0.5 * (0.5 - p) * (0.5 - p), 0.75 - p * p, 0.5 * (0.5 + p) * (0.5 + p)];
        let (kx, ky) = (weights(u - i as f32), weights(w - j as f32));
        let mut v = [Vec4::ZERO; 2];
        for (r, kr) in ky.into_iter().enumerate() {
            let row = &self.grid[(j + r - 1) * self.nx + i - 1..][..3];
            for (g, kc) in row.iter().zip(kx) { v[0] += g[0] * (kr * kc); v[1] += g[1] * (kr * kc); }
        }
        v
    }
    pub fn edge(&self, x: f32, y: f32) -> f32 { self.sample(x, y)[0].x }
    pub fn at(&self, x: f32, y: f32, z: f32) -> f32 {
        let [a, b] = self.sample(x, y);
        let (edge, m) = (a.x, a.w);
        let up = z >= m;
        let h = if up { a.y - m } else { m - a.z }.max(0.5);
        let r = if up { b.x } else { b.y };
        let p = self.full[usize::from(!up)];
        let a = (z - m).abs() / h;
        let c = (1.0 - edge / r).max(0.0);
        let (a1, c1) = (a.powf(p - 1.0), c.powf(p - 1.0));
        let sum = a1 * a + c1 * c;
        if sum < 0.02 { return -10.0; }
        let s = sum.powf(1.0 / p);
        ((s - 1.0) / (vec2(a1 / h, c1 / r).length() * s / sum)).max(-10.0)
    }
}

/// Meshes a solid within `room` [x0, y0, z0, x1, y1, z1] ("surface nets").
pub fn mesh(solid: impl Solid, room: [f32; 6], cell: f32) -> Geo {
    let [nx, ny, nz] = [0, 1, 2].map(|a| ((room[a + 3] - room[a]) / cell).ceil() as usize + 2);
    let at = |a: usize, i: f32| room[a] + (i - 0.5) * cell;
    let mut grid = vec![0f32; nx * ny * nz];
    // Only blocks near the surface are worked out in full.
    const B: usize = 4;
    let reach = B as f32 * cell * 1.3;
    let half = (B - 1) as f32 / 2.0;
    grid.par_chunks_mut(nx * ny * B).enumerate().for_each(|(k, slab)| {
        let k = k * B;
        for j in (0..ny).step_by(B) { for i in (0..nx).step_by(B) {
            let mid = solid(at(0, i as f32 + half), at(1, j as f32 + half), at(2, k as f32 + half));
            let near = mid.abs() < reach;
            for c in 0..slab.len() / (nx * ny) { for b in j..(j + B).min(ny) { for a in i..(i + B).min(nx) {
                slab[(c * ny + b) * nx + a] = if near { solid(at(0, a as f32), at(1, b as f32), at(2, (k + c) as f32)) } else { mid };
            } } }
        } }
    });
    let mut index = vec![u32::MAX; nx * ny * nz];
    let (mut points, mut faces): (Vec<Vec3>, Vec<u32>) = (vec![], vec![]);
    let step = [1, nx, nx * ny];
    let corner: [usize; 8] = std::array::from_fn(|c| (c & 1) + (c >> 1 & 1) * nx + (c >> 2) * nx * ny);
    for k in 0..nz - 1 { for j in 0..ny - 1 { for i in 0..nx - 1 {
        let o = (k * ny + j) * nx + i;
        let mask = (0..8).fold(0u32, |m, c| m | u32::from(grid[o + corner[c]] < 0.0) << c);
        if mask == 0 || mask == 255 { continue; }
        let (mut p, mut count) = (Vec3::ZERO, 0.0);
        for a in 0..3 { for c in 0..8usize {
            if c >> a & 1 == 1 { continue; }
            let d = c | 1 << a;
            if mask >> c & 1 == mask >> d & 1 { continue; }
            let (u, v) = (grid[o + corner[c]], grid[o + corner[d]]);
            let mut q = vec3((c & 1) as f32, (c >> 1 & 1) as f32, (c >> 2) as f32);
            q[a] += u / (u - v);
            p += q;
            count += 1.0;
        } }
        index[o] = points.len() as u32;
        let p = p / count;
        points.push(vec3(at(0, i as f32 + p.x), at(1, j as f32 + p.y), at(2, k as f32 + p.z)));
        let start = [i, j, k];
        for a in 0..3 {
            let (b, c) = ((a + 1) % 3, (a + 2) % 3);
            if start[b] == 0 || start[c] == 0 { continue; }
            let here = mask & 1;
            if here == mask >> (1 << a) & 1 { continue; }
            let q = [o, o - step[b], o - step[b] - step[c], o - step[c]].map(|i| index[i]);
            // A solid may reach the end of its room.
            if q.contains(&u32::MAX) { continue; }
            faces.extend(if here == 1 { [q[0], q[1], q[2], q[0], q[2], q[3]] } else { [q[0], q[2], q[1], q[0], q[3], q[2]] });
        }
    } } }
    // Pulls the points onto the exact surface and takes the shading from the formula.
    let nrm = points.par_iter_mut().with_min_len(512).map(|p| {
        let (g, d) = slope(&solid, *p, cell * 0.25);
        *p -= g * d.clamp(-cell * 0.5, cell * 0.5);
        slope(&solid, *p, cell * 0.4).0
    }).collect();
    Geo { pos: points, nrm, uv: vec![], idx: faces }
}
/// The direction away from the surface, and the distance.
fn slope(solid: &impl Solid, p: Vec3, h: f32) -> (Vec3, f32) {
    let (a, b, c, d) = (solid(p.x + h, p.y - h, p.z - h), solid(p.x - h, p.y - h, p.z + h), solid(p.x - h, p.y + h, p.z - h), solid(p.x + h, p.y + h, p.z + h));
    (vec3(a - b - c + d, c + d - a - b, b + d - a - c).normalize_or_zero(), (a + b + c + d) / 4.0)
}
/// Walks from a point along a direction until it meets the solid.
pub fn hit(solid: impl Solid, from: Vec3, along: Vec3, limit: f32) -> Option<Vec3> {
    let mut gone = 0.0;
    while gone < limit {
        let p = from + along * gone;
        let d = solid(p.x, p.y, p.z);
        if d < 0.004 { return Some(p); }
        gone += (d * 0.7).min(3.0).max(0.01);
    }
    None
}
/// A print that follows the solid: `u` and `v` are its right and up, `along` points into it.
pub fn sticker(solid: impl Solid, middle: Vec3, u: Vec3, v: Vec3, along: Vec3, w: f32, h: f32) -> Geo {
    const PARTS: u32 = 14;
    let (mut pos, mut uv, mut idx) = (vec![], vec![], vec![]);
    for j in 0..=PARTS { for i in 0..=PARTS {
        let (a, b) = (i as f32 / PARTS as f32, j as f32 / PARTS as f32);
        let from = middle + u * ((a - 0.5) * w) + v * ((b - 0.5) * h);
        pos.push(hit(&solid, from, along, 40.0).unwrap_or(from + along * 20.0) - along * 0.06);
        uv.push([a, b]);
        if i < PARTS && j < PARTS { let o = j * (PARTS + 1) + i; idx.extend([o, o + 1, o + PARTS + 2, o, o + PARTS + 2, o + PARTS + 1]); }
    } }
    sheet(pos, uv, idx)
}
