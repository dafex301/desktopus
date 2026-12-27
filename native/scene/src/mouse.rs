//! Mice, built from a model file. Built lying flat: x right, y to the front, z up, in millimetres.
use crate::geo::{Geo, sheet};
use crate::make::*;
use crate::solid::*;
use glam::{Quat, Vec3, vec3};
use serde_json::Value;
use soft::{Material, hex};
use std::f32::consts::{FRAC_PI_2, PI};

pub fn points(v: &Value) -> Vec<[f32; 2]> { v.as_array().into_iter().flatten().map(pair).collect() }

pub fn build(s: &Value, paint: &Value) -> Made {
    let size = &s["size"];
    let (long, tall, broad) = (size.n("length"), size.n("height"), size.n("width"));
    let half = long / 2.0;
    let at = move |y: f32| half - y; // distance from the front
    let outline = points(&s["outline"]);
    let thumb_side = s.some("left_outline").map_or_else(|| outline.clone(), points);
    let mut line = vec![[0.0, half]];
    line.extend(outline.iter().map(|[s, w]| [*w, half - s]));
    line.push([0.0, -half]);
    line.extend(thumb_side.iter().rev().map(|[s, w]| [-w, half - s]));
    let line = soft_loop(&line, 5);
    let [left_end, right_end] = [&thumb_side, &outline].map(|l| l.iter().map(|p| p[1]).fold(0.0, f32::max) + 2.6);
    let (high, widest) = (curve(points(&s["profile"])), curve(points(&s["waist"])));
    let (lean, round) = (s.n("lean"), s.n("roundness"));
    let base = &Pillow::new(Puff {
        line: &line,
        top: &|x, y| high(at(y)) + 0.6 - lean * x / broad,
        bottom: &|_, _| 0.0,
        middle: &|_, y| widest(at(y)),
        round_top: &|_, y| mix(6.0, 25.0, ease(-4.0, 34.0, at(y))) * round,
        round_bottom: &|_, y| mix(13.0, 5.5, ease(0.0, 26.0, at(y))) + 3.0 * ease(long - 26.0, long, at(y)),
        full_top: 2.25, full_bottom: 2.1, soft: 3,
    });

    // The seam around the main buttons: across the back, then down along the sides.
    let b = &s["buttons"];
    let (blong, bend, side) = (b.n("length"), b.n("bend"), curve(points(&b["sides"])));
    let keys = |x: f32, y: f32, z: f32| smax(at(y) - blong + bend * (x / 30.0).powi(2), (side(at(y)) - z) * 0.9, 5.0);
    let w = &s["wheel"];
    let (ws, wr, wz, whalf) = (w.n("at"), w.n("radius"), w.n("height"), w.n("width") / 2.0);
    let strip = s.n("spine") / 2.0;
    let slot = |x: f32, y: f32| box2(x, at(y) - ws, whalf + 1.15, wr - 1.2, 2.2);
    let spine = |x: f32, y: f32| if strip > 0.0 { (x.abs() - strip).max(at(y) - ws) } else { 99.0 };
    let dpi = s.some("dpi");
    let on_top = dpi.filter(|d| d["on"] == "top").map(|d| [d.n("at"), d.n("across"), d.n("width"), d.n("length")]);
    let dpi_top = |x: f32, y: f32| on_top.map_or(99.0, |[a, across, w, l]| box2(x - across, at(y) - a, w / 2.0, l / 2.0, w.min(l) / 2.0 - 0.5));
    let ids: Vec<(&str, [f32; 5])> = ["side_front", "side_back"].into_iter().filter_map(|id| s.some(id).map(|t| (id, ["at", "height", "length", "width", "tilt"].map(|k| t.n(k))))).collect();
    let pairs = ids.len() == 2;
    let thumb = |i: usize, y: f32, z: f32| {
        let (id, [s, z0, length, width, tilt]) = ids[i];
        let (w, h, (n, c)) = (length / 2.0, width / 2.0, (-tilt).to_radians().sin_cos());
        // Two buttons meet with straight ends and round off outside.
        let front = if !pairs { 0.0 } else if id == "side_front" { 1.0 } else { -1.0 };
        let (a, b) = (at(y) - s, z - z0);
        let (p, q) = (a * c - b * n, a * n + b * c);
        smax(box2(p, q, w, h, w.min(h) - 0.05), front * p - w + 0.35, 0.8)
    };
    let light = s.some("light").map(|l| [l.n("at"), l.n("width") / 2.0, l.n("length") / 2.0]);
    let lamp_at = |x: f32, y: f32| light.map_or(99.0, |[_, w, l]| box2(x, y, w, l, w.min(l) - 0.05));
    const FLOOR: f32 = 2.6;
    let body = |x: f32, y: f32, z: f32| {
        let skin = base.at(x, y, z);
        if !(-9.0..=2.0).contains(&skin) { return skin; }
        let mut d = smax(skin, FLOOR - z, 0.3);
        let in_slot = slot(x, y);
        if in_slot < 2.0 && z > 12.0 { d = smax(d, -in_slot, 0.5); }
        if skin > -3.0 {
            // The buttons lie in a shallow bed; the strip between them belongs to the body.
            let bed = (keys(x, y, z) - 0.24).max(0.24 - spine(x, y));
            d = smax(d, -bed.max(-skin - 1.5), 0.35);
            if x < 0.0 && !ids.is_empty() { let near = (0..ids.len()).map(|i| thumb(i, y, z)).fold(f32::MAX, f32::min); d = smax(d, -(near - 0.35).max(-skin - 1.6), 0.45); }
        }
        if let Some([a, w, _]) = light && z > 5.0 && x.abs() < w + 1.0 { d = smax(d, -lamp_at(x, at(y) - a).max(-skin - 0.35), 0.15); }
        d
    };
    let button = |sign: f32| move |x: f32, y: f32, z: f32| {
        let skin = base.at(x, y, z);
        if !(-4.0..=2.0).contains(&skin) { return skin.max(-skin - 3.0); }
        let mut region = keys(x, y, z).max(0.2 - sign * x).max(0.3 - spine(x, y)).max(-slot(x, y));
        if on_top.is_some() { region = region.max(0.35 - dpi_top(x, y)); }
        smax(skin, region, 0.45).max(-skin - 1.3)
    };
    let button = &button;
    let up = tall + lean.abs() / 2.0;
    let shell = |sign: f32| mesh(|x, y, z| button(sign)(x, y, z), [if sign < 0.0 { -left_end } else { -0.5 }, half - blong - 14.3, 8.0, if sign < 0.0 { 0.5 } else { right_end }, half + 2.0, up + 2.8], 0.5);
    let under = |x: f32, y: f32, z: f32| smax(base.at(x, y, z) + 0.35, z - FLOOR + 0.2, 0.3);
    let ((whole, below), (left, right)) = rayon::join(
        || rayon::join(|| mesh(body, [-left_end, -half - 2.0, FLOOR - 1.0, right_end, half + 2.0, up + 3.8], 0.55), || mesh(under, [-left_end, -half - 2.0, -1.0, right_end, half + 2.0, FLOOR + 0.5], 0.7)),
        || rayon::join(|| shell(-1.0), || shell(1.0)),
    );

    let mut m = Make::new();
    let shell = m.mat(matter(&paint["body"], 0.52));
    let dark = m.mat(matter(&paint["base"], 0.6));
    let black = m.mat(mat("#090909", 0.7, 0.0));
    let flat = m.group(ROOT, [0.0; 3]); // turned so that z points up
    m.nodes[flat].rot = Quat::from_rotation_x(-FRAC_PI_2);
    m.add(flat, whole, shell, [0.0; 3]);
    m.add(flat, below, dark, [0.0; 3]);
    const TOP: [f32; 3] = [0.0, 1.0, 0.0];
    const SIDE: [f32; 3] = [-1.0, 0.5, 0.0];
    let mut press = vec![];
    // They bend at the back, like the real plate.
    for (id, g) in [("left", left), ("right", right)] { let n = m.group(flat, [0.0, half - 50.0, 34.0]); m.add(n, g, shell, [0.0, 50.0 - half, -34.0]); m.part(id, None, TOP, vec![n]); press.push(n); }
    let shine = m.mat(matter(&paint["side"], 0.4));
    let mut thumbs = vec![];
    for (i, (id, [s, z, length, width, tilt])) in ids.iter().enumerate() {
        let solid = |x: f32, y: f32, z: f32| { let skin = base.at(x, y, z); smax(skin - 1.35, thumb(i, y, z), 1.3).max(-skin - 1.4) };
        let (l, h) = (length / 2.0 + 3.4, width / 2.0 + length / 2.0 * tilt.to_radians().sin().abs() + 3.0);
        let n = m.group(flat, [0.0; 3]);
        m.add(n, mesh(solid, [-left_end - 2.0, half - s - l, z - h, -left_end / 2.0, half - s + l, z + h], 0.42), shine, [0.0; 3]);
        m.part(*id, None, SIDE, vec![n]);
        thumbs.push((format!("p{id}"), n));
    }

    // The wheel: rubber teeth between two bright rims. Front, middle and back pick up, click and down.
    let spin = m.group(flat, [0.0, half - ws, wz]);
    let rubber = m.mat(matter(&paint["wheel"], 0.75));
    let rim = m.mat(matter(&paint["rim"], 0.28));
    let (r, hw) = (wr, whalf);
    let tread = [[-hw + 0.9, r - 1.6, 0.0], [-hw + 0.9, r - 0.4, 1.0], [-hw + 1.4, r, 1.0], [hw - 1.4, r, 1.0], [hw - 0.9, r - 0.4, 1.0], [hw - 0.9, r - 1.6, 0.0]];
    for (id, a, b) in [("wheel_up", 0.36, PI), ("wheel", -0.36, 0.36), ("wheel_down", -PI, -0.36)] { let n = m.add(spin, ring(a, b, &tread, 44.0), rubber, [0.0; 3]); m.part(id, None, TOP, vec![n]); }
    for s in [-1.0, 1.0] {
        let mut edge = [[s * (hw - 0.9), r - 2.4, 0.0], [s * (hw - 0.75), r - 0.5, 0.0], [s * (hw - 0.4), r - 0.25, 0.0], [s * hw, r - 0.7, 0.0], [s * hw, r - 2.2, 0.0], [s * (hw - 0.5), r - 2.9, 0.0], [s * (hw - 0.6), 2.0, 0.0]];
        if s < 0.0 { edge.reverse(); }
        m.add(spin, ring(-PI, PI, &edge, 0.0), rim, [0.0; 3]);
    }

    // Light and DPI button.
    let lamp = m.own(mat("#3c3c3c", 0.4, 0.0));
    if let Some([s, w, l]) = light {
        let n = m.add(flat, mesh(|x, y, z| smax(lamp_at(x, y), z.abs() - 0.5, 0.2), [-w - 1.35, -l - 1.05, -1.0, w + 1.35, l + 1.05, 1.0], 0.2), lamp, [0.0, half - s, high(s) + 0.05]);
        m.nodes[n].rot = Quat::from_rotation_x(((high(s + 1.0) - high(s - 1.0)) / -2.0).atan());
    }
    if let Some([a, across, w, l]) = on_top {
        let solid = |x: f32, y: f32, z: f32| { let skin = base.at(x, y, z); smax(skin - 0.7, dpi_top(x, y), 0.8).max(-skin - 2.0) };
        let n = m.add(flat, mesh(solid, [across - w / 2.0 - 2.0, half - a - l / 2.0 - 2.0, 8.0, across + w / 2.0 + 2.0, half - a + l / 2.0 + 2.0, tall + 3.8], 0.35), dark, [0.0; 3]);
        m.part("top", None, TOP, vec![n]);
    }

    // Underneath: gliding feet, sensor, DPI button, power switch, receiver bay.
    let slab = |m: &mut Make, region: &(dyn Fn(f32, f32) -> f32 + Sync), b: [f32; 4], height: f32, mat: u16, cell: f32| { m.add(flat, mesh(|x, y, z| smax(region(x, y), z.abs() - height, 0.3), [b[0], b[1], -height - 0.5, b[2], b[3], height + 0.5], cell), mat, [0.0; 3]); };
    let feet = m.mat(matter(&paint["feet"], 0.35));
    let u = &s["underside"];
    let (front_foot, back_foot, eye) = (u.n("front_foot"), u.n("back_foot"), half - u.n("sensor"));
    slab(&mut m, &|x, y| smax(6.5 - base.edge(x, y), at(y) - front_foot + 3.0 * (x / 24.0).powi(2), 3.0), [-left_end, half - front_foot - 3.0, right_end, half], 0.55, feet, 0.7);
    slab(&mut m, &|x, y| smax(smax((base.edge(x, y) - 11.0).abs() - 4.2, back_foot - at(y), 3.0), -half - y, 1.0), [-left_end, -half, right_end, half - back_foot + 2.0], 0.55, feet, 0.7);
    slab(&mut m, &|x, y| box2(x, y - eye, 5.6, 8.0, 5.4).abs() - 1.1, [-9.0, eye - 11.0, 9.0, eye + 11.0], 0.55, feet, 0.45);
    slab(&mut m, &|x, y| box2(x, y - eye, 4.6, 7.0, 4.5), [-6.0, eye - 9.0, 6.0, eye + 9.0], 0.12, black, 0.6);
    if u.some("receiver").is_some() { let bay = half - u.n("receiver"); slab(&mut m, &|x, y| box2(x, y - bay, 9.5, 7.5, 1.5).abs() - 0.18, [-11.0, bay - 9.0, 11.0, bay + 9.0], 0.1, black, 0.35); }
    let knob = |m: &mut Make, x: f32, eye: f32, w: f32, d: f32, h: f32, color: Material| {
        slab(m, &|a, b| box2(a - x, b - eye, w + 0.9, d + 0.9, w + 0.8), [x - w - 2.0, eye - d - 2.0, x + w + 2.0, eye + d + 2.0], 0.14, black, 0.45);
        let color = m.mat(color);
        m.add(flat, mesh(|a, b, c| smax(box2(a, b, w, d, w - 0.1), c.abs() - h, 0.5), [-w - 1.0, -d - 1.0, -h - 1.0, w + 1.0, d + 1.0, h + 1.0], 0.35), color, [x, eye, 0.0])
    };
    if u.yes("switch") { knob(&mut m, -15.5, eye, 1.9, 2.4, 0.8, mat("#5b6068", 0.5, 0.0)); }
    if let Some(d) = dpi.filter(|d| d["on"] == "underside") {
        let n = knob(&mut m, d.n("across"), half - d.n("at"), d.n("width") / 2.0, d.n("length") / 2.0, 0.9, mat("#3b3e44", 0.45, 0.0));
        m.part("top", None, [0.0, -1.0, 0.0], vec![n]);
    }
    let solid = |x: f32, y: f32, z: f32| base.at(x, y, z);
    details(&mut m, s.all("details"), &[
        Side { name: "top", solid: &solid, from: |a, b| vec3(a, b, 100.0), into: Vec3::NEG_Z, up: Vec3::Y },
        Side { name: "underside", solid: &solid, from: |a, b| vec3(a, -b, -30.0), into: Vec3::Z, up: Vec3::NEG_Y }, // the back end is up
        Side { name: "left", solid: &solid, from: |a, b| vec3(-80.0, -a, b), into: Vec3::X, up: Vec3::Z },
        Side { name: "right", solid: &solid, from: |a, b| vec3(80.0, a, b), into: Vec3::NEG_X, up: Vec3::Z },
    ], paint, flat);
    m.stand([f32::INFINITY, 2.24]);

    let mut made = Made::new(m, [-0.72, 0.95]);
    made.rest = ["left", "right", "side_front", "side_back"].map(|n| format!("p{n}")).into();
    made.show = Box::new(move |m, s| {
        let own = hex("#3c3c3c").unwrap();
        let c = s.light.as_deref().map(|c| hex(c).unwrap_or(own));
        m.color(lamp, c.unwrap_or(own));
        m.model.mats[lamp as usize].glow = c.map_or(Vec3::ZERO, |c| c * 1.4);
    });
    made.pose = Box::new(move |m, v| {
        for (n, id) in press.iter().zip(["pleft", "pright"]) { m.node(*n).rot = Quat::from_rotation_x(-0.018 * v.at(id)); }
        for (id, n) in &thumbs { m.node(*n).pos.x = 0.8 * v.at(id); }
    });
    made
}

/// A line [x, radius, how much of the teeth it gets] turned around x, from one angle to another.
fn ring(from: f32, to: f32, line: &[[f32; 3]], teeth: f32) -> Geo {
    let steps = ((to - from) * 56.0).round().max(8.0) as u32;
    let n = line.len() as u32;
    let (mut pos, mut idx) = (vec![], vec![]);
    for i in 0..=steps {
        let a = from + (to - from) * i as f32 / steps as f32;
        let dent = if teeth > 0.0 { 0.42 * (a * teeth).cos().max(0.0).powi(2) } else { 0.0 };
        for (j, [x, r, soft]) in line.iter().enumerate() {
            let q = r - dent * soft;
            pos.push(vec3(*x, a.sin() * q, a.cos() * q));
            if i > 0 && j > 0 { let o = i * n + j as u32; idx.extend([o, o - 1, o - n - 1, o, o - n - 1, o - n]); }
        }
    }
    sheet(pos, vec![], idx)
}
