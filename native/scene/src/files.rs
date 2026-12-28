//! 3D models are data: ui/models/<id>.json. This file knows the plain bodies, every field a model file may hold,
//! and how a file changes the model it extends. docs/adding-a-3d-model.md explains the fields.
use desktopus_core::store::Store;
use serde_json::{Map, Value, json};
use std::sync::LazyLock;

/// Bodies for devices without their own model. All sizes in millimetres.
pub(crate) static BODIES: LazyLock<Value> = LazyLock::new(|| serde_json::from_str(include_str!("../assets/bodies.json")).unwrap());
const SHIPPED: [(&str, &str); 10] = [
    ("8bitdo-ultimate-2", include_str!("../../../ui/models/8bitdo-ultimate-2.json")), ("aoc-24g4", include_str!("../../../ui/models/aoc-24g4.json")), ("aoc-u27g4xm", include_str!("../../../ui/models/aoc-u27g4xm.json")),
    ("example-office-mouse", include_str!("../../../ui/models/example-office-mouse.json")), ("focusrite-scarlett-solo-3", include_str!("../../../ui/models/focusrite-scarlett-solo-3.json")),
    ("macbook-pro-14", include_str!("../../../ui/models/macbook-pro-14.json")), ("obsbot-meet-2", include_str!("../../../ui/models/obsbot-meet-2.json")), ("rode-nt-usb-mini", include_str!("../../../ui/models/rode-nt-usb-mini.json")),
    ("vortexseries-ignix-f7", include_str!("../../../ui/models/vortexseries-ignix-f7.json")), ("wobkey-rainy-75", include_str!("../../../ui/models/wobkey-rainy-75.json")),
];

/// A shipped or own model file by its id.
pub fn file(id: &str) -> Option<Value> {
    Store::system().models().into_iter().find(|m| m.id == id).and_then(|m| serde_json::from_str(&m.text).ok()).or_else(|| shipped(id))
}
/// Only a shipped one.
pub fn shipped(id: &str) -> Option<Value> { SHIPPED.iter().find(|m| m.0 == id).map(|m| serde_json::from_str(m.1).unwrap()) }
/// What is wrong with a file, in plain words. Empty when it can be used.
pub fn check(file: &Value) -> Vec<String> { check_as(file, None) }
/// Whether it can be used with the files it extends, for this kind of device.
pub fn usable(id: &str, of: &dyn Fn(&str) -> Option<Value>, kind: &str) -> Result<(), String> { load(id, of, Some(kind)).map(|_| ()) }

/// What a field may hold. A length names the side of `size` it belongs to: a new size stretches everything along it.
enum Rule {
    Num(f64, f64, &'static str), Each(Vec<Rule>), List(Box<Rule>, usize, usize, /** each further from the front than the one before */ bool), One(&'static [&'static str]), Text(usize), Key, Color,
    /// True: the name of a paint of the finish will do too.
    Paint(bool), Bool, Fields(Fields), /** Or null, to leave the part out. */ Off(Box<Rule>),
}
use Rule::*;
type Fields = Vec<(&'static str, Rule)>;
const fn num(min: f64, max: f64) -> Rule { Num(min, max, "") }
const fn len(min: f64, max: f64, axis: &'static str) -> Rule { Num(min, max, axis) }
fn pair(a: Rule, b: Rule) -> Rule { Each(vec![a, b]) }
fn list(of: Rule, least: usize, most: usize) -> Rule { List(Box::new(of), least, most, false) }
fn off(r: Rule) -> Rule { Off(Box::new(r)) }
fn keys() -> Rule { list(Key, 0, 120) }
const KINDS: &[&str] = &["mouse", "controller", "keyboard", "webcam", "mic", "monitor", "interface", "laptop"];
const L: &str = "length";
const W: &str = "width";
const H: &str = "height";
const D: &str = "depth";

fn sides(kind: &str) -> Option<&'static [&'static str]> {
    match kind { "mouse" => Some(&["top", "underside", "left", "right"]), "controller" => Some(&["front", "back", "top"]), "keyboard" => Some(&["top"]), _ => None }
}
fn finish(kind: &str) -> Fields {
    let (paints, inks): (&[&str], &[&str]) = match kind {
        "mouse" => (&["body", "side", "base", "feet", "wheel", "rim", "accent"], &[]),
        "controller" => (&["body", "key", "ring", "seam", "stick", "neck", "dpad", "accent"], &["mark", "face"]),
        "keyboard" => (&["frame", "cap", "modifier", "accent", "inlay"], &["ink", "ink_modifier", "ink_accent"]),
        "webcam" => (&["body", "lens", "ring", "clip"], &[]),
        "mic" => (&["body", "grille", "stand", "knob"], &["mark"]),
        "monitor" => (&["body", "back", "stand", "foot", "accent"], &[]),
        "laptop" => (&["body", "well", "key", "trackpad"], &["ink"]),
        _ => (&["body", "front", "knob", "cap"], &["mark"]),
    };
    let mut all: Fields = paints.iter().map(|n| (*n, Paint(false))).chain(inks.iter().map(|n| (*n, Color))).collect();
    if kind == "keyboard" { all.push(("accents", keys())); }
    all
}
fn fields(kind: &str) -> Fields {
    let line = |a, b| List(Box::new(pair(len(0.0, 200.0, L), len(0.0, 100.0, a))), b, 40, true);
    let thumb = || off(Fields(vec![("at", len(5.0, 160.0, L)), ("height", len(3.0, 70.0, H)), ("length", len(4.0, 50.0, L)), ("width", num(2.0, 25.0)), ("tilt", num(-60.0, 60.0))]));
    let spot = || pair(len(-110.0, 110.0, W), len(-100.0, 100.0, H));
    let on = || pair(len(-250.0, 250.0, W), len(-80.0, 80.0, H));
    let small = || vec![("at", spot()), ("radius", num(1.0, 10.0)), ("icon", One(&["none", "minus", "plus", "square", "star", "grid", "home", "view", "menu", "up", "bar", "tall"]))];
    let shoulder = || Fields(vec![("at", pair(len(10.0, 100.0, W), len(0.0, 80.0, D))), ("width", len(4.0, 70.0, W)), ("height", len(3.0, 40.0, D))]);
    let words = || pair(Text(4), Text(4));
    let mut all = match kind {
        "mouse" => vec![
            ("size", Fields(vec![(L, num(60.0, 180.0)), (W, num(35.0, 110.0)), (H, num(15.0, 90.0))])),
            ("outline", line(W, 5)), ("left_outline", off(line(W, 5))), ("profile", line(H, 4)), ("waist", line(H, 2)),
            ("roundness", num(0.4, 1.6)), ("lean", num(-15.0, 15.0)),
            ("buttons", Fields(vec![("length", len(25.0, 140.0, L)), ("bend", num(-20.0, 20.0)), ("sides", line(H, 2))])),
            ("spine", len(0.0, 30.0, W)),
            ("wheel", Fields(vec![("at", len(8.0, 80.0, L)), ("radius", num(5.0, 18.0)), ("height", len(5.0, 60.0, H)), ("width", num(3.0, 16.0))])),
            ("side_front", thumb()), ("side_back", thumb()),
            ("dpi", off(Fields(vec![("on", One(&["top", "underside"])), ("at", len(5.0, 160.0, L)), ("across", len(-40.0, 40.0, W)), ("width", num(2.0, 25.0)), ("length", num(2.0, 30.0))]))),
            ("light", off(Fields(vec![("at", len(1.0, 170.0, L)), ("width", num(0.5, 20.0)), ("length", num(0.5, 20.0))]))),
            ("underside", Fields(vec![("front_foot", len(8.0, 80.0, L)), ("back_foot", len(40.0, 170.0, L)), ("sensor", len(20.0, 140.0, L)), ("receiver", off(len(20.0, 160.0, L))), ("switch", Bool)])),
        ],
        "controller" => vec![
            ("size", Fields(vec![(W, num(80.0, 220.0)), (H, num(50.0, 180.0)), (D, num(40.0, 90.0))])),
            ("outline", list(pair(len(0.0, 110.0, W), len(-100.0, 100.0, H)), 8, 40)),
            ("thickness", len(24.0, 70.0, D)), ("grips", Fields(vec![("from", len(5.0, 90.0, W)), ("to", len(15.0, 105.0, W))])),
            ("sticks", pair(spot(), spot())), ("stick_lights", Bool),
            ("dpad", Fields(vec![("at", spot()), ("arm", num(7.0, 18.0)), ("dish", num(0.0, 20.0))])),
            ("face", Fields(vec![("at", spot()), ("step", num(8.0, 16.0))])),
            ("select", off(Fields(small()))), ("start", off(Fields(small()))), ("extra", off(Fields(small()))), ("home", off(Fields(small().into_iter().chain([("ring", Bool)]).collect()))),
            ("others", list(Fields(small()), 0, 8)), ("profile_button", off(spot())), ("leds", list(spot(), 0, 12)),
            ("touchpad", off(Fields(vec![("at", spot()), ("width", len(10.0, 90.0, W)), ("height", len(8.0, 60.0, H))]))),
            ("bumpers", shoulder()), ("triggers", shoulder()), ("extra_bumpers", off(shoulder())),
            ("paddles", off(Fields(vec![("from", spot()), ("to", spot()), ("radius", pair(num(2.0, 16.0), num(2.0, 16.0)))]))),
            ("shoulder_text", Fields(vec![("bumpers", words()), ("triggers", words()), ("extra_bumpers", words())])),
        ],
        "keyboard" => vec![
            ("case", Fields(vec![("sides", num(1.0, 60.0)), ("back", num(1.0, 90.0)), ("front", num(1.0, 90.0)), ("corner", num(0.5, 30.0)), ("thickness", num(5.0, 40.0)), ("rim", num(-2.0, 12.0)), ("tilt", num(0.0, 15.0))])),
            ("caps", Fields(vec![("rows", list(pair(num(2.0, 16.0), num(-0.4, 0.4)), 6, 6)), ("taper", pair(num(0.3, 4.0), num(0.3, 4.0))), ("hollow", num(-1.0, 2.0))])),
            ("cable", off(num(6.0, 500.0))), ("modifiers", off(keys())), ("accents", keys()),
        ],
        "webcam" => vec![
            ("size", Fields(vec![(W, num(20.0, 200.0)), (H, num(15.0, 120.0)), (D, num(8.0, 120.0))])), ("corner", num(1.0, 60.0)),
            ("lens", Fields(vec![("at", on()), ("radius", num(3.0, 40.0)), ("length", len(0.5, 40.0, D))])),
            ("light", Fields(vec![("at", on()), ("width", num(0.8, 40.0)), ("height", num(0.8, 20.0))])), ("mics", list(on(), 0, 8)),
            ("clip", off(Fields(vec![("width", len(10.0, 120.0, W)), ("height", num(5.0, 60.0))]))),
        ],
        "mic" => vec![
            ("size", Fields(vec![(W, num(20.0, 160.0)), (H, num(40.0, 320.0)), (D, num(20.0, 160.0))])), ("standing", len(60.0, 450.0, H)), ("corner", num(2.0, 80.0)), ("grille", len(10.0, 250.0, H)),
            ("knob", Fields(vec![("height", len(3.0, 200.0, H)), ("radius", num(2.0, 25.0))])), ("foot", Fields(vec![("radius", num(20.0, 120.0)), ("thickness", num(3.0, 30.0))])), ("bow", Fields(vec![("height", len(10.0, 200.0, H)), ("width", num(4.0, 40.0))])),
        ],
        "monitor" => vec![
            ("size", Fields(vec![(W, num(250.0, 1400.0)), (H, num(150.0, 800.0)), (D, num(15.0, 200.0))])), ("standing", len(180.0, 1100.0, H)), ("corner", num(1.0, 30.0)),
            ("bezel", Fields(vec![("sides", num(1.0, 40.0)), ("top", num(1.0, 40.0)), ("bottom", num(1.0, 60.0))])), ("buttons", num(0.0, 8.0)),
            ("stand", Fields(vec![("shape", One(&["plate", "legs"])), ("width", num(15.0, 200.0)), ("depth", num(10.0, 120.0)), ("length", num(60.0, 400.0)), ("spread", num(5.0, 600.0)), ("thick", num(5.0, 80.0)), ("accent", num(0.0, 300.0)),
                ("window", off(Fields(vec![("at", pair(num(-60.0, 60.0), num(0.0, 400.0))), ("width", num(6.0, 80.0)), ("height", num(6.0, 150.0))])))])),
        ],
        "laptop" => vec![
            ("size", Fields(vec![(W, num(200.0, 450.0)), (H, num(8.0, 40.0)), (D, num(150.0, 350.0))])), ("corner", num(2.0, 30.0)), ("lid", num(2.0, 12.0)), ("feet", num(0.2, 5.0)), ("open", num(70.0, 150.0)), ("dip", num(0.0, 150.0)),
            ("keyboard", Fields(vec![("width", len(150.0, 420.0, W)), ("depth", len(60.0, 180.0, D)), ("from_back", len(3.0, 120.0, D))])),
            ("trackpad", Fields(vec![("width", len(40.0, 220.0, W)), ("depth", len(30.0, 150.0, D)), ("from_front", len(1.0, 60.0, D))])),
            ("speakers", off(Fields(vec![("width", num(2.0, 60.0)), ("depth", len(10.0, 200.0, D)), ("across", len(60.0, 220.0, W))]))),
            ("bezel", Fields(vec![("sides", num(1.0, 40.0)), ("top", num(1.0, 40.0)), ("bottom", num(1.0, 60.0)), ("corner", num(0.0, 20.0))])), ("notch", off(Fields(vec![("width", num(5.0, 120.0)), ("height", num(2.0, 15.0))]))),
            ("ports", list(Fields(vec![("side", One(&["left", "right"])), ("from_back", len(3.0, 340.0, D)), ("width", num(1.0, 60.0)), ("height", num(1.0, 20.0))]), 0, 20)),
        ],
        _ => vec![
            ("size", Fields(vec![(W, num(60.0, 500.0)), (H, num(20.0, 150.0)), (D, num(40.0, 350.0))])), ("corner", num(1.0, 30.0)), ("rim", num(0.5, 10.0)),
            ("controls", list(Fields(vec![("type", One(&["xlr", "jack", "knob", "button", "light", "line"])), ("name", Text(20)), ("label", Text(16)), ("at", on()), ("radius", num(0.5, 25.0))]), 0, 40)),
        ],
    };
    if let Some(sides) = sides(kind) {
        all.push(("details", list(Fields(vec![("on", One(sides)), ("at", pair(num(-300.0, 300.0), num(-150.0, 150.0))), ("size", pair(num(0.3, 200.0), num(0.3, 120.0))), ("corner", num(0.0, 60.0)), ("height", num(0.05, 40.0)), ("paint", Paint(true))]), 0, 24)));
    }
    all
}
fn is_hex(v: &Value) -> bool { v.as_str().is_some_and(|c| soft::hex(c).is_some()) }
fn is_id(id: &str) -> bool { !id.is_empty() && id.split('-').all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())) }

type Out<'a> = &'a mut Vec<String>;
fn look(value: &Value, rule: &Rule, path: &str, out: Out, finish: &Fields, more: &str) {
    let mut say = |problem: String| out.push(format!("{path} {problem}"));
    match rule {
        Off(r) => if !value.is_null() { look(value, r, path, out, finish, ", or null to leave the part out") },
        Num(min, max, _) => match value.as_f64() {
            None => say(format!("must be a number{more}")),
            Some(v) => if v < *min || v > *max { say(format!("is {v}, but must be between {min} and {max}")) },
        },
        Bool => if !value.is_boolean() { say("must be true or false".into()) },
        One(all) => if !value.as_str().is_some_and(|v| all.contains(&v)) { say(format!("must be one of: {}", all.join(", "))) },
        Text(most) => match value.as_str() {
            Some(t) if !t.trim().is_empty() && t.encode_utf16().count() <= *most => { let t = t.to_lowercase(); if ["<", ">", "://", "www.", "javascript:", "data:"].iter().any(|w| t.contains(w)) { say("must be plain text, without links or code".into()) } }
            _ => say(format!("must be text of 1 to {most} characters")),
        },
        Key => { let short = |p: &str| (1..3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()); if !value.as_str().and_then(|v| v.split_once('.')).is_some_and(|(a, b)| short(a) && short(b)) { say("must be \"row.col\" of a key in the device file, such as \"3.13\"".into()) } }
        Color => if !is_hex(value) { say("must be a colour such as \"#1c1c1c\"".into()) },
        Paint(named) => {
            let names: Vec<&str> = if *named { finish.iter().filter(|f| matches!(f.1, Paint(_) | Color)).map(|f| f.0).collect() } else { vec![] };
            if value.as_str().is_some_and(|v| names.contains(&v)) { return; }
            if value.is_object() { look(value, &Fields(vec![("color", Color), ("roughness", num(0.0, 1.0)), ("metalness", num(0.0, 1.0)), ("gloss", Bool)]), path, out, finish, ""); }
            if !(is_hex(value) || value.get("color").is_some()) {
                let or = if *named { format!(", or one of: {}", names.join(", ")) } else { String::new() };
                out.push(format!("{path} must be a colour such as \"#1c1c1c\", or {{\"color\": \"#1c1c1c\", \"roughness\": 0.5, \"metalness\": 0, \"gloss\": false}}{or}"));
            }
        }
        Each(rules) => match value.as_array().filter(|v| v.len() == rules.len()) {
            None => say(format!("must be a list of {}", rules.len())),
            Some(all) => for (i, (v, r)) in all.iter().zip(rules).enumerate() { look(v, r, &format!("{path}[{i}]"), out, finish, ""); },
        },
        List(of, least, most, rising) => match value.as_array().filter(|v| (*least..=*most).contains(&v.len())) {
            None => say(format!("must be a list of {least} to {most}{more}")),
            Some(all) => for (i, v) in all.iter().enumerate() {
                look(v, of, &format!("{path}[{i}]"), out, finish, "");
                if *rising && i > 0 && v[0].as_f64().zip(all[i - 1][0].as_f64()).is_none_or(|(a, b)| a <= b) { out.push(format!("{path}[{i}] must be further from the front than the point before it")); }
            },
        },
        Fields(rules) => match value.as_object() {
            None => say(format!("must be an object{more}")),
            Some(all) => for (k, v) in all {
                let at = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                match rules.iter().find(|r| r.0 == k) {
                    Some((_, r)) => look(v, r, &at, out, finish, ""),
                    None => out.push(format!("{at} is not a known field. Known here: {}", rules.iter().map(|r| r.0).collect::<Vec<_>>().join(", "))),
                }
            },
        },
    }
}

fn check_as(file: &Value, id: Option<&str>) -> Vec<String> {
    let Some(all) = file.as_object() else { return vec!["the file must hold one JSON object".into()] };
    let mut out = Vec::new();
    let Some(kind) = all.get("kind").and_then(Value::as_str).filter(|k| KINDS.contains(k)) else { return vec![format!("kind must be one of: {}", KINDS.join(", "))] };
    match all.get("id").and_then(Value::as_str) {
        Some(own) if is_id(own) => if BODIES.get(own).is_some() { out.push("id is the name of a plain body, choose another".into()) } else if let Some(id) = id.filter(|id| *id != own) { out.push(format!("id is \"{own}\", but the file is called {id}.json")) },
        _ => out.push("id must be lowercase letters, digits and dashes".into()),
    }
    if all.get("extends").is_some_and(|e| !e.as_str().is_some_and(is_id)) { out.push("extends must be the id of a model or a plain body".into()); }
    let mut rest = all.clone();
    let finishes = rest.shift_remove("finishes");
    let mut known: Fields = vec![("id", Text(80)), ("kind", One(KINDS)), ("extends", Text(80)), ("author", Text(60)), ("notes", Text(300))];
    known.extend(fields(kind));
    let finish = finish(kind);
    look(&Value::Object(rest), &Fields(known), "", &mut out, &finish, "");
    // Every item of `details` needs these; everything else has a fallback.
    for (i, d) in all.get("details").and_then(Value::as_array).into_iter().flatten().enumerate() { for k in ["on", "at", "size", "height", "paint"] { if d.is_object() && d.get(k).is_none() { out.push(format!("details[{i}] needs \"{k}\"")); } } }
    if let Some(f) = finishes {
        match f.as_object().filter(|f| (1..=12).contains(&f.len())) {
            None => out.push("finishes must hold 1 to 12 named finishes".into()),
            Some(all) => {
                let rule = Fields(finish);
                let Fields(names) = &rule else { unreachable!() };
                for (name, f) in all { look(&json!(name), &Text(30), "the name of a finish", &mut out, names, ""); look(f, &rule, &format!("finishes.{name}"), &mut out, names, ""); }
            }
        }
    }
    out
}

/// Scales every length of a model along the sides whose size changes.
fn stretch(value: &mut Value, rule: &Rule, by: &dyn Fn(&str) -> f64) {
    match (rule, value) {
        (Off(r), v) => stretch(v, r, by),
        (Num(_, _, axis), v) if !axis.is_empty() => if let Some(n) = v.as_f64() { *v = json!(n * by(axis)); },
        (Each(rules), Value::Array(all)) => for (v, r) in all.iter_mut().zip(rules) { stretch(v, r, by); },
        (List(of, ..), Value::Array(all)) => for v in all { stretch(v, of, by); },
        (Fields(rules), Value::Object(all)) => for (k, v) in all { if let Some((_, r)) = rules.iter().find(|r| r.0 == k) { stretch(v, r, by); } },
        _ => {}
    }
}
fn merge(a: &mut Value, b: Value) {
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => for (k, v) in b { merge(a.entry(k).or_insert(Value::Null), v); },
        (a, b) => *a = b,
    }
}
fn apply(mut model: Value, file: Value) -> Value {
    let Value::Object(mut file) = file else { return model };
    let size = model["size"].clone();
    let by = |axis: &str| file.get("size").and_then(|s| s[axis].as_f64()).zip(size[axis].as_f64()).map_or(1.0, |(new, old)| new / old);
    let rules = Fields(fields(model["kind"].as_str().unwrap()));
    stretch(&mut model, &rules, &by);
    if !size.is_null() { model["size"] = size; }
    file.shift_remove("extends");
    if let Some(Value::Object(new)) = file.shift_remove("finishes") {
        let old = &model["finishes"];
        let usual = old.as_object().unwrap().values().next().unwrap();
        let all: Map<String, Value> = new.into_iter().map(|(name, f)| {
            let mut whole = old.get(&name).unwrap_or(usual).clone();
            // A paint is replaced as a whole.
            for (k, v) in f.as_object().unwrap() { whole[k] = v.clone(); }
            (name, whole)
        }).collect();
        model["finishes"] = Value::Object(all);
    }
    merge(&mut model, Value::Object(file));
    model
}

/// The complete model `id`. `read` gives the content of a model file. Fails when a file is missing, broken or of another kind.
pub(crate) fn load(id: &str, read: &dyn Fn(&str) -> Option<Value>, kind: Option<&str>) -> Result<Value, String> {
    let mut files: Vec<Value> = vec![];
    let mut next = id.to_string();
    while BODIES.get(&next).is_none() {
        if files.len() == 5 { return Err(format!("{id}: extends more than 4 models, or itself")); }
        if !is_id(&next) { return Err(format!("\"{next}\" is not the id of a model")); }
        let file = read(&next).ok_or_else(|| format!("{next}.json is missing"))?;
        let wrong = check_as(&file, Some(&next));
        if !wrong.is_empty() { return Err(format!("{next}.json: {}", wrong.join("; "))); }
        // The body a file starts from when it does not say.
        next = file["extends"].as_str().unwrap_or(match file["kind"].as_str().unwrap() { "controller" => "controller-offset", k => k }).to_string();
        files.push(file);
    }
    let mut body = BODIES[&next].clone();
    body["id"] = json!(next);
    let kind = kind.or(files.first().unwrap_or(&body)["kind"].as_str()).unwrap().to_string();
    for f in files.iter().chain([&body]) { if f["kind"] != kind.as_str() { return Err(format!("{} is a {}, not a {kind}", f["id"].as_str().unwrap(), f["kind"].as_str().unwrap())); } }
    Ok(files.into_iter().rev().fold(body, apply))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn n(v: &Value) -> f64 { v.as_f64().unwrap() }
    /// What does not add up in a complete model, in words. It can still be shown.
    fn misfits(m: &Value) -> Vec<String> {
        let mut out = vec![];
        let most = |v: &Value, i: usize| v.as_array().unwrap().iter().map(|p| n(&p[i])).fold(f64::MIN, f64::max);
        let same = |out: &mut Vec<String>, what: &str, is: f64, name: &str| { let says = n(&m["size"][name]); if (is - says).abs() > (says * 0.02).max(1.5) { out.push(format!("{what} is {is:.1} mm, but size.{name} says {says}")); } };
        if m["kind"] == "mouse" {
            let left = if m["left_outline"].is_null() { &m["outline"] } else { &m["left_outline"] };
            same(&mut out, "the width of outline", most(&m["outline"], 1) + most(left, 1), "width");
            same(&mut out, "the highest point of profile", most(&m["profile"], 1), "height");
            for name in ["outline", "left_outline", "profile"] { if !m[name].is_null() { same(&mut out, &format!("the end of {name}"), most(&m[name], 0), "length"); } }
            // The height of the profile at a distance from the front.
            let profile = m["profile"].as_array().unwrap();
            for p in m["waist"].as_array().unwrap() {
                let (x, y) = (n(&p[0]), n(&p[1]));
                if x > most(&m["profile"], 0) { continue; }
                let i = profile.iter().position(|q| n(&q[0]) >= x).unwrap().max(1);
                let (a, b) = (&profile[i - 1], &profile[i]);
                if y > n(&a[1]) + (n(&b[1]) - n(&a[1])) * (x - n(&a[0])) / (n(&b[0]) - n(&a[0])) - 1.0 { out.push(format!("waist is not below profile {x:.0} mm from the front")); }
            }
            for (name, at) in [("wheel.at", &m["wheel"]["at"]), ("buttons.length", &m["buttons"]["length"]), ("side_front.at", &m["side_front"]["at"]), ("side_back.at", &m["side_back"]["at"]), ("dpi.at", &m["dpi"]["at"]), ("light.at", &m["light"]["at"])] {
                if at.as_f64().is_some_and(|v| v > n(&m["size"]["length"])) { out.push(format!("{name} is behind the end of the mouse")); }
            }
            if let Some((a, b)) = m["side_front"]["at"].as_f64().zip(m["side_back"]["at"].as_f64()) && a >= b { out.push("side_front must be nearer to the front than side_back".into()); }
        }
        if m["kind"] == "controller" {
            same(&mut out, "the width of outline", most(&m["outline"], 0) * 2.0, "width");
            let low = m["outline"].as_array().unwrap().iter().map(|p| n(&p[1])).fold(f64::MAX, f64::min);
            same(&mut out, "the height of outline", most(&m["outline"], 1) - low, "height");
            if n(&m["outline"][0][0]) != 0.0 { out.push("outline must start at the top middle, so with 0".into()); }
            if n(&m["thickness"]) > n(&m["size"]["depth"]) { out.push("thickness is more than size.depth, the deepest point of the grips".into()); }
            if n(&m["grips"]["from"]) >= n(&m["grips"]["to"]) { out.push("grips.from must be less than grips.to".into()); }
        }
        out
    }
    fn folder(name: &str) -> Vec<(String, String)> {
        std::fs::read_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").join(name)).unwrap().map(|f| { let p = f.unwrap().path(); (p.file_name().unwrap().to_str().unwrap().into(), std::fs::read_to_string(&p).unwrap()) }).collect()
    }
    fn devices() -> Vec<Value> { folder("core/devices").iter().filter(|f| f.0.ends_with(".json")).map(|f| serde_json::from_str(&f.1).unwrap()).collect() }

    #[test]
    fn every_shipped_model_is_fine() {
        let all = folder("ui/models");
        assert_eq!(all.len(), SHIPPED.len(), "a model file is missing in SHIPPED");
        for (name, text) in all {
            let id = name.strip_suffix(".json").unwrap_or_else(|| panic!("{name} does not belong in ui/models. Never add photos or code there"));
            assert!(text.len() < 32000, "{id} is larger than 32 kB");
            assert_eq!(check_as(&shipped(id).unwrap(), Some(id)), [""; 0], "{id}");
            let model = load(id, &shipped, None).unwrap();
            assert_eq!(misfits(&model), [""; 0], "{id}");
            let lists: Vec<&Value> = [&model["modifiers"], &model["accents"]].into_iter().chain(model["finishes"].as_object().unwrap().values().map(|f| &f["accents"])).collect();
            for d in devices().iter().filter(|d| d["model3d"] == id) {
                let known: Vec<String> = d["keyboard"]["keys"].as_array().into_iter().flatten().map(|k| format!("{}.{}", k["row"], k["col"])).collect();
                for k in lists.iter().filter_map(|l| l.as_array()).flatten().filter_map(Value::as_str).filter(|k| k.contains('.')) { assert!(known.iter().any(|n| n == k), "{}: no key {k}", d["id"]); }
            }
        }
    }
    #[test]
    fn device_files_name_models_that_exist_and_fit() {
        for d in devices() { if let Some(id) = d["model3d"].as_str() { usable(id, &shipped, d["kind"].as_str().unwrap_or("keyboard")).unwrap(); } }
    }
    #[test]
    fn the_plain_bodies_follow_the_same_rules() {
        for (id, body) in BODIES.as_object().unwrap() {
            let mut own = body.clone();
            own["id"] = json!(format!("x-{id}"));
            assert_eq!(check(&own), [""; 0]);
            assert_eq!(misfits(&load(id, &shipped, None).unwrap()), [""; 0]);
        }
    }
    #[test]
    fn a_file_with_only_an_id_and_a_kind_is_the_plain_body() {
        let mut m = load("mine", &|_| Some(json!({"id": "mine", "kind": "mouse"})), Some("mouse")).unwrap();
        m["id"] = json!("mouse");
        // 12 and 12.0 are the same.
        fn even(v: &Value) -> Value { match v { Value::Number(n) => json!(n.as_f64()), Value::Array(a) => a.iter().map(even).collect(), Value::Object(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), even(v))).collect()), v => v.clone() } }
        assert_eq!(even(&m), even(&load("mouse", &shipped, None).unwrap()));
    }
    #[test]
    fn a_model_changes_only_what_it_names_and_a_new_size_stretches_the_rest() {
        let read = |id: &str| Some(match id {
            "one" => json!({"id": "one", "kind": "mouse", "size": {"length": 91.5}, "side_back": null, "finishes": {"Red": {"body": "#ff0000"}}}),
            _ => json!({"id": "two", "kind": "mouse", "extends": "one", "wheel": {"width": 6}, "finishes": {"Red": {"base": "#110000"}}}),
        });
        let m = load("two", &read, None).unwrap();
        assert_eq!([n(&m["wheel"]["at"]), n(&m["wheel"]["width"]), n(&m["size"]["width"])], [18.0, 6.0, 66.0]);
        assert!(m["side_back"].is_null());
        assert_eq!(misfits(&m), [""; 0]);
        assert_eq!(m["finishes"].as_object().unwrap().len(), 1);
        let red = &m["finishes"]["Red"];
        assert_eq!([&red["body"], &red["base"], &red["feet"]], [&json!("#ff0000"), &json!("#110000"), &BODIES["mouse"]["finishes"]["Black"]["feet"]]);
        assert_eq!(BODIES["mouse"]["wheel"]["at"], 24);
    }
    #[test]
    fn bad_files_are_refused_with_a_reason() {
        let with = |k: &str, v: Value| { let mut m = json!({"id": "a", "kind": "mouse"}); m[k] = v; m };
        let bad = [
            (json!(null), "JSON object"), (json!([]), "JSON object"), (json!({"id": "a", "kind": "toString"}), "kind must be"), (with("id", json!("../a")), "id must"), (with("id", json!("mouse")), "plain body"),
            (with("wheels", json!(4)), "wheels is not a known field"), (with("__proto__", json!({})), "__proto__ is not"),
            (with("size", json!({"length": 900})), "size.length is 900, but must be between 60 and 180"), (with("lean", json!("3")), "lean must be a number"),
            (with("outline", json!([[1, 2], [1, 2], [3, 4], [5, 6], [7, 8]])), "further from the front"), (with("wheel", json!(null)), "wheel must be an object"),
            (with("author", json!("https://example.com")), "without links"), (with("notes", json!("<script>")), "without links"),
            (with("finishes", json!({})), "1 to 12"), (with("finishes", json!({"A": {"body": "url(x)"}})), "finishes.A.body must be a colour"), (with("finishes", json!({"A": {"body": {"roughness": 1}}})), "must be a colour"),
            (with("details", json!([{"on": "top"}])), "needs \"at\""), (with("details", json!([{"on": "top", "at": [0, 0], "size": [1, 1], "height": 1, "paint": "constructor"}])), "or one of: body"),
            (json!({"id": "a", "kind": "keyboard", "accents": ["Esc"]}), "row.col"),
        ];
        for (file, why) in bad { let said = check(&file).join("\n"); assert!(said.contains(why), "{said:?} does not say {why:?}"); }
        let fails = |id: &str, file: Value, kind: Option<&str>| load(id, &|id| { let mut f = file.clone(); if f["extends"] == "self" { f["id"] = json!(id); f["extends"] = json!(id); } Some(f) }, kind).unwrap_err();
        assert!(fails("a", with("extends", json!("self")), None).contains("itself"));
        assert!(fails("a", with("extends", json!("keyboard")), None).contains("keyboard is a keyboard, not a mouse"));
        assert!(fails("a", with("notes", json!("x")), Some("controller")).contains("a is a mouse, not a controller"));
        assert!(fails("../../x", with("notes", json!("x")), None).contains("not the id"));
    }
}
