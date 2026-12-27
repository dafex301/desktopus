//! Controllers, built from a model file. Millimetres, x right, y up, z to you.
use crate::geo::{Geo, sheet, thread, turned};
use crate::ink::{self, Weight};
use crate::keyboard::hue;
use crate::make::*;
use crate::mouse::points;
use crate::plain::About;
use crate::solid::*;
use glam::{Quat, Vec2, Vec3, vec2, vec3};
use serde_json::Value;
use soft::{Kind, Material, Print, hex};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The numbers these buttons have in every list of buttons.
const SMALL: [(&str, usize); 4] = [("select", 10), ("start", 11), ("extra", 12), ("home", 13)];
const FRONT: [f32; 3] = [0.0, 1.0, 0.3];
const TOP: [f32; 3] = [0.0, 0.7, -0.7];
const BACK: [f32; 3] = [0.0, -1.0, 0.0];
/// How high the rims around the sticks are.
const RIM: f32 = 2.1;

/// A region of a part along the top edge, seen from above as (|x|, z).
#[derive(Clone, Copy)]
struct Area { x: f32, z: f32, w: f32, h: f32 }
fn area(v: &Value) -> Area { let [x, z] = v.xy("at"); Area { x, z: -z, w: v.n("width") / 2.0, h: v.n("height") / 2.0 } }

pub fn build(s: &Value, paint: &Value, about: &About) -> Made {
    // Parts the device has no buttons for stay away.
    let paddles = s.some("paddles").filter(|p| about.buttons > 18 && **p != Value::Bool(false));
    let extras = s.some("extra_bumpers").filter(|p| about.buttons > 20 && **p != Value::Bool(false));
    let (grip_from, grip_to) = (s["grips"].n("from"), s["grips"].n("to"));
    let (flat, deepest) = (-s.n("thickness"), -s["size"].n("depth"));
    let mut round: Vec<(Option<usize>, &Value)> = SMALL.iter().filter_map(|(name, id)| Some((Some(*id), s.some(name)?))).collect();
    round.extend(s.all("others").iter().map(|o| (o["id"].as_u64().map(|i| i as usize), o)));
    let outline = points(&s["outline"]);
    let mut around = outline.clone();
    around.extend(outline[1..].iter().rev().map(|[x, y]| [-x, *y]));
    let line = soft_loop(&around, 5);
    let bulge = |x: f32, y: f32| ease(grip_from, grip_to, x.abs()) * (1.0 - ease(-18.0, 46.0, y));
    let base = &Pillow::new(Puff {
        line: &line,
        top: &|x, y| -0.0009 * x * x - 0.0052 * (-8.0 - y).max(0.0).powi(2) * ease(20.0, 45.0, x.abs()),
        bottom: &|x, y| mix(flat, deepest, bulge(x, y)) + 0.004 * (-30.0 - y).max(0.0).powi(2),
        middle: &|x, y| mix(-15.0, -25.0, bulge(x, y) * 0.8 + 0.2 * ease(40.0, 70.0, x.abs())),
        round_top: &|x, _| mix(9.5, 20.0, ease(24.0, 62.0, x.abs())),
        round_bottom: &|x, y| mix(6.0, 19.0, (ease(30.0, 58.0, x.abs()) * (1.0 - ease(10.0, 46.0, y))).max(0.25 * ease(20.0, 50.0, x.abs()))),
        full_top: 2.5, full_bottom: 2.3, soft: 4,
    });

    let b = area(&s["bumpers"]);
    let e = extras.map(area);
    let mut t = area(&s["triggers"]);
    if let Some(e) = e {
        // The triggers make room for the extra bumpers.
        let (from, to) = ((t.x - t.w).max(e.x + e.w + 0.7), t.x + t.w);
        (t.x, t.w) = ((from + to) / 2.0, (to - from) / 2.0);
    }
    let bumper = |x: f32, z: f32| {
        let d = box2(x - b.x, z - b.z, b.w, b.h, 3.0);
        e.map_or(d, |e| smax(d, -box2(x - e.x + 3.0, z - e.z + 2.1, e.w + 3.7, e.h + 3.3, 1.2), 0.8))
    };
    let extra = |x: f32, z: f32| e.map_or(99.0, |e| box2(x - e.x, z - e.z, e.w, e.h, 1.9));
    let trigger = |x: f32, z: f32| box2(x - t.x, z - t.z, t.w, t.h, if e.is_some() { 3.6 } else { 4.0 });
    let lever = paddles.map(|p| (Vec2::from(p.xy("from")), Vec2::from(p.xy("to")), p.xy("radius")));
    let paddle = |x: f32, y: f32| lever.map_or(99.0, |(a, b, [r1, r2])| {
        // A round pad that narrows towards the middle.
        let (d, p) = (b - a, vec2(x, y) - a);
        let t = (p.dot(d) / d.length_squared()).clamp(0.0, 1.0);
        (p - d * t).length() - mix(r1, r2, t * t * (3.0 - 2.0 * t))
    });
    let (arm, dish, at_cross) = (s["dpad"].n("arm"), s["dpad"].n("dish"), s["dpad"].xy("at"));
    let cross = |x: f32, y: f32, grow: f32| smin(box2(x, y, 4.6 + grow, arm + grow, 1.1), box2(x, y, arm + grow, 4.6 + grow, 1.1), 0.5);
    // Where A, B, X and Y are, and what is on them.
    type Face = ([[f32; 2]; 4], [&'static str; 4], [&'static str; 4]);
    const UP: [f32; 2] = [0.0, 1.0];
    const DOWN: [f32; 2] = [0.0, -1.0];
    const LEFT: [f32; 2] = [-1.0, 0.0];
    const RIGHT: [f32; 2] = [1.0, 0.0];
    let (ways, texts, inks): Face = match about.labels {
        "xbox" => ([DOWN, RIGHT, LEFT, UP], ["A", "B", "X", "Y"], ["#7ad15b", "#ff5a4f", "#4fa8ff", "#ffd13b"]),
        "playstation" => ([DOWN, RIGHT, LEFT, UP], ["cross", "ring", "box", "peak"], ["#8db8ff", "#ff7d78", "#f19bd3", "#66dcb4"]),
        _ => ([RIGHT, DOWN, UP, LEFT], ["A", "B", "X", "Y"], ["#f4f4f4"; 4]),
    };
    let ([fx, fy], step) = (s["face"].xy("at"), s["face"].n("step"));
    let face = ways.map(|[x, y]| [fx + x * step, fy + y * step]);
    let mut holes: Vec<[f32; 4]> = face.iter().map(|[x, y]| [*x, *y, 5.5, 2.4]).collect();
    holes.extend(round.iter().map(|(_, o)| { let [x, y] = o.xy("at"); [x, y, o.n("radius") + if o.yes("ring") { 0.9 } else { 0.25 }, 1.1] }));
    let sticks = points(&s["sticks"]);
    let ([lx, ly], [rx, ry]) = (sticks[0], sticks[1]);
    let plain = |x: f32, y: f32, z: f32| {
        let d = base.at(x, y, z);
        if z < -14.0 || d > 9.0 { return d; }
        let r = (x - lx).hypot(y - ly).min((x - rx).hypot(y - ry));
        let side = (r - 12.7 - (RIM - z) * 1.25) / 1.6;
        if r > 46.0 || side > d + 6.0 { return d; }
        smin(d, smax(smax(z - RIM, side, 1.6), 4.0 - base.edge(x, y), 9.0), 6.0)
    };
    let plain = &plain;
    let lights = s.yes("stick_lights");
    let (well, profile, edge_top) = (if lights { 11.5 } else { 10.4 }, s.some("profile_button").map(pair), outline[0][1]);
    let touch = s.some("touchpad").map(|t| { let [x, y] = t.xy("at"); [x, y, t.n("width") / 2.0, t.n("height") / 2.0] });
    let body = |x: f32, y: f32, z: f32| {
        let skin = plain(x, y, z);
        if !(-9.0..=3.0).contains(&skin) { return skin; }
        let mut d = skin;
        if z > -13.0 {
            let r = (x - lx).hypot(y - ly).min((x - rx).hypot(y - ry));
            if r < 16.0 { return smax(d, -(r - well).max(RIM - 1.1 - z).min((r - 9.7).max(-11.0 - z)), 0.5); }
            if skin < -5.0 { return d; }
            for h in &holes { let far = (x - h[0]).hypot(y - h[1]) - h[2]; if far < 2.0 { d = smax(d, -far.max(-skin - h[3]), 0.4); } }
            let (cx, cy) = (x - at_cross[0], y - at_cross[1]);
            if cx.abs() < 18.0 && cy.abs() < 18.0 {
                if dish > 0.0 { d = smax(d, -((cx.hypot(cy) - dish) * 0.35).max(-skin - 0.75), 1.2); }
                d = smax(d, -cross(cx, cy, 0.4).max(-skin - 4.0), 0.9);
            }
            if let Some([a, b]) = profile { d = smax(d, -box2(x - a, y - b, 3.9, 2.3, 2.3).max(-skin - 0.9), 0.3); }
            if let Some([a, b, w, h]) = touch { d = smax(d, -(box2(x - a, y - b, w, h, 3.0).abs() - 0.25).max(-skin - 0.8), 0.3); }
        }
        if skin < -5.0 { return d; }
        let a = x.abs();
        if y > edge_top - 20.0 {
            d = smax(d, -(bumper(a, z) - 0.5).max(-skin - 3.0), 1.0);
            d = smax(d, -(trigger(a, z) - 0.6).max(-skin - 3.6), 1.0);
            if e.is_some() { d = smax(d, -(extra(a, z) - 0.5).max(-skin - 3.0), 1.0); }
            if a < 7.0 { d = smax(d, -box2(x, z + 17.3, 4.7, 1.55, 1.5).max(-skin - 4.0), 0.3); }
        }
        if lever.is_some() && z < -18.0 { d = smax(d, -(paddle(a, y) - 0.45).max(-skin - 1.3), 1.0); }
        d
    };
    let (low, high) = line.iter().fold((Vec2::MAX, Vec2::MIN), |(a, b), p| (a.min(*p), b.max(*p)));
    // Shoulder parts follow the body, a little proud of it.
    let solid_bumper = |x: f32, y: f32, z: f32| { let p = plain(x, y, z); smax(smax(p - 2.2, bumper(x.abs(), z), 2.2), -2.5 - p, 1.0) };
    let lip = curve(vec![[-43.0, 0.6], [-38.0, -0.9], [-31.0, -1.4], [-24.0, 0.0], [-20.0, 1.5]]);
    let solid_trigger = |x: f32, y: f32, z: f32| {
        let a = x.abs();
        let e = base.edge(a, y);
        smax(smax(-e - lip(z - t.z - 32.0) - 0.8, trigger(a, z), 2.4), e - 4.2 + (z - t.z - 10.0) * 0.06, 1.4)
    };
    let solid_extra = |x: f32, y: f32, z: f32| { let p = plain(x, y, z); smax(smax(p - 1.9, extra(x.abs(), z), 1.8), -2.5 - p, 1.0) };
    let solid_paddle = |x: f32, y: f32, z: f32| {
        let (a, p) = (x.abs(), plain(x, y, z));
        smax(smax(p - 1.5 - 0.09 * (a - 30.0).clamp(0.0, 24.0), paddle(a, y), 1.8), -2.0 - p, 0.8)
    };
    // The cross is one piece that rocks. Each arm can be picked by itself.
    let solid_cross = |x: f32, y: f32, z: f32| {
        let r = x.hypot(y);
        let roof = 2.35 + 0.0075 * r * r - 0.9 * (1.0 - ease(1.6, 3.6, r));
        smax(smax(cross(x, y, 0.0), z - roof, 0.9), -5.0 - z, 0.3)
    };
    let room = |p: Area, y0: f32, y1: f32| [p.x - p.w - 2.5, edge_top + y0, p.z - p.h - 3.0, p.x + p.w + 2.5, edge_top + y1, p.z + p.h + 3.5];
    let mut made: [Geo; 6] = Default::default();
    {
        let [whole, bump, pull, more, back, rock] = &mut made;
        rayon::scope(|r| {
            r.spawn(|_| *whole = mesh(body, [low.x - 3.0, low.y - 3.0, deepest - 3.0, high.x + 3.0, high.y + 3.0, RIM + 3.0], 0.66));
            r.spawn(|_| *bump = mesh(solid_bumper, room(b, -20.0, 7.6), 0.6));
            r.spawn(|_| *pull = mesh(solid_trigger, room(t, -22.0, 9.6), 0.6));
            r.spawn(|_| if let Some(e) = e { *more = mesh(solid_extra, room(e, -16.0, 7.6), 0.5); });
            r.spawn(|_| if let Some((a, b, [r1, r2])) = lever {
                *back = mesh(solid_paddle, [(a.x - r1).min(b.x - r2) - 3.0, (a.y - r1).min(b.y - r2) - 4.0, deepest - 7.0, (a.x + r1).max(b.x + r2) + 4.0, (a.y + r1).max(b.y + r2) + 4.0, -24.0], 0.65);
            });
            r.spawn(|_| *rock = mesh(solid_cross, [-15.0, -15.0, -6.0, 15.0, 15.0, 6.0], 0.42));
        });
    }
    let [whole, bump, pull, more, back, rocker] = made;

    let mut m = Make::new();
    m.nodes[ROOT].rot = Quat::from_rotation_x(0.3 - FRAC_PI_2);
    let shell = m.mat(matter(&paint["body"], 0.56));
    let keys = m.mat(matter(&paint["key"], 0.5));
    let deep = m.mat(mat("#060606", 0.8, 0.0));
    let ringed = m.mat(matter(&paint["ring"], 0.4));
    let mark = color(&paint["mark"]);
    m.add(ROOT, whole, shell, [0.0; 3]);
    let height = |x: f32, y: f32| hit(plain, vec3(x, y, 14.0), Vec3::NEG_Z, 200.0).map_or(0.0, |p| p.z);
    // Left first in every pair of button numbers, the right one is its mirror. `hang`: where the axle is.
    let both = |m: &mut Make, ids: [usize; 2], g: Geo, side: [f32; 3], hang: [f32; 3]| {
        [(ids[0], g.mirrored()), (ids[1], g)].map(|(id, g)| { let n = m.group(ROOT, hang); m.add(n, g, keys, hang.map(|v| -v)); m.part(id.to_string(), None, side, vec![n]); n })
    };
    let stamp = |m: &mut Make, nodes: [usize; 2], solid: &(dyn Fn(f32, f32, f32) -> f32 + Sync), text: &Value, x: f32, z: f32, w: f32, hang: [f32; 3]| for (i, n) in nodes.into_iter().enumerate() {
        let g = sticker(|x: f32, y: f32, z: f32| solid(x, y, z), vec3(if i == 0 { -x } else { x }, 75.0, z), Vec3::X, Vec3::NEG_Z, Vec3::NEG_Y, w, w * 0.6);
        m.stick(n, g, ink::letters(text[i].as_str().unwrap_or(""), 0.74, Weight::Medium, 160, 96), mark, hang.map(|v| -v));
    };
    let text = &s["shoulder_text"];
    let bumpers = both(&mut m, [4, 5], bump, TOP, [0.0; 3]);
    stamp(&mut m, bumpers, &solid_bumper, &text["bumpers"], b.x + 6.0, b.z + 0.7, 9.0, [0.0; 3]);
    // Triggers swing around an axle near the front.
    const AXLE: [f32; 3] = [0.0, 41.0, -21.0];
    let pulls = both(&mut m, [6, 7], pull, TOP, AXLE);
    stamp(&mut m, pulls, &solid_trigger, &text["triggers"], t.x + if e.is_some() { 0.0 } else { 2.5 }, t.z + 0.5, 9.5, AXLE);
    let more = e.map(|e| { let n = both(&mut m, [20, 21], more, TOP, [0.0; 3]); stamp(&mut m, n, &solid_extra, &text["extra_bumpers"], e.x, e.z, 5.4, [0.0; 3]); n });
    let back = lever.map(|_| both(&mut m, [19, 18], back, BACK, [0.0; 3]));

    // Sticks, with the light ring in the rim.
    let (skirt, neck, rubber) = (m.mat(gloss("#1c1c1c")), m.mat(matter(&paint["neck"], 0.4)), m.mat(matter(&paint["stick"], 0.6)));
    let caps = [0, 1].map(|n| {
        let [x, y] = sticks[n];
        m.add(ROOT, turned(&[[9.9, RIM - 0.6], [9.6, RIM - 1.6], [9.5, -8.0], [6.0, -9.5], [0.01, -9.5]], 40), deep, [x, y, 0.0]);
        let tilt = m.group(ROOT, [x, y, -5.0]);
        const UP: [f32; 3] = [0.0, 0.0, 5.0];
        m.add(tilt, turned(&[[8.6, -7.0], [8.2, -3.2], [6.6, -0.6], [4.6, 0.6], [4.3, 1.2], [0.01, 1.2]], 40), skirt, UP);
        m.add(tilt, turned(&[[4.5, 0.5], [4.5, 6.6]], 36), neck, UP);
        m.add(tilt, turned(&[[4.4, 6.1], [8.2, 6.3], [8.75, 7.0], [8.9, 7.8], [8.7, 8.8], [8.1, 9.6], [7.3, 9.9], [6.7, 9.75], [6.2, 9.4], [3.5, 9.15], [0.01, 9.05]], 72), rubber, UP);
        m.part((8 + n).to_string(), None, FRONT, vec![tilt]);
        tilt
    });

    let mut pieces = rocker.split(|p| if p.x.abs().max(p.y.abs()) < 4.4 { 0 } else if p.x.abs() > p.y.abs() { if p.x > 0.0 { 17 } else { 16 } } else if p.y > 0.0 { 14 } else { 15 });
    let rock = m.group(ROOT, [at_cross[0], at_cross[1], height(at_cross[0], at_cross[1]) - if dish > 0.0 { 0.4 } else { 0.0 }]);
    let black = m.mat(matter(&paint["dpad"], 0.36));
    m.add(rock, pieces.remove(&0).unwrap_or_default(), black, [0.0; 3]);
    for (id, turn) in [(14, 0.0f32), (15, PI), (16, FRAC_PI_2), (17, -FRAC_PI_2)] {
        let (uy, ux) = turn.sin_cos();
        let at = arm * 0.68;
        let n = m.group(rock, [0.0; 3]);
        m.add(n, pieces.remove(&id).unwrap_or_default(), black, [0.0; 3]);
        m.stick(n, sticker(solid_cross, vec3(-uy * at, ux * at, 9.0), vec3(ux, uy, 0.0), vec3(-uy, ux, 0.0), Vec3::NEG_Z, 5.6, 5.6), ink::icon("arrow", 5.0), "#3b3b3b", [0.0; 3]);
        m.part(id.to_string(), None, FRONT, vec![n]);
    }

    // Face buttons: glossy domes with the letter under the gloss.
    let dome = m.geo(turned(&[[5.15, -3.0], [5.15, 1.5], [4.95, 2.05], [4.4, 2.4], [3.2, 2.75], [1.6, 2.95], [0.01, 3.0]], 48));
    // Buttons that go down: node, name, rest, how far.
    let mut press: Vec<(usize, String, f32, f32)> = vec![];
    for (i, [x, y]) in face.into_iter().enumerate() {
        let map = Some(m.print(ink::face(texts[i], inks[i], color(&paint["face"]))));
        let own = m.mat(Material { map, ..gloss("#ffffff") });
        let z = height(x, y) - 0.4;
        let n = m.again(ROOT, dome, own, [x, y, z]);
        m.part(i.to_string(), None, FRONT, vec![n]);
        press.push((n, format!("p{i}"), z, 1.5));
    }
    // The small buttons in the middle.
    for (id, o) in round {
        let ([x, y], r, sign) = (o.xy("at"), o.n("radius"), o["icon"].as_str().unwrap_or("none"));
        let z = height(x, y);
        let n = m.group(ROOT, [x, y, z]);
        m.add(n, turned(&[[r, -1.5], [r, 0.35], [r - 0.3, 0.68], [r - 0.8, 0.8], [0.01, 0.9]], 40), keys, [0.0; 3]);
        if sign != "none" { m.stick(n, turned(&[[r * 0.92, 0.0], [0.01, 0.0]], 24), ink::icon(sign, if sign == "grid" { 11.0 } else { 6.0 }), mark, [0.0, 0.0, 0.95]); }
        if let Some(id) = id { m.part(id.to_string(), None, FRONT, vec![n]); press.push((n, format!("p{id}"), z, 0.6)); }
        if o.yes("ring") { m.add(ROOT, turned(&[[r + 0.85, 0.05], [r + 0.8, 0.3], [r + 0.15, 0.35], [r + 0.1, -1.0]], 40), ringed, [x, y, z]); }
    }
    let dot = m.geo(turned(&[[0.85, 0.06], [0.01, 0.08]], 16));
    for [x, y] in points(&s["leds"]) { m.again(ROOT, dot, ringed, [x, y, height(x, y)]); }
    if let Some([x, y]) = profile {
        let pill = |x: f32, y: f32, z: f32| smax(box2(x, y, 3.65, 2.05, 2.05), z.abs() - 1.1, 0.7);
        m.add(ROOT, mesh(pill, [-5.0, -3.5, -2.0, 5.0, 3.5, 2.0], 0.35), keys, [x, y, height(x, y) - 0.4]);
    }

    // Along the top edge: the cable socket.
    let socket = |x: f32, y: f32, z: f32| (box2(x, z, 4.4, 1.35, 1.3).abs() - 0.22).max(y.abs() - 1.5);
    let steel = m.mat(mat("#b9bdc4", 0.3, 1.0));
    m.add(ROOT, mesh(socket, [-6.0, -2.0, -3.0, 6.0, 2.0, 3.0], 0.28), steel, [0.0, edge_top - 1.9, -17.3]);
    m.add(ROOT, sheet([[-4.4, 1.4], [4.4, 1.4], [4.4, -1.4], [-4.4, -1.4]].map(|[x, z]| vec3(x, 0.0, z)).to_vec(), vec![], vec![0, 1, 2, 0, 2, 3]), deep, [0.0, edge_top - 2.9, -17.3]);
    let whole = |x: f32, y: f32, z: f32| base.at(x, y, z);
    details(&mut m, s.all("details"), &[
        Side { name: "front", solid: plain, from: |a, b| vec3(a, b, 40.0), into: Vec3::NEG_Z, up: Vec3::Y },
        Side { name: "back", solid: &whole, from: |a, b| vec3(-a, b, -120.0), into: Vec3::Z, up: Vec3::Y },
        Side { name: "top", solid: &whole, from: |a, b| vec3(a, 120.0, -b), into: Vec3::NEG_Y, up: Vec3::NEG_Z },
    ], paint, ROOT);

    // The seam between the front and the back shell.
    let run: Vec<Vec3> = (0..line.len()).filter_map(|i| {
        let p = line[i];
        if p.y > 36.0 || p.x.hypot(p.y - 10.0) < 1.0 { return None; }
        // Start outside and walk in, square to the outline.
        let d = line[(i + line.len() - 1) % line.len()] - line[(i + 1) % line.len()];
        let n = vec3(d.y, -d.x, 0.0).normalize();
        hit(plain, p.extend(-22.0 + 0.12 * p.y) + n * 8.0, -n, 30.0)
    }).collect();
    if run.len() > 4 { let seam = m.mat(matter(&paint["seam"], 0.9)); m.add(ROOT, thread(&run, 0.17), seam, [0.0; 3]); }

    // Light rings: the colours of the chosen mode. A picture runs around the stick, and out from it.
    let blank = || Print::new(1, 1, vec![[0; 4]]);
    let (ring_map, shine_map) = (m.print(blank()), m.print(blank()));
    let (ring, shine) = (m.own(Material { map: Some(ring_map), ..lamp() }), m.own(Material { kind: Kind::Halo, map: Some(shine_map), color: Vec3::ONE, ..Default::default() }));
    const AROUND: u32 = 96;
    let mut shines = vec![];
    if lights { for [x, y] in sticks {
        let mut g = turned(&[[11.35, RIM - 0.5], [11.2, RIM - 0.15], [10.6, RIM - 0.05], [9.95, RIM - 0.3], [9.8, RIM - 1.2]], AROUND);
        for (i, uv) in g.uv.iter_mut().enumerate() { *uv = [(i as u32 % (AROUND + 1)) as f32 / AROUND as f32, 0.5]; }
        m.flat(ROOT, g, ring, [x, y, 0.0]);
        let (mut pos, mut uv, mut idx) = (vec![], vec![], vec![]);
        for j in 0..=7u32 { for i in 0..=AROUND {
            let (sin, cos) = (i as f32 / AROUND as f32 * TAU).sin_cos();
            let r = 11.4 + (j as f32 / 7.0).powf(1.3) * 9.0;
            pos.push(hit(plain, vec3(x + cos * r, y + sin * r, 8.0), Vec3::NEG_Z, 200.0).unwrap_or(vec3(x, y, 0.0)) + Vec3::Z * 0.12);
            uv.push([i as f32 / AROUND as f32, 1.0 - j as f32 / 7.0]);
            if j > 0 && i < AROUND { let o = j * (AROUND + 1) + i; idx.extend([o - AROUND - 1, o + 1, o - AROUND, o - AROUND - 1, o, o + 1]); }
        } }
        shines.push(m.flat(ROOT, sheet(pos, uv, idx), shine, [0.0; 3]));
    } }
    let resting = hex(color(&paint["ring"])).unwrap_or(Vec3::ONE) * 0.8;
    m.stand([3.1, f32::INFINITY]);

    let mut made = Made::new(m, [0.38, 0.8]);
    made.rest = made.make.parts.iter().map(|p| format!("p{}", p.id)).chain(["lx", "ly", "rx", "ry"].map(String::from)).collect();
    let shown = std::sync::Mutex::new(None);
    made.show = Box::new(move |m, s| {
        let mode = s.light.as_deref().filter(|m| !m.is_empty()).unwrap_or("Off").to_lowercase();
        let mut shown = shown.lock().unwrap();
        if shines.is_empty() || shown.as_ref() == Some(&mode) { return; }
        let lit = !mode.contains("off");
        // The colour as a picture has it, and how strong it is.
        let at = |a: f32| if mode.contains("rainbow") || mode.contains("custom") { (hue(a / TAU, 1.0, 0.55), 1.0) } else if mode.contains("fire") { (hue(0.075 + 0.035 * (a * 3.0 + 1.0).sin(), 1.0, 0.56), 1.0) } else if mode.contains("trac") { (hue(0.55, 1.0, 0.55), 0.35 + 0.65 * (0.5 + 0.5 * (a - 0.9).cos())) } else { (soft::encode(resting), 0.0) };
        let byte = |c: Vec3, a: f32| { let c = (c * a * 255.0 + 0.5).to_array().map(|v| v.clamp(0.0, 255.0) as u8); [c[0], c[1], c[2], 255] };
        let place = |i: usize| ((i % 128) as f32 + 0.5) / 128.0 * TAU;
        m.model.prints[ring_map as usize] = Print::new(128, 4, (0..512).map(|i| { let (c, s) = at(place(i)); byte(if lit { soft::encode(soft::decode(c) * (0.45 + s * 0.75)) } else { c }, 1.0) }).collect());
        m.model.prints[shine_map as usize] = Print::new(128, 32, (0..4096).map(|i| { let (c, s) = at(place(i)); byte(c, if lit { s * 0.62 * (1.0 - ((i / 128) as f32 + 0.5) / 32.0).powf(2.2) } else { 0.0 }) }).collect());
        for n in &shines { m.node(*n).shown = lit; }
        *shown = Some(mode);
    });
    made.pose = Box::new(move |m, v| {
        for (n, id, z, by) in &press { m.node(*n).pos.z = z - by * v.at(id); }
        for (i, n) in caps.iter().enumerate() {
            let (x, y) = if i == 1 { (v.at("rx"), v.at("ry")) } else { (v.at("lx"), v.at("ly")) };
            let n = m.node(*n);
            n.rot = Quat::from_rotation_x(y * 0.3) * Quat::from_rotation_y(x * 0.3);
            n.pos.z = -5.0 - 1.1 * v.at(["p8", "p9"][i]);
        }
        m.node(rock).rot = Quat::from_rotation_x((v.at("p15") - v.at("p14")) * 0.09) * Quat::from_rotation_y((v.at("p17") - v.at("p16")) * 0.09);
        for (i, n) in bumpers.iter().enumerate() { m.node(*n).pos.y = -1.1 * v.at(["p4", "p5"][i]); }
        for (i, n) in pulls.iter().enumerate() { m.node(*n).rot = Quat::from_rotation_x(-0.24 * v.at(["p6", "p7"][i])); }
        for (i, n) in more.iter().flatten().enumerate() { m.node(*n).pos.y = -v.at(["p20", "p21"][i]); }
        for (i, n) in back.iter().flatten().enumerate() { m.node(*n).pos.z = 1.1 * v.at(["p19", "p18"][i]); }
    });
    made
}
