//! 8BitDo Ultimate 2 Bluetooth and Ultimate 2 Wireless.
//!
//! The pad keeps one record with three profiles. The two models differ in the
//! size of that record and the end of it. Only the commands below are ever sent. The short `81 05 ..` commands, which include
//! the firmware updater, are not in this module.
use super::beken::{hex, unhex};
use crate::definition::Family;
use crate::hid::{Bus, Channel, Interface};
use crate::model::*;
use crate::Result;
use std::time::{Duration, Instant};

const WRITE: u16 = 0x0001;
const READ: u16 = 0x0002;
const COMMIT: u16 = 0x0006;
/// 1 lets the pad send button presses, 0 stops them.
const REPORTS: u16 = 0x0007;
const SET_LIGHT: u16 = 0x0040;
const GET_LIGHT: u16 = 0x0041;
const INFO: u16 = 0x0100;
const COMMIT_KEY: u16 = 0x0123;

pub struct Model {
    /// What the products with a settings channel call themselves.
    pub ids: &'static [u16],
    size: usize,
    gyro: (usize, usize),
    names: [&'static str; 22],
    usual: [u32; 22],
    gyro_buttons: [(u32, &'static str); 6],
    /// Its official app stops button presses while it writes.
    quiet: bool,
}

const BLUETOOTH: Model = Model {
    ids: &[0x600f],
    size: 0xad0,
    gyro: (2732, 12),
    names: BUTTON_NAMES,
    usual: USUAL,
    gyro_buttons: GYRO_BUTTONS,
    quiet: false,
};

/// Its receiver passes settings on, so it needs no cable.
const WIRELESS: Model = Model {
    ids: &[0x6012, RECEIVER],
    size: 0x638,
    gyro: (1172, 12),
    names: [
        "A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Left stick", "Right stick", "View", "Menu", "Star", "Home", "Up",
        "Down", "Left", "Right", "Back right", "Back left", "L4", "R4",
    ],
    usual: [
        0x2000, 0x1000, 0x10, 0x20, 0x400, 0x800, 0x4000, 0x8000, 0x2, 0x4, 0x8, 0x1, 0x1_0000, 0x2_0000, 0x200, 0x100,
        0x80, 0x40, 0, 0, 0, 0,
    ],
    gyro_buttons: [
        (0x4000, "LT"), (0x8000, "RT"), (0x400, "LB"), (0x800, "RB"), (0x2, "Left stick click"), (0x4, "Right stick click"),
    ],
    quiet: true,
};

/// The receiver of the Ultimate 2 Wireless, by USB id and in its own words.
pub const RECEIVER: u16 = 0x6013;

pub fn model(family: Family) -> Option<&'static Model> {
    match family {
        Family::Bitdo => Some(&BLUETOOTH),
        Family::BitdoWireless => Some(&WIRELESS),
        _ => None,
    }
}

const CHUNK: usize = 45;
const ON: u32 = 0x2020_0911;
const OFF: u32 = 0x2019_0000;

// Start of each section and the distance to the next profile.
const FLAG: (usize, usize) = (0, 4);
const MODE: usize = 16;
const ACTIVE: usize = 18;
const NAME: (usize, usize) = (20, 32);
const RUMBLE: (usize, usize) = (116, 12);
const STICKS: (usize, usize) = (152, 8);
const TRIGGERS: (usize, usize) = (176, 8);
const OPTIONS: (usize, usize) = (200, 8);
const BUTTONS: (usize, usize) = (224, 92);

const STICK_MAX: u8 = 128;
const TRIGGER_MAX: u8 = 255;

const BUTTON_NAMES: [&str; 22] = [
    "A", "B", "X", "Y", "L", "R", "ZL", "ZR", "Left stick", "Right stick", "Minus", "Plus", "Star", "Home", "Up",
    "Down", "Left", "Right", "Back right", "Back left", "L4", "R4",
];

/// Named after an Xbox controller, which is what Windows sees.
const OUTPUTS: [(u32, &str); 28] = [
    (0, "Nothing"),
    (0x2000, "A"),
    (0x1000, "B"),
    (0x10, "X"),
    (0x20, "Y"),
    (0x400, "LB"),
    (0x800, "RB"),
    (0x4000, "LT"),
    (0x8000, "RT"),
    (0x2, "Left stick click"),
    (0x4, "Right stick click"),
    (0x8, "View"),
    (0x1, "Menu"),
    (0x2_0000, "Home"),
    (0x200, "D-pad up"),
    (0x100, "D-pad down"),
    (0x80, "D-pad left"),
    (0x40, "D-pad right"),
    (0x0800_0010, "Left stick up"),
    (0x0800_0020, "Left stick down"),
    (0x0800_0040, "Left stick left"),
    (0x0800_0080, "Left stick right"),
    (0x0800_0001, "Right stick up"),
    (0x0800_0002, "Right stick down"),
    (0x0800_0004, "Right stick left"),
    (0x0800_0008, "Right stick right"),
    (0x40_0000, "Screenshot"),
    (0x1_0000, "Star button"),
];

const OPTION_NAMES: [(u32, &str); 7] = [
    (0x1, "Invert left stick X"),
    (0x2, "Invert left stick Y"),
    (0x4, "Invert right stick X"),
    (0x8, "Invert right stick Y"),
    (0x10, "Swap sticks"),
    (0x80, "Swap triggers"),
    (0x100, "Swap left stick and D-pad"),
];

/// The order in which the Star button steps through them.
const LIGHTS: [(u32, &str); 4] = [(2, "Light tracing"), (3, "Fire ring"), (4, "Rainbow or custom"), (5, "Off")];

const GYRO_BUTTONS: [(u32, &str); 6] =
    [(0x4000, "ZL"), (0x8000, "ZR"), (0x400, "L"), (0x800, "R"), (0x2, "Left stick click"), (0x4, "Right stick click")];

/// Each button does its usual job; the four extra buttons do nothing.
/// The first generation, also with a Nintendo layout, sends the Xbox button in
/// the same position, so the right button (A) sends B.
const USUAL: [u32; 22] = [
    0x1000, 0x2000, 0x20, 0x10, 0x400, 0x800, 0x4000, 0x8000, 0x2, 0x4, 0x8, 0x1, 0x1_0000, 0x2_0000, 0x200, 0x100, 0x80,
    0x40, 0, 0, 0, 0,
];

pub fn interface(interfaces: &[Interface]) -> Option<&Interface> {
    interfaces.iter().find(|i| i.vid == 0x2dc8 && matches!((i.pid, i.usage_page), (0x310b, 0xff7a) | (RECEIVER, 0xffa0)))
}

pub fn open(bus: &dyn Bus, interfaces: &[Interface]) -> Result<Box<dyn Channel>> {
    bus.open(interface(interfaces).ok_or("This controller has no settings channel")?)
}

fn crc16(data: &[u8]) -> u16 {
    data.iter().fold(0xffff, |crc, b| {
        (0..8).fold(crc ^ *b as u16, |c, _| if c & 1 == 1 { c >> 1 ^ 0xa001 } else { c >> 1 })
    })
}

fn request(cmd: u16, sub: u16, total: u32, offset: u32, data: &[u8]) -> [u8; 64] {
    let mut p = [0u8; 64];
    let crc = if data.is_empty() { 0 } else { crc16(data) };
    p[..2].copy_from_slice(&[0x81, 0x04]);
    for (at, v) in [(2, cmd), (4, sub), (6, data.len() as u16), (8, crc)] {
        p[at..at + 2].copy_from_slice(&v.to_le_bytes());
    }
    p[10..14].copy_from_slice(&total.to_le_bytes());
    p[14..18].copy_from_slice(&offset.to_le_bytes());
    p[18..18 + data.len()].copy_from_slice(data);
    p
}

/// Sends a request and waits for the answer to that command and offset.
fn ask(ch: &mut dyn Channel, packet: &[u8; 64], tries: usize, wait: Duration) -> Result<Vec<u8>> {
    let cmd = [packet[2], packet[3]];
    for _ in 0..tries {
        ch.write(packet)?;
        let end = Instant::now() + wait;
        while let Some(left) = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
            let r = ch.read(left)?;
            if r.is_empty() {
                break;
            }
            let same_place = cmd == INFO.to_le_bytes() || r.get(14..18) == Some(&packet[14..18]);
            if r.len() >= 64 && r[..4] == [2, 4, 4, 0] && r[4..6] == cmd && same_place {
                return Ok(r);
            }
        }
    }
    Err("The controller did not answer. Press Home to wake it up, then try again.".into())
}

/// Which product is on the other end. The USB id is shared by several.
pub fn reported_id(ch: &mut dyn Channel) -> Result<u16> {
    let r = ask(ch, &request(INFO, 0, 0, 0, &[]), 3, Duration::from_millis(400))?;
    Ok(u16::from_le_bytes([r[22], r[23]]))
}

/// Ends a settings session the way the official app does, so the pad surely
/// sends button presses. It stores nothing, and a missing answer is harmless.
fn presses_on(ch: &mut dyn Channel) {
    let _ = ask(ch, &request(REPORTS, 1, 0, 0, &[]), 1, Duration::from_millis(400));
}

/// Battery percent of the pad behind a receiver. `None` when it is off.
pub fn battery(ch: &mut dyn Channel) -> Option<u8> {
    let mut packet = [0u8; 64];
    packet[..7].copy_from_slice(&[0x81, 0x04, 0x21, 0x01, 0, 0, 6]);
    for _ in 0..3 {
        ch.write(&packet).ok()?;
        // Skip late answers to an earlier question.
        for _ in 0..4 {
            let r = ch.read(Duration::from_millis(300)).ok()?;
            if r.is_empty() {
                break;
            }
            if r.len() >= 24 && r[..6] == [2, 4, 4, 0, 0x21, 1] {
                return Some(r[18].min(100));
            }
        }
    }
    None
}

fn read_record(ch: &mut dyn Channel, m: &Model) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(m.size);
    while out.len() < m.size {
        let n = CHUNK.min(m.size - out.len());
        let r = ask(ch, &request(READ, 0, m.size as u32, out.len() as u32, &vec![0; n]), 4, Duration::from_millis(400))?;
        out.extend_from_slice(&r[18..18 + n]);
    }
    Ok(out)
}

/// `None` when the controller does not know the question.
fn light(ch: &mut dyn Channel) -> Option<u8> {
    let r = ask(ch, &request(GET_LIGHT, 0, 0, 0, &[]), 2, Duration::from_millis(300)).ok()?;
    Some(r[18]).filter(|l| LIGHTS.iter().any(|x| x.0 == *l as u32))
}

fn set_light(ch: &mut dyn Channel, code: u8) -> Result<()> {
    if !LIGHTS.iter().any(|l| l.0 == code as u32) {
        return Err("That light mode does not exist on this controller".into());
    }
    match light(ch) {
        None => return Err("This controller has no light modes".into()),
        Some(now) if now == code => return Ok(()),
        _ => {}
    }
    ask(ch, &request(SET_LIGHT, code as u16, 0, 0, &[]), 1, Duration::from_secs(2))?;
    if light(ch) != Some(code) {
        return Err("The controller kept its old light mode".into());
    }
    Ok(())
}

fn at(section: (usize, usize), profile: usize) -> usize {
    section.0 + section.1 * profile
}

fn u32_at(d: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]])
}

fn put_u32(d: &mut [u8], i: usize, v: u32) {
    d[i..i + 4].copy_from_slice(&v.to_le_bytes());
}

fn parse_profile(d: &[u8], p: usize, m: &Model) -> Profile {
    // A section counts only while its own flag is on.
    let on = |s| Some(at(s, p)).filter(|i| u32_at(d, *i) == ON);
    let range = |i: usize| Range { left: [d[i + 4], d[i + 5]], right: [d[i + 6], d[i + 7]] };
    let percent = |i: usize| (f32::from_le_bytes([d[i], d[i + 1], d[i + 2], d[i + 3]]).clamp(0.0, 1.0) * 100.0).round() as u8;
    Profile {
        enabled: u32_at(d, at(FLAG, p)) == ON,
        buttons: on(BUTTONS).map(|i| (0..22).map(|k| u32_at(d, i + 4 + 4 * k)).collect()),
        sticks: on(STICKS).map(range),
        triggers: on(TRIGGERS).map(range),
        vibration: on(RUMBLE).map(|i| [percent(i + 4), percent(i + 8)]),
        options: on(OPTIONS).map(|i| u32_at(d, i + 4)),
        gyro: on(m.gyro).filter(|i| matches!(d[i + 11], 1 | 2)).map(|i| Gyro {
            left: d[i + 11] == 2,
            button: u32_at(d, i + 4),
            toggle: d[i + 8] == 2,
            sensitivity: d[i + 9],
            dead_zone: d[i + 10],
        }),
        curves: None,
    }
}

fn parse(d: &[u8], m: &Model) -> Controller {
    let names = |list: &[(u32, &str)]| list.iter().map(|(code, name)| Named { code: *code, name: (*name).into() }).collect();
    let active = u16::from_le_bytes([d[ACTIVE], d[ACTIVE + 1]]) as usize;
    Controller {
        profiles: (0..3).map(|p| parse_profile(d, p, m)).collect(),
        active: Some(active).filter(|a| *a < 3),
        button_names: m.names.iter().map(|n| n.to_string()).collect(),
        usual_buttons: m.usual.to_vec(),
        outputs: names(&OUTPUTS),
        options: names(&OPTION_NAMES),
        light: None,
        lights: names(&LIGHTS),
        gyro_buttons: names(&m.gyro_buttons),
        stick_max: STICK_MAX,
        trigger_max: TRIGGER_MAX,
        always_on: false,
        curves: vec![],
    }
}

pub fn read(ch: &mut dyn Channel, m: &Model) -> Result<DeviceState> {
    let result = read_settings(ch, m);
    presses_on(ch);
    result
}

fn read_settings(ch: &mut dyn Channel, m: &Model) -> Result<DeviceState> {
    let info = ask(ch, &request(INFO, 0, 0, 0, &[]), 3, Duration::from_millis(400))?;
    let version = u16::from_le_bytes([info[18], info[19]]);
    let record = read_record(ch, m)?;
    let mut pad = parse(&record, m);
    pad.light = light(ch);
    let mut state = DeviceState { controller: Some(pad), ..Default::default() };
    state.firmware = Some(format!("{}.{:02}", version / 100, version % 100));
    state.raw.insert("record".into(), hex(&record));
    Ok(state)
}

/// The profile in use right now, 0 to 2. Quick enough to ask every second.
pub fn active(ch: &mut dyn Channel, m: &Model) -> Result<Option<usize>> {
    let result = active_settings(ch, m);
    presses_on(ch);
    result
}

fn active_settings(ch: &mut dyn Channel, m: &Model) -> Result<Option<usize>> {
    let r = ask(ch, &request(READ, 0, m.size as u32, 0, &[0; 20]), 2, Duration::from_millis(400))?;
    let slot = u16::from_le_bytes([r[18 + ACTIVE], r[19 + ACTIVE]]) as usize;
    Ok(Some(slot).filter(|s| *s < 3))
}

fn check(new: &Profile, old: &Profile, m: &Model) -> Result<()> {
    if let Some(b) = &new.buttons {
        let known = |i: usize, c: u32| {
            OUTPUTS.iter().any(|o| o.0 == c) || old.buttons.as_ref().is_some_and(|o| o[i] == c)
        };
        if b.len() != 22 || !b.iter().enumerate().all(|(i, c)| known(i, *c)) {
            return Err("That button setting does not exist on this controller".into());
        }
    }
    for (range, max) in [(&new.sticks, STICK_MAX), (&new.triggers, TRIGGER_MAX)] {
        if let Some(r) = range {
            if [r.left, r.right].iter().any(|[start, end]| start >= end || *end > max) {
                return Err("The start of a range must be below its end".into());
            }
        }
    }
    if new.vibration.is_some_and(|v| v.iter().any(|p| *p > 100)) {
        return Err("Vibration goes from 0 to 100 percent".into());
    }
    if let Some(g) = new.gyro.filter(|g| Some(*g) != old.gyro) {
        if !m.gyro_buttons.iter().any(|b| b.0 == g.button) || !(1..=10).contains(&g.sensitivity) || g.dead_zone > 100 {
            return Err("Those motion settings do not exist on this controller".into());
        }
    }
    if new.curves.is_some() {
        return Err("This controller has no stick curves".into());
    }
    let known_bits = OPTION_NAMES.iter().fold(old.options.unwrap_or(0), |a, o| a | o.0);
    if new.options.is_some_and(|o| o & !known_bits != 0) {
        return Err("That option does not exist on this controller".into());
    }
    Ok(())
}

/// Changes one profile inside the record. Everything else keeps its bytes.
fn edit(d: &mut [u8], p: usize, new: &Profile, m: &Model) -> Result<()> {
    if p >= 3 {
        return Err("There are only 3 profiles".into());
    }
    let old = parse_profile(d, p, m);
    check(new, &old, m)?;
    let blank = |v: u32| v == 0xffff_ffff || v == 0;
    let switch = |d: &mut [u8], i: usize, on: bool| {
        // A section that was never used and stays unused is left alone.
        if on {
            put_u32(d, i, ON);
        } else if !blank(u32_at(d, i)) {
            put_u32(d, i, OFF);
        }
    };
    if new.enabled && blank(u32_at(d, at(FLAG, p))) {
        let i = at(NAME, p);
        d[i..i + 32].fill(0);
        for (k, c) in format!("Profile {}", p + 1).encode_utf16().enumerate() {
            d[i + k * 2..i + k * 2 + 2].copy_from_slice(&c.to_be_bytes());
        }
    }
    switch(d, at(FLAG, p), new.enabled);
    if new.buttons != old.buttons {
        let i = at(BUTTONS, p);
        switch(d, i, new.buttons.is_some());
        for (k, code) in new.buttons.iter().flatten().enumerate() {
            put_u32(d, i + 4 + 4 * k, *code);
        }
    }
    for (section, new, old) in [(STICKS, new.sticks, old.sticks), (TRIGGERS, new.triggers, old.triggers)] {
        if new != old {
            let i = at(section, p);
            switch(d, i, new.is_some());
            if let Some(r) = new {
                d[i + 4..i + 8].copy_from_slice(&[r.left[0], r.left[1], r.right[0], r.right[1]]);
            }
        }
    }
    if new.vibration != old.vibration {
        let i = at(RUMBLE, p);
        switch(d, i, new.vibration.is_some());
        for (k, percent) in new.vibration.iter().flatten().enumerate() {
            d[i + 4 + 4 * k..i + 8 + 4 * k].copy_from_slice(&(*percent as f32 / 100.0).to_le_bytes());
        }
    }
    if new.gyro != old.gyro {
        let i = at(m.gyro, p);
        switch(d, i, new.gyro.is_some());
        if let Some(g) = new.gyro {
            put_u32(d, i + 4, g.button);
            d[i + 8..i + 12].copy_from_slice(&[1 + g.toggle as u8, g.sensitivity, g.dead_zone, 1 + g.left as u8]);
        }
    }
    if new.options != old.options {
        let i = at(OPTIONS, p);
        switch(d, i, new.options.is_some());
        if let Some(bits) = new.options {
            put_u32(d, i + 4, bits);
        }
    }
    Ok(())
}

/// The profile button on the pad can change this at any moment.
fn hide_active(d: &[u8]) -> Vec<u8> {
    let mut d = d.to_vec();
    d[ACTIVE..ACTIVE + 2].fill(0);
    d
}

/// Sends only the bytes that differ, saves, and reads everything back.
fn write_record(ch: &mut dyn Channel, old: &[u8], new: &[u8], m: &Model) -> Result<()> {
    let (a, b) = (hide_active(old), hide_active(new));
    let mut i = 0;
    let mut sent = false;
    if m.quiet && a != b {
        // Every caller turns them back on, also after an error.
        ask(ch, &request(REPORTS, 0, 0, 0, &[]), 2, Duration::from_millis(400))?;
    }
    while i < m.size {
        // Whole 4-byte fields, so a value is never split.
        if a[i..i + 4] == b[i..i + 4] || i == MODE {
            i += 4;
            continue;
        }
        let mut end = i + 4;
        while end < m.size && end != MODE && end + 4 - i <= CHUNK && a[end..end + 4] != b[end..end + 4] {
            end += 4;
        }
        ask(ch, &request(WRITE, 0, m.size as u32, i as u32, &new[i..end]), 3, Duration::from_millis(600))?;
        sent = true;
        i = end;
    }
    if !sent {
        return Ok(());
    }
    ch.pause(Duration::from_millis(100));
    ask(ch, &request(COMMIT, COMMIT_KEY, 0, 0, &[]), 1, Duration::from_secs(5))
        .map_err(|_| "The controller took the change but did not confirm saving it. It may be lost when it switches off.")?;
    if hide_active(&read_record(ch, m)?) != b {
        return Err("The controller kept some of its old settings".into());
    }
    Ok(())
}

pub fn apply(ch: &mut dyn Channel, m: &Model, changes: &[Change]) -> Result<()> {
    let result = apply_settings(ch, m, changes);
    presses_on(ch);
    result
}

fn apply_settings(ch: &mut dyn Channel, m: &Model, changes: &[Change]) -> Result<()> {
    let old = read_record(ch, m)?;
    let mut new = old.clone();
    for change in changes {
        match change {
            Change::Profile { index, profile } => edit(&mut new, *index, profile, m)?,
            Change::Light { .. } => {}
            _ => return Err("This controller has no such setting".into()),
        }
    }
    write_record(ch, &old, &new, m)?;
    for change in changes {
        if let Change::Light { code } = change {
            set_light(ch, *code)?;
        }
    }
    Ok(())
}

pub fn restore(ch: &mut dyn Channel, m: &Model, saved: &DeviceState) -> Result<()> {
    let result = restore_settings(ch, m, saved);
    presses_on(ch);
    result
}

fn restore_settings(ch: &mut dyn Channel, m: &Model, saved: &DeviceState) -> Result<()> {
    let record = saved.raw.get("record").and_then(|t| unhex(t)).filter(|r| r.len() == m.size).ok_or("This backup is damaged")?;
    let now = read_record(ch, m)?;
    write_record(ch, &now, &record, m)?;
    // Backups from before light modes were known have none.
    saved.controller.as_ref().and_then(|c| c.light).map_or(Ok(()), |l| set_light(ch, l))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_match_ones_the_real_pad_answered() {
        let p = request(READ, 0, BLUETOOTH.size as u32, 45, &[0; 45]);
        assert_eq!(hex(&p[..18]), "8104020000002d0030cfd00a00002d000000");
    }
}
