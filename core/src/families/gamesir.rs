//! GameSir Cyclone 2, on its cable or its 2.4 GHz receiver.
//!
//! The pad keeps four profiles of 680 bytes and saves every write by itself.
//! Only the commands below are ever sent. The firmware loader, calibration and
//! raw memory commands are not in this module.
use super::beken::{hex, unhex};
use crate::hid::{Bus, Channel, Interface};
use crate::model::*;
use crate::Result;
use std::time::{Duration, Instant};

const WRITE: u8 = 0x03;
const READ: u8 = 0x04;
const DATA: u8 = 0x05;
const ACK: u8 = 0x06;
const SWITCH: u8 = 0x07;
const VERSION: u8 = 0x09;
const CURRENT: u8 = 0x0b;
/// Keeps the settings channel open.
const HEARTBEAT: u8 = 0xf2;

const SIZE: usize = 680;
const PROFILES: usize = 4;
const LIGHT_BANK: u8 = 0x20;
const LIGHTS: u32 = 4;
const MAX: u8 = 100;

// Places inside a profile. The right side repeats the left at a fixed distance.
const MOTORS: usize = 0x20;
const RATE: usize = 0x2e;
const TRIGGER_ZONE: [usize; 2] = [0x1f0, 0x20c];
const STICK_ZONE: [usize; 2] = [0x228, 0x248];
const STICK_CURVE: [usize; 2] = [0x22d, 0x24d];
const RATES: [u16; 3] = [250, 500, 1000];

const NOTHING: u32 = 255;
const HOME: usize = 13;

/// Name, what it does by itself, and where its job is stored, in the order of
/// Desktopus's drawing. A job is an on switch and up to three buttons.
const BUTTONS: [(&str, u32, usize); 20] = [
    ("A", 9, 0x7a),
    ("B", 10, 0x81),
    ("X", 11, 0x88),
    ("Y", 12, 0x8f),
    ("LB", 5, 0x5e),
    ("RB", 6, 0x65),
    ("LT", 19, 0x1f5),
    ("RT", 20, 0x211),
    ("Left stick", 7, 0x6c),
    ("Right stick", 8, 0x73),
    ("View", 14, 0x9d),
    ("Menu", 15, 0xa4),
    ("Capture", 16, 0xab),
    ("Home", 13, 0x96),
    ("Up", 1, 0x42),
    ("Down", 2, 0x49),
    ("Left", 3, 0x50),
    ("Right", 4, 0x57),
    ("R4", NOTHING, 0x151),
    ("L4", NOTHING, 0xb2),
];

const OUTPUTS: [(u32, &str); 27] = [
    (NOTHING, "Nothing"),
    (9, "A"),
    (10, "B"),
    (11, "X"),
    (12, "Y"),
    (5, "LB"),
    (6, "RB"),
    (19, "LT"),
    (20, "RT"),
    (7, "Left stick click"),
    (8, "Right stick click"),
    (14, "View"),
    (15, "Menu"),
    (13, "Home"),
    (16, "Screenshot"),
    (1, "D-pad up"),
    (2, "D-pad down"),
    (3, "D-pad left"),
    (4, "D-pad right"),
    (21, "Left stick up"),
    (22, "Left stick down"),
    (23, "Left stick left"),
    (24, "Left stick right"),
    (25, "Right stick up"),
    (26, "Right stick down"),
    (27, "Right stick left"),
    (28, "Right stick right"),
];

/// Bit, name, and the byte that holds it as 0 or 1.
const OPTIONS: [(u32, &str, usize); 7] = [
    (0x1, "Invert left stick X", 0x23b),
    (0x2, "Invert left stick Y", 0x23c),
    (0x4, "Invert right stick X", 0x25b),
    (0x8, "Invert right stick Y", 0x25c),
    (0x10, "D-pad without diagonals", 0x2b),
    (0x20, "Swap A with B and X with Y on a PC", 0x2c),
    (0x40, "Swap A with B and X with Y on a Switch", 0x2d),
];

/// Kind, strength and the first four of five points, as the official app writes
/// them. The table comes from Deadband (MIT, see CREDITS.md).
const CURVES: [(&str, [u8; 10]); 3] = [
    ("Straight", [0, 0x64, 0, 0, 0x28, 0x29, 0x80, 0x80, 0xd7, 0xd6]),
    ("Finer near the centre", [1, 0x64, 0, 0, 0x5e, 0x17, 0xb0, 0x4f, 0xe8, 0xa1]),
    ("Quicker near the centre", [2, 0x64, 0, 0, 0x28, 0x4d, 0x80, 0x80, 0xd7, 0xb3]),
];

/// On a cable the pad has two such interfaces, and only one answers.
pub fn interfaces(list: &[Interface]) -> impl Iterator<Item = &Interface> {
    list.iter().filter(|i| i.vid == 0x3537 && i.usage_page == 0xfff0)
}

pub struct Pad {
    ch: Box<dyn Channel>,
    beat: Option<Instant>,
    battery: Option<Battery>,
    version: String,
}

pub fn open(bus: &dyn Bus, list: &[Interface]) -> Result<Pad> {
    for i in interfaces(list) {
        let Ok(ch) = bus.open(i) else { continue };
        let mut pad = Pad { ch, beat: None, battery: None, version: String::new() };
        if let Ok(r) = pad.ask(&[VERSION], 3, |r| r[1] == VERSION + 1) {
            // Four digits of UTF-16, "0352" for 3.5.2.
            let digits: Vec<_> = r[2..10].iter().step_by(2).filter(|c| c.is_ascii_digit()).map(|c| (*c as char).to_string()).collect();
            pad.version = digits.join(".").trim_start_matches("0.").into();
            return Ok(pad);
        }
    }
    Err("The controller did not answer. Press Home to wake it up, then try again.".into())
}

impl Pad {
    fn send(&mut self, args: &[u8]) -> Result<()> {
        let mut p = [0u8; 64];
        p[0] = 0x0f;
        p[1..1 + args.len()].copy_from_slice(args);
        self.ch.write(&p)
    }

    /// Sends a command until the right answer comes. A busy pad says so.
    fn ask(&mut self, args: &[u8], tries: usize, right: impl Fn(&[u8]) -> bool) -> Result<Vec<u8>> {
        for _ in 0..tries {
            if self.beat.is_none_or(|t| t.elapsed() > Duration::from_millis(800)) {
                self.send(&[HEARTBEAT, 0])?;
                self.beat = Some(Instant::now());
            }
            self.send(args)?;
            let end = Instant::now() + Duration::from_millis(220);
            while let Some(left) = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
                let r = self.ch.read(left)?;
                match r.as_slice() {
                    [] => break,
                    [0x12, ..] if r.len() > 36 && r[36] <= 100 => {
                        self.battery = Some(Battery { percent: r[36], charging: r[35] & 1 == 1 });
                    }
                    [0x10, ACK, 1, ..] => {
                        self.ch.pause(Duration::from_millis(40));
                        break;
                    }
                    [0x10, ..] if r.len() >= 64 && right(&r) => return Ok(r),
                    _ => {}
                }
            }
        }
        Err("The controller did not answer. Press Home to wake it up, then try again.".into())
    }

    fn done(&mut self, args: &[u8]) -> Result<()> {
        self.ask(args, 10, |r| r[1] == ACK && r[2] == 0).map(|_| ())
    }

    /// The profile in use, 1 to 4.
    fn current(&mut self) -> Result<u8> {
        Ok(self.ask(&[CURRENT], 5, |r| r[1] == CURRENT + 1 && (1..=PROFILES as u8).contains(&r[2]))?[2])
    }

    fn read_bank(&mut self, bank: u8, len: usize, tries: usize) -> Result<Vec<u8>> {
        let mut out = vec![];
        while out.len() < len {
            let n = 56.min(len - out.len());
            let [hi, lo] = (out.len() as u16).to_be_bytes();
            let place = [bank, hi, lo, n as u8];
            let r = self.ask(&[&[READ], &place[..]].concat(), tries, |r| r[1] == DATA && r[2..6] == place)?;
            out.extend_from_slice(&r[6..6 + n]);
        }
        Ok(out)
    }

    /// Sends only the bytes that differ.
    fn write_bytes(&mut self, bank: u8, old: &[u8], new: &[u8]) -> Result<()> {
        let mut i = 0;
        while i < old.len() {
            if old[i] == new[i] {
                i += 1;
                continue;
            }
            let len = (i..old.len().min(i + 48)).take_while(|k| old[*k] != new[*k]).count();
            let [hi, lo] = (i as u16).to_be_bytes();
            self.done(&[&[WRITE, bank, hi, lo, len as u8], &new[i..i + len]].concat())?;
            // Commands that follow each other too closely get lost.
            self.ch.pause(Duration::from_millis(20));
            i += len;
        }
        Ok(())
    }

    fn switch(&mut self, bank: u8) -> Result<()> {
        self.done(&[SWITCH, bank])?;
        self.ch.pause(Duration::from_millis(200));
        if self.current()? != bank {
            return Err("The controller did not switch to that profile".into());
        }
        Ok(())
    }

    /// A profile only takes changes while it is in use, so this switches to it
    /// for a moment.
    fn write_profile(&mut self, bank: u8, old: &[u8], new: &[u8]) -> Result<()> {
        if old == new {
            return Ok(());
        }
        let before = self.current()?;
        if before == bank {
            return self.write_active(bank, old, new);
        }
        let result = self.switch(bank).and_then(|_| self.write_active(bank, old, new));
        let back = self.switch(before).map_err(|_| format!("The controller now uses profile {bank} instead of {before}. Switch back on the controller."));
        result.and(back)
    }

    fn write_active(&mut self, bank: u8, old: &[u8], new: &[u8]) -> Result<()> {
        // Some firmware may only tell the truth about the profile in use.
        if self.read_bank(bank, SIZE, 10)? != old {
            return Err(format!("Profile {bank} holds other settings than Desktopus read before. Nothing was changed. Scan again."));
        }
        self.write_bytes(bank, old, new)?;
        if self.read_bank(bank, SIZE, 10)? != new {
            return Err("The controller kept some of its old settings".into());
        }
        Ok(())
    }

    /// The profiles that can be read right now, and the one in use.
    fn banks(&mut self) -> Result<([Option<Vec<u8>>; PROFILES], u8)> {
        let current = self.current()?;
        let mut out = [const { None }; PROFILES];
        for (i, bank) in out.iter_mut().enumerate() {
            let n = i as u8 + 1;
            *bank = match self.read_bank(n, SIZE, if n == current { 10 } else { 3 }) {
                Err(e) if n == current => return Err(e),
                r => r.ok(),
            };
        }
        Ok((out, current))
    }

    fn light(&mut self) -> Result<u8> {
        Ok(self.read_bank(LIGHT_BANK, 1, 3)?[0])
    }

    fn set_light(&mut self, code: u8) -> Result<()> {
        if code as u32 >= LIGHTS {
            return Err("That light effect does not exist on this controller".into());
        }
        let now = self.light()?;
        self.write_bytes(LIGHT_BANK, &[now], &[code])?;
        if self.light()? != code {
            return Err("The controller kept its old light effect".into());
        }
        Ok(())
    }
}

fn job(d: &[u8], i: usize) -> u32 {
    let (_, usual, at) = BUTTONS[i];
    let code = u32::from_le_bytes([d[at + 1], d[at + 2], d[at + 3], 0]);
    if d[at] & 1 == 0 || code == 0 { usual } else { code }
}

fn zones(d: &[u8], at: [usize; 2]) -> Option<Range> {
    let pair = |i: usize| if d[i] & 1 == 1 { [d[i + 1], d[i + 2]] } else { [0, MAX] };
    at.iter().any(|i| d[*i] & 1 == 1).then(|| Range { left: pair(at[0]), right: pair(at[1]) })
}

fn parse_profile(d: &[u8]) -> Profile {
    let jobs: Vec<u32> = (0..BUTTONS.len()).map(|i| job(d, i)).collect();
    let curve = |i: usize| if d[i] & 1 == 1 { d[i + 1] } else { 0 };
    Profile {
        enabled: true,
        buttons: jobs.iter().zip(BUTTONS).any(|(j, b)| *j != b.1).then_some(jobs),
        sticks: zones(d, STICK_ZONE),
        triggers: zones(d, TRIGGER_ZONE),
        vibration: Some([d[MOTORS], d[MOTORS + 1]]),
        options: Some(OPTIONS.iter().filter(|o| d[o.2] & 1 == 1).map(|o| o.0).sum()),
        gyro: None,
        curves: STICK_CURVE.iter().any(|i| d[*i] & 1 == 1).then(|| STICK_CURVE.map(curve)),
    }
}

/// Changes one profile. Everything else keeps its bytes.
fn edit(d: &mut [u8], new: &Profile) -> Result<()> {
    let old = parse_profile(d);
    if !new.enabled {
        return Err("The profiles of this controller are always on".into());
    }
    if new.gyro.is_some() {
        return Err("Desktopus does not change motion control on this controller".into());
    }
    if new.buttons != old.buttons {
        let usual: Vec<u32> = BUTTONS.iter().map(|b| b.1).collect();
        let jobs = new.buttons.as_ref().unwrap_or(&usual);
        if jobs.len() != BUTTONS.len() {
            return Err("That button setting does not exist on this controller".into());
        }
        for (i, code) in jobs.iter().enumerate() {
            if job(d, i) == *code {
                continue;
            }
            let at = BUTTONS[i].2;
            if i == HOME || !OUTPUTS.iter().any(|o| o.0 == *code) {
                return Err("That button setting does not exist on this controller".into());
            }
            let on = *code != usual[i];
            d[at..at + 4].copy_from_slice(&[on as u8, if on { *code as u8 } else { 0 }, 0, 0]);
        }
    }
    for (at, new, old) in [(STICK_ZONE, new.sticks, old.sticks), (TRIGGER_ZONE, new.triggers, old.triggers)] {
        if new == old {
            continue;
        }
        let Some(r) = new else {
            at.iter().for_each(|i| d[*i] = 0);
            continue;
        };
        if [r.left, r.right].iter().any(|[start, end]| start >= end || *end > MAX) {
            return Err("The start of a range must be below its end".into());
        }
        for (i, [start, end]) in at.into_iter().zip([r.left, r.right]) {
            d[i..i + 3].copy_from_slice(&[1, start, end]);
        }
    }
    if new.vibration != old.vibration {
        // 75 is what the controller comes with.
        let v = new.vibration.unwrap_or([75, 75]);
        if v.iter().any(|p| *p > 100) {
            return Err("Vibration goes from 0 to 100 percent".into());
        }
        d[MOTORS..MOTORS + 2].copy_from_slice(&v);
    }
    if new.options != old.options {
        let bits = new.options.unwrap_or(0);
        if bits >> OPTIONS.len() != 0 {
            return Err("That option does not exist on this controller".into());
        }
        for (bit, _, at) in OPTIONS.iter().filter(|o| (bits ^ old.options.unwrap_or(0)) & o.0 != 0) {
            d[*at] = (bits & bit != 0) as u8;
        }
    }
    if new.curves != old.curves {
        for (side, at) in STICK_CURVE.into_iter().enumerate() {
            let code = new.curves.map(|c| c[side]);
            if code == old.curves.map(|c| c[side]) {
                continue;
            }
            d[at] = code.is_some() as u8;
            if let Some(code) = code {
                let curve = CURVES.get(code as usize).ok_or("That stick curve does not exist on this controller")?;
                d[at + 1..at + 11].copy_from_slice(&curve.1);
            }
        }
    }
    Ok(())
}

fn named(list: impl Iterator<Item = (u32, String)>) -> Vec<Named> {
    list.map(|(code, name)| Named { code, name }).collect()
}

pub fn read(pad: &mut Pad) -> Result<DeviceState> {
    let (banks, current) = pad.banks()?;
    let light = pad.light().ok();
    let mut state = DeviceState { firmware: Some(pad.version.clone()), battery: pad.battery.clone(), ..Default::default() };
    for (i, bank) in banks.iter().enumerate() {
        if let Some(b) = bank {
            state.raw.insert(format!("profile{}", i + 1), hex(b));
        }
    }
    let rate = banks.get(current as usize - 1).and_then(Option::as_ref).and_then(|b| RATES.get(b[RATE] as usize));
    state.polling = rate.map(|hz| Polling { hz: *hz, options: RATES.to_vec() });
    state.controller = Some(Controller {
        profiles: banks.iter().map(|b| b.as_ref().map_or_else(Profile::default, |b| parse_profile(b))).collect(),
        active: Some(current as usize - 1),
        button_names: BUTTONS.iter().map(|b| b.0.into()).collect(),
        usual_buttons: BUTTONS.iter().map(|b| b.1).collect(),
        outputs: named(OUTPUTS.iter().map(|o| (o.0, o.1.into()))),
        options: named(OPTIONS.iter().map(|o| (o.0, o.1.into()))),
        light: light.filter(|l| (*l as u32) < LIGHTS),
        lights: named((0..LIGHTS).map(|i| (i, format!("Effect {}", i + 1)))),
        gyro_buttons: vec![],
        stick_max: MAX,
        trigger_max: MAX,
        always_on: true,
        curves: named(CURVES.iter().enumerate().map(|(i, c)| (i as u32, c.0.into()))),
    });
    Ok(state)
}

pub fn active(pad: &mut Pad) -> Result<Option<usize>> {
    Ok(Some(pad.current()? as usize - 1))
}

fn bank(banks: &mut [Option<Vec<u8>>], i: usize) -> Result<&mut Vec<u8>> {
    let bank = banks.get_mut(i).ok_or("There are only 4 profiles")?;
    Ok(bank.as_mut().ok_or(format!("Switch the controller to profile {} first, then scan again.", i + 1))?)
}

pub fn apply(pad: &mut Pad, changes: &[Change]) -> Result<()> {
    let (old, current) = pad.banks()?;
    let mut new = old.clone();
    let mut light = None;
    for change in changes {
        match change {
            Change::Profile { index, profile } => edit(bank(&mut new, *index)?, profile)?,
            Change::Polling { hz } => {
                let code = RATES.iter().position(|r| r == hz).ok_or("The controller does not have that polling rate")?;
                bank(&mut new, current as usize - 1)?[RATE] = code as u8;
            }
            Change::Light { code } if (*code as u32) < LIGHTS => light = Some(*code),
            _ => return Err("This controller has no such setting".into()),
        }
    }
    for (i, (old, new)) in old.iter().zip(&new).enumerate() {
        if let (Some(old), Some(new)) = (old, new) {
            pad.write_profile(i as u8 + 1, old, new)?;
        }
    }
    light.map_or(Ok(()), |code| pad.set_light(code))
}

pub fn restore(pad: &mut Pad, saved: &DeviceState) -> Result<()> {
    let mut banks = vec![];
    for n in 1..=PROFILES as u8 {
        let Some(text) = saved.raw.get(&format!("profile{n}")) else { continue };
        banks.push((n, unhex(text).filter(|b| b.len() == SIZE).ok_or("This backup is damaged")?));
    }
    if banks.is_empty() {
        return Err("This backup is damaged".into());
    }
    let (now, _) = pad.banks()?;
    for (n, bank) in banks {
        let old = now[n as usize - 1].as_ref().ok_or(format!("Switch the controller to profile {n} first, then try again."))?;
        pad.write_profile(n, old, &bank)?;
    }
    saved.controller.as_ref().and_then(|c| c.light).map_or(Ok(()), |l| pad.set_light(l))
}
