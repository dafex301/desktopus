//! A laptop, open: the lower half with keyboard and trackpad, and the lid with its screen. In millimetres, as in `desk`.
//! The keyboard is always the one with 78 keys: rows of 14.5 keys, a full row of function keys and small arrows.
use crate::geo::*;
use crate::ink::{self, Weight};
use crate::make::*;
use crate::plain::{crease, disc, lit, screen, slab, tone};
use glam::{Quat, Vec2, Vec3, vec2};
use serde_json::Value;
use soft::{Kind, Material};
use std::f32::consts::{FRAC_PI_2, PI};
use tiny_skia::PathBuilder;

/// What stands on each key, `|` between what is above and below, and how many keys wide it is.
const ROWS: [&[(&str, f32)]; 6] = [
    &[("esc", 1.5), ("F1", 1.0), ("F2", 1.0), ("F3", 1.0), ("F4", 1.0), ("F5", 1.0), ("F6", 1.0), ("F7", 1.0), ("F8", 1.0), ("F9", 1.0), ("F10", 1.0), ("F11", 1.0), ("F12", 1.0), (TOUCH, 1.0)],
    &[("~|`", 1.0), ("!|1", 1.0), ("@|2", 1.0), ("#|3", 1.0), ("$|4", 1.0), ("%|5", 1.0), ("^|6", 1.0), ("&|7", 1.0), ("*|8", 1.0), ("(|9", 1.0), (")|0", 1.0), ("_|-", 1.0), ("+|=", 1.0), ("delete", 1.5)],
    &[("tab", 1.5), ("Q", 1.0), ("W", 1.0), ("E", 1.0), ("R", 1.0), ("T", 1.0), ("Y", 1.0), ("U", 1.0), ("I", 1.0), ("O", 1.0), ("P", 1.0), ("{|[", 1.0), ("}|]", 1.0), ("BAR|\\", 1.0)],
    &[("caps lock", 1.75), ("A", 1.0), ("S", 1.0), ("D", 1.0), ("F", 1.0), ("G", 1.0), ("H", 1.0), ("J", 1.0), ("K", 1.0), ("L", 1.0), (":|;", 1.0), ("\"|'", 1.0), ("return", 1.75)],
    &[("shift", 2.25), ("Z", 1.0), ("X", 1.0), ("C", 1.0), ("V", 1.0), ("B", 1.0), ("N", 1.0), ("M", 1.0), ("<|,", 1.0), (">|.", 1.0), ("?|/", 1.0), ("shift", 2.25)],
    &[("fn", 1.0), ("control", 1.0), ("option", 1.0), ("command", 1.25), ("", 5.0), ("command", 1.25), ("option", 1.0), (ARROWS, 3.0)],
];
const TOUCH: &str = "touch";
const ARROWS: &str = "arrows";
const ACROSS: f32 = 14.5;
/// Pixels of the print for each millimetre.
const FINE: f32 = 7.0;

/// A flat shape that looks at you, its lower edge at y = 0, with other corners above than below.
fn leaf(w: f32, h: f32, up: f32, down: f32) -> Vec<Vec2> {
    let mut p = Pen::default();
    for (x, y, r, a) in [(w / 2.0 - down, down, down, -FRAC_PI_2), (w / 2.0 - up, h - up, up, 0.0), (up - w / 2.0, h - up, up, FRAC_PI_2), (down - w / 2.0, down, down, PI)] { p.arc(x, y, r, a, a + FRAC_PI_2, 20); }
    p.closed()
}
fn sheet_of(outer: Vec<Vec2>, d: f32, b: f32) -> Geo { crease(extrude(&Line { outer, holes: vec![] }, d - 2.0 * b, Some(Bevel { thick: b, size: b, offset: -b, steps: 3 }))).shift(0.0, 0.0, b) }

struct Cap { at: Vec2, w: f32, d: f32, name: &'static str }
/// The keys in a field of `w` x `d`, its middle at 0. y runs to you.
fn caps(w: f32, d: f32) -> Vec<Cap> {
    let (u, v) = (w / ACROSS, d / 6.0);
    let gap = u * 0.13;
    let mut all = vec![];
    for (j, row) in ROWS.iter().enumerate() {
        let (mut x, y) = (-w / 2.0, (j as f32 + 0.5) * v - d / 2.0);
        for (name, wide) in *row {
            if *name == ARROWS {
                let half = (v - gap) / 2.0 - 0.25;
                for (i, side, name) in [(0.0, 1.0, "left"), (1.0, -1.0, "up"), (1.0, 1.0, "down"), (2.0, 1.0, "right")] { all.push(Cap { at: vec2(x + (i + 0.5) * u, y + side * (half / 2.0 + 0.25)), w: u - gap, d: half, name }); }
            } else { all.push(Cap { at: vec2(x + wide * u / 2.0, y), w: wide * u - gap, d: v - gap, name }); }
            x += wide * u;
        }
    }
    all
}
fn print(w: f32, d: f32, caps: &[Cap]) -> soft::Print {
    let mut p = PathBuilder::new();
    let put = |p: &mut PathBuilder, t: &str, size: f32, x: f32, y: f32, side: f32| ink::write(p, t, Weight::Medium, size * FINE, (x + w / 2.0) * FINE, (y + d / 2.0 + size * ink::MIDDLE) * FINE, side, f32::MAX);
    for c in caps {
        let (x, y) = (c.at.x, c.at.y);
        match c.name {
            "" | TOUCH => {}
            "left" | "right" | "up" | "down" => {
                let r = 1.1;
                let points = match c.name { "left" => [(-r, 0.0), (r * 0.8, -r), (r * 0.8, r)], "right" => [(r, 0.0), (-r * 0.8, -r), (-r * 0.8, r)], "up" => [(0.0, -r), (r, r * 0.8), (-r, r * 0.8)], _ => [(0.0, r), (r, -r * 0.8), (-r, -r * 0.8)] };
                for (i, (a, b)) in points.into_iter().enumerate() { let (a, b) = ((x + a + w / 2.0) * FINE, (y + b + d / 2.0) * FINE); if i == 0 { p.move_to(a, b) } else { p.line_to(a, b) } }
                p.close();
            }
            n if n.len() > 1 && n.contains('|') => { let (a, b) = n.split_once('|').unwrap_or_default(); put(&mut p, if a == "BAR" { "|" } else { a }, 4.0, x, y - 3.2, 0.5); put(&mut p, b, 4.0, x, y + 3.2, 0.5); }
            n if n.starts_with('F') && n.len() > 1 => put(&mut p, n, 2.7, x, y + c.d * 0.24, 0.5),
            n if n.chars().count() == 1 => put(&mut p, n, 5.4, x, y, 0.5),
            // Words stand in the lower corner that is further outside.
            n => { let side = if x < 0.0 { -1.0 } else { 1.0 }; put(&mut p, n, 2.6, x + side * (c.w / 2.0 - 1.6), y + c.d * 0.27, if side < 0.0 { 0.0 } else { 1.0 }); }
        }
    }
    ink::ink((w * FINE) as usize, (d * FINE) as usize, p)
}
/// Rows of small holes.
fn holes(w: f32, d: f32) -> soft::Print {
    const PX: f32 = 9.0;
    const STEP: f32 = 1.25;
    let mut p = PathBuilder::new();
    let (nx, ny) = ((w / STEP) as usize, (d / STEP) as usize);
    for i in 0..nx { for j in 0..ny { p.push_circle((i as f32 + 0.5) * STEP * PX, (j as f32 + 0.5) * STEP * PX, 0.36 * PX); } }
    ink::ink((w * PX) as usize, (d * PX) as usize, p)
}

/// `own` is the colour of a plain one, which comes in every colour.
pub fn build(mut m: Make, root: usize, s: &Value, p: &Value, own: Option<&str>) -> Made {
    let [w, h, d] = ["width", "height", "depth"].map(|k| s["size"].n(k));
    let [corner, lid, feet] = ["corner", "lid", "feet"].map(|k| s.n(k));
    let paint = matter(&p["body"], 0.45);
    let body = m.own(Material { color: own.map_or(paint.color, tone), ..paint });
    let [well, keys, pad, glass, black, hole] = [matter(&p["well"], 0.6), matter(&p["key"], 0.55), matter(&p["trackpad"], 0.4), varnish(mat("#050506", 0.35, 0.0), 0.6, 0.12), mat("#0B0B0D", 0.6, 0.0), mat("#030304", 0.8, 0.0)].map(|x| m.mat(x));
    let low = h - lid - feet; // the lower half without its feet
    let top = feet + low;
    for x in [-1.0, 1.0] { for z in [-1.0, 1.0] { m.add(root, disc(w * 0.028, feet + 0.6, 0.4, 40), black, [x * w * 0.42, 0.0, z * d * 0.41]); } }
    m.add(root, slab(w, d, low, corner, 1.3), body, [0.0, feet, 0.0]);
    // The dip in the front edge, to open it with a finger.
    if s.n("dip") > 0.0 { m.flat(root, slab(s.n("dip"), 2.2, 0.1, 1.0, 0.02), black, [0.0, top - 0.04, d / 2.0 - 2.3]); }

    let k = &s["keyboard"];
    let (kw, kd) = (k.n("width"), k.n("depth"));
    let kz = -d / 2.0 + k.n("from_back") + kd / 2.0;
    let edge = 1.3;
    m.add(root, slab(kw + edge * 2.0, kd + edge * 2.0, 0.12, 3.6, 0.03), well, [0.0, top - 0.06, kz]);
    let board = m.group(root, [0.0, top, kz]);
    let all = caps(kw, kd);
    const TALL: f32 = 0.9;
    let mut shapes: Vec<([f32; 2], usize)> = vec![];
    for c in &all {
        let g = shapes.iter().find(|s| s.0 == [c.w, c.d]).map(|s| s.1).unwrap_or_else(|| { let g = m.geo(slab(c.w, c.d, TALL, 1.6, 0.25)); shapes.push(([c.w, c.d], g)); g });
        m.again(board, g, keys, [c.at.x, 0.0, c.at.y]);
        if c.name == TOUCH { let ring = m.mat(mat("#2A2B2F", 0.35, 0.5)); m.flat(board, torus(c.d * 0.36, 0.3, 8, 48, PI * 2.0).rx(FRAC_PI_2), ring, [c.at.x, TALL, c.at.y]); }
    }
    let map = Some(m.print(print(kw, kd, &all)));
    let shine = m.own(Material { kind: Kind::Ink, map, ..mat(color(&p["ink"]), 0.6, 0.0) });
    let ink = m.model.mats[shine as usize].color;
    m.flat(board, plane(kw, kd, 1, 1).rx(-FRAC_PI_2), shine, [0.0, TALL + 0.04, 0.0]);

    let mut mics = root;
    if let Some(o) = s.some("speakers") {
        let (sw, sd) = (o.n("width"), o.n("depth"));
        for side in [-1.0f32, 1.0] {
            let g = m.group(root, [side * o.n("across"), top, kz]);
            m.add(g, slab(sw, sd, 0.12, 1.0, 0.03), body, [0.0, -0.07, 0.0]);
            m.stick(g, plane(sw, sd, 1, 1).rx(-FRAC_PI_2), holes(sw, sd), "#050506", [0.0, 0.1, 0.0]);
            // The microphones listen through the left one.
            if side < 0.0 { mics = g; }
        }
    }
    let t = &s["trackpad"];
    let (tw, td) = (t.n("width"), t.n("depth"));
    let tz = d / 2.0 - t.n("from_front") - td / 2.0;
    m.add(root, slab(tw + 0.8, td + 0.8, 0.1, 4.2, 0.02), hole, [0.0, top - 0.06, tz]);
    let own_pad = if own.is_some() { body } else { pad };
    let touch = m.add(root, slab(tw, td, 0.16, 4.0, 0.04), own_pad, [0.0, top - 0.06, tz]);
    for o in s.all("ports") {
        let side = if o["side"] == "left" { -1.0 } else { 1.0 };
        let (pw, ph) = (o.n("width"), o.n("height"));
        m.add(root, slab(pw, ph, 0.3, ph / 2.0, 0.05).rz(-side * FRAC_PI_2).rx(FRAC_PI_2), hole, [side * (w / 2.0 - 0.22), feet + low * 0.52, o.n("from_back") - d / 2.0]);
    }

    // The lid turns around the back edge.
    let back = -d / 2.0 + lid + 1.6;
    m.add(root, cylinder(lid * 0.62, lid * 0.62, w * 0.84, 40).rz(FRAC_PI_2), black, [0.0, top - 0.4, back - lid * 0.5]);
    let up = m.group(root, [0.0, top + 0.7, back]);
    let lean = s.n("open").to_radians() - FRAC_PI_2;
    m.nodes[up].rot = Quat::from_rotation_x(-lean);
    let tall = d - 3.0;
    m.add(up, sheet_of(leaf(w, tall, corner, 3.5), lid, 1.0), body, [0.0, 0.0, -lid]);
    m.add(up, sheet_of(leaf(w - 1.6, tall - 1.6, corner - 0.8, 3.0), 0.3, 0.05), glass, [0.0, 0.8, -0.15]);
    let b = &s["bezel"];
    let (sw, sh) = (w - b.n("sides") * 2.0, tall - b.n("top") - b.n("bottom"));
    let (g, picture) = screen(&mut m, sw, sh, 1.0, None);
    let view = if b.n("corner") > 0.0 { flat(leaf(sw, sh, b.n("corner"), 0.6), sw, sh) } else { g };
    let shown = m.flat(up, view, picture, [0.0, b.n("bottom") + if b.n("corner") > 0.0 { 0.0 } else { sh / 2.0 }, 0.22]);
    let eye = m.group(up, [0.0, tall - b.n("top"), 0.0]);
    let mut middle = b.n("top") / 2.0;
    if let Some(n) = s.some("notch") {
        let (nw, nh) = (n.n("width"), n.n("height"));
        m.add(eye, sheet_of(leaf(nw, nh + 1.0, 0.3, 2.0), 0.14, 0.02), glass, [0.0, -nh, 0.2]);
        middle = -nh * 0.42;
    }
    let [rim, lens] = [mat("#17191D", 0.3, 0.3), varnish(mat("#0D1524", 0.08, 0.2), 1.0, 0.02)].map(|x| m.mat(x));
    m.add(eye, disc(1.9, 0.1, 0.03, 40).rx(FRAC_PI_2), rim, [0.0, middle, 0.32]);
    m.add(eye, disc(1.15, 0.1, 0.03, 32).rx(FRAC_PI_2), lens, [0.0, middle, 0.4]);
    let green = m.own(lamp());
    m.flat(eye, disc(0.6, 0.1, 0.03, 20).rx(FRAC_PI_2), green, [6.0, middle, 0.36]);

    let (sin, cos) = lean.sin_cos();
    let on_lid = |y: f32| [0.0, top + 0.7 + y * cos, back - y * sin];
    m.part("keys", Some([0.0, top + TALL, kz]), [0.0, 1.0, 0.3], vec![board]);
    m.part("camera", Some(on_lid(tall - b.n("top") + middle)), [0.0, 0.1, 1.0], vec![eye]);
    m.part("screen", Some(on_lid(b.n("bottom") + sh * 0.5)), [0.0, 0.1, 1.0], vec![shown]);
    if mics != root { let a = m.nodes[mics].pos; m.part("mics", Some([a.x, a.y, a.z]), [0.0, 1.0, 0.3], vec![mics]); }
    m.part("trackpad", Some([0.0, top, tz]), [0.0, 1.0, 0.3], vec![touch]);
    let mut made = Made::new(m, [-0.42, 1.08]);
    // `level` is the light of the keyboard, `on` the green light beside the camera.
    made.show = Box::new(move |m, s| {
        lit(m, true, Some(78.0), picture);
        m.color(shine, ink * (0.3 + 0.7 * (s.level.unwrap_or(60.0) / 100.0).clamp(0.0, 1.0).sqrt()));
        m.color(green, if s.on == Some(true) { tone("#4BE36B") } else { Vec3::splat(0.004) });
    });
    made
}
/// A picture on a flat shape, its lower edge at y = 0.
fn flat(outer: Vec<Vec2>, w: f32, h: f32) -> Geo { crease(extrude(&Line { outer, holes: vec![] }, 0.02, None)).uvs(|p| [p.x / w + 0.5, p.y / h]) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_keyboard_has_as_many_keys_as_the_maker_says() {
        assert_eq!(caps(276.0, 112.0).len(), 78);
        for r in ROWS { assert_eq!(r.iter().map(|k| k.1).sum::<f32>(), ACROSS); }
    }
}
