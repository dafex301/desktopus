//! Everything that needs no device and no time.
use crate::changes::*;
use crate::controls::curve_path;
use crate::macros::{Recorder, shown, usage};
use crate::mouse::switch_stage;
use crate::pad::{held_parts, option_tab};
use crate::parts::{Part, choose, numbered, steps, tab};
use crate::settings::{fit, place};
use desktopus_core::macros::{Macro, Step};
use desktopus_core::model::*;
use kit::iced::keyboard::key::Code;
use kit::{Item, Kind};
use serde_json::json;

const ASLEEP: &str = "The mouse did not answer. Move it to wake it up, then try again.";
fn hz(hz: u16) -> Change { Change::Polling { hz } }
fn stage(index: usize, dpi: u16) -> Change { Change::DpiStage { index, dpi } }
/// A queue with time that only moves when told to, on a device that answers when the test says so.
#[derive(Default)]
struct Desk { q: Queue, now: u64, calls: Vec<(Vec<Change>, bool)> }
impl Desk {
    fn set(&mut self, c: Change) { self.q.set(c, false, self.now); }
    fn same(&mut self, c: Change) { self.q.set(c, true, self.now); }
    fn pass(&mut self, ms: u64) {
        let end = self.now + ms;
        loop {
            if let Some(call) = self.q.start(self.now) { self.calls.push(call); }
            match self.q.due() { Some(d) if d <= end && d > self.now => self.now = d, _ => break }
        }
        self.now = end;
        if let Some(call) = self.q.start(self.now) { self.calls.push(call); }
    }
    fn yes(&mut self) { self.q.done(self.now); }
    fn no(&mut self, e: &str) -> bool { self.q.failed(e, self.now) }
    fn list(&self) -> Vec<Change> { self.q.list().cloned().collect() }
}

#[test]
fn rapid_changes_become_one_write_500_ms_after_the_last_one() {
    let mut d = Desk::default();
    for v in 1..=10 { d.set(stage(0, v * 100)); d.pass(50); }
    d.set(hz(500));
    d.pass(499);
    assert!(d.calls.is_empty() && d.q.busy());
    d.pass(1);
    assert_eq!(d.calls, [(vec![stage(0, 1000), hz(500)], false)]);
    d.yes();
    assert!(!d.q.busy());
    d.pass(5000);
    assert_eq!(d.calls.len(), 1);
}
#[test]
fn a_change_back_to_what_the_device_holds_is_not_written() {
    let mut d = Desk::default();
    d.set(hz(500));
    d.same(hz(1000));
    assert!(!d.q.busy());
    d.pass(1000);
    assert!(d.calls.is_empty());
}
#[test]
fn changes_made_during_a_write_follow_in_one_more() {
    let mut d = Desk::default();
    d.set(hz(500));
    d.pass(500);
    d.set(hz(250));
    d.set(stage(1, 800));
    // The device held 1000 before, but the running write changes that.
    d.same(hz(1000));
    d.pass(2000);
    assert_eq!((d.calls.len(), d.list()), (1, vec![hz(500), stage(1, 800), hz(1000)]));
    d.yes();
    d.pass(0);
    assert_eq!((d.calls.len(), &d.calls[1].0), (2, &vec![stage(1, 800), hz(1000)]));
}
#[test]
fn a_refused_write_is_dropped_and_what_came_after_it_still_goes_out() {
    let mut d = Desk::default();
    d.set(hz(500));
    d.pass(500);
    d.set(stage(0, 900));
    assert!(d.no("The mouse kept its old settings"));
    // Nothing is sent while the real values are read.
    d.pass(700);
    assert_eq!((d.calls.len(), d.q.writing(), d.list()), (1, true, vec![stage(0, 900)]));
    d.q.release(false, d.now);
    d.pass(0);
    assert_eq!(d.calls[1].0, [stage(0, 900)]);
    d.yes();
    assert!(!d.q.unsaved());
}
#[test]
fn a_sleeping_device_gets_everything_once_it_wakes_up_with_the_newest_values() {
    let mut d = Desk::default();
    d.set(hz(500));
    d.set(stage(0, 900));
    d.pass(500);
    assert!(!d.calls[0].1);
    assert!(!d.no(ASLEEP));
    assert_eq!(d.q.away(), Some(ASLEEP));
    d.set(hz(125));
    for i in 1..30 {
        d.pass(if i <= 20 { 1499 } else { 4999 });
        assert_eq!(d.calls.len(), i);
        d.pass(1);
        assert!(d.calls.len() == i + 1 && d.calls[i].1 && d.q.busy());
        d.no(ASLEEP);
    }
    d.pass(5000);
    assert_eq!(d.calls.last().unwrap().0, [stage(0, 900), hz(125)]);
    d.yes();
    assert_eq!((d.q.away(), d.q.unsaved()), (None, false));
}
#[test]
fn closing_writes_at_once_but_does_not_hurry_a_sleeping_device() {
    let mut d = Desk::default();
    d.set(hz(500));
    d.q.flush(d.now);
    d.pass(0);
    assert_eq!(d.calls.len(), 1);
    d.set(hz(250));
    d.yes();
    d.pass(100);
    assert!(d.q.unsaved() && d.calls.len() == 1);
    d.pass(400);
    d.no(ASLEEP);
    d.q.flush(d.now);
    d.pass(1000);
    assert_eq!(d.calls.len(), 2);
}
#[test]
fn another_job_waits_for_the_running_write_and_replaces_what_waits_only_when_it_works() {
    let mut d = Desk::default();
    d.set(hz(500));
    d.pass(500);
    d.set(stage(0, 900));
    assert!(d.q.want() && !d.q.want() && !d.q.hold());
    d.yes();
    d.pass(1000);
    assert!(d.calls.len() == 1 && d.q.hold() && !d.q.want());
    d.q.release(false, d.now);
    d.pass(0);
    assert_eq!(d.calls[1].0, [stage(0, 900)]);
    d.yes();
    d.set(stage(0, 1000));
    assert!(d.q.want() && d.q.hold());
    d.q.release(true, d.now);
    d.pass(1000);
    assert_eq!((d.calls.len(), d.q.unsaved()), (2, false));
}
#[test]
fn a_light_follows_its_slider_and_is_stored_once_when_it_rests() {
    let mut d = Desk::default();
    let light = |brightness| Lighting { effect: 1, brightness, speed: 1, hue: 10, saturation: 255 };
    for b in 1..=20 { d.set(Change::Lighting(light(b))); d.pass(30); if d.q.writing() { d.yes(); } }
    assert!((8..=15).contains(&d.calls.len()), "{} writes while it moves", d.calls.len());
    assert!(d.calls.iter().all(|c| matches!(c.0[..], [Change::LightingPreview(_)])));
    d.pass(100);
    if d.q.writing() { d.yes(); }
    assert!(!d.q.busy() && d.q.unsaved() && !d.q.rested(d.now));
    d.pass(900);
    assert!(d.q.rested(d.now));
    d.q.store(Some(light(20)), d.now);
    d.pass(40);
    assert_eq!(d.calls.last().unwrap().0, [Change::Lighting(light(20))]);
    d.yes();
    assert!(!d.q.unsaved());
}

fn state() -> DeviceState {
    serde_json::from_value(json!({
        "dpi": { "active": 1, "min": 50, "max": 12000, "stages": [{ "dpi": 800, "enabled": true, "color": "#ff0000" }, { "dpi": 1600, "enabled": true, "color": "#00ff00" }, { "dpi": 2400, "enabled": false, "color": "#0000ff" }, { "dpi": null, "enabled": false, "color": "#ffffff" }] },
        "polling": { "hz": 1000, "options": [500, 1000] }, "power": { "sleep_seconds": 30, "debounce_ms": 8 }, "lighting": { "effect": 1, "brightness": 3, "speed": 2, "hue": 7, "saturation": 9 },
        "buttons": [{ "slot": 4, "action": "Back", "code": 5, "modifier": 0, "key": 0 }], "actions": [{ "code": 5, "name": "Back" }, { "code": 6, "name": "Forward" }],
        "keymap": { "rows": 2, "cols": 2, "layers": [[4, 5, 6, 7], [1, 1, 1, 1]] }, "macros": { "slots": [{ "steps": [] }, { "steps": [], "foreign": true }] },
        "controller": { "light": 2, "profiles": [Profile::default()], "active": null, "button_names": [], "usual_buttons": [], "outputs": [], "options": [], "stick_max": 128, "trigger_max": 255 },
        "settings": [{ "id": "/a/0", "group": "g", "name": "n", "shown": "", "kind": { "type": "color" }, "value": "#000000" }, { "id": "x", "group": "g", "name": "n", "shown": "", "kind": { "type": "text" }, "value": "y" }], "raw": {}
    })).unwrap()
}
#[test]
fn every_change_shows_in_the_state_and_can_be_taken_back() {
    let profile = Profile { enabled: true, buttons: Some(vec![1]), ..Default::default() };
    let changes = [stage(0, 900), Change::StageColor { index: 0, color: "#123456".into() }, Change::StageEnabled { index: 2, enabled: true }, Change::ActiveStage { index: 0 }, hz(500),
        Change::Power(Power { sleep_seconds: 60, debounce_ms: 8 }), Change::Lighting(Lighting { effect: 2, brightness: 3, speed: 2, hue: 7, saturation: 9 }), Change::Light { code: 3 },
        Change::Button { slot: 4, code: 6, modifier: 0, key: 0 }, Change::Profile { index: 0, profile }, Change::Key { layer: 1, row: 1, col: 0, code: 9 },
        Change::Macro { index: 0, value: Macro { steps: vec![Step::Text { text: "a".into() }], foreign: false } }, Change::Setting { id: "/a/0".into(), value: "#ffffff".into() }];
    let then = state();
    let with = |list: &[Change], from: &DeviceState| list.iter().fold(from.clone(), |mut s, c| { put(&mut s, c); s });
    for c in &changes {
        let now = with(std::slice::from_ref(c), &then);
        assert!(now != then, "{c:?}");
        let undo = back(&now, &then);
        assert_eq!((undo.len(), with(&undo, &now)), (1, then.clone()), "{c:?}");
    }
    let all = with(&changes, &then);
    assert_eq!((all.buttons[0].action.as_str(), back(&all, &then).len()), ("Forward", changes.len()));
    assert_eq!(with(&back(&all, &then), &all), then);
    assert!(back(&then, &then).is_empty());
    let mut ids: Vec<_> = changes.iter().map(id_of).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), changes.len());
    // A macro made elsewhere cannot be written back, and nonsense changes nothing.
    assert!(back(&with(&[Change::Macro { index: 1, value: Macro::default() }], &then), &then).is_empty());
    assert_eq!(with(&[stage(9, 1), Change::Key { layer: 9, row: 9, col: 9, code: 1 }], &then), then);
}
#[test]
fn the_stage_in_use_hands_over_before_it_is_switched_off() {
    let dpi = state().dpi.unwrap();
    let off = |index| Change::StageEnabled { index, enabled: false };
    assert_eq!(switch_stage(&dpi, 1, false), [Change::ActiveStage { index: 0 }, off(1)]);
    assert_eq!(switch_stage(&dpi, 0, false), [off(0)]);
    let stage = |dpi| DpiStage { dpi, enabled: true, color: String::new() };
    assert_eq!(switch_stage(&Dpi { active: 0, min: 50, max: 100, stages: vec![stage(Some(800)), stage(None)] }, 0, false), []);
}
#[test]
fn numbers_stay_in_the_range_and_steps_of_the_device() {
    assert_eq!([snap_dpi(1234.0, 50, 12000), snap_dpi(10040.0, 50, 12000), snap_dpi(99999.0, 50, 12000), snap_dpi(0.0, 100, 12000)], [1250, 10000, 12000, 100]);
    assert_eq!([move_range([0, 128], 0, 50.0, 128), move_range([60, 70], 0, 90.0, 100), move_range([60, 70], 1, 10.0, 100)], [[64, 128], [69, 70], [60, 61]]);
    let row = steps("x", "", 90, &[30, 60, 120], |v| format!("{v} s"), |_, _| {});
    let Kind::Slider { value, max, show, .. } = &row.item.kind else { panic!() };
    assert_eq!((*value, *max, show(2.0), show(3.0)), (2.0, 3.0, "90 s".into(), "120 s".into()));
}
#[test]
fn colours_and_key_codes() {
    for hex in ["#ff0000", "#00ff00", "#0000ff", "#ffffff"] { let (hue, saturation) = from_hex(hex); assert_eq!(to_hex(&Lighting { effect: 0, brightness: 0, speed: 0, hue, saturation }), hex); }
    let name = |code, name: &str| Name { code, name: name.into(), group: String::new() };
    let names = [name(6, "C"), name(0x7f09, "Show battery")];
    assert_eq!([key_name(&names, 0x306), key_name(&names, 0x7f09), key_name(&names, 0x5300)], ["Ctrl+Shift+C", "Show battery", "0x5300"]);
    assert_eq!([mods_of(0x106), mods_of(0x5221), mods_of(6)], [0x100, 0, 0]);
}
#[test]
fn ready_made_looks_use_the_effects_and_limits_of_the_keyboard() {
    let info = serde_json::from_value(json!({ "effects": ["Off", "Wave", "Solid"], "max_brightness": 9, "max_speed": 4 })).unwrap();
    let looks = crate::keyboard::ready_looks(&info, &Lighting { effect: 1, brightness: 1, speed: 1, hue: 5, saturation: 6 });
    assert_eq!(looks.iter().map(|l| l.card.id.as_str()).collect::<Vec<_>>(), ["Warm desk", "Clear white", "Night", "Rainbow", "Battery saver"]);
    assert!(looks.iter().all(|l| l.light.effect < 3 && l.light.brightness <= 9 && l.light.speed <= 4));
    assert_eq!(looks.last().unwrap().light, Lighting { effect: 0, brightness: 0, speed: 0, hue: 5, saturation: 6 });
}
#[test]
fn groups_become_tabs_and_what_does_not_fit_goes_under_more() {
    assert_eq!((place("Profile 2, in use").part, place("Keys held with the SteelSeries key").part, place("Key colours").label), ("2, in use".into(), "With SteelSeries".into(), "Colors".into()));
    let make = |ids: &[&'static str]| ids.iter().map(|id| { let id = *id; tab(id, id, move |_| vec![Item::text(id, id, "").into()], None) }).collect::<Vec<Part>>();
    let ids = |t: &[Part]| t.iter().map(|t| t.id).collect::<Vec<_>>();
    assert_eq!(ids(&fit(make(&["a", "b", "c", "d", "e"]))), ["a", "b", "c", "d", "e"]);
    let many = fit(make(&["a", "b", "c", "d", "e", "f"]));
    assert_eq!(ids(&many), ["a", "b", "c", "d", "more"]);
    let (_, one) = crate::session::pretend(&super::sim::nothing(), super::pages::found("mouse"), None, None);
    let s = one.lock();
    let folds = (many[4].rows)(&s);
    assert_eq!(folds.iter().map(|f| f.item.label.as_str()).collect::<Vec<_>>(), ["e", "f"]);
    assert!(matches!(&folds[1].item.kind, Kind::Fold { items, open: false } if items[0].id == "f"));
    assert_eq!((fit(make(&["a", "a"]))[0].rows)(&s).len(), 2);
    assert!(matches!(choose("x", "", 0, numbered((0..6).map(|i| (i, "x")))).kind, Kind::Select { .. }));
}
#[test]
fn controllers_options_find_their_tab_and_a_job_lights_up_every_button_that_has_it() {
    assert_eq!(["Swap triggers", "Invert left stick X", "Swap sticks", "Swap left stick and D-pad", "D-pad without diagonals"].map(option_tab), ["triggers", "sticks", "sticks", "buttons", "buttons"]);
    let input = desktopus_core::families::bitdo_input::Input { held: vec!["A"], left: [0; 2], right: [0; 2], triggers: 0 };
    assert_eq!(held_parts(Some(&input), 4, |i| ["A", "", "B", "A"][i].into()), ["0".to_string(), "3".into()].into());
    assert!(held_parts(None, 4, |_| "A".into()).is_empty());
    let line = curve_path(0.1, 0.9, Some(&[[0.0, 0.0], [0.4, 0.1], [1.0, 1.0]]));
    assert!(line.starts_with("M0.0 160.0L38.0 160.0C") && line.ends_with("L380.0 10.0"), "{line}");
}
#[test]
fn only_refusals_before_anything_is_sent_count_as_asleep() {
    assert!(is_away(ASLEEP) && is_away("The device is no longer connected") && !is_away("The mouse kept its old settings"));
}
#[test]
fn a_recording_lets_go_of_every_key_and_keeps_pauses_only_when_asked() {
    let take = |pauses| {
        let mut r = Recorder::new(pauses);
        for (code, down, time) in [(Code::ControlLeft, true, 0.0), (Code::KeyC, true, 100.0), (Code::KeyC, true, 120.0), (Code::KeyC, false, 163.0), (Code::Fn, true, 170.0), (Code::KeyZ, false, 180.0)] { r.key(code, down, time); }
        r.stop()
    };
    let waits = |steps: &[Step]| steps.iter().filter_map(|s| if let Step::Wait { ms } = s { Some(*ms) } else { None }).collect::<Vec<_>>();
    let steps = take(false);
    let keys: Vec<_> = steps.iter().filter(|s| !matches!(s, Step::Wait { .. })).cloned().collect();
    assert_eq!(keys, [Step::Down { key: 0xe0 }, Step::Down { key: 6 }, Step::Up { key: 6 }, Step::Up { key: 0xe0 }]);
    assert_eq!((waits(&steps), waits(&take(true))), (vec![20, 20, 20], vec![100, 60, 20]));
    Macro { steps: steps.clone(), foreign: false }.check().unwrap();
    let name = |k| if k == 6 { "C".to_string() } else { "Ctrl".into() };
    assert_eq!(shown(&steps, name), ["Ctrl ↓", "C", "Ctrl ↑"]);
    assert_eq!(shown(&[Step::Text { text: "Hi".into() }, Step::Wait { ms: 1500 }], name), ["\"Hi\"", "1.5 s"]);
    use Code::*;
    assert_eq!([KeyA, KeyZ, Digit1, Digit0, Enter, Backslash, Semicolon, Slash, CapsLock, F1, F12, PrintScreen, ArrowUp, NumLock, NumpadEnter].map(usage), [4, 0x1d, 0x1e, 0x27, 0x28, 0x31, 0x33, 0x38, 0x39, 0x3a, 0x45, 0x46, 0x52, 0x53, 0x58].map(Some));
    assert_eq!([Numpad1, Numpad0, NumpadDecimal, IntlBackslash, ContextMenu, F13, F24, ControlLeft, SuperLeft, SuperRight].map(usage), [0x59, 0x62, 0x63, 0x64, 0x65, 0x68, 0x73, 0xe0, 0xe3, 0xe7].map(Some));
    assert_eq!([Fn, FnLock, F25, NumpadComma, BrowserBack].map(usage), [None; 5]);
}
