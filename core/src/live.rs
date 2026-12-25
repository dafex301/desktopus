//! Shows what a controller sends right now. It only listens.
//!
//! Windows and macOS hand out every controller as a HID device that describes
//! its own reports, so one parser serves them all. Linux keeps Xbox controllers
//! out of HID; there the `gilrs` crate reads the system's own controller events.
use crate::definition::{ControllerLook, Labels, Sticks};
use crate::families::bitdo_input::{self, Input};
use crate::hid::{Bus, Interface};
use crate::Result;
use std::time::{Duration, Instant};

pub const HINT: &str =
    "Live view only: the buttons and sticks below work, but Desktopus cannot change the settings of this controller.";

/// Gives the next moment of a controller, or `None` when nothing arrived in time.
pub type Source<'a> = Box<dyn FnMut(Duration) -> Result<Option<Input>> + 'a>;

pub fn is_pad(i: &Interface) -> bool {
    i.usage_page == 1 && matches!(i.usage, 4 | 5)
}

/// The drawing for a controller without a device file.
pub fn look(vid: u16) -> ControllerLook {
    match vid {
        0x054c => ControllerLook { sticks: Sticks::Symmetric, labels: Labels::Playstation },
        0x057e => ControllerLook { sticks: Sticks::Offset, labels: Labels::Nintendo },
        0x046d => ControllerLook { sticks: Sticks::Symmetric, labels: Labels::Xbox },
        _ => ControllerLook { sticks: Sticks::Offset, labels: Labels::Xbox },
    }
}

/// Calls `tell` on every change of the controller `key` until `go_on` says no.
/// `None` means that the controller is not connected.
pub fn watch(bus: &dyn Bus, key: &str, go_on: impl Fn() -> bool, tell: impl FnMut(Option<Input>)) {
    #[cfg(target_os = "linux")]
    {
        let _ = bus;
        let pads = std::cell::RefCell::new(None);
        follow(go_on, tell, || system::source(&pads, key));
    }
    #[cfg(not(target_os = "linux"))]
    follow(go_on, tell, || hid_source(bus, key));
}

/// Opens the source again whenever it breaks off.
fn follow<S: FnMut(Duration) -> Result<Option<Input>>>(
    go_on: impl Fn() -> bool,
    mut tell: impl FnMut(Option<Input>),
    mut open: impl FnMut() -> Result<S>,
) {
    let mut last: Option<Option<Input>> = None;
    let mut told = Instant::now();
    let mut waiting = None;
    while go_on() {
        let lost: Result<()> = (|| {
            let mut source = open()?;
            while go_on() {
                // Silence means that the latest position still counts.
                let Some(now) = source(Duration::from_millis(30))?.or_else(|| waiting.take()) else { continue };
                let before = last.as_ref().and_then(Option::as_ref);
                // Buttons go out at once, stick movement at most 60 times a second.
                let pressed = before.is_none_or(|b| b.held != now.held);
                if pressed || (before != Some(&now) && told.elapsed() >= Duration::from_millis(17)) {
                    last = Some(Some(now.clone()));
                    told = Instant::now();
                    waiting = None;
                    tell(Some(now));
                } else {
                    waiting = Some(now);
                }
            }
            Ok(())
        })();
        if lost.is_err() && go_on() {
            waiting = None;
            if last != Some(None) {
                last = Some(None);
                tell(None);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    }
}

/// Reads the controller's HID interface.
pub fn hid_source(bus: &dyn Bus, key: &str) -> Result<Source<'static>> {
    let list = crate::scan::groups(bus)?.remove(key).ok_or("not connected")?;
    let pad = list.iter().find(|i| is_pad(i)).ok_or("not a controller")?;
    let mut ch = bus.open(pad)?;
    if (pad.vid, pad.pid) == (0x2dc8, 0x310b) && cfg!(windows) {
        return Ok(Box::new(move |wait| Ok(bitdo_input::input(&ch.read(wait)?))));
    }
    let layout = Layout::new(&ch.descriptor()?, pad.vid).ok_or("This controller does not describe its buttons")?;
    Ok(Box::new(move |wait| Ok(layout.input(&ch.read(wait)?))))
}

/// Button names in the order the reports number them, by position as on an Xbox controller.
const XBOX: &[&str] =
    &["A", "B", "X", "Y", "LB", "RB", "View", "Menu", "Left stick click", "Right stick click", "Home"];
/// Also the usual order of PC controllers in their DirectInput mode.
const PLAYSTATION: &[&str] = &[
    "X", "A", "B", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "Left stick click", "Right stick click", "Home",
];
const NINTENDO: &[&str] = &[
    "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "View", "Menu", "Left stick click", "Right stick click", "Home",
];
/// The order of the Android and Linux rules, used by Bluetooth controllers.
const ANDROID: &[&str] = &[
    "A", "B", "", "X", "Y", "", "LB", "RB", "LT", "RT", "View", "Menu", "Home", "Left stick click", "Right stick click",
];

const X: u32 = 0x1_0030;
const Y: u32 = 0x1_0031;
const Z: u32 = 0x1_0032;
const RX: u32 = 0x1_0033;
const RY: u32 = 0x1_0034;
const RZ: u32 = 0x1_0035;
const HAT: u32 = 0x1_0039;
const ACCELERATOR: u32 = 0x2_00c4;
const BRAKE: u32 = 0x2_00c5;
const BUTTON: u32 = 0x9_0000;

#[derive(Clone, Debug)]
struct Field {
    report: u8,
    bit: usize,
    size: usize,
    /// Usage page and usage.
    usage: u32,
    min: i64,
    max: i64,
}

/// Where the controller keeps its buttons and sticks.
#[derive(Clone, Debug)]
pub struct Layout {
    vid: u16,
    /// Reports start with their number.
    numbered: bool,
    fields: Vec<Field>,
    names: &'static [&'static str],
    right: [u32; 2],
    /// LT and RT. One shared value when both are the same.
    triggers: Option<[u32; 2]>,
}

impl Layout {
    /// Reads a HID report descriptor.
    pub fn new(descriptor: &[u8], vid: u16) -> Option<Layout> {
        let (fields, numbered) = fields(descriptor);
        let has = |u: u32| fields.iter().any(|f| f.usage == u);
        if !has(X) || !has(Y) {
            return None;
        }
        let shared = has(Z) && !has(RZ) && has(RX) && has(RY);
        let right = if has(Z) && has(RZ) { [Z, RZ] } else { [RX, RY] };
        let triggers = match () {
            _ if has(ACCELERATOR) && has(BRAKE) => Some([BRAKE, ACCELERATOR]),
            _ if shared => Some([Z, Z]),
            _ if right == [Z, RZ] && has(RX) && has(RY) => Some([RX, RY]),
            _ => None,
        };
        let buttons = fields.iter().filter(|f| f.usage >> 16 == 9).count();
        let names = match vid {
            0x054c => PLAYSTATION,
            0x057e => NINTENDO,
            _ if shared => XBOX,
            _ if buttons >= 15 => ANDROID,
            0x045e => XBOX,
            _ => PLAYSTATION,
        };
        Some(Layout { vid, numbered, fields, names, right, triggers })
    }

    pub fn input(&self, report: &[u8]) -> Option<Input> {
        let short;
        let report = match (self.vid, report) {
            // Over Bluetooth, games switch PlayStation controllers to longer
            // reports. These hold the same values as report 1 in another place.
            (0x054c, [0x11, _, _, d @ ..]) if d.len() >= 9 => {
                short = [&[1], &d[..9]].concat();
                &short[..]
            }
            (0x054c, [0x31, _, d @ ..]) if d.len() >= 10 => {
                short = [&[1], &d[..4], &d[7..10], &d[4..6]].concat();
                &short[..]
            }
            _ => report,
        };
        let id = if self.numbered { *report.first()? } else { 0 };
        let mine = || self.fields.iter().filter(move |f| f.report == id);
        // Too short: not a whole report.
        if mine().any(|f| f.usage >> 16 < 0xff00 && f.value(report).is_none()) {
            return None;
        }
        let value = |usage: u32| mine().find(|f| f.usage == usage).and_then(|f| Some((f, f.value(report)?)));
        let axis = |usage: u32| value(usage).map(|(f, v)| f.scaled(v, 200) - 100);
        // A resting stick trembles a little; showing that would never stop.
        let calm = |v: i64| if v.abs() < 3 { 0 } else { v.clamp(-100, 100) as i8 };
        let stick = |[x, y]: [u32; 2]| Some([calm(axis(x)?), calm(axis(y)?)]);
        let left = stick([X, Y])?;
        let right = stick(self.right).unwrap_or_default();

        let mut held: Vec<&'static str> = vec![];
        for f in mine().filter(|f| f.usage > BUTTON) {
            let name = self.names.get((f.usage - BUTTON) as usize - 1).copied().unwrap_or("");
            if !name.is_empty() && f.value(report) == Some(1) {
                held.push(name);
            }
        }
        if let Some((f, v)) = value(HAT).filter(|(f, v)| (f.min..=f.max).contains(v)) {
            // Clockwise from up, in 8 steps.
            hold_pad(&mut held, (v - f.min) * 8 / (f.max - f.min + 1).max(1));
        }
        let (lt, rt) = match self.triggers {
            Some([a, b]) if a == b => {
                let v = axis(a).unwrap_or(0);
                (v.max(0), (-v).max(0))
            }
            Some([a, b]) => {
                let percent = |u| value(u).map_or(0, |(f, v)| f.scaled(v, 100));
                (percent(a), percent(b))
            }
            None => (0, 0),
        };
        hold_moved(&mut held, left, right, lt > 50, rt > 50);
        Some(Input { held, left, right, triggers: calm(lt - rt) })
    }
}

fn hold_pad(held: &mut Vec<&'static str>, step: i64) {
    for (name, steps) in
        [("D-pad up", [7, 0, 1]), ("D-pad right", [1, 2, 3]), ("D-pad down", [3, 4, 5]), ("D-pad left", [5, 6, 7])]
    {
        if steps.contains(&step) {
            held.push(name);
        }
    }
}

/// Sticks and triggers count as held from half way.
fn hold_moved(held: &mut Vec<&'static str>, left: [i8; 2], right: [i8; 2], lt: bool, rt: bool) {
    for (on, name) in [
        (left[0] < -50, "Left stick left"),
        (left[0] > 50, "Left stick right"),
        (left[1] < -50, "Left stick up"),
        (left[1] > 50, "Left stick down"),
        (right[0] < -50, "Right stick left"),
        (right[0] > 50, "Right stick right"),
        (right[1] < -50, "Right stick up"),
        (right[1] > 50, "Right stick down"),
        (lt, "LT"),
        (rt, "RT"),
    ] {
        if on && !held.contains(&name) {
            held.push(name);
        }
    }
}

impl Field {
    fn value(&self, report: &[u8]) -> Option<i64> {
        let raw = (0..self.size).try_fold(0u64, |v, i| {
            let at = self.bit + i;
            Some(v | ((report.get(at / 8)? >> (at % 8) & 1) as u64) << i)
        })?;
        let negative = self.min < 0 && self.size > 0 && raw >> (self.size - 1) & 1 == 1;
        Some(if negative { raw as i64 - (1i64 << self.size) } else { raw as i64 })
    }

    fn scaled(&self, v: i64, top: i64) -> i64 {
        ((v - self.min) * top + (self.max - self.min) / 2) / (self.max - self.min).max(1)
    }
}

/// The parts of a HID report descriptor that matter here: single values in input reports.
fn fields(d: &[u8]) -> (Vec<Field>, bool) {
    #[derive(Clone, Default)]
    struct Global {
        page: u32,
        min: i64,
        max: i64,
        size: usize,
        count: usize,
        report: u8,
    }
    let mut g = Global::default();
    let (mut saved, mut out, mut numbered) = (vec![], vec![], false);
    let mut used = std::collections::BTreeMap::<u8, usize>::new();
    let (mut usages, mut range) = (vec![], (0u32, 0u32));
    let mut i = 0;
    while i < d.len() {
        if d[i] == 0xfe {
            i += 3 + d.get(i + 1).copied().unwrap_or(0) as usize;
            continue;
        }
        let len = [0, 1, 2, 4][(d[i] & 3) as usize];
        let Some(bytes) = d.get(i + 1..i + 1 + len) else { break };
        let v = bytes.iter().rev().fold(0u32, |v, b| v << 8 | *b as u32);
        let signed = match len {
            1 => v as u8 as i8 as i64,
            2 => v as u16 as i16 as i64,
            _ => v as i32 as i64,
        };
        let full = |v: u32, page: u32| if len == 4 { v } else { page << 16 | v };
        match d[i] & 0xfc {
            0x04 => g.page = v,
            0x14 => g.min = signed,
            // Some controllers write 65535 in two bytes, which reads as -1.
            0x24 => g.max = if signed < g.min { v as i64 } else { signed },
            0x74 => g.size = (v as usize).min(64),
            0x94 => g.count = (v as usize).min(4096),
            0x84 => (g.report, numbered) = (v as u8, true),
            0xa4 => saved.push(g.clone()),
            0xb4 => g = saved.pop().unwrap_or_default(),
            0x08 => usages.push(full(v, g.page)),
            0x18 => range.0 = full(v, g.page),
            0x28 => range.1 = full(v, g.page),
            0x80 => {
                let start = used.entry(g.report).or_default();
                // Skips padding (constant) and lists (not variable).
                if v & 3 == 2 && g.size <= 32 {
                    for k in 0..g.count {
                        let usage = match range {
                            (0, 0) => usages.get(k).or(usages.last()).copied(),
                            (a, b) => Some(a + k as u32).filter(|u| *u <= b),
                        };
                        if let Some(usage) = usage {
                            let bit = *start + k * g.size;
                            out.push(Field { report: g.report, bit, size: g.size, usage, min: g.min, max: g.max });
                        }
                    }
                }
                *start += g.size * g.count;
            }
            _ => {}
        }
        if d[i] >> 2 & 3 == 0 {
            (usages, range) = (vec![], (0, 0));
        }
        i += 1 + len;
    }
    if numbered {
        out.iter_mut().for_each(|f| f.bit += 8);
    }
    (out, numbered)
}

/// Controllers as Linux knows them, whatever driver they use.
#[cfg(target_os = "linux")]
mod system {
    use super::{hold_moved, Input, Source};
    use crate::Result;
    use gilrs::{Axis, Button, Gamepad, Gilrs, GilrsBuilder};
    use std::cell::RefCell;

    const BUTTONS: [(Button, &str); 17] = [
        (Button::South, "A"),
        (Button::East, "B"),
        (Button::West, "X"),
        (Button::North, "Y"),
        (Button::LeftTrigger, "LB"),
        (Button::RightTrigger, "RB"),
        (Button::LeftTrigger2, "LT"),
        (Button::RightTrigger2, "RT"),
        (Button::Select, "View"),
        (Button::Start, "Menu"),
        (Button::Mode, "Home"),
        (Button::LeftThumb, "Left stick click"),
        (Button::RightThumb, "Right stick click"),
        (Button::DPadUp, "D-pad up"),
        (Button::DPadDown, "D-pad down"),
        (Button::DPadLeft, "D-pad left"),
        (Button::DPadRight, "D-pad right"),
    ];

    fn input(pad: &Gamepad) -> Input {
        let mut held: Vec<_> = BUTTONS.iter().filter(|(b, _)| pad.is_pressed(*b)).map(|(_, name)| *name).collect();
        let axis = |a| (pad.value(a) * 100.0).round() as i8;
        let left = [axis(Axis::LeftStickX), -axis(Axis::LeftStickY)];
        let right = [axis(Axis::RightStickX), -axis(Axis::RightStickY)];
        let pull = |b| pad.button_data(b).map_or(0.0, |d| d.value());
        let (lt, rt) = (pull(Button::LeftTrigger2), pull(Button::RightTrigger2));
        hold_moved(&mut held, left, right, lt > 0.5, rt > 0.5);
        Input { held, left, right, triggers: ((lt - rt) * 100.0) as i8 }
    }

    /// `pads` stays open between tries: each opening leaves a thread behind for a while.
    pub fn source<'a>(pads: &'a RefCell<Option<Gilrs>>, key: &'a str) -> Result<Source<'a>> {
        if pads.borrow().is_none() {
            let new = GilrsBuilder::new().with_force_feedback(false).build().map_err(|e| e.to_string())?;
            pads.replace(Some(new));
        }
        let is_mine = move |p: &Gamepad| {
            matches!((p.vendor_id(), p.product_id()), (Some(v), Some(d)) if format!("{v:04x}:{d:04x}") == key)
        };
        let mut first = true;
        Ok(Box::new(move |wait| {
            let mut pads = pads.borrow_mut();
            let pads = pads.as_mut().ok_or("no controllers")?;
            let event = pads.next_event_blocking(Some(wait)).map(|e| e.id);
            let mine = pads.gamepads().find(|(id, p)| is_mine(p) && event.is_none_or(|e| e == *id));
            match mine {
                Some((_, p)) if event.is_some() || std::mem::take(&mut first) => Ok(Some(input(&p))),
                None if !pads.gamepads().any(|(_, p)| is_mine(&p)) => Err("not connected".into()),
                _ => Ok(None),
            }
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(hex: &str) -> Vec<u8> {
        let hex: String = hex.split_whitespace().collect();
        (0..hex.len() / 2).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()).collect()
    }

    // Five 16-bit axes, ten buttons and the D-pad, as Windows describes every XInput controller.
    const XINPUT: &str = "0501 0905 a101 0930 0931 1500 27ffff0000 7510 9502 8102 0933 0934 8102 0932 9501 8102
        0509 1901 290a 1500 2501 7501 950a 8102 0501 0939 1501 2508 7504 9501 8142 7502 9501 8103 7508 9502 8103 c0";
    // The start of the DualShock 4's own description.
    const DUALSHOCK: &str = "0501 0905 a101 8501 0930 0931 0932 0935 1500 26ff00 7508 9504 8102
        0939 1500 2507 3500 463b01 6514 7504 9501 8142 6500 0509 1901 290e 1500 2501 7501 950e 8102
        0600ff 0920 7506 9501 1500 257f 8102 0501 0933 0934 1500 26ff00 7508 9502 8102 c0";

    #[test]
    fn agrees_with_the_8bitdo_reader_on_captured_reports() {
        let layout = Layout::new(&bytes(XINPUT), 0x2dc8).unwrap();
        for report in [
            "0080ff7f008000800080 00000000",
            "0080ff7f008000800080 01000000",
            "0080ff7f008000800080 08000000",
            "0080ff7f008000800080 00040000",
            "0080ff7f008000800080 000c0000",
            "0080ff7f008000800080 00140000",
            "0080ff7f008000800080 001c0000",
            "0080ff7f3f0240480080 00000000",
            "0080ff7fffff00000080 01000000",
            "0080ff7f0080008080ff 00000000",
        ] {
            let (mut a, mut b) = (layout.input(&bytes(report)).unwrap(), bitdo_input::input(&bytes(report)).unwrap());
            a.held.sort();
            b.held.sort();
            assert_eq!(a.held, b.held, "{report}");
            for (x, y) in [(a.left, b.left), (a.right, b.right), ([a.triggers, 0], [b.triggers, 0])] {
                assert!((x[0] - y[0]).abs() <= 1 && (x[1] - y[1]).abs() <= 1, "{report}: {a:?} {b:?}");
            }
        }
        assert_eq!(layout.input(&[0; 4]), None);
    }

    #[test]
    fn reads_playstation_reports_on_cable_and_bluetooth() {
        let layout = Layout::new(&bytes(DUALSHOCK), 0x054c).unwrap();
        let read = |hex: &str| layout.input(&bytes(hex)).unwrap();
        // Sticks at rest, D-pad released, cross and R1 held, L2 pulled.
        let expected = read("01 80 80 80 80 28 02 00 ff 00");
        assert_eq!(expected.held, ["A", "RB", "LT"]);
        assert_eq!((expected.left, expected.triggers), ([0, 0], 100));
        assert_eq!(read("01 00 80 80 ff 02 00 01 00 00").held, ["Home", "D-pad right", "Left stick left", "Right stick down"]);
        assert_eq!(read("11 c0 00 80 80 80 80 28 02 00 ff 00 00 00"), expected);
        assert_eq!(read("31 01 80 80 80 80 ff 00 5a 28 02 00 00 00"), expected);
        assert_eq!(layout.input(&bytes("05 80 80 80 80 28 02 00 ff 00")), None);
    }

    #[test]
    fn reads_a_controller_with_android_button_order() {
        // The description a Flydigi Vader 4 Pro sends: buttons listed from the last bit on.
        let layout = Layout::new(
            &bytes(
                "0501 0905 a101 7508 9504 1500 26ff00 3500 46ff00 0930 0931 0932 0935 8102 7504 9501 2507 463b01 6514 0939
                 8142 6500 2501 4501 050c 0969 7501 9501 8102 0509 0914 0913 0912 0911 0910 090f 090e 090c 090b 090a 0909
                 0908 0907 0906 0905 0904 0903 0902 0901 7501 9513 8102 0502 1500 26ff00 09c5 09c4 9502 7508 8102 c0",
            ),
            0x04b4,
        )
        .unwrap();
        // Button 1 is the last of the 19 button bits, brake the first of the last two bytes.
        let i = layout.input(&bytes("80 80 80 ff 0f 00 80 ff 00")).unwrap();
        assert_eq!(i.held, ["A", "Right stick down", "LT"]);
    }

    #[test]
    fn survives_broken_descriptions() {
        let whole = bytes(DUALSHOCK);
        for end in 0..whole.len() {
            if let Some(l) = Layout::new(&whole[..end], 0) {
                for n in 0..12 {
                    let _ = l.input(&vec![0xff; n]);
                }
            }
        }
        let _ = Layout::new(&bytes("0501 0930 0931 1500 1500 75ff 96ffff 8102"), 0);
        assert!(Layout::new(&[], 0).is_none());
    }
}
