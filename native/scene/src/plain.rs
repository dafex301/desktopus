//! The plain model of every kind of device, for those nobody has modelled yet. After the owner's design.
//! One unit is about half the width of the thing. x right, y up, z to you, the floor is y = 0.
use crate::geo::*;
use crate::ink;
use crate::legend::{Key, board, usual};
use crate::make::*;
use glam::{Quat, Vec2, Vec3, vec2, vec3};

use soft::{Kind, Material, hex};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub fn skin(color: &str) -> Material { varnish(mat(color, 0.42, 0.0), 0.25, 0.4) }
pub fn dark() -> Material { mat("#24272C", 0.55, 0.0) }
const ACCENT: &str = "#FF7A4D";
pub const ON: &str = "#8FF0C4";
pub const OFF: &str = "#4A4F56";
pub fn tone(c: &str) -> Vec3 { hex(c).unwrap_or(Vec3::ONE) }

pub fn rrect(w: f32, d: f32, r: f32) -> Vec<Vec2> {
    let (x, y) = (w / 2.0, d / 2.0);
    let r = r.min(x).min(y).max(0.002);
    let mut p = Pen::default();
    for (a, b, turn) in [(x - r, r - y, -FRAC_PI_2), (x - r, y - r, 0.0), (r - x, y - r, FRAC_PI_2), (r - x, r - y, PI)] { p.arc(a, b, r, turn, turn + FRAC_PI_2, 12); }
    p.closed()
}
fn pulled(outer: Vec<Vec2>, h: f32, b: f32, steps: usize) -> Vec<Vec3> {
    let g = extrude(&Line { outer, holes: vec![] }, (h - 2.0 * b).max(0.001), Some(Bevel { thick: b, size: b, offset: 0.0, steps }));
    g.into_iter().map(|p| vec3(p.x, p.z + b, -p.y)).collect()
}
pub fn crease(p: Vec<Vec3>) -> Geo { creased(p, 0.7, 1e4) }
/// A flat box with round corners `r` and round edges `b`.
pub fn slab(w: f32, d: f32, h: f32, r: f32, b: f32) -> Geo { crease(pulled(rrect(w - 2.0 * b, d - 2.0 * b, r - b), h, b, 5)) }
/// A disc with round edges.
pub fn disc(r: f32, h: f32, b: f32, sides: usize) -> Geo {
    let mut p = vec![vec2(0.0001, 0.0), vec2(r - b, 0.0)];
    for i in 1..=8 { let (s, c) = (i as f32 / 16.0 * PI).sin_cos(); p.push(vec2(r - b + s * b, b - c * b)); }
    for i in 0..=8 { let (s, c) = (i as f32 / 16.0 * PI).sin_cos(); p.push(vec2(r - b + c * b, h - b + s * b)); }
    p.push(vec2(0.0001, h));
    lathe(&p, sides)
}
/// A lit picture, looking at you: `words`, or a view when there are none.
pub fn screen(m: &mut Make, w: f32, h: f32, r: f32, words: Option<&str>) -> (Geo, u16) {
    let g = creased(pulled(rrect(w, h, r), 0.001, 0.0, 1), 0.7, 1e4).rx(FRAC_PI_2).uvs(|p| [p.x / w + 0.5, p.y / h + 0.5]);
    let map = Some(m.print(words.map_or_else(ink::scenery, |t| ink::greeting(t, w / h))));
    (g, m.own(Material { map, ..lamp() }))
}
pub fn lit(m: &mut Make, on: bool, level: Option<f32>, glass: u16) { m.color(glass, Vec3::splat(if on { 0.18 + level.unwrap_or(70.0) * 0.0082 } else { 0.012 })); }

/// What a builder may want to know about the device.
pub struct About<'a> { pub body: &'a str, pub keys: Vec<Key>, pub labels: &'a str, pub symmetric: Option<bool>, pub buttons: usize, pub words: Option<&'a str> }

pub fn build(kind: &str, a: &About) -> Made {
    match kind {
        "keyboard" => keyboard(a), "mouse" => mouse(a), "controller" => controller(a), "headset" => headset(a), "mic" => mic(a), "webcam" => webcam(a), "speaker" => speaker(a),
        "pad" => pad(a), "tablet" => tablet(a), "monitor" => monitor(a),
        // The front is full of sockets and knobs, so it is made like the real ones.
        "interface" => { let mut made = crate::desk::build(&crate::files::BODIES["interface"], &crate::files::BODIES["interface"]["finishes"]["Black"], None, Some(a.body)); made.fit = Some(([1.6, 0.95], [0.0, 0.38, 0.0])); made }
        "laptop" => { let b = &crate::files::BODIES["laptop"]; crate::desk::build(b, &b["finishes"]["Silver"], None, Some(a.body)) }
        _ => other(a),
    }
}

fn cap(w: f32, d: f32) -> Geo {
    const H: f32 = 0.52;
    crease(pulled(rrect(w - 0.24, d - 0.24, 0.08), H, 0.08, 4).into_iter().map(|p| { let f = p.y / H; vec3(p.x * (1.0 - 0.17 / w * f), p.y, p.z * (1.0 - 0.17 / d * f) - 0.02 * f) }).collect())
}
fn keyboard(a: &About) -> Made {
    let own = !a.keys.is_empty();
    let keys = if own { a.keys.clone() } else { board() };
    let (w, d) = keys.iter().fold((0f32, 0f32), |(w, d), k| (w.max(k.x + k.w), d.max(k.y + k.h)));
    let mut m = Make::new();
    let k = m.group(ROOT, [0.0, 0.1, 0.0]);
    m.nodes[k].scale = Vec3::splat((3.95 / (w + 0.8)).min(0.25));
    m.nodes[k].rot = Quat::from_rotation_x(0.075);
    let body = m.own(skin(a.body));
    let c = tone(a.body);
    let l = c.x * 0.3 + c.y * 0.6 + c.z * 0.1;
    let (key, pop) = (m.mat(mat("#F8F8F5", 0.5, 0.0)), m.mat(mat(ACCENT, 0.5, 0.0)));
    let other = m.own(mat(if l > 0.6 { "#C9CDD3" } else if l < 0.08 { "#6A7079" } else { a.body }, 0.5, 0.0));
    m.add(k, slab(w + 0.8, d + 0.8, 1.15, 0.55, 0.2), body, [0.0; 3]);
    let deck = || plane(w + 0.1, d + 0.1, 1, 1).rx(-FRAC_PI_2);
    let light = m.own(lamp());
    let single = m.flat(k, deck(), light, [0.0, 1.16, 0.0]);
    let stripes = ["#FF5D5D", "#FFC14D", "#7BE07B", "#4DD2FF", "#7D7BFF", "#FF6FD0"].map(ink::bytes);
    let stops: Vec<_> = stripes.iter().enumerate().map(|(i, c)| (i as f32 / 5.0, [c[0].into(), c[1].into(), c[2].into(), 255.0])).collect();
    let map = m.print(soft::Print::new(256, 4, (0..1024).map(|i| ink::blend(&stops, ((i % 256) as f32 + 0.5) / 256.0).map(|v| (v + 0.5) as u8)).collect()));
    let bow = m.own(Material { map: Some(map), ..lamp() });
    let rainbow = m.flat(k, deck(), bow, [0.0, 1.165, 0.0]);
    let black = m.mat(dark());
    for x in [-1.0, 1.0] { m.add(k, disc(0.35, 0.5, 0.08, 64), black, [x * (w / 2.0 - 0.5), -0.42, -d / 2.0 + 0.2]); }
    m.add(k, slab(1.0, 0.12, 0.34, 0.06, 0.03), black, [-w * 0.3, 0.4, -d / 2.0 - 0.38]);

    let names = usual(&keys);
    let last = keys.iter().map(|q| q.y).fold(0.0, f32::max);
    const DOT: f32 = 136.0; // pixels for one key
    let mut shapes: HashMap<[u32; 2], (usize, usize)> = HashMap::new();
    for q in &keys {
        let id = q.id();
        let name = names.get(&id).map_or("", |n| n);
        let kind = if name == "Esc" || name == "Enter" { pop } else if name == "↑" || (q.w < 4.0 && (q.w > 1.1 || q.y == last)) { other } else { key };
        let (a, b) = (q.w / 2.0 - 0.13, q.h / 2.0 - 0.13);
        let (shape, print) = *shapes.entry([q.w, q.h].map(f32::to_bits)).or_insert_with(|| (m.geo(cap(q.w, q.h)), m.geo(plane(a * 2.0, b * 2.0, 1, 1).rx(-FRAC_PI_2))));
        let n = m.again(k, shape, kind, [q.x + q.w / 2.0 - w / 2.0, 1.0, q.y + q.h / 2.0 - d / 2.0]);
        let p = m.part(id, None, [0.0, 1.0, 0.0], vec![n]);
        m.lifts(p, 0.22);
        m.legend(p, n, print, [0.0, 0.527, 0.0], Kind::Ink, "#3A4048", [a * 2.0 * DOT, b * 2.0 * DOT]);
    }
    let mut made = Made::new(m, [-0.5, 0.82]);
    if !own { made.fit = Some(([2.0, 1.12], [0.0, 0.15, 0.0])); }
    made.usual = names;
    made.letter = Some(|name, w, h| {
        let mut p = tiny_skia::PathBuilder::new();
        let mut size = if name.chars().count() > 1 { 27.0 } else { 40.0 };
        while ink::width(name, ink::Weight::Semi, size) > w - 6.0 && size > 14.0 { size -= 2.0; }
        ink::write(&mut p, name, ink::Weight::Semi, size, w / 2.0, h * 0.47 + size * ink::MIDDLE, 0.5, w - 4.0);
        ink::ink(w.ceil() as usize, h.ceil() as usize, p)
    });
    made.show = Box::new(move |m, s| {
        let (hue, level) = (s.light.as_deref().unwrap_or("#FFE2A8"), s.level.unwrap_or(70.0) / 100.0);
        if m.nodes[rainbow].shown != (hue == "rainbow") { m.node(rainbow).shown = hue == "rainbow"; m.node(single).shown = hue != "rainbow"; }
        m.color(bow, Vec3::splat(0.1 + 0.9 * level));
        let off = tone("#1B1E22");
        m.color(light, off.lerp(hex(hue).unwrap_or(off), level));
    });
    made
}

fn mouse(a: &About) -> Made {
    let mut m = Make::new();
    let body = m.own(skin(a.body));
    let [black, seam, gold] = [dark(), mat("#24272C", 0.8, 0.0), mat("#FFC44D", 0.4, 0.0)].map(|x| m.mat(x));
    const L: f32 = 1.12;
    const EX: f32 = 0.84;
    const EY: f32 = 0.74;
    const EZ: f32 = 0.88;
    fn wide(z: f32) -> f32 { 0.62 * (1.0 - 0.1 * (-((z + 0.02) / 0.4).powi(2)).exp() + 0.05 * z) }
    fn high(z: f32) -> f32 { 0.6 * (0.88 + 0.17 * ((z + 0.15) * 1.5).sin()) }
    let mut shape = sphere(1.0, 128, 96);
    for p in &mut shape.pos {
        let q = p.z.abs().powf(EZ).copysign(p.z);
        *p = vec3(p.x.abs().powf(EX).copysign(p.x) * wide(q), 0.09 + if p.y >= 0.0 { p.y.max(0.0).powf(EY) * high(q) } else { p.y * 0.09 }, q * L);
    }
    soften(&mut shape);
    // The first and the last column of points are at the same place, so they get the same shading.
    for i in 0..=96 { let (a, b) = (i * 129, i * 129 + 128); let v = (shape.nrm[a] + shape.nrm[b]).normalize_or_zero(); (shape.nrm[a], shape.nrm[b]) = (v, v); }
    let back = |x: f32| 0.16 * (x / 0.93 / wide(0.0)).powi(2);
    let [front, palm] = shape.cut(|x, z| z - back(x));
    let [left, right] = front.cut(|x, _| x);
    m.add(ROOT, palm, body, [0.0; 3]);
    let (left, right) = (m.add(ROOT, left, body, [0.0; 3]), m.add(ROOT, right, body, [0.0; 3]));
    let top = |x: f32, z: f32| { let q = z / L; let (a, b) = ((x.abs() / wide(q)).min(1.0).powf(1.0 / EX), q.abs().powf(1.0 / EZ)); 0.09 + (1.0 - a * a - b * b).max(0.0).sqrt().powf(EY) * high(q) };
    let side = |y: f32, z: f32| { let q = z / L; let (a, b) = (((y - 0.09) / high(q)).min(1.0).powf(1.0 / EY), q.abs().powf(1.0 / EZ)); (1.0 - a * a - b * b).max(0.0).sqrt().powf(EX) * wide(q) };
    let line: Vec<Vec3> = (0..41).map(|i| { let z = -1.09 + i as f32 / 40.0 * 1.09; vec3(0.0, top(0.0, z), z) }).collect();
    m.add(ROOT, tube(&line, 120, 0.009), seam, [0.0; 3]);
    let line: Vec<Vec3> = (0..51).map(|i| { let x = (i as f32 / 25.0 - 1.0) * 0.93 * wide(0.0); vec3(x, top(x, back(x)), back(x)) }).collect();
    m.add(ROOT, tube(&line, 140, 0.009), seam, [0.0; 3]);
    // A flat oval that follows the back of the mouse.
    let patch = |m: &mut Make, w: f32, l: f32, at: f32, up: f32, mat: u16| {
        let mut g = plane(2.0, 2.0, 16, 48).rx(-FRAC_PI_2);
        for p in &mut g.pos { let v = p.z * l; let e = (v.abs() - (l - w)).max(0.0); let (x, z) = (p.x * (w * w - e * e).max(0.0).sqrt(), at + v); *p = vec3(x, top(x, z) + up, z); }
        soften(&mut g);
        m.flat(ROOT, g, mat, [0.0; 3])
    };
    const AT: f32 = -0.6;
    let axle = top(0.0, AT);
    patch(&mut m, 0.105, 0.25, AT, 0.006, seam);
    let wheel = m.group(ROOT, [0.0, axle - 0.115, AT]);
    m.add(wheel, disc(0.17, 0.12, 0.03, 48).shift(0.0, -0.06, 0.0).rz(FRAC_PI_2), black, [0.0; 3]);
    let rib = m.geo(cube(0.09, 0.012, 0.016));
    for i in 0..28 { let a = i as f32 / 28.0 * TAU; let n = m.again(wheel, rib, seam, [0.0, a.cos() * 0.17, a.sin() * 0.17]); m.nodes[n].rot = Quat::from_rotation_x(a); }
    for x in [-0.045, 0.045] { m.add(wheel, torus(0.171, 0.008, 8, 48, TAU).ry(FRAC_PI_2), gold, [x, 0.0, 0.0]); }
    let light = m.own(lamp());
    let led = patch(&mut m, 0.028, 0.085, -0.18, 0.012, light);
    let [forth, rear] = [-0.16, 0.2].map(|z| { let n = m.add(ROOT, sphere(1.0, 32, 24), black, [-side(0.42, z) + 0.012, 0.42, z]); m.nodes[n].scale = vec3(0.035, 0.05, 0.155); m.nodes[n].rot = Quat::from_rotation_z(-0.35); n });
    m.add(ROOT, slab(0.2, 0.03, 0.08, 0.02, 0.008), black, [0.0, 0.13, -1.1]);
    // The underside: gliding feet and the sensor.
    let feet = m.mat(mat("#E4E5E2", 0.5, 0.0));
    for z in [-0.78, 0.8] { m.add(ROOT, slab(0.5, 0.16, 0.02, 0.08, 0.008), feet, [0.0, -0.005, z]); }
    m.add(ROOT, disc(0.1, 0.02, 0.008, 40), black, [0.0, -0.004, 0.0]);
    for (id, x, z, node) in [("left", -0.26, -0.62, Some(left)), ("right", 0.26, -0.62, Some(right)), ("top", 0.0, -0.18, Some(led)), ("palm", 0.0, 0.55, None)] { m.part(id, Some([x, top(x, z) + 0.02, z]), [x, 1.0, 0.0], node.into_iter().collect()); }
    m.part("wheel", Some([0.0, axle + 0.09, AT]), [0.0, 1.0, -0.2], vec![wheel]);
    for (id, z, node) in [("side_front", -0.16, forth), ("side_back", 0.2, rear)] { m.part(id, Some([-side(0.42, z) - 0.03, 0.42, z]), [-1.0, 0.5, 0.0], vec![node]); }
    let mut made = Made::new(m, [-0.72, 0.95]);
    made.fit = Some(([1.18, 0.98], [0.0, 0.28, 0.0]));
    made.show = Box::new(move |m, s| if let Some(c) = hex(s.light.as_deref().unwrap_or("#FFE2A8")) { m.color(light, c); });
    made.rest = ["left", "right", "wheel", "side_front", "side_back"].map(|n| format!("p{n}")).into();
    let edge = [side(0.42, -0.16), side(0.42, 0.2)];
    made.pose = Box::new(move |m, v| {
        m.node(left).pos.y = -0.018 * v.at("pleft");
        m.node(right).pos.y = -0.018 * v.at("pright");
        m.node(wheel).pos.y = axle - 0.115 - 0.02 * v.at("pwheel");
        m.node(forth).pos.x = -edge[0] + 0.012 + 0.015 * v.at("pside_front");
        m.node(rear).pos.x = -edge[1] + 0.012 + 0.015 * v.at("pside_back");
    });
    made
}

fn controller(a: &About) -> Made {
    let mut m = Make::new();
    let k = m.group(ROOT, [0.0, 0.36, 0.0]);
    m.nodes[k].rot = Quat::from_rotation_x(0.3);
    let body = m.own(skin(a.body));
    let [black, rubber, white] = [dark(), mat("#34383E", 0.85, 0.0), mat("#F6F6F3", 0.4, 0.0)].map(|x| m.mat(x));
    // The outline is a drawing of 220 by 148 points.
    let at = |x: f32, y: f32| [(x - 110.0) / 62.0, (y - 74.0) / 62.0];
    let to = |x: f32, y: f32| { let p = at(x, y); vec2(p[0], -p[1]) };
    let mut line = Pen(vec![to(58.0, 14.0)]);
    for (i, [a, b, c, d, e, f]) in [[74., 8., 88., 16., 110., 16.], [132., 16., 146., 8., 162., 14.], [188., 22., 206., 78., 208., 116.], [209., 140., 190., 146., 176., 130.], [164., 116., 156., 104., 140., 104.], [64., 104., 56., 116., 44., 130.], [30., 146., 11., 140., 12., 116.], [14., 78., 32., 22., 58., 14.]].into_iter().enumerate() {
        if i == 5 { let p = to(80.0, 104.0); line.to(p.x, p.y); }
        line.cubic(to(a, b), to(c, d), to(e, f), 40);
    }
    m.add(k, crease(extrude(&Line { outer: line.closed(), holes: vec![] }, 0.12, Some(Bevel { thick: 0.2, size: 0.1, offset: 0.0, steps: 10 }))).rx(-FRAC_PI_2).shift(0.0, 0.2, 0.0), body, [0.0; 3]);
    const TOP: f32 = 0.52;
    let turn = Quat::from_rotation_x(0.3);
    let lying = |x: f32, y: f32, z: f32| Some((turn * vec3(x, y, z) + vec3(0.0, 0.36, 0.0)).to_array());
    let on = |m: &mut Make, id: usize, x: f32, z: f32, node: usize| { m.part(id.to_string(), lying(x, TOP + 0.1, z), [0.0, 1.0, 0.3], vec![node]); };
    let mut shoulders = vec![];
    for (s, d) in [-1.0f32, 1.0].into_iter().enumerate() {
        let grip = m.add(k, sphere(1.0, 48, 32), body, [d * 1.3, 0.17, 0.55]);
        m.nodes[grip].scale = vec3(0.3, 0.27, 0.62);
        m.nodes[grip].rot = Quat::from_rotation_y(d * 0.22);
        let bumper = m.add(k, slab(0.66, 0.3, 0.2, 0.12, 0.06), black, [d * 0.82, 0.28, -0.98]);
        let pull = m.group(k, [d * 0.86, 0.13, -0.9]); // the axle of the trigger
        m.add(pull, slab(0.46, 0.34, 0.26, 0.14, 0.09), black, [0.0, -0.13, -0.1]);
        let lean = Quat::from_rotation_y(-d * 0.14);
        (m.nodes[bumper].rot, m.nodes[pull].rot) = (lean, lean);
        m.part((4 + s).to_string(), lying(d * 0.82, 0.5, -1.05), [0.0, 0.7, -0.7], vec![bumper]);
        m.part((6 + s).to_string(), lying(d * 0.86, 0.12, -1.18), [0.0, 0.1, -1.0], vec![pull]);
        shoulders.push((bumper, pull, lean));
        if a.buttons > 18 {
            let paddle = m.add(k, slab(0.2, 0.5, 0.12, 0.1, 0.05), black, [d * 0.72, 0.14, 0.12]);
            m.nodes[paddle].rot = Quat::from_rotation_y(-d * 0.35);
            m.part((19 - s).to_string(), None, [0.0, -1.0, 0.0], vec![paddle]);
        }
        if a.buttons > 20 {
            let extra = m.add(k, slab(0.2, 0.24, 0.2, 0.08, 0.05), black, [d * 0.36, 0.26, -0.93]);
            m.part((20 + s).to_string(), None, [0.0, 0.7, -0.7], vec![extra]);
        }
    }
    let symmetric = a.symmetric.unwrap_or(a.labels == "playstation");
    let sticks = [if symmetric { at(84.0, 82.0) } else { at(62.0, 46.0) }, at(136.0, if symmetric { 82.0 } else { 78.0 })];
    let sticks: Vec<usize> = sticks.into_iter().enumerate().map(|(i, [x, z])| {
        m.add(k, torus(0.27, 0.03, 16, 64, TAU).rx(FRAC_PI_2), black, [x, TOP, z]);
        m.add(k, disc(0.25, 0.03, 0.01, 64), rubber, [x, TOP - 0.01, z]);
        let stick = m.group(k, [x, TOP, z]);
        m.add(stick, cylinder(0.09, 0.13, 0.2, 32), rubber, [0.0, 0.1, 0.0]);
        let line = [[0.0001, -0.02], [0.1, -0.02], [0.19, 0.0], [0.2, 0.03], [0.195, 0.06], [0.175, 0.075], [0.15, 0.06], [0.1, 0.035], [0.0001, 0.03]].map(Vec2::from);
        m.add(stick, lathe(&line, 48), black, [0.0, 0.2, 0.0]);
        on(&mut m, 8 + i, x, z, stick);
        stick
    }).collect();
    // The cross, one arm for each direction.
    let [cx, cz] = if symmetric { at(62.0, 46.0) } else { at(85.0, 80.0) };
    let cross = m.group(k, [cx, TOP, cz]);
    let (a1, b1) = (0.075, 0.21);
    let plus = [[-a1, b1], [-a1, a1], [-b1, a1], [-b1, -a1], [-a1, -a1], [-a1, -b1], [a1, -b1], [a1, -a1], [b1, -a1], [b1, a1], [a1, a1], [a1, b1]].map(Vec2::from).to_vec();
    let [up_right, down_left] = crease(pulled(plus, 0.1, 0.02, 3)).cut(|x, z| z - x);
    let ([up, right], [left, down]) = (up_right.cut(|x, z| x + z), down_left.cut(|x, z| x + z));
    for (i, (g, x, z)) in [(up, 0.0, -1.0), (down, 0.0, 1.0), (left, -1.0, 0.0), (right, 1.0, 0.0)].into_iter().enumerate() { let n = m.add(cross, g, black, [0.0; 3]); on(&mut m, 14 + i, cx + x * 0.15, cz + z * 0.15, n); }
    // Where A, B, X and Y are for each way to letter them: 0 top, 1 right, 2 bottom, 3 left.
    let places = if a.labels == "nintendo" { [1, 2, 0, 3] } else { [2, 1, 3, 0] };
    let face: Vec<usize> = places.into_iter().enumerate().map(|(i, place)| {
        let [x, z] = [at(160.0, 33.0), at(173.0, 46.0), at(160.0, 59.0), at(147.0, 46.0)][place];
        let color = m.mat(varnish(mat(["#F2B632", "#EC6A5A", "#49B48B", "#5B8DE8"][place], 0.25, 0.0), 1.0, 0.0));
        let n = m.add(k, disc(0.095, 0.1, 0.03, 40), color, [x, TOP - 0.01, z]);
        on(&mut m, i, x, z, n);
        n
    }).collect();
    let home = m.add(k, disc(0.09, 0.04, 0.015, 40), white, [0.0, TOP - 0.005, -0.58]);
    on(&mut m, 13, 0.0, -0.58, home);
    for (i, x) in [-0.22, 0.22].into_iter().enumerate() { let n = m.add(k, slab(0.13, 0.055, 0.04, 0.027, 0.01), black, [x, TOP - 0.005, -0.42]); on(&mut m, 10 + i, x, -0.42, n); }
    let light = m.own(lamp());
    let bar = m.flat(k, slab(0.3, 0.03, 0.02, 0.015, 0.006), light, [0.0, TOP - 0.004, -0.25]);
    on(&mut m, 12, 0.0, -0.25, bar);
    m.part("grip_left", lying(-1.32, 0.45, 0.6), [0.0, 1.0, 0.3], vec![]);
    m.part("grip_right", lying(1.32, 0.45, 0.6), [0.0, 1.0, 0.3], vec![]);
    let mut made = Made::new(m, [0.38, 0.8]);
    made.fit = Some(([1.95, 1.5], [0.0, 0.42, 0.05]));
    made.rest = made.make.parts.iter().map(|p| format!("p{}", p.id)).chain(["lx", "ly", "rx", "ry"].map(String::from)).collect();
    made.show = Box::new(move |m, s| m.color(light, tone(if s.on.unwrap_or(true) { ON } else { OFF })));
    made.pose = Box::new(move |m, v| {
        for (i, n) in sticks.iter().enumerate() {
            let (x, y) = if i == 1 { (v.at("rx"), v.at("ry")) } else { (v.at("lx"), v.at("ly")) };
            let n = m.node(*n);
            n.rot = Quat::from_rotation_x(y * 0.35) * Quat::from_rotation_z(-x * 0.35);
            n.pos.y = TOP - 0.03 * v.at(["p8", "p9"][i]);
        }
        for (i, n) in face.iter().enumerate() { m.node(*n).pos.y = TOP - 0.01 - 0.035 * v.at(["p0", "p1", "p2", "p3"][i]); }
        m.node(cross).rot = Quat::from_rotation_x((v.at("p15") - v.at("p14")) * 0.12) * Quat::from_rotation_z((v.at("p16") - v.at("p17")) * 0.12);
        for (i, (bumper, pull, lean)) in shoulders.iter().enumerate() {
            m.node(*bumper).pos.y = 0.28 - 0.03 * v.at(["p4", "p5"][i]);
            m.node(*pull).rot = Quat::from_rotation_x(-0.3 * v.at(["p6", "p7"][i])) * *lean;
        }
    });
    made
}

fn headset(a: &About) -> Made {
    let mut m = Make::new();
    let k = m.group(ROOT, [0.0, 0.88, 0.0]);
    let body = m.own(skin(a.body));
    let [black, pad, metal] = [dark(), mat("#2C3035", 0.95, 0.0), mat("#C9CDD2", 0.3, 0.9)].map(|x| m.mat(x));
    let light = m.own(lamp());
    let band = m.add(k, torus(1.02, 0.07, 24, 96, PI), body, [0.0, 0.1, 0.0]);
    m.nodes[band].scale = vec3(1.0, 1.12, 2.3);
    let inner = m.add(k, torus(0.93, 0.075, 24, 72, PI * 0.66), pad, [0.0, 0.1, 0.0]);
    m.nodes[inner].rot = Quat::from_rotation_z(PI * 0.17);
    m.nodes[inner].scale = vec3(1.0, 1.1, 2.0);
    for f in [0.17f32, 0.83] { let (s, c) = (PI * f).sin_cos(); let n = m.add(k, sphere(0.075, 24, 16), pad, [c * 0.93, 0.1 + s * 0.93 * 1.1, 0.0]); m.nodes[n].scale.z = 2.0; }
    let cups = [-1.0f32, 1.0].map(|d| {
        let c = m.group(k, [d, -0.3, 0.0]);
        m.nodes[c].rot = Quat::from_rotation_z(d * 0.07);
        m.add(c, slab(0.07, 0.2, 0.62, 0.03, 0.015), metal, [d * 0.06, 0.1, 0.0]);
        let e = m.group(c, [0.0; 3]);
        m.nodes[e].rot = Quat::from_rotation_z(-d * FRAC_PI_2);
        m.nodes[e].scale = vec3(1.16, 1.0, 1.0);
        m.add(e, disc(0.47, 0.32, 0.13, 72), body, [0.0, -0.08, 0.0]);
        m.add(e, disc(0.33, 0.035, 0.015, 64), black, [0.0, 0.225, 0.0]);
        m.add(e, torus(0.33, 0.016, 12, 64, TAU).rx(FRAC_PI_2), metal, [0.0, 0.25, 0.0]);
        m.add(e, disc(0.44, 0.09, 0.03, 64), black, [0.0, -0.15, 0.0]);
        m.add(e, torus(0.31, 0.135, 24, 64, TAU).rx(FRAC_PI_2), pad, [0.0, -0.2, 0.0]);
        if d > 0.0 { m.flat(e, disc(0.05, 0.02, 0.008, 24), light, [0.0, 0.25, 0.0]); }
        c
    });
    m.add(k, tube(&[vec3(-1.14, -0.5, 0.3), vec3(-1.13, -0.68, 0.55), vec3(-0.95, -0.76, 0.86), vec3(-0.6, -0.74, 1.02)], 60, 0.03), black, [0.0; 3]);
    let boom = m.add(k, capsule(0.075, 0.17, 10, 24), pad, [-0.52, -0.735, 1.05]);
    m.nodes[boom].rot = Quat::from_rotation_y(-0.3) * Quat::from_rotation_z(FRAC_PI_2);
    m.part("left", Some([-1.36, 0.6, 0.1]), [-1.0, 0.0, 0.4], vec![cups[0]]);
    m.part("right", Some([1.36, 0.6, 0.0]), [1.0, 0.0, 0.3], vec![cups[1]]);
    m.part("band", Some([0.45, 2.1, 0.0]), [0.2, 1.0, 0.3], vec![band]);
    m.part("boom", Some([-0.52, 0.16, 1.14]), [0.0, 0.2, 1.0], vec![boom]);
    let mut made = Made::new(m, [0.55, 1.28]);
    made.fit = Some(([1.5, 1.32], [0.0, 1.05, 0.05]));
    made.show = Box::new(move |m, s| m.color(light, tone(if s.on.unwrap_or(true) { ON } else { "#565C64" })));
    made
}

fn mic(a: &About) -> Made {
    let mut m = Make::new();
    let body = m.own(skin(a.body));
    let [black, metal, accent, white] = [dark(), mat("#D3D6DA", 0.28, 0.95), mat(ACCENT, 0.35, 0.0), mat("#ffffff", 0.5, 0.0)].map(|x| m.mat(x));
    let light = m.own(lamp());
    m.add(ROOT, disc(0.62, 0.11, 0.045, 80), body, [0.0; 3]);
    m.add(ROOT, cylinder(0.045, 0.045, 0.42, 24), metal, [0.0, 0.3, 0.0]);
    m.add(ROOT, torus(0.5, 0.036, 16, 64, PI).rz(PI), metal, [0.0, 1.0, 0.0]);
    for d in [-1.0f32, 1.0] { m.add(ROOT, disc(0.085, 0.13, 0.03, 32).rz(-d * FRAC_PI_2), black, [d * 0.36, 1.0, 0.0]); }
    let k = m.group(ROOT, [0.0, 1.0, 0.0]);
    m.nodes[k].rot = Quat::from_rotation_x(-0.12);
    let mut low = vec![vec2(0.0001, -0.42)];
    for i in 0..=10 { let (s, c) = (i as f32 / 20.0 * PI).sin_cos(); low.push(vec2(0.24 + s * 0.12, -0.3 - c * 0.12)); }
    low.extend([vec2(0.36, 0.2), vec2(0.0001, 0.2)]);
    let can = m.add(k, lathe(&low, 72), body, [0.0; 3]);
    m.add(k, disc(0.372, 0.06, 0.015, 72), accent, [0.0, 0.19, 0.0]);
    let mut up = vec![vec2(0.35, 0.25), vec2(0.35, 0.7)];
    for i in 1..=16 { let (s, c) = (i as f32 / 32.0 * PI).sin_cos(); up.push(vec2((c * 0.35).max(0.0001), 0.7 + s * 0.33)); }
    let map = Some(m.print(ink::dots("#C4C8CD", "#33383E", 10.0)));
    let net = m.mat(Material { map, again: true, ..mat("#ffffff", 0.35, 0.75) });
    let grille = m.add(k, lathe(&up, 72).tile(40.0, 16.0), net, [0.0; 3]);
    let knob = m.add(k, disc(0.1, 0.07, 0.02, 40).rx(FRAC_PI_2), black, [0.0, -0.1, 0.34]);
    m.add(knob, cube(0.014, 0.06, 0.01), white, [0.0, 0.05, 0.075]);
    let led = m.flat(k, disc(0.035, 0.02, 0.006, 24).rx(FRAC_PI_2), light, [0.0, 0.07, 0.352]);
    m.part("knob", Some([0.0, 0.83, 0.44]), [0.0, 0.2, 1.0], vec![knob]);
    m.part("led", Some([0.0, 1.12, 0.37]), [0.0, 0.2, 1.0], vec![led]);
    m.part("grille", Some([0.12, 1.72, 0.32]), [0.2, 0.3, 1.0], vec![grille]);
    m.part("body", Some([0.2, 0.72, 0.3]), [0.4, 0.0, 1.0], vec![can]);
    let mut made = Made::new(m, [-0.5, 1.2]);
    made.fit = Some(([0.95, 1.14], [0.0, 1.0, 0.0]));
    made.show = Box::new(move |m, s| { m.color(light, tone(if s.on.unwrap_or(true) { "#5BE0A0" } else { "#FF4B3E" })); m.node(knob).rot = Quat::from_rotation_z(2.3 - s.level.unwrap_or(50.0) * 0.046); });
    made
}

fn webcam(a: &About) -> Made {
    let mut m = Make::new();
    let body = m.own(skin(a.body));
    let [black, metal, glass, ring] = [dark(), mat("#C9CDD2", 0.3, 0.9), varnish(mat("#0B1420", 0.05, 0.1), 1.0, 0.02), mat("#59616B", 0.4, 0.6)].map(|x| m.mat(x));
    let light = m.own(lamp());
    m.add(ROOT, slab(1.1, 0.8, 0.09, 0.22, 0.035), body, [0.0; 3]);
    m.add(ROOT, cylinder(0.06, 0.06, 0.4, 24), metal, [0.0, 0.28, 0.0]);
    m.add(ROOT, sphere(0.1, 32, 24), black, [0.0, 0.48, 0.0]);
    let k = m.group(ROOT, [0.0, 0.88, 0.0]);
    m.nodes[k].rot = Quat::from_rotation_x(-0.06);
    let n = m.add(k, capsule(0.4, 1.05, 24, 64).rz(FRAC_PI_2), body, [0.0; 3]);
    m.nodes[n].scale.z = 0.82;
    m.add(k, slab(1.5, 0.52, 0.1, 0.26, 0.04).rx(FRAC_PI_2), black, [0.0, 0.0, 0.255]);
    let lens = m.group(k, [0.0, 0.0, 0.32]);
    m.add(lens, disc(0.235, 0.12, 0.03, 64).rx(FRAC_PI_2), black, [0.0; 3]);
    m.add(lens, torus(0.2, 0.014, 12, 64, TAU), metal, [0.0, 0.0, 0.122]);
    m.add(lens, torus(0.13, 0.01, 12, 64, TAU), ring, [0.0, 0.0, 0.128]);
    let n = m.add(lens, sphere(0.185, 48, 32), glass, [0.0, 0.0, 0.1]);
    m.nodes[n].scale.z = 0.38;
    let led = m.flat(k, disc(0.028, 0.02, 0.006, 24).rx(FRAC_PI_2), light, [0.52, 0.0, 0.345]);
    let mics = m.group(k, [0.0; 3]);
    for x in [-0.42, -0.48, -0.54] { m.add(mics, disc(0.012, 0.015, 0.004, 12).rx(FRAC_PI_2), metal, [x, 0.0, 0.347]); }
    m.part("lens", Some([0.0, 0.92, 0.55]), [0.0, 0.1, 1.0], vec![lens]);
    m.part("led", Some([0.52, 0.89, 0.37]), [0.0, 0.1, 1.0], vec![led]);
    m.part("mics", Some([-0.48, 0.9, 0.37]), [0.0, 0.1, 1.0], vec![mics]);
    let mut made = Made::new(m, [0.5, 1.2]);
    made.fit = Some(([1.22, 0.86], [0.0, 0.66, 0.05]));
    made.show = Box::new(move |m, s| { m.color(light, tone(if s.on.unwrap_or(true) { "#5BE0A0" } else { "#565C64" })); m.node(lens).pos.z = 0.3 + s.level.unwrap_or(0.0) * 0.0013; });
    made
}

fn speaker(a: &About) -> Made {
    let mut m = Make::new();
    let map = Some(m.print(ink::dots("#FFFFFF", "#A4A4A4", 9.0)));
    let cloth = m.own(Material { map, again: true, ..mat(a.body, 0.95, 0.0) });
    let black = m.mat(varnish(mat("#1D2024", 0.15, 0.0), 1.0, 0.0));
    let light = m.own(lamp());
    m.add(ROOT, disc(0.66, 0.1, 0.04, 80), black, [0.0; 3]);
    let body = m.add(ROOT, disc(0.7, 1.32, 0.2, 96).tile(72.0, 40.0), cloth, [0.0, 0.07, 0.0]);
    m.add(ROOT, disc(0.5, 0.03, 0.012, 72), black, [0.0, 1.38, 0.0]);
    let ring = m.flat(ROOT, torus(0.47, 0.02, 12, 80, TAU).rx(FRAC_PI_2), light, [0.0, 1.408, 0.0]);
    m.part("ring", Some([0.33, 1.42, 0.33]), [0.0, 1.0, 0.4], vec![ring]);
    m.part("body", Some([0.2, 0.75, 0.7]), [0.3, 0.1, 1.0], vec![body]);
    let mut made = Made::new(m, [0.4, 1.02]);
    made.fit = Some(([0.98, 1.0], [0.0, 0.7, 0.0]));
    made.show = Box::new(move |m, s| m.color(light, tone("#3A3F45").lerp(tone(s.light.as_deref().unwrap_or("#9BE8FF")), if s.on.unwrap_or(true) { s.level.unwrap_or(50.0) / 100.0 } else { 0.0 })));
    made
}

fn pad(a: &About) -> Made {
    let mut m = Make::new();
    let k = m.group(ROOT, [0.0, 0.12, 0.0]);
    m.nodes[k].rot = Quat::from_rotation_x(0.12);
    let body = m.own(skin(a.body));
    let [key, accent, black, metal] = [mat("#F8F8F5", 0.5, 0.0), mat(ACCENT, 0.5, 0.0), dark(), mat("#D3D6DA", 0.28, 0.95)].map(|x| m.mat(x));
    let light = m.own(lamp());
    m.add(k, slab(1.95, 2.05, 0.34, 0.26, 0.08), body, [0.0; 3]);
    let g = m.geo(cap(1.0, 1.0).scale(0.54));
    for i in 0..6 {
        let (x, row) = (-0.57 + (i % 3) as f32 * 0.57, (i / 3) as f32);
        let n = m.again(k, g, if i == 5 { accent } else { key }, [x, 0.31, 0.02 + row * 0.57]);
        let p = m.part(format!("k{}", i + 1), Some([x, 0.68 - row * 0.07, row * 0.57]), [0.0, 1.0, 0.2], vec![n]);
        m.lifts(p, 0.09);
    }
    m.add(k, disc(0.27, 0.05, 0.02, 64), black, [0.52, 0.33, -0.62]);
    let knob = m.add(k, disc(0.22, 0.26, 0.03, 64), metal, [0.52, 0.36, -0.62]);
    m.add(knob, cube(0.02, 0.012, 0.1), black, [0.0, 0.262, -0.13]);
    let screen = m.add(k, slab(0.92, 0.42, 0.05, 0.08, 0.015), black, [-0.36, 0.315, -0.62]);
    for i in 0..3 { m.flat(k, slab(0.16, 0.05, 0.01, 0.025, 0.003), light, [-0.62 + i as f32 * 0.26, 0.363, -0.62]); }
    m.part("knob", Some([0.52, 0.8, -0.55]), [0.0, 1.0, 0.2], vec![knob]);
    m.part("screen", Some([-0.36, 0.56, -0.62]), [0.0, 1.0, 0.2], vec![screen]);
    let mut made = Made::new(m, [-0.55, 0.85]);
    made.fit = Some(([1.3, 1.12], [0.0, 0.25, 0.0]));
    made.show = Box::new(move |m, s| { m.node(knob).rot = Quat::from_rotation_y(2.2 - s.level.unwrap_or(50.0) * 0.044); m.color(light, tone(if s.on.unwrap_or(true) { ON } else { OFF })); });
    made
}

fn tablet(a: &About) -> Made {
    let mut m = Make::new();
    let body = m.own(skin(a.body));
    let [sheet, key, white, accent, black] = [mat("#2A2E34", 0.8, 0.0), mat("#454B53", 0.6, 0.0), mat("#F6F6F3", 0.4, 0.0), mat(ACCENT, 0.4, 0.0), dark()].map(|x| m.mat(x));
    let light = m.own(lamp());
    m.add(ROOT, slab(3.3, 2.05, 0.12, 0.2, 0.05), body, [0.0; 3]);
    let area = m.add(ROOT, slab(2.55, 1.72, 0.02, 0.1, 0.006), sheet, [0.24, 0.112, 0.0]);
    for i in 0..4 { let z = -0.6 + i as f32 * 0.4; let n = m.add(ROOT, slab(0.2, 0.3, 0.05, 0.08, 0.018), key, [-1.37, 0.1, z]); m.part(format!("k{}", i + 1), Some([-1.37, 0.17, z]), [0.0, 1.0, 0.3], vec![n]); }
    m.flat(ROOT, slab(0.12, 0.025, 0.012, 0.012, 0.003), light, [0.24, 0.13, -0.93]);
    let pen = m.group(ROOT, [0.45, 0.2, 0.1]);
    m.nodes[pen].rot = Quat::from_rotation_y(0.6);
    m.add(pen, disc(0.065, 1.35, 0.03, 32).rz(FRAC_PI_2), white, [0.7, 0.0, 0.0]);
    m.add(pen, cylinder(0.0, 0.063, 0.2, 32).rz(FRAC_PI_2), white, [-0.75, 0.0, 0.0]);
    m.add(pen, cylinder(0.067, 0.067, 0.07, 32).rz(FRAC_PI_2), accent, [0.5, 0.0, 0.0]);
    m.add(pen, slab(0.3, 0.05, 0.03, 0.02, 0.01), black, [-0.3, 0.055, 0.0]);
    m.part("pen", Some([0.15, 0.3, 0.3]), [0.0, 1.0, 0.3], vec![pen]);
    m.part("area", Some([0.9, 0.14, -0.5]), [0.0, 1.0, 0.3], vec![area]);
    let mut made = Made::new(m, [0.45, 0.8]);
    made.fit = Some(([1.95, 1.42], [0.0, 0.1, 0.0]));
    made.show = Box::new(move |m, s| m.color(light, tone(if s.on.unwrap_or(true) { ON } else { OFF })));
    made
}

fn monitor(a: &About) -> Made {
    let mut m = Make::new();
    let body = m.own(skin(a.body));
    let [black, joint] = [varnish(mat("#1E2125", 0.35, 0.0), 0.6, 0.2), dark()].map(|x| m.mat(x));
    let light = m.own(lamp());
    let stand = m.group(ROOT, [0.0; 3]);
    m.add(stand, slab(1.25, 0.86, 0.09, 0.26, 0.035), body, [0.0; 3]);
    m.add(stand, slab(0.3, 0.16, 0.95, 0.07, 0.03), body, [0.0, 0.06, -0.16]);
    m.add(stand, disc(0.17, 0.14, 0.04, 40).rx(FRAC_PI_2), joint, [0.0, 1.16, -0.2]);
    let k = m.group(ROOT, [0.0, 1.2, 0.0]);
    m.nodes[k].rot = Quat::from_rotation_x(-0.05);
    let (w, h) = (2.7, 1.62);
    m.add(k, slab(w, h, 0.16, 0.17, 0.06).rx(FRAC_PI_2), body, [0.0, 0.0, -0.08]);
    m.add(k, slab(1.5, 0.9, 0.1, 0.3, 0.05).rx(FRAC_PI_2), body, [0.0, 0.0, -0.15]);
    m.add(k, slab(w - 0.13, h - 0.13, 0.03, 0.11, 0.01).rx(FRAC_PI_2), black, [0.0, 0.0, 0.068]);
    let (g, glass) = screen(&mut m, w - 0.24, h - 0.24, 0.06, a.words);
    let shown = m.flat(k, g, glass, [0.0, 0.0, 0.1]);
    let led = m.flat(k, slab(0.12, 0.02, 0.012, 0.01, 0.003).rx(FRAC_PI_2), light, [0.0, -h / 2.0 + 0.03, 0.082]);
    m.part("screen", Some([0.0, 1.25, 0.12]), [0.0, 0.05, 1.0], vec![shown]);
    m.part("light", Some([0.0, 0.42, 0.14]), [0.0, 0.0, 1.0], vec![led]);
    m.part("stand", Some([0.3, 0.12, 0.35]), [0.0, 1.0, 0.3], vec![stand]);
    let mut made = Made::new(m, [0.42, 1.28]);
    made.fit = Some(([1.5, 1.2], [0.0, 1.02, 0.0]));
    made.show = Box::new(move |m, s| { let on = s.on.unwrap_or(true); lit(m, on, s.level, glass); m.color(light, tone(if on { ON } else { "#FF9E6B" })); });
    made
}

/// Anything else: a friendly USB stick with a loop, lying on the desk.
fn other(a: &About) -> Made {
    let mut m = Make::new();
    let k = m.group(ROOT, [0.0, 0.02, 0.0]);
    let body = m.own(skin(a.body));
    let [black, metal, accent] = [dark(), mat("#D3D6DA", 0.28, 0.95), mat(ACCENT, 0.45, 0.0)].map(|x| m.mat(x));
    let light = m.own(lamp());
    let stick = m.add(k, slab(1.55, 0.86, 0.42, 0.34, 0.15), body, [0.1, 0.0, 0.0]);
    m.add(k, slab(0.2, 0.62, 0.3, 0.06, 0.04), black, [-0.68, 0.06, 0.0]);
    let plug = m.group(k, [-0.98, 0.1, 0.0]);
    m.add(plug, slab(0.56, 0.5, 0.2, 0.03, 0.015), metal, [0.0; 3]);
    for z in [-0.12, 0.12] { m.flat(plug, slab(0.1, 0.1, 0.01, 0.01, 0.003), black, [-0.08, 0.195, z]); }
    m.add(k, disc(0.225, 0.03, 0.012, 64), black, [0.02, 0.405, 0.0]);
    let button = m.add(k, disc(0.18, 0.06, 0.025, 48), accent, [0.02, 0.41, 0.0]);
    let led = m.flat(k, slab(0.05, 0.2, 0.012, 0.025, 0.004), light, [0.46, 0.415, 0.0]);
    m.add(k, tube(&[vec3(0.8, 0.2, -0.05), vec3(1.02, 0.2, -0.24), vec3(1.3, 0.12, -0.26), vec3(1.46, 0.08, 0.0), vec3(1.3, 0.12, 0.26), vec3(1.02, 0.2, 0.24), vec3(0.8, 0.2, 0.05)], 80, 0.045), accent, [0.0; 3]);
    m.part("button", Some([0.02, 0.49, 0.0]), [0.0, 1.0, 0.0], vec![button]);
    m.part("light", Some([0.46, 0.44, 0.0]), [0.0, 1.0, 0.0], vec![led]);
    m.part("plug", Some([-1.05, 0.32, 0.0]), [-0.4, 1.0, 0.0], vec![plug]);
    m.part("body", Some([0.3, 0.4, 0.3]), [0.0, 1.0, 0.4], vec![stick]);
    let mut made = Made::new(m, [-0.55, 0.92]);
    made.fit = Some(([1.5, 0.95], [0.08, 0.2, 0.0]));
    made.show = Box::new(move |m, s| m.color(light, tone(if s.on.unwrap_or(true) { ON } else { OFF })));
    made
}
