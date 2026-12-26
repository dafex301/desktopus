//! Beken mice behind 1d57 receivers. Settings live in feature reports that must
//! be requested through report 0xA0 before each read.
//!
//! Report 0x10 enters the bootloader on this platform. Only the ids in
//! `READABLE` and `WRITABLE`, and the macro report, ever leave this module.
use super::paw3311::CODES;
use crate::hid::{Bus, Channel, Interface};
use crate::macros::{self, Macros};
use crate::model::*;
use crate::Result;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

type Raw = BTreeMap<String, String>;

pub const EVENTS_PAGE: u16 = 0x0a;
pub const CONFIG_PAGE: u16 = 0x0b;

const DPI: u8 = 0x04;
const POWER: u8 = 0x05;
const POLLING: u8 = 0x06;
const BUTTONS: u8 = 0x08;
const FIRMWARE: u8 = 0x0b;
const READABLE: [(u8, usize); 5] = [(FIRMWARE, 8), (DPI, 56), (POLLING, 9), (BUTTONS, 59), (POWER, 15)];
const WRITABLE: [u8; 4] = [DPI, POLLING, BUTTONS, POWER];

/// One macro. Read as 131 bytes, written as three parts of 64.
const MACRO: u8 = 0x09;
const MACRO_LEN: usize = 131;
/// The macros Desktopus offers. The mouse finds one by its number, and these are 1 to 3.
const MACRO_SLOTS: u8 = 3;

const LEFT_CLICK: u8 = 0x02;
const SHORTCUT: u8 = 0x11;
const PLAY: u8 = 0x12;
/// What a button may be set to. The wireless switch is left out: a button that already has it keeps it.
/// Macros come on top when the mouse shows that it has them.
const ACTIONS: [(u8, &str); 24] = [
    (LEFT_CLICK, "Left click"),
    (0x03, "Right click"),
    (0x04, "Middle click"),
    (0x05, "Back"),
    (0x06, "Forward"),
    (0x07, "Double click"),
    (0x09, "Scroll up"),
    (0x0a, "Scroll down"),
    (0x0d, "Next DPI stage"),
    (0x0e, "DPI up"),
    (0x0f, "DPI down"),
    (SHORTCUT, "Keyboard shortcut"),
    (0x18, "Play or pause"),
    (0x17, "Next track"),
    (0x16, "Previous track"),
    (0x1b, "Volume up"),
    (0x1c, "Volume down"),
    (0x1a, "Mute"),
    (0x25, "Browser home"),
    (0x24, "Refresh page"),
    (0x23, "Open This PC"),
    (0x1d, "Calculator"),
    (0x28, "Next polling rate"),
    (0x01, "Nothing"),
];
/// The receiver hands out the button table in another order than it accepts.
/// Entry N names the place, when reading, of place N when writing; none is unused.
const BUTTON_ORDER: [Option<usize>; 18] = [
    Some(0), Some(1), Some(2), Some(3), None, Some(7), Some(4), Some(5), Some(8),
    Some(9), Some(10), Some(11), Some(12), Some(13), Some(14), Some(15), Some(17), Some(16),
];

pub const MIN_DPI: u16 = 50;
/// Higher values use multiplier bits that nobody has confirmed on this family.
pub const MAX_DPI: u16 = 12_000;
const RATES: [(u8, u16); 4] = [(8, 125), (4, 250), (2, 500), (1, 1000)];

pub fn is_family(interfaces: &[Interface]) -> bool {
    interfaces.iter().any(|i| i.vid == 0x1d57 && i.usage_page == CONFIG_PAGE)
        && interfaces.iter().any(|i| i.usage_page == EVENTS_PAGE)
}

#[derive(Debug, PartialEq)]
pub struct Status {
    pub model: u8,
    pub battery: Battery,
}

pub fn parse_status(report: &[u8]) -> Option<Status> {
    match report {
        [0x03, model, 0x40 | 0x41, power, percent, ..] if *percent <= 100 => {
            Some(Status { model: *model, battery: Battery { percent: *percent, charging: *power == 3 } })
        }
        _ => None,
    }
}

/// Waits for the status report the receiver sends by itself. Sends nothing.
pub fn listen(bus: &dyn Bus, interfaces: &[Interface], limit: Duration) -> Result<Option<Status>> {
    let Some(events) = interfaces.iter().find(|i| i.usage_page == EVENTS_PAGE) else { return Ok(None) };
    let mut channel = bus.open(events)?;
    let end = Instant::now() + limit;
    while let Some(left) = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) {
        let report = channel.read(left)?;
        if report.is_empty() {
            break;
        }
        if let Some(status) = parse_status(&report) {
            return Ok(Some(status));
        }
    }
    Ok(None)
}

pub fn open(bus: &dyn Bus, interfaces: &[Interface]) -> Result<Box<dyn Channel>> {
    let config = interfaces.iter().find(|i| i.usage_page == CONFIG_PAGE).ok_or("The mouse has no settings channel")?;
    bus.open(config)
}

fn fetch(ch: &mut dyn Channel, id: u8) -> Result<Vec<u8>> {
    let len = READABLE.iter().find(|r| r.0 == id).ok_or("Report not allowed")?.1;
    ask(ch, id, len, 1, 8, |d| intact(id, d))
}

/// `which`: the profile, or the number of a macro.
fn ask(ch: &mut dyn Channel, id: u8, len: usize, which: u8, tries: usize, good: impl Fn(&[u8]) -> bool) -> Result<Vec<u8>> {
    for _ in 0..tries {
        // The first request after a pause is often refused, so errors just retry.
        if ch.set_feature(&[0xa0, id, len as u8, 0, which, 0, 0, 0]).is_err() {
            ch.pause(Duration::from_millis(250));
            continue;
        }
        ch.pause(Duration::from_millis(300));
        for _ in 0..5 {
            if matches!(ch.get_feature(0xa0, 8).as_deref(), Ok([0xa0, 1, ..])) {
                ch.pause(Duration::from_millis(120));
                if let Ok(data) = ch.get_feature(id, len) {
                    if good(&data) {
                        return Ok(data);
                    }
                }
                break;
            }
            ch.pause(Duration::from_millis(150));
        }
        ch.pause(Duration::from_millis(500));
    }
    Err("The mouse did not answer. Move it to wake it up, then try again.".into())
}

/// A macro without the bytes around it. Only one that arrives whole counts.
fn fetch_macro(ch: &mut dyn Channel, number: u8, tries: usize) -> Result<Vec<u8>> {
    // A macro that was never set up is all 0xff, also where its checksum would be.
    let good = |d: &[u8]| {
        d.len() == MACRO_LEN && d[0] == MACRO && d[2] == number && (d[129..] == [sum(&d[3..129])[1], sum(&d[3..129])[0]] || d[3..].iter().all(|b| *b == 0xff))
    };
    ask(ch, MACRO, MACRO_LEN, number, tries, good).map(|d| d[3..129].to_vec())
}

fn send_macro(ch: &mut dyn Channel, number: u8, body: &[u8]) -> Result<()> {
    let mut parts = [[0u8; 64]; 3];
    for (i, (part, bytes)) in parts.iter_mut().zip(body.chunks(60)).enumerate() {
        part[..4].copy_from_slice(&[MACRO, 64, number, i as u8]);
        part[4..4 + bytes.len()].copy_from_slice(bytes);
    }
    // The last byte of the steps is left out, as in the research. Macros made here keep it empty.
    parts[2][10..12].copy_from_slice(&sum(&body[..macros::BODY - 1]));
    for part in &parts {
        ch.set_feature(part)?;
        ch.pause(Duration::from_millis(150));
    }
    ch.pause(Duration::from_millis(1000));
    if fetch_macro(ch, number, 4)? == body { Ok(()) } else { Err("The mouse kept its old macro".into()) }
}

fn write_macro(ch: &mut dyn Channel, number: u8, old: &[u8], body: &[u8]) -> Result<()> {
    if old == body {
        return Ok(());
    }
    // One that was never set up holds nothing. It cannot be written as it was, so it becomes an empty one.
    let empty = [0; macros::BODY];
    let [old, body] = [old, body].map(|b| if macros::blank(b) { &empty } else { b });
    send_macro(ch, number, body).map_err(|e| {
        let undone = fetch_macro(ch, number, 4).is_ok_and(|now| now == old) || send_macro(ch, number, old).is_ok();
        if undone { e } else { "The macro could not be stored completely. Wake the mouse and restore the latest backup.".into() }
    })
}

fn sum(data: &[u8]) -> [u8; 2] {
    data.iter().map(|b| *b as u16).sum::<u16>().to_be_bytes()
}

/// Checks id, length and checksum of a report.
fn intact(id: u8, d: &[u8]) -> bool {
    let Some((_, len)) = READABLE.iter().find(|r| r.0 == id) else { return false };
    if d.len() != *len || d[0] != id || d[1] as usize != *len {
        return false;
    }
    match id {
        DPI => d[50..52] == sum(&d[3..50]),
        POLLING => d[4] == !d[3],
        BUTTONS => d[57..59] == sum(&d[3..57]),
        POWER => d[11..13] == sum(&d[3..11]) && power_ok(d[9], d[10]),
        _ => true,
    }
}

fn code_for(dpi: u16) -> Option<(u8, u8)> {
    let index = match dpi {
        50..=10_000 if dpi % 50 == 0 => dpi / 50 - 1,
        10_100..=12_000 if dpi % 100 == 0 => 200 + (dpi - 10_100) / 100,
        _ => return None,
    };
    Some((CODES[index as usize], (dpi > 10_000) as u8))
}

fn dpi_for(low: u8, high: u8, double: bool, triple: bool) -> Option<u16> {
    let base = match high {
        0 => CODES[..200].iter().position(|c| *c == low).map(|i| (i as u16 + 1) * 50),
        1 => CODES[200..].iter().position(|c| *c == low).map(|i| 10_100 + i as u16 * 100),
        _ => None,
    }?;
    // Factory settings set both bits for a doubled value.
    Some(if double { base * 2 } else if triple { base * 3 } else { base })
}

fn parse_dpi(d: &[u8]) -> Dpi {
    let bit = |byte: usize, i: usize| d[byte] >> i & 1 == 1;
    let stages = (0..8)
        .map(|i| DpiStage {
            dpi: dpi_for(d[8 + i], d[16 + i], bit(6, i), bit(7, i)),
            enabled: bit(5, i),
            color: format!("#{:02x}{:02x}{:02x}", d[25 + i * 3], d[26 + i * 3], d[27 + i * 3]),
        })
        .collect();
    Dpi { stages, active: (d[24] as usize).saturating_sub(1).min(7), min: MIN_DPI, max: MAX_DPI }
}

fn parse_polling(d: &[u8]) -> Option<Polling> {
    let hz = RATES.iter().find(|r| r.0 == d[3])?.1;
    Some(Polling { hz, options: RATES.iter().map(|r| r.1).collect() })
}

fn action_name(code: u8) -> String {
    match code {
        PLAY => "Macro".into(),
        0x3c => "Switch connection".into(),
        _ => ACTIONS.iter().find(|a| a.0 == code).map_or(format!("Unknown (0x{code:02x})"), |a| a.1.into()),
    }
}

/// Sleep in half minutes up to 30 minutes, debounce in steps of 2 ms from 4 to 50.
fn power_ok(sleep: u8, debounce: u8) -> bool {
    (1..=60).contains(&sleep) && (2..=25).contains(&debounce)
}

/// Turns a button table as read into the order used for writing.
fn to_write_order(d: &[u8]) -> Vec<u8> {
    let mut out = d.to_vec();
    for (to, from) in BUTTON_ORDER.iter().enumerate() {
        let slot = from.map_or([1, 0, 0], |f| [d[3 + f * 3], d[4 + f * 3], d[5 + f * 3]]);
        out[3 + to * 3..6 + to * 3].copy_from_slice(&slot);
    }
    let check = sum(&out[3..57]);
    out[57..59].copy_from_slice(&check);
    out
}

fn name_of(id: u8) -> String {
    format!("{id:02x}")
}

/// A report that was read before.
fn kept(raw: &Raw, id: u8) -> Result<Vec<u8>> {
    raw.get(&name_of(id)).and_then(|t| unhex(t)).filter(|d| intact(id, d)).ok_or("This mouse has no such setting".into())
}

fn kept_macro(raw: &Raw, number: u8) -> Result<Vec<u8>> {
    let body = raw.get(&format!("macro{number}")).and_then(|t| unhex(t)).filter(|b| b.len() == macros::BODY);
    body.ok_or("Read the macros of this mouse first".into())
}

/// Reads everything but the macros. The mouse stops moving for a moment at each report, so do it seldom.
pub fn read(ch: &mut dyn Channel) -> Result<DeviceState> {
    let mut raw = Raw::new();
    for (id, _) in READABLE {
        match fetch(ch, id) {
            Ok(d) => raw.insert(name_of(id), hex(&d)),
            // Some models have no such report. The rest still works.
            Err(_) if id == POWER => continue,
            Err(e) => return Err(e),
        };
    }
    Ok(parse(raw))
}

/// What the reports say. Touches no device.
pub fn parse(raw: Raw) -> DeviceState {
    let mut state = DeviceState::default();
    if let Ok(d) = kept(&raw, FIRMWARE) {
        state.firmware = Some(format!("{}.{:02}", d[2], d[3]));
    }
    state.dpi = kept(&raw, DPI).ok().map(|d| parse_dpi(&d));
    state.polling = kept(&raw, POLLING).ok().and_then(|d| parse_polling(&d));
    state.power = kept(&raw, POWER).ok().map(|d| Power { sleep_seconds: d[9] as u16 * 30, debounce_ms: d[10] * 2 });
    if let Ok(d) = kept(&raw, BUTTONS) {
        // Zeroed slots are unused.
        state.buttons = (0..18)
            .filter(|i| d[3 + i * 3] != 0)
            .map(|slot| {
                let at = 3 + slot * 3;
                Button { slot, action: action_name(d[at]), code: d[at], modifier: d[at + 1], key: d[at + 2] }
            })
            .collect();
        state.actions = ACTIONS.iter().map(|a| Named { code: a.0 as u32, name: a.1.into() }).collect();
    }
    match (1..=MACRO_SLOTS).map(|n| kept_macro(&raw, n)).collect::<Result<Vec<_>>>() {
        Ok(all) => {
            state.macros = Some(Macros { slots: all.iter().map(|b| macros::from_beken(b)).collect(), text: false, repeats: true });
            state.actions.push(Named { code: PLAY as u32, name: "Macro".into() });
        }
        Err(_) => state.macros_unread = true,
    }
    state.raw = raw;
    state
}

/// Adds the macros to `now`. Where a mouse does not hand them out, nothing is ever written, because nothing could be put back.
pub fn load_macros(ch: &mut dyn Channel, now: &DeviceState) -> Result<DeviceState> {
    let mut raw = now.raw.clone();
    for n in 1..=MACRO_SLOTS {
        let body = fetch_macro(ch, n, 3).map_err(|_| "The mouse did not show its macros, so Desktopus leaves them alone. Move it to wake it up, then try again.")?;
        raw.insert(format!("macro{n}"), hex(&body));
    }
    Ok(parse(raw))
}

/// Reads again only what the changes touch, so that nothing is built on an old value.
pub fn refresh(ch: &mut dyn Channel, now: &DeviceState, changes: &[Change]) -> Result<DeviceState> {
    let mut raw = now.raw.clone();
    let id = |c: &Change| match c {
        Change::DpiStage { .. } | Change::ActiveStage { .. } | Change::StageColor { .. } | Change::StageEnabled { .. } => Some(DPI),
        Change::Polling { .. } => Some(POLLING),
        Change::Button { .. } => Some(BUTTONS),
        Change::Power(_) => Some(POWER),
        _ => None,
    };
    for id in WRITABLE.into_iter().filter(|w| changes.iter().any(|c| id(c) == Some(*w))) {
        raw.insert(name_of(id), hex(&fetch(ch, id)?));
    }
    for change in changes {
        if let Change::Macro { index, .. } = change {
            let number = slot(*index)?;
            kept_macro(&raw, number)?;
            raw.insert(format!("macro{number}"), hex(&fetch_macro(ch, number, 4)?));
        }
    }
    Ok(parse(raw))
}

fn slot(index: usize) -> Result<u8> {
    u8::try_from(index + 1).ok().filter(|n| *n <= MACRO_SLOTS).ok_or("That macro does not exist on this mouse".into())
}

/// Edits the DPI report in place, so bytes we do not understand stay as they are.
fn edit_dpi(d: &mut [u8], change: &Change) -> Result<()> {
    match *change {
        Change::DpiStage { index, dpi } => {
            if index >= 8 {
                return Err("There are only 8 DPI stages".into());
            }
            let (low, high) = code_for(dpi)
                .ok_or(format!("{dpi} DPI is not possible: use {MIN_DPI} to {MAX_DPI} in steps of 50 (100 above 10,000)"))?;
            d[8 + index] = low;
            d[16 + index] = high;
            d[6] &= !(1 << index);
            d[7] &= !(1 << index);
        }
        Change::ActiveStage { index } => {
            if index >= 8 || d[5] >> index & 1 == 0 {
                return Err("That DPI stage is switched off".into());
            }
            d[24] = index as u8 + 1;
        }
        Change::StageColor { index, ref color } => {
            let rgb = color.strip_prefix('#').filter(|c| c.len() == 6).and_then(unhex).filter(|_| index < 8);
            d[25 + index * 3..28 + index * 3].copy_from_slice(&rgb.ok_or("That is not a color")?);
        }
        Change::StageEnabled { index, enabled } => {
            if index >= 8 {
                return Err("There are only 8 DPI stages".into());
            }
            if enabled && dpi_for(d[8 + index], d[16 + index], false, false).is_none() {
                return Err("Give that stage a DPI value first".into());
            }
            d[5] = if enabled { d[5] | 1 << index } else { d[5] & !(1 << index) };
        }
        _ => return Err("Not a DPI setting".into()),
    }
    if d[5] >> (d[24].saturating_sub(1)) & 1 == 0 {
        return Err("The stage in use cannot be switched off. Pick another one first.".into());
    }
    let check = sum(&d[3..50]);
    d[50..52].copy_from_slice(&check);
    Ok(())
}

/// Works out the reports to send, from the ones that were just read.
fn plan(raw: &Raw, changes: &[Change]) -> Result<Vec<Vec<u8>>> {
    let (mut dpi, mut polling, mut buttons, mut power) = (None, None, None::<Vec<u8>>, None);
    // Switching a stage off must see the new active stage, whatever the order.
    let mut changes: Vec<&Change> = changes.iter().collect();
    changes.sort_by_key(|c| match c {
        Change::DpiStage { .. } => 0,
        Change::StageEnabled { enabled: true, .. } => 1,
        Change::ActiveStage { .. } => 2,
        _ => 3,
    });
    for change in changes {
        match change {
            Change::DpiStage { .. } | Change::ActiveStage { .. } | Change::StageColor { .. } | Change::StageEnabled { .. } => {
                if dpi.is_none() {
                    dpi = Some(kept(raw, DPI)?);
                }
                edit_dpi(dpi.as_mut().unwrap(), change)?;
            }
            Change::Button { slot, code, modifier, key } => {
                if buttons.is_none() {
                    buttons = Some(kept(raw, BUTTONS)?);
                }
                let d = buttons.as_mut().unwrap();
                let at = 3 + slot * 3;
                if *slot >= 18 || d[at] == 0 || d[at] == 0x3c {
                    return Err("That button cannot be changed".into());
                }
                if *code == PLAY {
                    if *modifier != 0 || !(1..=MACRO_SLOTS).contains(key) {
                        return Err("That macro does not exist on this mouse".into());
                    }
                    kept_macro(raw, *key)?;
                    d[at..at + 3].copy_from_slice(&[PLAY, 0, *key]);
                    continue;
                }
                let shortcut = *code == SHORTCUT;
                if !ACTIONS.iter().any(|a| a.0 == *code) || *modifier > 15 || shortcut != (*key >= 4 && *key <= 0xe7) || (!shortcut && *modifier != 0) {
                    return Err("That button setting does not exist on this mouse".into());
                }
                d[at..at + 3].copy_from_slice(&[*code, *modifier, *key]);
            }
            Change::Power(p) => {
                let (sleep, debounce) = (p.sleep_seconds / 30, p.debounce_ms / 2);
                if p.sleep_seconds % 30 != 0 || p.debounce_ms % 2 != 0 || sleep > 60 || !power_ok(sleep as u8, debounce) {
                    return Err("Sleep goes from 30 seconds to 30 minutes, click delay from 4 to 50 ms".into());
                }
                let mut d = kept(raw, POWER)?;
                (d[9], d[10]) = (sleep as u8, debounce);
                let check = sum(&d[3..11]);
                d[11..13].copy_from_slice(&check);
                power = Some(d);
            }
            Change::Polling { hz } => {
                let code = RATES.iter().find(|r| r.1 == *hz).ok_or(format!("{hz} Hz is not available"))?.0;
                let mut d = kept(raw, POLLING)?;
                d[3] = code;
                d[4] = !code;
                polling = Some(d);
            }
            Change::Macro { .. } => {}
            _ => return Err("This mouse has no such setting".into()),
        }
    }
    if let Some(d) = &buttons {
        if !(0..18).any(|i| d[3 + i * 3] == LEFT_CLICK) {
            return Err("One button must stay the left click, or you could not click any more".into());
        }
    }
    Ok(dpi.into_iter().chain(polling).chain(power).chain(buttons.map(|d| to_write_order(&d))).collect())
}

/// `before`: the report the mouse holds. Returns what it holds after that.
fn send(ch: &mut dyn Channel, before: &[u8], report: &[u8]) -> Result<Vec<u8>> {
    let id = report[0];
    if !WRITABLE.contains(&id) || !intact(id, report) {
        return Err("Refused to send a damaged or unknown report".into());
    }
    let mut last = String::new();
    for _ in 0..3 {
        if let Err(e) = ch.set_feature(report) {
            last = e;
            ch.pause(Duration::from_millis(300));
            continue;
        }
        ch.pause(Duration::from_millis(1000));
        let now = fetch(ch, id)?;
        if same(id, &now, report) {
            return Ok(now);
        }
        if id == BUTTONS && now[3..57] == report[3..57] && now != before {
            // This model uses one order for both. Put the table back as it was.
            ch.set_feature(before)?;
            ch.pause(Duration::from_millis(1000));
            let undone = fetch(ch, id)? == before;
            return Err(if undone {
                "This mouse stores its buttons in another order. Desktopus put the old buttons back.".into()
            } else {
                "This mouse stores its buttons in another order. Restore the latest backup in the maker's app.".into()
            });
        }
        last = "The mouse kept its old setting".into();
    }
    Err(last)
}

fn same(id: u8, a: &[u8], b: &[u8]) -> bool {
    match id {
        // Byte 7 may come back as a copy of byte 6, which also moves the checksum.
        DPI => a[3..7] == b[3..7] && a[8..50] == b[8..50],
        BUTTONS => to_write_order(a)[3..57] == b[3..57],
        POWER => a[3..11] == b[3..11],
        _ => a[3..5] == b[3..5],
    }
}

/// `now` comes from `refresh`. Returns what the mouse holds after the changes, as it was read back.
pub fn apply(ch: &mut dyn Channel, now: &DeviceState, changes: &[Change]) -> Result<DeviceState> {
    let mut raw = now.raw.clone();
    let mut bodies = vec![];
    for change in changes {
        let Change::Macro { index, value } = change else { continue };
        value.check(true)?;
        let number = slot(*index)?;
        let old = kept_macro(&raw, number)?;
        bodies.push((number, macros::to_beken(value, &old)?, old));
    }
    let reports = plan(&raw, changes)?;
    for (number, body, old) in bodies {
        write_macro(ch, number, &old, &body)?;
        raw.insert(format!("macro{number}"), hex(&body));
    }
    for report in reports {
        let old = kept(&raw, report[0])?;
        if !same(report[0], &old, &report) {
            raw.insert(name_of(report[0]), hex(&send(ch, &old, &report)?));
        }
    }
    Ok(parse(raw))
}

pub fn restore(ch: &mut dyn Channel, saved: &DeviceState) -> Result<()> {
    let mut reports = vec![];
    for id in WRITABLE {
        let Some(text) = saved.raw.get(&format!("{id:02x}")) else {
            // Backups from before sleep support, and models without it.
            if id == POWER {
                continue;
            }
            return Err("This backup is incomplete".into());
        };
        let report = unhex(text).filter(|r| intact(id, r)).ok_or("This backup is damaged")?;
        reports.push(if id == BUTTONS { to_write_order(&report) } else { report });
    }
    // Before the buttons that play them. Backups from before macro support hold none.
    for number in 1..=MACRO_SLOTS {
        let Some(text) = saved.raw.get(&format!("macro{number}")) else { continue };
        let body = unhex(text).filter(|b| b.len() == macros::BODY).ok_or("This backup is damaged")?;
        let old = fetch_macro(ch, number, 4)?;
        write_macro(ch, number, &old, &body)?;
    }
    for report in reports {
        let old = fetch(ch, report[0])?;
        if !same(report[0], &old, &report) {
            send(ch, &old, &report)?;
        }
    }
    Ok(())
}

pub fn hex(d: &[u8]) -> String {
    d.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    if s.len() % 2 != 0 || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codes_match_the_values_read_from_a_real_ignix_f7() {
        for (dpi, code) in [(800, 0x12), (1600, 0x25), (2400, 0x38), (3200, 0x4b), (8000, 0xbc)] {
            assert_eq!(code_for(dpi), Some((code, 0)), "{dpi}");
        }
        assert_eq!(dpi_for(0x8d, 1, true, true), Some(24_000));
    }

    #[test]
    fn every_writable_dpi_reads_back_as_itself() {
        for dpi in (50..=10_000).step_by(50).chain((10_100..=12_000).step_by(100)) {
            let (low, high) = code_for(dpi).unwrap();
            assert_eq!(dpi_for(low, high, false, false), Some(dpi));
        }
        for bad in [0, 49, 75, 10_050, 12_100, 24_000] {
            assert_eq!(code_for(bad), None, "{bad}");
        }
    }
}
