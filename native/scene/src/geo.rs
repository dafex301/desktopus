//! Simple shapes as triangles, made like the library the first design was drawn with. Millimetres or units, as the caller likes.
use glam::{Mat3, Vec2, Vec3, vec2, vec3};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Without `idx` every three points are a triangle.
#[derive(Clone, Default)]
pub struct Geo { pub pos: Vec<Vec3>, pub nrm: Vec<Vec3>, pub uv: Vec<[f32; 2]>, pub idx: Vec<u32> }
impl Geo {
    fn turn(mut self, m: Mat3) -> Self { for p in &mut self.pos { *p = m * *p; } for n in &mut self.nrm { *n = m * *n; } self }
    pub fn rx(self, a: f32) -> Self { self.turn(Mat3::from_rotation_x(a)) }
    pub fn ry(self, a: f32) -> Self { self.turn(Mat3::from_rotation_y(a)) }
    pub fn rz(self, a: f32) -> Self { self.turn(Mat3::from_rotation_z(a)) }
    pub fn shift(mut self, x: f32, y: f32, z: f32) -> Self { for p in &mut self.pos { *p += vec3(x, y, z); } self }
    pub fn scale(mut self, k: f32) -> Self { for p in &mut self.pos { *p *= k; } self }
    /// How often a picture repeats on it.
    pub fn tile(mut self, x: f32, y: f32) -> Self { for u in &mut self.uv { *u = [u[0] * x, u[1] * y]; } self }
    pub fn uvs(mut self, f: impl Fn(Vec3) -> [f32; 2]) -> Self { self.uv = self.pos.iter().map(|p| f(*p)).collect(); self }
    /// The same on the other side of x = 0.
    pub fn mirrored(&self) -> Self {
        let mut out = self.clone();
        for v in out.pos.iter_mut().chain(&mut out.nrm) { v.x = -v.x; }
        for t in out.idx.as_chunks_mut::<3>().0 { t.swap(1, 2); }
        out
    }
    pub fn bounds(&self) -> (Vec3, Vec3) { self.pos.iter().fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(*p), b.max(*p))) }
    fn faces(&self) -> Vec<[u32; 3]> { if self.idx.is_empty() { (0..self.pos.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect() } else { self.idx.as_chunks::<3>().0.to_vec() } }
    /// Splits it: `group` names the piece for the middle of each face.
    pub fn split<K: std::hash::Hash + Eq>(&self, group: impl Fn(Vec3) -> K) -> HashMap<K, Self> {
        let mut out: HashMap<K, (Self, HashMap<u32, u32>)> = HashMap::new();
        for t in self.faces() {
            let (g, seen) = out.entry(group(t.iter().map(|i| self.pos[*i as usize]).sum::<Vec3>() / 3.0)).or_default();
            for i in t { let n = *seen.entry(i).or_insert_with(|| { g.pos.push(self.pos[i as usize]); g.nrm.push(self.nrm[i as usize]); g.pos.len() as u32 - 1 }); g.idx.push(n); }
        }
        out.into_iter().map(|(k, v)| (k, v.0)).collect()
    }
    /// Cuts it along `side(x, z)` = 0 into the piece where it is below 0 and the rest, with a clean edge.
    pub fn cut(&self, side: impl Fn(f32, f32) -> f32) -> [Self; 2] {
        let far: Vec<f32> = self.pos.iter().map(|p| side(p.x, p.z)).collect();
        let mut out = [Self::default(), Self::default()];
        for t in self.faces() { for (g, way) in out.iter_mut().zip([1.0, -1.0]) {
            // A corner is a point, or a place between two points.
            let mut kept: Vec<(Vec3, Vec3)> = vec![];
            for c in 0..3 {
                let (a, b) = (t[c] as usize, t[(c + 1) % 3] as usize);
                if far[a] * way <= 0.0 { kept.push((self.pos[a], self.nrm[a])); }
                if far[a] * far[b] < 0.0 { let k = far[a] / (far[a] - far[b]); kept.push((self.pos[a].lerp(self.pos[b], k), self.nrm[a].lerp(self.nrm[b], k))); }
            }
            for c in 2..kept.len() { for q in [0, c - 1, c] { g.pos.push(kept[q].0); g.nrm.push(kept[q].1); } }
        } }
        out
    }
}

/// Points and faces, with the shading of a soft surface.
pub fn sheet(pos: Vec<Vec3>, uv: Vec<[f32; 2]>, idx: Vec<u32>) -> Geo { let mut g = Geo { nrm: vec![], pos, uv, idx }; soften(&mut g); g }
pub fn soften(g: &mut Geo) {
    g.nrm = vec![Vec3::ZERO; g.pos.len()];
    for [a, b, c] in g.idx.as_chunks::<3>().0 {
        let (p, q, r) = (g.pos[*a as usize], g.pos[*b as usize], g.pos[*c as usize]);
        let n = (r - q).cross(p - q);
        for i in [a, b, c] { g.nrm[*i as usize] += n; }
    }
    for n in &mut g.nrm { *n = n.normalize_or_zero(); }
}
/// Rows of `nx` + 1 points: the faces between them.
fn grid(nx: u32, ny: u32) -> Vec<u32> { (0..ny).flat_map(|j| (0..nx).flat_map(move |i| { let a = j * (nx + 1) + i; let b = a + nx + 1; [a, b, a + 1, b, b + 1, a + 1] })).collect() }

/// Even shading over small angles, sharp edges over large ones. Points closer than 1 / `fine` count as one.
pub fn creased(pos: Vec<Vec3>, limit: f32, fine: f32) -> Geo {
    let face: Vec<Vec3> = pos.as_chunks::<3>().0.iter().map(|[a, b, c]| (*b - *a).cross(*c - *a)).collect();
    let mut at: HashMap<[i32; 3], Vec<u32>> = HashMap::with_capacity(pos.len() / 4);
    let key = |p: Vec3| (p * fine).to_array().map(|v| v.round() as i32);
    for (i, p) in pos.iter().enumerate() { at.entry(key(*p)).or_default().push(i as u32 / 3); }
    let cos = limit.cos();
    let nrm = pos.iter().enumerate().map(|(i, p)| {
        let me = face[i / 3];
        at[&key(*p)].iter().map(|f| face[*f as usize]).filter(|f| f.dot(me) > cos * f.length() * me.length()).sum::<Vec3>().normalize_or(me.normalize_or_zero())
    }).collect();
    Geo { pos, nrm, uv: vec![], idx: vec![] }
}

/// A closed line, and holes in it.
#[derive(Clone, Default)]
pub struct Line { pub outer: Vec<Vec2>, pub holes: Vec<Vec<Vec2>> }
/// Draws lines with curves as short pieces.
#[derive(Default)]
pub struct Pen(pub Vec<Vec2>);
impl Pen {
    pub fn to(&mut self, x: f32, y: f32) { let p = vec2(x, y); if self.0.last().is_none_or(|q| q.distance_squared(p) > 1e-10) { self.0.push(p); } }
    pub fn quad(&mut self, c: Vec2, e: Vec2, pieces: usize) { let s = self.0[self.0.len() - 1]; for i in 1..=pieces { let t = i as f32 / pieces as f32; let p = s.lerp(c, t).lerp(c.lerp(e, t), t); self.to(p.x, p.y); } }
    pub fn cubic(&mut self, a: Vec2, b: Vec2, e: Vec2, pieces: usize) {
        let s = self.0[self.0.len() - 1];
        for i in 1..=pieces { let t = i as f32 / pieces as f32; let (p, q, r) = (s.lerp(a, t), a.lerp(b, t), b.lerp(e, t)); let p = p.lerp(q, t).lerp(q.lerp(r, t), t); self.to(p.x, p.y); }
    }
    pub fn arc(&mut self, x: f32, y: f32, r: f32, from: f32, to: f32, pieces: usize) { for i in 0..=pieces { let a = from + (to - from) * i as f32 / pieces as f32; self.to(x + a.cos() * r, y + a.sin() * r); } }
    /// Goes round the corners of a closed line with radius `r`.
    pub fn rounded(points: &[Vec2], r: f32, pieces: usize) -> Vec<Vec2> {
        let n = points.len();
        let mut pen = Self::default();
        for (i, q) in points.iter().enumerate() {
            let to = |o: Vec2| { let l = o.distance(*q); *q + (o - *q) * (r.min(l / 2.0) / l) };
            let (s, e) = (to(points[(i + n - 1) % n]), to(points[(i + 1) % n]));
            pen.to(s.x, s.y);
            pen.quad(*q, e, pieces);
        }
        pen.closed()
    }
    pub fn closed(mut self) -> Vec<Vec2> { while self.0.len() > 1 && self.0[0].distance_squared(self.0[self.0.len() - 1]) < 1e-8 { self.0.pop(); } self.0 }
}
fn area(p: &[Vec2]) -> f32 { (0..p.len()).map(|i| p[i].perp_dot(p[(i + 1) % p.len()])).sum::<f32>() / 2.0 }

/// How the edges of an extruded line are rounded off.
#[derive(Clone, Copy)]
pub struct Bevel { pub thick: f32, pub size: f32, pub offset: f32, pub steps: usize }
/// A line pulled along z from 0 to `depth`, the bevels outside of that. Three points for each face, without shading.
pub fn extrude(line: &Line, depth: f32, bevel: Option<Bevel>) -> Vec<Vec3> {
    let mut loops = vec![line.outer.clone()];
    loops.extend(line.holes.iter().cloned());
    for (i, l) in loops.iter_mut().enumerate() { if (area(l) > 0.0) != (i == 0) { l.reverse(); } }
    // Which way each point moves when the line grows by one.
    let out: Vec<Vec<Vec2>> = loops.iter().map(|l| (0..l.len()).map(|i| {
        let (a, b, c) = (l[(i + l.len() - 1) % l.len()], l[i], l[(i + 1) % l.len()]);
        let (n, m) = (-(b - a).perp().normalize_or_zero(), -(c - b).perp().normalize_or_zero());
        let v = (n + m) / (1.0 + n.dot(m)).max(1e-3);
        if v.length_squared() > 2.0 { v * (2.0 / v.length_squared()).sqrt() } else { v }
    }).collect()).collect();
    let mut layers = vec![];
    if let Some(b) = bevel {
        for i in 0..b.steps { let a = i as f32 / b.steps as f32 * FRAC_PI_2; layers.push((b.size * a.sin() + b.offset, -b.thick * a.cos())); }
        layers.push((b.size + b.offset, 0.0));
        layers.push((b.size + b.offset, depth));
        for i in (0..b.steps).rev() { let a = i as f32 / b.steps as f32 * FRAC_PI_2; layers.push((b.size * a.sin() + b.offset, depth + b.thick * a.cos())); }
    } else { layers.extend([(0.0, 0.0), (0.0, depth)]); }
    let at = |l: usize, i: usize, (grow, z): (f32, f32)| { let i = i % loops[l].len(); (loops[l][i] + out[l][i] * grow).extend(z) };
    let mut pos = vec![];
    // The lids.
    let flat: Vec<(usize, usize)> = loops.iter().enumerate().flat_map(|(l, p)| (0..p.len()).map(move |i| (l, i))).collect();
    let holes: Vec<u32> = loops.iter().scan(0, |n, l| { *n += l.len() as u32; Some(*n) }).take(loops.len() - 1).collect();
    let mut faces: Vec<u32> = vec![];
    earcut::Earcut::new().earcut(flat.iter().map(|(l, i)| loops[*l][*i].to_array()), &holes, &mut faces);
    let (first, last) = (layers[0], layers[layers.len() - 1]);
    for t in faces.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| flat[i as usize]);
        let p = |k: (usize, usize)| loops[k.0][k.1];
        let (b, c) = if (p(b) - p(a)).perp_dot(p(c) - p(a)) > 0.0 { (b, c) } else { (c, b) };
        pos.extend([a, c, b].map(|k| at(k.0, k.1, first)));
        pos.extend([a, b, c].map(|k| at(k.0, k.1, last)));
    }
    for (l, p) in loops.iter().enumerate() { for i in 0..p.len() { for w in layers.windows(2) {
        let (a, b, c, d) = (at(l, i, w[0]), at(l, i + 1, w[0]), at(l, i + 1, w[1]), at(l, i, w[1]));
        pos.extend([a, b, d, b, c, d]);
    } } }
    pos
}

/// The points of a line [radius, y] turned around the y axis. A picture runs along the line, not by its points.
pub fn lathe(p: &[Vec2], sides: usize) -> Geo {
    let n = p.len();
    let mut run = vec![0.0];
    for w in p.windows(2) { run.push(run[run.len() - 1] + w[0].distance(w[1])); }
    let step = |i: usize| { let d = p[i + 1] - p[i]; vec2(d.y, -d.x) };
    let side: Vec<Vec2> = (0..n).map(|i| match i { 0 => step(0), i if i == n - 1 => step(n - 2), i => step(i - 1) + step(i) }.normalize_or_zero()).collect();
    let mut g = Geo::default();
    for i in 0..=sides { let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos(); for j in 0..n {
        g.pos.push(vec3(p[j].x * s, p[j].y, p[j].x * c));
        g.nrm.push(vec3(side[j].x * s, side[j].y, side[j].x * c));
        g.uv.push([i as f32 / sides as f32, run[j] / run[n - 1]]);
        if i < sides && j + 1 < n { let a = (i * n + j) as u32; let b = a + n as u32; g.idx.extend([a, b, a + 1, b + 1, a + 1, b]); }
    } }
    g
}
pub fn sphere(r: f32, across: u32, down: u32) -> Geo {
    let mut g = Geo::default();
    for j in 0..=down { let (st, ct) = (j as f32 / down as f32 * PI).sin_cos(); for i in 0..=across {
        let (s, c) = (i as f32 / across as f32 * TAU).sin_cos();
        let n = vec3(-c * st, ct, s * st);
        g.pos.push(n * r);
        g.nrm.push(n);
        g.uv.push([i as f32 / across as f32, 1.0 - j as f32 / down as f32]);
    } }
    g.idx = grid(across, down);
    g
}
pub fn torus(r: f32, tube: f32, around: u32, along: u32, arc: f32) -> Geo {
    let mut g = Geo::default();
    for j in 0..=around { let (sv, cv) = (j as f32 / around as f32 * TAU).sin_cos(); for i in 0..=along {
        let (s, c) = (i as f32 / along as f32 * arc).sin_cos();
        g.pos.push(vec3((r + tube * cv) * c, (r + tube * cv) * s, tube * sv));
        g.nrm.push(vec3(cv * c, cv * s, sv));
        g.uv.push([0.0; 2]);
        if j > 0 && i > 0 { let a = j * (along + 1) + i - 1; let b = a - along - 1; g.idx.extend([a, b, a + 1, b, b + 1, a + 1]); }
    } }
    g
}
/// Upright, its middle at 0. A radius of 0 makes a cone.
pub fn cylinder(top: f32, bottom: f32, h: f32, sides: u32) -> Geo {
    let mut g = Geo::default();
    let slope = (bottom - top) / h;
    for (r, y) in [(top, h / 2.0), (bottom, -h / 2.0)] { for i in 0..=sides { let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos(); g.pos.push(vec3(r * s, y, r * c)); g.nrm.push(vec3(s, slope, c).normalize()); } }
    g.idx = grid(sides, 1);
    for (r, y, way) in [(top, h / 2.0, 1.0), (bottom, -h / 2.0, -1.0)] {
        if r <= 0.0 { continue; }
        let mid = g.pos.len() as u32;
        g.pos.push(vec3(0.0, y, 0.0));
        for i in 0..=sides { let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos(); g.pos.push(vec3(r * s, y, r * c)); if i > 0 { g.idx.extend(if way > 0.0 { [mid + i, mid + i + 1, mid] } else { [mid + i + 1, mid + i, mid] }); } }
        g.nrm.resize(g.pos.len(), vec3(0.0, way, 0.0));
    }
    g
}
pub fn capsule(r: f32, long: f32, around: usize, sides: usize) -> Geo {
    let mut pen = Pen::default();
    pen.arc(0.0, -long / 2.0, r, -FRAC_PI_2, 0.0, around);
    pen.arc(0.0, long / 2.0, r, 0.0, FRAC_PI_2, around);
    lathe(&pen.0, sides)
}
pub fn cube(w: f32, h: f32, d: f32) -> Geo {
    let p = [vec2(-w / 2.0, -h / 2.0), vec2(w / 2.0, -h / 2.0), vec2(w / 2.0, h / 2.0), vec2(-w / 2.0, h / 2.0)];
    creased(extrude(&Line { outer: p.to_vec(), holes: vec![] }, d, None), 0.7, 1e4).shift(0.0, 0.0, -d / 2.0)
}
/// Flat, looking at you.
pub fn plane(w: f32, h: f32, nx: u32, ny: u32) -> Geo {
    let mut g = Geo::default();
    for j in 0..=ny { for i in 0..=nx { let (u, v) = (i as f32 / nx as f32, j as f32 / ny as f32); g.pos.push(vec3((u - 0.5) * w, (0.5 - v) * h, 0.0)); g.nrm.push(Vec3::Z); g.uv.push([u, 1.0 - v]); } }
    g.idx = grid(nx, ny);
    g
}
/// A round tube along a soft curve through the points.
pub fn tube(points: &[Vec3], steps: usize, r: f32) -> Geo {
    const SIDES: u32 = 12;
    let n = points.len();
    let at = |t: f32| {
        let f = t * (n - 1) as f32;
        let i = (f as usize).min(n - 2);
        let k = f - i as f32;
        let (b, c) = (points[i], points[i + 1]);
        let a = if i > 0 { points[i - 1] } else { b * 2.0 - c };
        let d = if i + 2 < n { points[i + 2] } else { c * 2.0 - b };
        let gap = |p: Vec3, q: Vec3| p.distance_squared(q).powf(0.25).max(1e-4);
        let (x, y, z) = (gap(a, b), gap(b, c), gap(c, d));
        let s = ((b - a) / x - (c - a) / (x + y) + (c - b) / y) * y;
        let e = ((c - b) / y - (d - b) / (y + z) + (d - c) / z) * y;
        b + s * k + (-3.0 * b + 3.0 * c - 2.0 * s - e) * k * k + (2.0 * b - 2.0 * c + s + e) * k * k * k
    };
    // Even steps along the way, not along the points.
    let fine: Vec<Vec3> = (0..=400).map(|i| at(i as f32 / 400.0)).collect();
    let mut run = vec![0.0f32];
    for w in fine.windows(2) { run.push(run[run.len() - 1] + w[0].distance(w[1])); }
    let place = |k: f32| { let far = k.clamp(0.0, 1.0) * run[400]; let i = run.partition_point(|r| *r < far).clamp(1, 400); fine[i - 1].lerp(fine[i], ((far - run[i - 1]) / (run[i] - run[i - 1]).max(1e-9)).clamp(0.0, 1.0)) };
    let mut g = Geo::default();
    let mut side = Vec3::ZERO;
    for i in 0..=steps {
        let k = i as f32 / steps as f32;
        let t = (place(k + 0.004) - place(k - 0.004)).normalize();
        side = if i == 0 { t.any_orthonormal_vector() } else { (side - t * side.dot(t)).normalize() };
        let up = t.cross(side);
        for j in 0..=SIDES { let (s, c) = (j as f32 / SIDES as f32 * TAU).sin_cos(); let q = side * c + up * s; g.pos.push(place(k) + q * r); g.nrm.push(q); g.uv.push([0.0; 2]); }
    }
    g.idx = grid(SIDES, steps as u32);
    for t in g.idx.as_chunks_mut::<3>().0 { t.swap(1, 2); }
    g
}
/// A turned part around the z axis: rings [radius, z] from the outside in. A picture lies flat across.
pub fn turned(rings: &[[f32; 2]], sides: u32) -> Geo {
    let wide = rings.iter().map(|r| r[0]).fold(0.0, f32::max);
    let (mut pos, mut uv, mut idx) = (vec![], vec![], vec![]);
    for (j, [r, z]) in rings.iter().enumerate() { for i in 0..=sides {
        let (s, c) = (i as f32 / sides as f32 * TAU).sin_cos();
        pos.push(vec3(c * r, s * r, *z));
        uv.push([0.5 + c * r / wide / 2.0, 0.5 + s * r / wide / 2.0]);
        if j > 0 && i < sides { let o = j as u32 * (sides + 1) + i; let a = o - sides - 1; idx.extend([a, a + 1, o + 1, a, o + 1, o]); }
    } }
    sheet(pos, uv, idx)
}
/// A flat rounded piece that lies on z = 0 and reaches 2 mm below it, so no gap shows on a curved body.
pub fn tile(w: f32, h: f32, corner: f32, height: f32) -> Geo {
    let r = corner.min(w / 2.0).min(h / 2.0).max(0.05);
    let (a, b) = (w / 2.0 - r, h / 2.0 - r);
    let mut pen = Pen::default();
    for (i, [x, y]) in [[a, b], [-a, b], [-a, -b], [a, -b]].into_iter().enumerate() { pen.arc(x, y, r, i as f32 * FRAC_PI_2, (i + 1) as f32 * FRAC_PI_2, 12); }
    let bevel = 0.4f32.min(r).min(height * 0.6);
    creased(extrude(&Line { outer: pen.closed(), holes: vec![] }, height + 2.0 - bevel * 2.0, Some(Bevel { thick: bevel, size: bevel, offset: -bevel, steps: 3 })), 0.72, 200.0).shift(0.0, 0.0, bevel - 2.0)
}
/// A thin thread along points, for the seams between two shells.
pub fn thread(points: &[Vec3], radius: f32) -> Geo {
    const SIDES: u32 = 5;
    let n = points.len();
    let (mut pos, mut idx) = (vec![], vec![]);
    for i in 0..n {
        let t = (points[(i + 1).min(n - 1)] - points[i.saturating_sub(1)]).normalize_or_zero();
        let u = Vec3::Z.cross(t);
        let u = if u.length_squared() < 0.01 { Vec3::X } else { u.normalize() };
        let v = t.cross(u);
        for s in 0..SIDES {
            let (sin, cos) = (s as f32 / SIDES as f32 * TAU).sin_cos();
            pos.push(points[i] + u * cos * radius + v * sin * radius);
            if i + 1 < n { let (a, b, k) = (i as u32 * SIDES, (i as u32 + 1) * SIDES, (s + 1) % SIDES); idx.extend([a + s, a + k, b + k, a + s, b + k, b + s]); }
        }
    }
    sheet(pos, vec![], idx)
}
