//! Keyboards, drawn from the key layout of the device and a model file. Millimetres, x right, y up, z to you.
use crate::geo::*;
use crate::ink::{self, Weight};
use crate::legend::{Key, usual};
use crate::make::*;
use crate::solid::{box2, ease, mesh, mix};
use glam::{Quat, Vec2, Vec3, vec2, vec3};
use serde_json::Value;
use soft::{Kind, Material, Print, hex};
use std::collections::{BTreeMap, HashMap};
use std::f32::consts::FRAC_PI_2;

const U: f32 = 19.05;
/// Pixels for a millimetre of print.
const SCALE: f32 = 9.0;

/// The hollowed top of a keycap.
#[derive(Clone, Copy)]
struct Top { tw: f32, td: f32, h: f32, slope: f32, dip: f32, bar: bool }
const SHIFT: f32 = -0.75; // the top sits a little to the back
impl Top {
    fn at(&self, x: f32, z: f32) -> f32 { let e = if self.bar { (z - SHIFT) / self.td } else { x / self.tw }; self.h - self.slope * (z - SHIFT) - self.dip * (1.0 - (e * e).min(1.0)) }
    /// The same, never beside the top.
    fn near(&self, x: f32, z: f32) -> f32 { self.at(x.clamp(-self.tw, self.tw), z.clamp(SHIFT - self.td, SHIFT + self.td)) }
}
/// A keycap: a rounded base that narrows to a hollowed top.
fn cap(w: f32, d: f32, t: Top) -> Geo {
    let (bw, bd) = (w * U / 2.0 - 0.45, d * U / 2.0 - 0.45);
    let ring = |hw: f32, hd: f32, r: f32, oz: f32| {
        let mut out: Vec<Vec2> = vec![];
        for (q, (sx, sz)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].into_iter().enumerate() {
            let (cx, cz) = (sx * (hw - r), sz * (hd - r));
            for i in 0..=5 { let (s, c) = ((q as f32 + i as f32 / 5.0) * FRAC_PI_2).sin_cos(); out.push(vec2(cx + c * r, cz + s * r + oz)); }
            let (a, b, n) = match q { 0 => (vec2(hw - r, hd), vec2(r - hw, hd), 8), 1 => (vec2(-hw, hd - r), vec2(-hw, r - hd), 3), 2 => (vec2(r - hw, -hd), vec2(hw - r, -hd), 8), _ => (vec2(hw, r - hd), vec2(hw, hd - r), 3) };
            for i in 1..n { let p = a.lerp(b, i as f32 / n as f32); out.push(vec2(p.x, p.y + oz)); }
        }
        out
    };
    let mut rings: Vec<Vec<Vec3>> = vec![];
    for k in [0f32, 0.35, 0.7, 0.9] { let e = k.powf(0.92); rings.push(ring(mix(bw, t.tw + 0.55, e), mix(bd, t.td + 0.55, e), mix(0.8, 2.1, k), SHIFT * k).iter().map(|p| vec3(p.x, mix(0.0, t.near(p.x, p.y) - 0.75, k / 0.9), p.y)).collect()); }
    for (g, y) in [(0.38, -0.32), (0.12, -0.08), (-0.25, 0.0)] { rings.push(ring(t.tw + g, t.td + g, 2.0, SHIFT).iter().map(|p| vec3(p.x, t.near(p.x, p.y) + y, p.y)).collect()); }
    for k in [0.8, 0.55, 0.28, 0.002] { rings.push(ring(t.tw - 0.25, t.td - 0.25, 2.0, 0.0).iter().map(|p| vec3(p.x * k, t.at(p.x * k, p.y * k + SHIFT), p.y * k + SHIFT)).collect()); }
    let n = rings[0].len() as u32;
    let mut idx = vec![];
    for j in 1..rings.len() as u32 { for i in 0..n { let (a, b) = ((j - 1) * n + i, (j - 1) * n + (i + 1) % n); idx.extend([a, a + n, b + n, a, b + n, b]); } }
    let pos: Vec<Vec3> = rings.concat();
    let uv = pos.iter().map(|p| [0.5, (p.y / t.h).clamp(0.0, 1.0)]).collect();
    sheet(pos, uv, idx)
}

/// Outlines of the gaps the caps stand in, in units.
fn openings(keys: &[Key], w: f32, h: f32) -> Vec<Vec<Vec2>> {
    const STEP: f32 = 0.05;
    const GROW: f32 = 0.025;
    let r = |v: f32| (v / STEP).round() as i32;
    let (nx, ny) = (r(w) + 4, r(h) + 4);
    let mut full = vec![false; (nx * ny) as usize];
    for k in keys { for j in r(k.y)..r(k.y + k.h) { for i in r(k.x)..r(k.x + k.w) { full[((j + 1) * nx + i + 1) as usize] = true; } } }
    let at = |i: i32, j: i32| i >= 0 && j >= 0 && i < nx && j < ny && full[(j * nx + i) as usize];
    let mut next: BTreeMap<(i32, i32), Vec<(i32, i32)>> = BTreeMap::new();
    for j in 0..ny { for i in 0..nx {
        if !at(i, j) { continue; }
        for (free, a, b) in [(!at(i, j - 1), (i, j), (i + 1, j)), (!at(i + 1, j), (i + 1, j), (i + 1, j + 1)), (!at(i, j + 1), (i + 1, j + 1), (i, j + 1)), (!at(i - 1, j), (i, j + 1), (i, j))] { if free { next.entry(a).or_default().push(b); } }
    } }
    let mut loops = vec![];
    while let Some((&first, _)) = next.first_key_value() {
        let (mut p, mut line) = (first, vec![]);
        while let Some(list) = next.get_mut(&p) { line.push(p); let to = list.pop().unwrap(); if list.is_empty() { next.remove(&p); } p = to; }
        // Keep the corners only, moved out a little.
        let around = |l: &[(i32, i32)], i: usize| (l[(i + l.len() - 1) % l.len()], l[(i + 1) % l.len()]);
        let corners: Vec<_> = (0..line.len()).filter(|i| { let (q, (a, b)) = (line[*i], around(&line, *i)); !((a.0 == q.0 && b.0 == q.0) || (a.1 == q.1 && b.1 == q.1)) }).map(|i| line[i]).collect();
        loops.push((0..corners.len()).map(|i| {
            let (q, (a, b)) = (corners[i], around(&corners, i));
            let (d1, d2) = (((q.0 - a.0).signum(), (q.1 - a.1).signum()), ((b.0 - q.0).signum(), (b.1 - q.1).signum()));
            vec2((q.0 - 1) as f32 * STEP + (d1.1 + d2.1) as f32 * GROW, (q.1 - 1) as f32 * STEP - (d1.0 + d2.0) as f32 * GROW)
        }).collect());
    }
    loops
}

/// What to print on a cap for the name of its job.
fn legend(name: &str, w: f32, h: f32) -> Print {
    const SHIFTED: [(&str, &str); 21] = [("`", "~"), ("1", "!"), ("2", "@"), ("3", "#"), ("4", "$"), ("5", "%"), ("6", "^"), ("7", "&"), ("8", "*"), ("9", "("), ("0", ")"), ("-", "_"), ("=", "+"), ("[", "{"), ("]", "}"), ("\\", "|"), (";", ":"), ("'", "\""), (",", "<"), (".", ">"), ("/", "?")];
    let px = |mm: f32| mm * SCALE;
    let mut p = tiny_skia::PathBuilder::new();
    let many = f32::MAX;
    let text = match name { "Left" => "←", "Right" => "→", "Up" => "↑", "Down" => "↓", "Caps" => "Caps Lock", "LShift" | "RShift" => "Shift", "RCtrl" => "Ctrl", "RAlt" => "Alt", "RWin" => "Win", "Space" => "", t => t };
    if let Some((_, up)) = SHIFTED.iter().find(|s| s.0 == name) {
        ink::write(&mut p, up, Weight::Semi, px(4.4), px(1.7), px(5.0), 0.0, many);
        ink::write(&mut p, name, Weight::Semi, px(4.4), px(1.7), px(10.6), 0.0, many);
    } else if ["←", "→", "↑", "↓"].contains(&text) { ink::write(&mut p, text, Weight::Semi, px(7.0), w / 2.0, h / 2.0 + px(2.0), 0.5, many); } else if text.chars().count() == 1 { ink::write(&mut p, text, Weight::Semi, px(5.9), px(1.6), px(6.2), 0.0, many); } else {
        let room = w - px(1.8);
        let mut size = 3.9;
        let mut lines = vec![text.to_string()];
        if ink::width(text, Weight::Semi, px(size)) > room && text.contains(' ') {
            lines = vec![];
            for word in text.split(' ') {
                match lines.last_mut() { Some(l) if ink::width(&format!("{l} {word}"), Weight::Semi, px(size)) <= room => { l.push(' '); l.push_str(word); } _ => lines.push(word.to_string()) }
            }
            lines.truncate(3);
        }
        while size > 1.7 && lines.iter().any(|l| ink::width(l, Weight::Semi, px(size)) > room) { size -= 0.15; }
        let first = h / 2.0 - (lines.len() - 1) as f32 * px(size) * 1.12 / 2.0 + px(size) * 0.36;
        for (i, l) in lines.iter().enumerate() { ink::write(&mut p, l, Weight::Semi, px(size), px(1.1), first + i as f32 * px(size) * 1.12, 0.0, room); }
    }
    ink::ink(w.ceil() as usize, h.ceil() as usize, p)
}

pub fn build(s: &Value, paint: &Value, keys: &[Key]) -> Made {
    let (wide, deep) = keys.iter().fold((0f32, 0f32), |(w, d), k| (w.max(k.x + k.w), d.max(k.y + k.h)));
    let (w, d) = (wide * U, deep * U);
    let (px, pz) = (|u: f32| u * U - w / 2.0, |u: f32| u * U - d / 2.0);
    let case = &s["case"];
    let tilt = case.n("tilt").to_radians();
    let mut m = Make::new();
    let board = m.group(ROOT, [0.0; 3]);
    m.nodes[board].rot = Quat::from_rotation_x(tilt);

    // Case: one block of aluminium with openings, deeper at the back.
    let [mx, back, front, rim, thick] = ["sides", "back", "front", "rim", "thickness"].map(|k| case.n(k));
    // The shape lies in x and -z, so that it extrudes along y.
    let mut line = Line { outer: Pen::rounded(&[vec2(-w / 2.0 - mx, d / 2.0 + back), vec2(w / 2.0 + mx, d / 2.0 + back), vec2(w / 2.0 + mx, -d / 2.0 - front), vec2(-w / 2.0 - mx, -d / 2.0 - front)], case.n("corner"), 9), holes: vec![] };
    for l in openings(keys, wide, deep) { line.holes.push(Pen::rounded(&l.iter().map(|p| vec2(px(p.x), -pz(p.y))).collect::<Vec<_>>(), 1.3, 9)); }
    const BEVEL: f32 = 0.9;
    let block = extrude(&line, thick - BEVEL * 2.0, Some(Bevel { thick: BEVEL, size: BEVEL, offset: -BEVEL, steps: 4 })).into_iter().map(|p| {
        let up = p.z + BEVEL - thick; // 0 on top, -thick below
        let low = ease(-thick * 0.3, -thick * 0.7, up);
        vec3(p.x, rim + up - low * (p.y + d / 2.0 + front) * tilt.tan(), -p.y)
    }).collect();
    let frame = m.mat(matter(&paint["frame"], 0.45));
    m.add(board, creased(block, 0.72, 200.0), frame, [0.0; 3]);

    // The plate below the caps, with a light under every key.
    let deck = || plane(w + 4.0, d + 4.0, 1, 1).rx(-FRAC_PI_2);
    let plate = m.mat(mat("#121212", 0.7, 0.0));
    m.add(board, deck(), plate, [0.0, -0.6, 0.0]);
    let map = m.print(Print::new(1, 1, vec![[0; 4]]));
    let shine = m.own(Material { kind: Kind::Halo, map: Some(map), color: Vec3::ONE, ..Default::default() });
    let glow = m.flat(board, deck(), shine, [0.0, -0.3, 0.0]);
    m.nodes[glow].shown = false;
    let lamps: Vec<[f32; 4]> = keys.iter().map(|k| [px(k.x + k.w / 2.0) + w / 2.0 + 2.0, pz(k.y + k.h / 2.0) + d / 2.0 + 2.0, U * (k.w * 0.62).max(0.75), U * 0.75]).collect();
    let glowing = move |rainbow: bool| {
        const N: [usize; 2] = [512, 256];
        let mut sum = vec![0f32; N[0] * N[1]];
        let k = [N[0] as f32 / (w + 4.0), N[1] as f32 / (d + 4.0)];
        for [x, y, rx, ry] in &lamps {
            for j in ((y - ry) * k[1]).max(0.0) as usize..(((y + ry) * k[1]).ceil() as usize).min(N[1]) { for i in ((x - rx) * k[0]).max(0.0) as usize..(((x + rx) * k[0]).ceil() as usize).min(N[0]) {
                let r = (((i as f32 + 0.5) / k[0] - x) / rx).hypot(((j as f32 + 0.5) / k[1] - y) / ry);
                sum[j * N[0] + i] += if r < 0.55 { mix(221.0, 119.0, r / 0.55) } else { (119.0 * (1.0 - r) / 0.45).max(0.0) };
            } }
        }
        let hues: Vec<_> = (0..=6).map(|i| { let c = hue(i as f32 * 55.0 / 360.0, 1.0, 0.6) * 255.0; (i as f32 / 6.0, [c.x, c.y, c.z, 255.0]) }).collect();
        Print::new(N[0], N[1], sum.iter().enumerate().map(|(i, v)| {
            let v = v.min(255.0) / 255.0;
            let c = if rainbow { ink::blend(&hues, ((i % N[0]) as f32 + 0.5) / N[0] as f32) } else { [255.0; 4] };
            [(c[0] * v) as u8, (c[1] * v) as u8, (c[2] * v) as u8, 255]
        }).collect())
    };

    // Caps. The same size in the same row shares one shape.
    let rise: Vec<_> = [(0.0, 255.0), (0.45, 90.0), (0.85, 10.0), (1.0, 0.0)].map(|(k, v)| (k, [v; 4])).to_vec();
    let rise = m.print(Print::new(4, 64, (0..256).map(|i| { let v = ink::blend(&rise, 1.0 - ((i / 4) as f32 + 0.5) / 64.0)[0] as u8; [v, v, v, 255] }).collect()));
    let skins = ["cap", "modifier", "accent"].map(|k| m.own(Material { rise: Some(rise), ..matter(&paint[k], 0.6) }));
    let mut lines: Vec<f32> = keys.iter().map(|k| k.y).collect();
    lines.sort_by(f32::total_cmp);
    lines.dedup();
    let row = |k: &Key| { let i = lines.iter().position(|y| *y == k.y).unwrap(); if lines.len() >= 6 { i.min(5) } else { 6 - lines.len() + i } };
    let longest = keys.iter().fold(&keys[0], |a, b| if b.w > a.w { b } else { a });
    let has = |list: &Value, id: &str| list.as_array().is_some_and(|l| l.iter().any(|k| k == id));
    let accents = paint.some("accents").unwrap_or(&s["accents"]);
    let caps = &s["caps"];
    let taper = caps.xy("taper");
    let mut shapes: HashMap<(u32, u32, usize), (usize, usize, Top)> = HashMap::new();
    for k in keys {
        let id = k.id();
        let bar = k.w > 4.0;
        let kind = if has(accents, &id) { 2 } else if s.some("modifiers").map_or_else(|| k == longest || k.w > 1.2, |l| has(l, &id)) { 1 } else { 0 };
        let (shape, print, top) = *shapes.entry((k.w.to_bits(), k.h.to_bits(), row(k))).or_insert_with(|| {
            let [h, slope] = pair(&caps["rows"][row(k)]);
            let t = Top { tw: k.w * U / 2.0 - 0.45 - taper[0], td: k.h * U / 2.0 - 0.45 - taper[1], h, slope, dip: if bar { -0.7 } else { caps.n("hollow") }, bar };
            // The print follows the hollow of the cap.
            let mut g = plane((t.tw - 0.2) * 2.0, (t.td - 0.2) * 2.0, 10, 4).rx(-FRAC_PI_2).shift(0.0, 0.0, SHIFT);
            for p in &mut g.pos { p.y = t.at(p.x, p.z) + 0.05; }
            soften(&mut g);
            let g = g.uvs(|p| [p.x / t.tw / 2.0 + 0.5, 0.5 - (p.z - SHIFT) / t.td / 2.0]);
            (m.geo(cap(k.w, k.h, t)), m.geo(g), t)
        });
        let n = m.again(board, shape, skins[kind], [px(k.x + k.w / 2.0), 0.9, pz(k.y + k.h / 2.0)]);
        let p = m.part(id, None, [0.0, 1.0, 0.0], vec![n]);
        m.lifts(p, 3.6);
        m.legend(p, n, print, [0.0; 3], Kind::Print, color(&paint[["ink", "ink_modifier", "ink_accent"][kind]]), [top.tw * 2.0 * SCALE, top.td * 2.0 * SCALE]);
    }

    // Below: an inlay and four rubber feet. Behind: the cable socket.
    let floor = m.group(board, [0.0, rim - thick - (d / 2.0 + front) * tilt.tan(), 0.0]);
    m.nodes[floor].rot = Quat::from_rotation_x(-tilt);
    let slab = |m: &mut Make, w: f32, d: f32, r: f32, h: f32, mat: u16, x: f32, z: f32| {
        let l = Line { outer: Pen::rounded(&[vec2(-w, d), vec2(w, d), vec2(w, -d), vec2(-w, -d)], r, 8), holes: vec![] };
        let n = m.add(floor, creased(extrude(&l, h, Some(Bevel { thick: 0.3, size: 0.3, offset: -0.3, steps: 2 })), 0.72, 200.0), mat, [x, 0.0, z]);
        m.nodes[n].rot = Quat::from_rotation_x(FRAC_PI_2);
    };
    let middle = (front - back) / 2.0;
    slab(&mut m, w / 2.0 + mx - 1.2, (d + back + front) / 2.0 - 1.4, (case.n("corner") - 1.0).max(0.5), 0.01, frame, 0.0, middle);
    let inlay = m.mat(matter(&paint["inlay"], 0.55));
    slab(&mut m, w / 2.0 - 12.0, 17.0, 3.0, 0.35, inlay, 0.0, -18.0);
    let rubber = m.mat(mat("#1a1a1a", 0.85, 0.0));
    for x in [-w / 2.0 + 14.0, w / 2.0 - 14.0] { for z in [-d / 2.0 + 2.0, d / 2.0 - 1.0] { slab(&mut m, 15.0, 1.8, 1.7, 1.0, rubber, x, z); } }
    if s.some("cable").is_some() {
        let hole = m.mat(mat("#0b0b0b", 0.6, 0.0));
        m.add(board, mesh(|a, b, c| box2(a, b, 5.0, 1.8, 1.7).max(c.abs() - 0.6), [-6.0, -3.0, -1.5, 6.0, 3.0, 1.5], 0.4), hole, [s.n("cable") - w / 2.0 - mx, rim - thick + 0.4, -d / 2.0 - back]);
    }
    // Knobs, displays and other extras, measured from the middle of the case. They lie on its top.
    let top = |_: f32, y: f32, _: f32| y - rim;
    let from = m.group(board, [0.0, 0.0, middle]);
    details(&mut m, s.all("details"), &[Side { name: "top", solid: &top, from: |x, y| vec3(x, 40.0, -y), into: Vec3::NEG_Y, up: Vec3::NEG_Z }], paint, from);

    m.stand([3.95, 2.2]);
    let mut made = Made::new(m, [-0.5, 0.82]);
    made.usual = usual(keys);
    made.letter = Some(legend);
    let shown = std::sync::Mutex::new(None);
    made.show = Box::new(move |m, s| {
        let strength = s.level.unwrap_or(70.0) / 100.0;
        let all = s.light.as_deref() == Some("rainbow");
        let color = s.light.as_deref().and_then(hex);
        let on = (all || color.is_some()) && strength > 0.0;
        let color = color.unwrap_or(Vec3::ONE);
        if m.nodes[glow].shown != on { m.node(glow).shown = on; }
        if on {
            let mut shown = shown.lock().unwrap();
            if *shown != Some(all) { m.model.prints[map as usize] = glowing(all); *shown = Some(all); }
            m.color(shine, color * (0.35 + strength * 1.1));
        }
        for skin in skins { m.model.mats[skin as usize].glow = if on && !all { color * (0.25 + strength * 1.15) } else { Vec3::ZERO }; }
    });
    made
}
/// `h`, `s` and `l` from 0 to 1, as the numbers of a picture from 0 to 1.
pub fn hue(h: f32, s: f32, l: f32) -> Vec3 {
    Vec3::from([0.0, 8.0, 4.0].map(|n| { let k = (n + h.rem_euclid(1.0) * 12.0) % 12.0; l - s * l.min(1.0 - l) * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0) }))
}
