//! The real shape of cameras, microphones, monitors and audio interfaces, from model files. Everything is written in
//! millimetres and scaled at the end. x right, y up, z to you, the floor is y = 0.
use crate::geo::*;
use crate::ink::{self, Weight};
use crate::make::*;
use crate::plain::{OFF, ON, crease, disc, lit, rrect, screen, slab, tone};
use glam::{Quat, Vec2, Vec3};
use serde_json::Value;
use soft::{Material, hex};
use std::collections::BTreeMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// A flat box and a disc that look at you: width, height, how far they come out, corner, edge.
fn plate(w: f32, h: f32, d: f32, r: f32, b: f32) -> Geo { slab(w, h, d, r, b).rx(FRAC_PI_2) }
fn round(r: f32, d: f32, b: f32, sides: usize) -> Geo { disc(r, d, b, sides).rx(FRAC_PI_2) }

/// `body` is the colour of a plain one, which comes in every colour.
pub fn build(s: &Value, paint: &Value, words: Option<&str>, body: Option<&str>) -> Made {
    let mut m = Make::new();
    let root = m.group(ROOT, [0.0; 3]);
    let (mut made, scale) = match s["kind"].as_str() { Some("webcam") => (webcam(m, root, s, paint), 0.038), Some("mic") => (mic(m, root, s, paint), 0.0142), Some("monitor") => (monitor(m, root, s, paint, words), 0.0052), Some("laptop") => (crate::laptop::build(m, root, s, paint, body), 0.0074), _ => (audio(m, root, s, paint, body), 0.0175) };
    made.make.nodes[root].scale = Vec3::splat(scale);
    for p in &mut made.make.parts { p.at = p.at.map(|a| a * scale); }
    made
}

/// A box with one lens in front, on a clip.
fn webcam(mut m: Make, root: usize, s: &Value, p: &Value) -> Made {
    let [w, h, d] = ["width", "height", "depth"].map(|k| s["size"].n(k));
    let [clip, black, body, shade, edge, cone, brass, glass] = [matter(&p["clip"], 0.55), mat("#0C0D0F", 0.5, 0.0), matter(&p["body"], 0.55), matter(&p["lens"], 0.55), matter(&p["ring"], 0.55), mat("#33363B", 0.42, 0.0), mat("#4A4F57", 0.3, 0.0), varnish(mat("#0B1018", 0.06, 0.1), 1.0, 0.02)].map(|x| m.mat(x));
    let light = m.own(lamp());
    let mut up = 0.0;
    if let Some(c) = s.some("clip") {
        let (cw, ch) = (c.n("width"), c.n("height"));
        up = ch;
        // Folded, as it stands on a desk: two leaves around a hinge.
        m.add(root, slab(cw, d * 1.25, ch * 0.36, 3.0, 0.8), clip, [0.0, 0.0, -d * 0.1]);
        m.add(root, slab(cw * 0.94, d * 0.95, ch * 0.34, 3.0, 0.8), clip, [0.0, ch * 0.42, 0.0]);
        m.add(root, disc(ch * 0.36, cw * 0.62, 0.6, 32).rz(FRAC_PI_2), clip, [cw * 0.31, ch * 0.42, d * 0.46]);
        m.add(root, slab(cw * 0.5, d * 0.6, ch * 0.26, 2.0, 0.3), clip, [0.0, ch * 0.75, 0.0]);
    }
    let k = m.group(root, [0.0, up + h / 2.0, 0.0]);
    m.add(k, plate(w, h, d, s.n("corner"), 0.9), body, [0.0, 0.0, -d / 2.0]);
    let face = d / 2.0;
    let (r, l, at) = (s["lens"].n("radius"), s["lens"].n("length"), s["lens"].xy("at"));
    let lens = m.group(k, [at[0], at[1], face]);
    m.add(lens, round(r, l, 0.7, 96), shade, [0.0; 3]);
    m.add(lens, round(r * 0.9, 0.3, 0.1, 96), black, [0.0, 0.0, l - 0.05]);
    m.flat(lens, torus(r * 0.905, r * 0.018, 12, 96, TAU), edge, [0.0, 0.0, l + 0.2]);
    // The funnel and its steps, down to the small glass in the middle.
    m.add(lens, round(r * 0.66, 0.3, 0.1, 80), cone, [0.0, 0.0, l + 0.1]);
    for f in [0.46, 0.41, 0.36] { m.flat(lens, torus(r * f, r * 0.012, 8, 64, TAU), black, [0.0, 0.0, l + 0.42]); }
    m.add(lens, round(r * 0.31, 0.5, 0.15, 64), black, [0.0, 0.0, l + 0.2]);
    m.flat(lens, torus(r * 0.24, r * 0.02, 12, 64, TAU), brass, [0.0, 0.0, l + 0.7]);
    let n = m.add(lens, sphere(r * 0.2, 40, 24), glass, [0.0, 0.0, l + 0.55]);
    m.nodes[n].scale.z = 0.4;
    let (lamp_at, lw, lh) = (s["light"].xy("at"), s["light"].n("width"), s["light"].n("height"));
    m.add(k, plate(lw + 0.7, lh + 0.7, 0.2, 9.0, 0.08), black, [lamp_at[0], lamp_at[1], face - 0.05]);
    let led = m.flat(k, plate(lw - 0.3, lh - 0.3, 0.2, 9.0, 0.05), light, [lamp_at[0], lamp_at[1], face + 0.03]);
    let mics = m.group(k, [0.0; 3]);
    let places: Vec<[f32; 2]> = s.all("mics").iter().map(pair).collect();
    for [x, y] in &places { m.add(mics, round(0.55, 0.12, 0.04, 20), black, [*x, *y, face - 0.04]); }
    m.part("lens", None, [0.0, 0.1, 1.0], vec![lens]);
    m.part("led", None, [0.0, 0.1, 1.0], vec![led]);
    let first = places.first().copied().unwrap_or_default();
    m.part("mics", Some([first[0], up + h / 2.0 + first[1], face]), [0.0, 0.1, 1.0], vec![mics]);
    let mut made = Made::new(m, [0.5, 1.2]);
    made.show = Box::new(move |m, s| m.color(light, tone(if s.on.unwrap_or(true) { "#5BE0A0" } else { "#3A3E44" })));
    made
}

/// An upright body with a grille, held by a bow on a round foot.
fn mic(mut m: Make, root: usize, s: &Value, p: &Value) -> Made {
    let [w, d, h] = ["width", "depth", "height"].map(|k| s["size"].n(k));
    let (radius, thick) = (s["foot"].n("radius"), s["foot"].n("thickness"));
    let [body, stand, knobs, mark] = [matter(&p["body"], 0.55), matter(&p["stand"], 0.55), matter(&p["knob"], 0.4), matter(&p["mark"], 0.55)].map(|x| m.mat(x));
    let light = m.own(lamp());
    m.add(root, disc(radius, thick, thick * 0.42, 96), stand, [0.0; 3]);
    let low = s.n("standing") - h;
    let (bow, wide, corner) = (s["bow"].n("height"), s["bow"].n("width"), s.n("corner"));
    m.add(root, disc(6.5, low - thick - 4.0, 1.0, 40), stand, [0.0, thick - 1.0, 0.0]);
    m.add(root, round(5.0, 8.0, 0.8, 32), knobs, [0.0, (thick + low) / 2.0 - 1.0, 3.0]);
    // The bow: a flat U around the lower half.
    let outer = w / 2.0 + 5.5;
    let top = low + bow;
    let (y0, r) = (low - 6.0, 17.0);
    let mut u = Pen::default();
    u.to(-outer, top);
    u.arc(-outer + r, y0 + r, r, PI, PI * 1.5, 40);
    u.arc(outer - r, y0 + r, r, PI * 1.5, TAU, 40);
    u.to(outer, top);
    u.to(outer - 3.0, top);
    u.arc(outer - r, y0 + r, r - 3.0, 0.0, -FRAC_PI_2, 40);
    u.arc(-outer + r, y0 + r, r - 3.0, -FRAC_PI_2, -PI, 40);
    u.to(-outer + 3.0, top);
    m.add(root, crease(extrude(&Line { outer: u.closed(), holes: vec![] }, wide, Some(Bevel { thick: 0.4, size: 0.4, offset: 0.0, steps: 3 }))), stand, [0.0, 0.0, -wide / 2.0]);
    let k = m.group(root, [0.0, top, 0.0]);
    for s in [-1.0f32, 1.0] {
        m.add(root, disc(wide * 0.72, 3.6, 0.7, 48).rz(-s * FRAC_PI_2), stand, [s * (outer - 3.4), top, 0.0]);
        for i in 0..3 { let (sin, cos) = (i as f32 / 3.0 * TAU + 0.5).sin_cos(); m.flat(root, disc(0.8, 0.2, 0.05, 16).rz(-s * FRAC_PI_2), mark, [s * (outer + 0.1), top + sin * 3.2, cos * 3.2]); }
    }
    m.nodes[k].rot = Quat::from_rotation_x(-0.06);
    let y = -bow; // the lower end of the body, seen from the bow
    let can = m.group(k, [0.0; 3]);
    m.add(can, slab(w, d, h, corner, 2.4), body, [0.0, y, 0.0]);
    let map = Some(m.print(ink::dots(color(&p["grille"]), "#070708", 9.0)));
    let net = m.mat(Material { map, again: true, ..mat("#ffffff", 0.45, 0.6) });
    let (g0, g1) = (y + h - s.n("grille"), y + h - 4.0);
    // The wire mesh runs across, and up in front and on the sides.
    let g = wall(slab(w + 0.7, d + 0.7, g1 - g0, corner, 0.3).scale(1.0 / 2.3)).scale(2.3);
    let grille = m.add(k, g, net, [0.0, g0, 0.0]);
    // Smooth cheeks beside the grille.
    for s in [-1.0, 1.0] { m.add(can, slab(5.0, d - corner * 1.35, g1 - g0 + 1.0, 2.0, 0.4), body, [s * (w / 2.0 - 1.9), g0 - 0.5, 0.0]); }
    let front = d / 2.0;
    let (kr, kh) = (s["knob"].n("radius"), s["knob"].n("height"));
    let knob = m.add(k, round(kr, 6.0, 1.0, 64), knobs, [0.0, y + kh, front - 0.6]);
    m.flat(knob, plate(0.9, kr * 0.6, 0.2, 0.4, 0.05), mark, [0.0, kr * 0.6, 6.0]);
    for i in 0..11 { let (sin, cos) = ((i as f32 - 5.0) / 5.0 * 2.3).sin_cos(); m.flat(k, round(0.35, 0.15, 0.05, 10), mark, [sin * (kr + 2.4), y + kh + cos * (kr + 2.4), front - 0.03]); }
    let led = m.group(k, [0.0; 3]);
    for x in [-3.2, 3.2] { m.flat(led, round(1.0, 0.25, 0.05, 20), light, [x, g0 - 4.5, front]); }
    m.part("knob", None, [0.0, 0.2, 1.0], vec![knob]);
    m.part("led", Some([3.2, top + g0 - 4.5, front + 1.0]), [0.0, 0.2, 1.0], vec![led]);
    m.part("grille", None, [0.2, 0.3, 1.0], vec![grille]);
    m.part("body", Some([w * 0.3, top + g0 - 14.0, front]), [0.4, 0.0, 1.0], vec![can]);
    let mut made = Made::new(m, [-0.5, 1.22]);
    made.show = Box::new(move |m, s| { m.color(light, tone(if s.on.unwrap_or(true) { "#5BE0A0" } else { "#FF4B3E" })); m.node(knob).rot = Quat::from_rotation_z(2.3 - s.level.unwrap_or(50.0) * 0.046); });
    made
}
/// A picture that repeats once for each unit: flat on the lids, and around the walls.
fn wall(mut g: Geo) -> Geo {
    g.uv = g.pos.as_chunks::<3>().0.iter().flat_map(|t| {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        t.map(|p| if n.y.abs() > 0.7 { [p.x, -p.z] } else { [if n.z.abs() > n.x.abs() { p.x } else { -p.z }, 1.0 - p.y] })
    }).collect();
    g
}

fn monitor(mut m: Make, root: usize, s: &Value, p: &Value, words: Option<&str>) -> Made {
    let [w, h, d] = ["width", "height", "depth"].map(|k| s["size"].n(k));
    let [sides, top, bottom] = ["sides", "top", "bottom"].map(|k| s["bezel"].n(k));
    let [body, back, stand, foot, accent] = ["body", "back", "stand", "foot", "accent"].map(|k| m.mat(matter(&p[k], 0.55)));
    let light = m.own(lamp());
    let middle = s.n("standing") - h / 2.0;
    let t = &s["stand"];
    let [tw, td, tl, spread, thick, stripe] = ["width", "depth", "length", "spread", "thick", "accent"].map(|k| t.n(k));
    let post = m.group(root, [0.0, 0.0, -d - td / 2.0 + 6.0]);
    m.add(post, slab(tw, td, middle + 60.0, td * 0.32, 2.0), stand, [0.0, 4.0, 0.0]);
    m.add(post, slab(tw + 26.0, td + 20.0, 12.0, 12.0, 2.5), stand, [0.0; 3]);
    if stripe > 0.0 { for x in [-1.0, 1.0] { m.add(post, slab(2.4, td * 0.5, stripe, 1.0, 0.5), accent, [x * (tw / 2.0 + 0.4), 18.0, 0.0]); } }
    if let Some(o) = t.some("window") {
        // The opening for cables, seen from the front and from one side.
        let ([x, y], ww, wh) = (o.xy("at"), o.n("width"), o.n("height"));
        m.add(post, plate(ww, wh, 1.2, 2.0, 0.3), accent, [x, y, td / 2.0 - 0.4]);
        m.add(post, slab(1.6, td * 0.32, wh, 0.6, 0.3), accent, [-tw / 2.0 - 0.2, y - wh / 2.0, 0.0]);
    }
    if t["shape"] == "legs" {
        for x in [-1.0, 1.0] {
            let leg = m.group(post, [x * tw * 0.3, 0.0, td * 0.2]);
            m.nodes[leg].rot = Quat::from_rotation_y((x * spread).to_radians());
            m.add(leg, slab(thick, tl, 9.0, 4.0, 2.0), foot, [0.0, 0.0, tl / 2.0]);
        }
        m.add(post, slab(tw * 0.8, 52.0, 9.0, 5.0, 2.0), foot, [0.0, 0.0, -td / 2.0 - 14.0]);
    } else { m.add(post, slab(spread, tl, 8.0, 8.0, 2.0), foot, [0.0, 0.0, tl * 0.22]); }
    let k = m.group(root, [0.0, middle, 0.0]);
    m.nodes[k].rot = Quat::from_rotation_x(-0.04);
    m.add(k, plate(w, h, 12.0, s.n("corner"), 1.6), body, [0.0, 0.0, -12.0]);
    // The back comes out in two steps, towards the stand.
    m.add(k, plate(w * 0.86, h * 0.8, d * 0.4, 26.0, 5.0), back, [0.0, -h * 0.02, -12.0 - d * 0.36]);
    m.add(k, plate(w * 0.5, h * 0.58, d * 0.5, 34.0, 6.0), back, [0.0, -h * 0.02, -d]);
    m.add(k, torus(h * 0.25, 1.6, 10, 80, TAU), accent, [0.0, 0.0, -d]);
    let (sw, sh) = (w - sides * 2.0, h - top - bottom);
    let lift = (bottom - top) / 2.0;
    let black = m.mat(mat("#08090A", 0.3, 0.0));
    m.add(k, plate(sw + 1.6, sh + 1.6, 0.5, 1.0, 0.1), black, [0.0, lift, -0.3]);
    let (g, glass) = screen(&mut m, sw, sh, 0.5, words);
    let picture = m.flat(k, g, glass, [0.0, lift, 0.4]);
    let led = m.flat(k, plate(7.0, 1.6, 0.4, 0.8, 0.1), light, [w / 2.0 - 26.0, -h / 2.0 + bottom * 0.42, 0.0]);
    for i in 0..s.n("buttons").ceil() as usize { m.add(k, slab(9.0, 5.0, 2.0, 1.5, 0.4), stand, [w / 2.0 - 40.0 - i as f32 * 15.0, -h / 2.0 - 1.2, -7.0]); }
    m.part("screen", Some([w * 0.02, middle + h * 0.08, 2.0]), [0.0, 0.05, 1.0], vec![picture]);
    m.part("light", None, [0.0, 0.0, 1.0], vec![led]);
    m.part("stand", Some([0.0, 12.0, -d]), [0.0, 1.0, 0.3], vec![post]);
    let mut made = Made::new(m, [0.42, 1.28]);
    made.show = Box::new(move |m, s| { let on = s.on.unwrap_or(true); lit(m, on, s.level, glass); m.color(light, tone(if on { ON } else { "#FF9E6B" })); });
    made
}

/// The print on the front of an audio interface: words, and the scale around each knob.
fn legend(w: f32, h: f32, controls: &[Value]) -> soft::Print {
    let (pw, ph) = ((w * 9.0).round(), (h * 9.0).round());
    let mut p = tiny_skia::PathBuilder::new();
    for c in controls {
        let ([ax, ay], r, knob) = (c.xy("at"), c.n("radius"), c["type"] == "knob");
        let (x, y) = (pw / 2.0 + ax * 9.0, ph / 2.0 - ay * 9.0);
        if c["type"] == "line" && let Some(r) = tiny_skia::Rect::from_xywh(x - 1.0, 34.0, 2.0, ph - 68.0) { p.push_rect(r); }
        if let Some(t) = c["label"].as_str() { ink::write(&mut p, &t.to_uppercase(), Weight::Semi, 19.0, x, y - (r + if knob { 3.6 } else { 2.4 }) * 9.0 + 19.0 * ink::MIDDLE, 0.5, f32::MAX); }
        if knob { for a in [-2.35f32, 2.35] {
            let (dir, q, r) = (Vec2::new(a.sin(), -a.cos()), (r + 1.6) * 9.0, (r + 3.0) * 9.0);
            let (o, side) = (Vec2::new(x, y), dir.perp() * 1.5);
            for (i, v) in [o + dir * q + side, o + dir * r + side, o + dir * r - side, o + dir * q - side].into_iter().enumerate() { if i == 0 { p.move_to(v.x, v.y) } else { p.line_to(v.x, v.y) } }
            p.close();
        } }
    }
    ink::ink(pw as usize, ph as usize, p)
}

/// A metal box with sockets and knobs in front.
fn audio(mut m: Make, root: usize, s: &Value, p: &Value, own: Option<&str>) -> Made {
    let [w, h, d] = ["width", "height", "depth"].map(|k| s["size"].n(k));
    let paint = matter(&p["body"], 0.55);
    let body = m.own(Material { color: own.map_or(paint.color, tone), ..paint });
    let [front, knobs, cap, hole, mark, ink] = [matter(&p["front"], 0.55), matter(&p["knob"], 0.55), matter(&p["cap"], 0.55), mat("#050506", 0.7, 0.0), matter(&p["mark"], 0.55), mat("#141518", 0.55, 0.0)].map(|x| m.mat(x));
    const FEET: f32 = 2.4;
    for x in [-1.0, 1.0] { for z in [-1.0, 1.0] { m.add(root, disc(6.0, FEET + 1.0, 0.6, 32), hole, [x * w * 0.36, 0.0, z * d * 0.33]); } }
    let k = m.group(root, [0.0, FEET + h / 2.0, 0.0]);
    const DEEP: f32 = 2.0; // how far the front lies behind the edge
    let (corner, rim) = (s.n("corner"), s.n("rim"));
    let case = m.group(k, [0.0; 3]);
    m.add(case, plate(w, h, d - DEEP, corner, 0.4), body, [0.0, 0.0, -d / 2.0]);
    let frame = Line { outer: rrect(w, h, corner), holes: vec![rrect(w - rim * 2.0, h - rim * 2.0, corner - rim)] };
    m.add(case, crease(extrude(&frame, DEEP + 0.4, None)), body, [0.0, 0.0, d / 2.0 - DEEP - 0.4]);
    for z in [d / 2.0 - DEEP, -d / 2.0 - 0.5] { m.add(k, plate(w - rim * 2.0, h - rim * 2.0, 0.6, corner - rim, 0.1), front, [0.0, 0.0, z]); }
    let face = d / 2.0 - DEEP + 0.6;
    let controls = s.all("controls");
    m.stick(k, plane(w, h, 1, 1), legend(w, h, controls), color(&p["mark"]), [0.0, 0.0, face + 0.06]);
    let ring = m.own(lamp());
    let (mut big, mut seen): (Vec<usize>, BTreeMap<&str, usize>) = (vec![], BTreeMap::new());
    for c in controls {
        let ([x, y], r, kind) = (c.xy("at"), c.n("radius"), c["type"].as_str().unwrap_or(""));
        if kind == "line" { continue; }
        let o = m.group(k, [x, y, face]);
        let id = c["name"].as_str().map(String::from).unwrap_or_else(|| { let n = seen.entry(kind).or_default(); *n += 1; format!("{kind}_{n}") });
        let mut node = o;
        match kind {
            "xlr" => {
                m.add(o, round(r, 1.3, 0.5, 72), knobs, [0.0; 3]);
                m.add(o, round(r * 0.84, 0.2, 0.05, 72), hole, [0.0, 0.0, 1.25]);
                m.flat(o, torus(r * 0.62, 0.35, 10, 64, TAU), knobs, [0.0, 0.0, 1.45]);
                for a in [FRAC_PI_2 + PI, PI * 0.12, PI * 0.88] { m.add(o, round(r * 0.13, 0.5, 0.1, 20), knobs, [a.cos() * r * 0.36, a.sin() * r * 0.36, 1.3]); }
                m.add(o, plate(r * 0.5, r * 0.22, 0.6, 0.5, 0.15), knobs, [0.0, r * 0.72, 1.3]);
            }
            "jack" => { m.add(o, round(r, 0.9, 0.35, 48), knobs, [0.0; 3]); m.add(o, round(r * 0.68, 0.2, 0.05, 48), hole, [0.0, 0.0, 0.85]); }
            "button" => { m.add(o, round(r, 1.7, 0.5, 40), knobs, [0.0; 3]); }
            "light" => { m.flat(o, round(r, 0.3, 0.08, 20), ring, [0.0; 3]); }
            _ => {
                let main = id == "knob";
                if !main { m.flat(o, torus(r + 0.75, 0.55, 12, 72, TAU), ring, [0.0, 0.0, 0.1]); }
                node = m.group(o, [0.0; 3]);
                let long = if main { 14.0 } else { 12.0 };
                m.add(node, round(r, long, 0.7, 72), knobs, [0.0; 3]);
                if main { m.add(node, round(r * 0.9, 0.3, 0.1, 72), cap, [0.0, 0.0, long - 0.1]); big.push(node); }
                m.flat(node, plate(0.8, r * 0.55, 0.15, 0.3, 0.04), if main { ink } else { mark }, [0.0, r * 0.55, long + if main { 0.2 } else { 0.0 }]);
                m.nodes[node].rot = Quat::from_rotation_z(-0.9);
            }
        }
        m.part(id, None, [0.0, 0.1, 1.0], vec![node]);
    }
    m.part("body", Some([w * 0.2, FEET + h, 0.0]), [0.0, 1.0, 0.3], vec![case]);
    let mut made = Made::new(m, [0.42, 1.12]);
    made.show = Box::new(move |m, s| {
        m.color(ring, if s.on.unwrap_or(true) { s.light.as_deref().and_then(hex).unwrap_or(tone("#45E07A")) } else { tone(OFF) });
        for n in &big { m.node(*n).rot = Quat::from_rotation_z(2.35 - s.level.unwrap_or(50.0) * 0.047); }
    });
    made
}
