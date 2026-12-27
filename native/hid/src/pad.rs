//! A controller: one profile at a time. A part that is not changed (`None`) follows the controller's normal behaviour,
//! and Reset goes back to that.
use crate::changes::{move_range, name_of};
use crate::controls;
use crate::mouse::rate;
use crate::parts::{Part, Row, Undo, choose, number, numbered, tab};
use crate::session::{Session, Want};
use desktopus_core::definition::{ControllerLook, Kind, Labels};
use desktopus_core::families::bitdo_input::Input;
use desktopus_core::model::{Change, Controller, Feature, Gyro, Profile, Range};
use desktopus_core::scan::Status;
use kit::{Choice, Item, Scene};
use std::collections::HashSet;

/// What the computer receives for each button without a profile, in button order.
const USUAL: [&str; 14] = ["LB", "RB", "LT", "RT", "Left stick click", "Right stick click", "View", "Menu", "", "Home", "D-pad up", "D-pad down", "D-pad left", "D-pad right"];
/// From here on: buttons that do nothing until a profile gives them a job.
const EXTRA: usize = 18;
const TILT: Gyro = Gyro { left: false, button: 0x4000, toggle: false, sensitivity: 10, dead_zone: 40 };
/// The points the controller stores for its own curves, 0 to 1.
const FINER: [[f32; 2]; 5] = [[0.0, 0.0], [0.369, 0.09], [0.69, 0.31], [0.91, 0.631], [1.0, 1.0]];
const QUICKER: [[f32; 2]; 5] = [[0.0, 0.0], [0.157, 0.302], [0.502, 0.502], [0.843, 0.702], [1.0, 1.0]];

/// Which tab an option such as "Swap triggers" belongs on.
pub fn option_tab(name: &str) -> &'static str {
    let n = name.to_lowercase();
    if n.contains("trigger") { "triggers" } else if (n.starts_with("invert ") && n.contains("stick")) || n.starts_with("swap sticks") { "sticks" } else { "buttons" }
}
const GROUPS: [&str; 3] = ["Buttons", "D-pad", "Move a stick"];
fn job_group(name: &str) -> usize { if ["up", "down", "left", "right"].iter().any(|d| name.ends_with(&format!("stick {d}"))) { 2 } else { name.starts_with("D-pad").into() } }

fn index(s: &Session, c: &Controller) -> usize { s.ui.profile.or(c.active).unwrap_or(0).min(c.profiles.len().saturating_sub(1)) }
/// The controller and the profile that is shown.
fn open(s: &Session) -> Option<(&Controller, &Profile, usize)> { let c = s.now().controller.as_ref()?; let i = index(s, c); Some((c, c.profiles.get(i)?, i)) }
/// Changing something in a profile also switches that profile on.
fn edit(s: &mut Session, f: impl FnOnce(&Controller, &mut Profile)) {
    let Some((c, p, index)) = open(s) else { return };
    let mut profile = Profile { enabled: true, ..p.clone() };
    f(c, &mut profile);
    s.ui.profile = Some(index);
    s.set([Change::Profile { index, profile }]);
}
/// Settings of a profile that cannot be read cannot be changed.
fn can(s: &Session, f: Feature) -> bool { s.can(f) && open(s).is_some_and(|(c, p, _)| p.enabled || !c.always_on) }
fn jobs<'a>(c: &'a Controller, p: &'a Profile) -> &'a [u32] { p.buttons.as_ref().unwrap_or(&c.usual_buttons) }
fn name(c: &Controller, code: u32) -> String { name_of(&c.outputs, code).map_or_else(|| format!("0x{code:x}"), Into::into) }

fn which(s: &Session) -> Vec<Row> {
    let Some((c, p, n)) = open(s) else { return vec![] };
    let names = (0..c.profiles.len()).map(|i| (i, if Some(i) == c.active { format!("{}, in use", i + 1) } else { (i + 1).to_string() }));
    let mut out = vec![Row::from(Item::segmented("profile", "Profile", n.to_string(), numbered(names))).pick(|s, i| s.ui.profile = Some(number(i)))];
    if c.always_on && !p.enabled { out.push(Item::sentence("closed", format!("Profile {} can only be read while the controller uses it. Switch to it on the controller, then look again under Buttons.", n + 1)).into()); }
    out
}
const SIDES: [&str; 2] = ["left", "right"];
fn options(s: &Session, place: &str) -> Vec<Row> {
    let Some((c, p, _)) = open(s) else { return vec![] };
    let side = format!(" {} ", SIDES[s.ui.right as usize]);
    c.options.iter().filter(|o| option_tab(&o.name) == place && (!o.name.starts_with("Invert") || o.name.contains(&side))).map(|o| {
        let label = if !o.name.starts_with("Invert") { &o.name } else if o.name.ends_with(" X") { "Invert left and right" } else { "Invert up and down" };
        let code = o.code;
        Row::from(Item::toggle(format!("option{code}"), label, p.options.unwrap_or(0) & code != 0).disabled(!can(s, Feature::Options))).toggle(move |s, _| edit(s, |_, p| p.options = Some(p.options.unwrap_or(0) ^ code)))
    }).collect()
}
/// Goes back to the normal behaviour for the parts of one tab.
fn reset(s: &Session, name: &'static str, parts: &[Feature]) -> Option<Undo> {
    let (c, p, index) = open(s)?;
    let bits = c.options.iter().filter(|o| option_tab(&o.name) == name).fold(0, |all, o| all | o.code);
    let (mut to, mut usual) = (p.clone(), true);
    for f in parts {
        usual &= match f {
            Feature::Buttons => to.buttons.take().is_none(),
            Feature::Sticks => to.sticks.take().is_none(),
            Feature::Triggers => to.triggers.take().is_none(),
            Feature::Vibration => to.vibration.take().is_none(),
            Feature::Gyro => to.gyro.take().is_none(),
            Feature::Curves => to.curves.take().is_none(),
            _ => {
                let old = p.options.unwrap_or(0);
                to.options = Some(old & !bits).filter(|left| *left != 0 || c.always_on);
                old & bits == 0
            }
        };
    }
    Some(Undo { label: format!("Reset {name}"), disabled: usual || !parts.iter().all(|f| can(s, *f)), changes: vec![Change::Profile { index, profile: to }] })
}

/// A dead zone of a stick, or the way of a trigger, in percent. `outer` ones are counted from the edge inwards.
fn range_slider(s: &Session, trigger: bool, right: bool, i: usize, label: &str, outer: bool) -> Option<Row> {
    let (c, p, _) = open(s)?;
    let (feature, what, max) = if trigger { (Feature::Triggers, "triggers", c.trigger_max) } else { (Feature::Sticks, "sticks", c.stick_max) };
    let full = Range { left: [0, max], right: [0, max] };
    let now = (if trigger { p.triggers } else { p.sticks }).unwrap_or(full);
    let percent = (if right { now.right } else { now.left }[i] as f64 / max as f64 * 100.0).round();
    let (min, most) = if i == 1 { (percent.min(50.0), 100.0) } else { (0.0, percent.max(50.0)) };
    let (value, min, most) = if outer { (100.0 - percent, 0.0, 100.0 - min) } else { (percent, min, most) };
    let item = Item::slider(format!("{what}-{}-{i}", SIDES[right as usize]), label, value, min..=most, 1.0).unit("%").disabled(!can(s, feature));
    Some(Row::from(item).slide(move |s, v| edit(s, |_, p| {
        let all = (if trigger { &mut p.triggers } else { &mut p.sticks }).get_or_insert(full);
        let side = if right { &mut all.right } else { &mut all.left };
        *side = move_range(*side, i, if outer { 100.0 - v } else { v }, max);
    })))
}

fn sticks(s: &Session) -> Vec<Row> {
    let Some((c, p, _)) = open(s) else { return vec![] };
    let right = s.ui.right;
    let n = right as usize;
    let [from, to] = p.sticks.map_or([0, c.stick_max], |r| if right { r.right } else { r.left }).map(|v| v as f32 / c.stick_max as f32);
    let curves = p.curves.unwrap_or_default();
    let curve = name_of(&c.curves, curves[n].into()).map(str::to_lowercase);
    let points = curve.as_ref().and_then(|c| if c.starts_with("finer") { Some(FINER) } else if c.starts_with("quicker") { Some(QUICKER) } else { None });
    let mut out = which(s);
    out.push(Row::from(Item::segmented("side", "Stick", SIDES[n], numbered([("left", "Left"), ("right", "Right")])).part(format!("stick_{}", SIDES[n]))).pick(|s, side| s.ui.right = side == "right"));
    out.push(Item::own("graph", move |t, w| controls::curve(t, w, from, to, points.as_ref().map(|p| &p[..]))).into());
    if !c.curves.is_empty() {
        let mut item = choose("curve", "Response", curves[n], numbered(c.curves.iter().map(|o| (o.code, o.name.trim_end_matches(" near the centre").to_string())))).disabled(!can(s, Feature::Curves));
        if curve.is_none() { item.note = "In use now: a curve made in another app.".into(); }
        out.push(Row::from(item).pick(move |s, code| edit(s, |_, p| p.curves.get_or_insert_default()[n] = number(code))));
    }
    out.extend(range_slider(s, false, right, 0, "Inner dead zone", false));
    out.extend(range_slider(s, false, right, 1, "Outer dead zone", true));
    out.extend(options(s, "sticks"));
    out
}

fn motors(s: &Session) -> Vec<Row> {
    let Some((c, p, _)) = open(s) else { return vec![] };
    // 75 is what the one controller with fixed profiles comes with.
    let now = p.vibration.unwrap_or(if c.always_on { [75; 2] } else { [100; 2] });
    ["Left motor", "Right motor"].iter().enumerate().map(|(i, label)| {
        Row::from(Item::slider(format!("motor{i}"), *label, now[i].into(), 0.0..=100.0, 1.0).unit("%").disabled(!can(s, Feature::Vibration))).slide(move |s, v| edit(s, |_, p| p.vibration.get_or_insert(now)[i] = v as u8))
    }).collect()
}
fn triggers(s: &Session) -> Vec<Row> {
    let mut out = which(s);
    for (right, side) in [(false, "Left"), (true, "Right")] {
        out.extend(range_slider(s, true, right, 0, &format!("{side} starts at"), false).map(|mut r| { r.item.part = Some(format!("trigger_{}", SIDES[right as usize])); r }));
        out.extend(range_slider(s, true, right, 1, &format!("{side} full press at"), false));
    }
    out.extend(options(s, "triggers"));
    out
}

fn live(s: &Session) -> Row { let input = s.input.clone(); Item::own("live", move |t, _| controls::live(t, input.as_ref())).into() }
fn buttons(s: &Session) -> Vec<Row> {
    let Some((c, p, n)) = open(s) else { return vec![live(s)] };
    let now = jobs(c, p);
    let disabled = !can(s, Feature::Buttons);
    let mut known: Vec<_> = c.outputs.iter().map(|o| (job_group(&o.name), o)).collect();
    known.sort_by_key(|k| k.0);
    let known: Vec<Choice> = known.into_iter().map(|(g, o)| Choice { id: o.code.to_string(), label: o.name.clone(), group: GROUPS[g].into(), ..Default::default() }).collect();
    let mut out = vec![live(s)];
    out.extend(which(s));
    if !c.always_on {
        let note = if p.enabled && c.active != Some(n) { "Press the profile button on the controller to switch to it." } else { "" };
        out.push(Row::from(Item::toggle("use", format!("Use profile {}", n + 1), p.enabled).note(note).disabled(disabled)).toggle(|s, on| edit(s, |_, p| p.enabled = on)));
    }
    let (active, busy) = (c.active.map_or("Normal".into(), |a| format!("Profile {}", a + 1)), s.queue.busy());
    out.push(Row::from(Item::own("active", move |t, _| controls::check(t, "In use now", &active, "Look again", busy))).pick(|s, _| s.wants.push(Want::Active)));
    // Buttons on the back come first: they do nothing until they get a job here.
    let mut order: Vec<usize> = (0..c.button_names.len().min(now.len())).collect();
    order.sort_by_key(|i| *i < EXTRA);
    for i in order {
        let mut options = known.clone();
        let id = now[i].to_string();
        if !options.iter().any(|o| o.id == id) { options.insert(0, Choice { id: id.clone(), label: name(c, now[i]), ..Default::default() }); }
        out.push(Row::from(Item::select(format!("button{i}"), c.button_names[i].clone(), id, options).part(i.to_string()).disabled(disabled))
            .pick(move |s, code| edit(s, |c, p| p.buttons.get_or_insert_with(|| c.usual_buttons.clone())[i] = number(code))));
    }
    out.extend(options(s, "buttons"));
    out.extend(rate(s));
    out
}

fn motion(s: &Session) -> Vec<Row> {
    let Some((c, p, _)) = open(s) else { return vec![] };
    let disabled = !can(s, Feature::Gyro);
    let mut out = which(s);
    out.push(Row::from(Item::toggle("gyro", "Aim by tilting", p.gyro.is_some()).disabled(disabled)).toggle(|s, on| edit(s, |_, p| p.gyro = on.then_some(TILT))));
    let Some(g) = p.gyro else { return out };
    let set = |s: &mut Session, f: &dyn Fn(&mut Gyro)| edit(s, |_, p| if let Some(g) = &mut p.gyro { f(g); });
    let pair = |id: &str, label: &str, value: bool, a: &str, b: &str| Row::from(Item::segmented(id, label, value.to_string(), numbered([("false", a), ("true", b)])).disabled(disabled));
    out.push(pair("left", "Tilting moves", g.left, "Right stick", "Left stick").pick(move |s, v| set(s, &|g| g.left = v == "true")));
    out.push(pair("toggle", "Active", g.toggle, "While you hold", "After you press").pick(move |s, v| set(s, &|g| g.toggle = v == "true")));
    out.push(Row::from(choose("trigger", "Button", g.button, numbered(c.gyro_buttons.iter().map(|b| (b.code, b.name.clone())))).disabled(disabled)).pick(move |s, v| set(s, &|g| g.button = number(v))));
    out.push(Row::from(Item::slider("sensitivity", "Sensitivity", g.sensitivity.into(), 1.0..=10.0, 1.0).disabled(disabled)).slide(move |s, v| set(s, &|g| g.sensitivity = v as u8)));
    out.push(Row::from(Item::slider("dead", "Dead zone compensation", g.dead_zone.into(), 0.0..=100.0, 1.0).unit("%").disabled(disabled)).slide(move |s, v| set(s, &|g| g.dead_zone = v as u8)));
    out
}

fn light(s: &Session) -> Option<Row> {
    let c = s.now().controller.as_ref()?;
    let item = choose("light", "Lights around the sticks", c.light?, numbered(c.lights.iter().map(|l| (l.code, l.name.clone())))).disabled(!s.can(Feature::Lights));
    Some(Row::from(item).pick(|s, code| s.set([Change::Light { code: number(code) }])))
}

fn look(s: &Session) -> Option<ControllerLook> { s.about.as_ref().and_then(|a| a.controller).or(s.d.look) }
pub fn labels(s: &Session) -> Option<Labels> { look(s).map(|l| l.labels) }
/// What the computer gets for button `i` now, in words.
fn sends(s: &Session, i: usize) -> String {
    let Some(c) = s.state.as_ref().and_then(|s| s.controller.as_ref()) else {
        let faces = if labels(s) == Some(Labels::Nintendo) { ["B", "A", "Y", "X"] } else { ["A", "B", "X", "Y"] };
        return faces.iter().chain(&USUAL).nth(i).copied().unwrap_or_default().into();
    };
    let profile = c.active.and_then(|a| c.profiles.get(a)).filter(|p| p.enabled);
    profile.map_or(&c.usual_buttons[..], |p| jobs(c, p)).get(i).filter(|_| i < c.button_names.len()).map_or(String::new(), |code| name(c, *code))
}

pub fn tabs(s: &Session) -> Vec<Part> {
    let Some(c) = &s.now().controller else {
        return if s.d.kind == Some(Kind::Controller) && s.d.status == Status::Recognised { vec![tab("buttons", "Buttons", buttons, None)] } else { vec![] };
    };
    let tilt = !c.gyro_buttons.is_empty();
    let stick_parts: &[Feature] = if c.curves.is_empty() { &[Feature::Sticks, Feature::Options] } else { &[Feature::Sticks, Feature::Curves, Feature::Options] };
    let trigger_parts: &[Feature] = if tilt { &[Feature::Triggers, Feature::Vibration, Feature::Options] } else { &[Feature::Triggers, Feature::Options] };
    let mut out = vec![
        tab("sticks", "Sticks", sticks, reset(s, "sticks", stick_parts)),
        // Without motion control there is room for vibration on a tab of its own.
        Part { camera: Some([2.733, 0.95]), ..tab("triggers", "Triggers", move |s| { let mut r = triggers(s); if tilt { r.extend(motors(s)); } r }, reset(s, "triggers", trigger_parts)) },
        tab("buttons", "Buttons", buttons, reset(s, "buttons", &[Feature::Buttons, Feature::Options])),
        if tilt { tab("motion", "Motion", motion, reset(s, "motion", &[Feature::Gyro])) } else { tab("vibration", "Vibration", |s| { let mut r = which(s); r.extend(motors(s)); r }, reset(s, "vibration", &[Feature::Vibration])) },
    ];
    if c.light.is_some() { out.push(tab("lights", "Lights", |s| light(s).into_iter().collect(), s.undo(|c| matches!(c, Change::Light { .. })))); }
    out
}

pub fn quick(s: &Session) -> Vec<Row> {
    let Some(c) = &s.now().controller else { return vec![] };
    let mut out: Vec<Row> = vec![Item::text("active", "In use now", c.active.map_or("Normal settings".into(), |a| format!("Profile {}", a + 1))).into()];
    out.extend(light(s));
    out
}

/// The computer gets the job, not the button, so every button with that job lights up.
pub fn held_parts(input: Option<&Input>, count: usize, job: impl Fn(usize) -> String) -> HashSet<String> {
    let Some(input) = input else { return HashSet::new() };
    (0..count).filter(|i| { let j = job(*i); !j.is_empty() && input.held.contains(&j.as_str()) }).map(|i| i.to_string()).collect()
}

pub fn scene(s: &Session) -> Scene {
    let shown = open(s);
    let count = shown.map_or(EXTRA, |(c, ..)| c.button_names.len());
    let mut out = Scene { held: held_parts(s.input.as_ref(), count, |i| sends(s, i)), ..Default::default() };
    let (left, right, pull) = s.input.as_ref().map_or(([0; 2], [0; 2], 0), |i| (i.left, i.right, i.triggers));
    let stick = |v: [i8; 2]| v.map(|v| v as f32 / 100.0).to_vec();
    // Both triggers share one value: left positive, right negative.
    let share = |v: i8| vec![v.max(0) as f32 / 100.0];
    out.values = [("stick_left", stick(left)), ("stick_right", stick(right)), ("trigger_left", share(pull)), ("trigger_right", share(pull.saturating_neg()))].map(|(k, v)| (k.to_string(), v)).into();
    let Some((c, p, n)) = shown else {
        out.names = Some((0..count).map(|i| (i.to_string(), sends(s, i))).collect());
        return out;
    };
    let old = s.base.as_ref().and_then(|b| b.controller.as_ref()?.profiles.get(n)?.buttons.as_ref()).unwrap_or(&c.usual_buttons);
    let now = jobs(c, p);
    out.names = Some(now.iter().zip(&c.button_names).enumerate().map(|(i, (code, button))| (i.to_string(), format!("{button}: {}", name(c, *code)))).collect());
    out.changed = now.iter().zip(old).enumerate().filter(|(_, (a, b))| a != b).map(|(i, _)| i.to_string()).collect();
    out.light = c.light.and_then(|l| name_of(&c.lights, l.into())).map(Into::into);
    out
}

pub fn on_part(s: &mut Session, part: &str) {
    let Some(count) = s.now().controller.as_ref().map(|c| c.button_names.len()) else { return };
    match part.split_once('_') {
        Some(("stick", side)) => { s.ui.right = side == "right"; s.go_to("sticks", Some("side".into())); }
        Some(("trigger", side)) => s.go_to("triggers", Some(format!("triggers-{side}-0"))),
        _ => if part.parse::<usize>().is_ok_and(|i| i < count) { s.go_to("buttons", Some(format!("button{part}"))); },
    }
}
