//! VIA keyboards. Only the version, layer count, keymap read, single key write,
//! lighting and macro commands are used; reset and bootloader commands are never sent.
use crate::definition::{Keyboard, LightingInfo};
use crate::hid::{Bus, Channel, Interface};
use crate::macros::{self, Macros};
use crate::model::*;
use crate::Result;
use std::time::Duration;

pub const USAGE: (u16, u16) = (0xff60, 0x61);
const VERSION: u8 = 0x01;
const SET_KEY: u8 = 0x05;
const SET_LIGHT: u8 = 0x07;
const GET_LIGHT: u8 = 0x08;
const SAVE_LIGHT: u8 = 0x09;
const LIGHTS: u8 = 3;
const BRIGHTNESS: u8 = 1;
const EFFECT: u8 = 2;
const SPEED: u8 = 3;
const COLOR: u8 = 4;
const LAYER_COUNT: u8 = 0x11;
const READ_KEYMAP: u8 = 0x12;
const MACRO_COUNT: u8 = 0x0c;
const MACRO_SIZE: u8 = 0x0d;
const READ_MACROS: u8 = 0x0e;
const WRITE_MACROS: u8 = 0x0f;
/// Older versions store macros in another way.
const MACROS_SINCE: u16 = 11;
const CHUNK: usize = 28;
const ASLEEP: &str = "The keyboard did not answer. Press any key on it to wake it up, then try again.";

pub fn interface(interfaces: &[Interface]) -> Option<&Interface> {
    interfaces.iter().find(|i| (i.usage_page, i.usage) == USAGE)
}

pub fn open(bus: &dyn Bus, interfaces: &[Interface]) -> Result<Box<dyn Channel>> {
    bus.open(interface(interfaces).ok_or("This keyboard has no VIA channel")?)
}

fn send(ch: &mut dyn Channel, command: &[u8]) -> Result<()> {
    // Report id 0, then 32 bytes.
    let mut packet = [0u8; 33];
    packet[1..1 + command.len()].copy_from_slice(command);
    ch.write(&packet)
}

/// Sends a query and returns the reply that repeats the same leading bytes.
fn ask(ch: &mut dyn Channel, query: &[u8], tries: usize) -> Result<Vec<u8>> {
    for _ in 0..tries {
        send(ch, query)?;
        for _ in 0..4 {
            let reply = ch.read(Duration::from_millis(700))?;
            if reply.is_empty() {
                break;
            }
            if reply.len() >= 32 && reply.starts_with(query) {
                return Ok(reply);
            }
        }
    }
    Err(ASLEEP.into())
}

pub fn version(ch: &mut dyn Channel, tries: usize) -> Result<u16> {
    let r = ask(ch, &[VERSION], tries)?;
    Ok(u16::from_be_bytes([r[1], r[2]]))
}

fn read_keymap(ch: &mut dyn Channel, rows: usize, cols: usize) -> Result<Keymap> {
    let layers = (ask(ch, &[LAYER_COUNT], 3)?[1] as usize).clamp(1, 16);
    let per_layer = rows * cols;
    let total = layers * per_layer * 2;
    let mut bytes = Vec::with_capacity(total);
    while bytes.len() < total {
        // The Rainy 75 answers 0xff for everything past the end of a layer, so
        // no request may cross into the next one.
        let left = per_layer * 2 - bytes.len() % (per_layer * 2);
        let (at, n) = (bytes.len() as u16, CHUNK.min(left));
        let [hi, lo] = at.to_be_bytes();
        let reply = ask(ch, &[READ_KEYMAP, hi, lo, n as u8], 3)?;
        bytes.extend_from_slice(&reply[4..4 + n]);
    }
    let codes: Vec<u16> = bytes.chunks(2).map(|b| u16::from_be_bytes([b[0], b[1]])).collect();
    Ok(Keymap { rows, cols, layers: codes.chunks(per_layer).map(<[u16]>::to_vec).collect() })
}

/// The number of macros and the memory that holds them. None when the keyboard has none.
fn read_macros(ch: &mut dyn Channel) -> Result<Option<(usize, Vec<u8>)>> {
    // A keyboard without macros stays silent or answers with an error, so asking once is enough.
    let Ok(count) = ask(ch, &[MACRO_COUNT], 1).map(|r| r[1] as usize) else { return Ok(None) };
    let Ok(size) = ask(ch, &[MACRO_SIZE], 1).map(|r| u16::from_be_bytes([r[1], r[2]]) as usize) else { return Ok(None) };
    if !(1..=128).contains(&count) || !(count + 1..=16_384).contains(&size) {
        return Ok(None);
    }
    let mut memory = Vec::with_capacity(size);
    while memory.len() < size {
        let ([hi, lo], n) = ((memory.len() as u16).to_be_bytes(), CHUNK.min(size - memory.len()));
        let reply = ask(ch, &[READ_MACROS, hi, lo, n as u8], 3)?;
        memory.extend_from_slice(&reply[4..4 + n]);
    }
    Ok(Some((count.min(16), memory)))
}

fn put_macros(ch: &mut dyn Channel, at: usize, bytes: &[u8]) -> Result<()> {
    let [hi, lo] = (at as u16).to_be_bytes();
    let head = [WRITE_MACROS, hi, lo, bytes.len() as u8];
    // The answer only says that the piece arrived. The caller reads everything back.
    for _ in 0..3 {
        send(ch, &[&head, bytes].concat())?;
        for _ in 0..4 {
            let reply = ch.read(Duration::from_millis(700))?;
            if reply.is_empty() {
                break;
            }
            if reply.starts_with(&head) {
                return Ok(());
            }
        }
    }
    Err(ASLEEP.into())
}

fn send_macros(ch: &mut dyn Channel, new: &[u8]) -> Result<()> {
    let last = new.len() - 1;
    // While the last byte is not zero, the keyboard plays no macro, so a half written one never types.
    put_macros(ch, last, &[0xff])?;
    // Everything, also what stays the same: the Rainy 75 empties the memory at the byte above.
    for (i, piece) in new[..last].chunks(CHUNK).enumerate() {
        put_macros(ch, i * CHUNK, piece)?;
    }
    // The Rainy 75 shows only 0xff until the last byte below, and stores everything then.
    let ready = read_macros(ch)?.is_some_and(|(_, m)| m[..last] == new[..last] || m.iter().all(|b| *b == 0xff));
    if ready {
        put_macros(ch, last, &[0])?;
    }
    if ready && read_macros(ch)?.is_some_and(|(_, m)| m == new) { Ok(()) } else { Err("The keyboard kept its old macros".into()) }
}

fn write_macros(ch: &mut dyn Channel, new: &[u8]) -> Result<()> {
    let (_, old) = read_macros(ch)?.filter(|(_, m)| m.len() == new.len()).ok_or("This keyboard has no macros")?;
    if old == new {
        return Ok(());
    }
    send_macros(ch, new).map_err(|e| {
        // Memory that was never set up cannot be put back as it was, and holds nothing.
        let now = read_macros(ch).ok().flatten().map(|(_, m)| m);
        let undone = now.is_some_and(|now| now == old) || old.ends_with(&[0]) && send_macros(ch, &old).is_ok();
        if undone { e } else { "The macros could not be stored completely. Wake the keyboard and restore the latest backup.".into() }
    })
}

fn read_lighting(ch: &mut dyn Channel) -> Result<Lighting> {
    let mut get = |value| ask(ch, &[GET_LIGHT, LIGHTS, value], 3);
    let color = get(COLOR)?;
    Ok(Lighting {
        effect: get(EFFECT)?[3],
        brightness: get(BRIGHTNESS)?[3],
        speed: get(SPEED)?[3],
        hue: color[3],
        saturation: color[4],
    })
}

fn check_lighting(l: &Lighting, info: Option<&LightingInfo>) -> Result<()> {
    let info = info.ok_or("This keyboard has no lighting settings")?;
    if l.effect as usize >= info.effects.len() || l.brightness > info.max_brightness || l.speed > info.max_speed {
        return Err("That lighting setting is out of range".into());
    }
    Ok(())
}

/// `known` only says what to send first. What counts is read back.
fn write_lighting(ch: &mut dyn Channel, known: Lighting, new: &Lighting, lasting: bool) -> Result<()> {
    let mut old = known;
    // A second round, because Fn keys change the light too, without telling anyone.
    for _ in 0..2 {
        for (value, before, after) in
            [(EFFECT, old.effect, new.effect), (BRIGHTNESS, old.brightness, new.brightness), (SPEED, old.speed, new.speed)]
        {
            if before != after {
                ask(ch, &[SET_LIGHT, LIGHTS, value, after], 3)?;
            }
        }
        if (old.hue, old.saturation) != (new.hue, new.saturation) {
            ask(ch, &[SET_LIGHT, LIGHTS, COLOR, new.hue, new.saturation], 3)?;
        }
        old = read_lighting(ch)?;
        if old == *new {
            if lasting {
                // Without this the change is lost when the keyboard switches off.
                ask(ch, &[SAVE_LIGHT, LIGHTS], 3)?;
            }
            return Ok(());
        }
    }
    Err("The keyboard kept its old lighting".into())
}

pub fn read(ch: &mut dyn Channel, board: &Keyboard) -> Result<DeviceState> {
    let version = version(ch, 3)?;
    let keymap = read_keymap(ch, board.rows, board.cols)?;
    let lighting = if board.lighting.is_some() { Some(read_lighting(ch)?) } else { None };
    Ok(DeviceState { firmware: Some(format!("VIA {version}")), keymap: Some(keymap), lighting, macros_unread: version >= MACROS_SINCE, ..Default::default() })
}

/// Puts macros that were read earlier into a state that was read without them.
pub fn with_macros(mut state: DeviceState, memory: &[u8], count: usize) -> DeviceState {
    let slots = macros::split(memory, count).iter().map(|m| macros::from_via(m)).collect();
    state.macros = Some(Macros { slots, text: true, repeats: false });
    state.macros_unread = false;
    state.raw.insert("macros".into(), super::beken::hex(memory));
    state
}

/// Reads again what the changes touch, for a backup. The keys are the ones from the last complete read.
pub fn refresh(ch: &mut dyn Channel, mut now: DeviceState, board: &Keyboard, changes: &[Change]) -> Result<DeviceState> {
    if board.lighting.is_some() && changes.iter().any(|c| matches!(c, Change::Lighting(_) | Change::LightingPreview(_))) {
        now.lighting = Some(read_lighting(ch)?);
    }
    if changes.iter().any(|c| matches!(c, Change::Macro { .. })) {
        now = load_macros(ch, now)?;
    }
    Ok(now)
}

pub fn load_macros(ch: &mut dyn Channel, now: DeviceState) -> Result<DeviceState> {
    let (count, memory) = read_macros(ch)?.ok_or("This keyboard did not show any macros. Press a key on it, then try again.")?;
    Ok(with_macros(now, &memory, count))
}

/// `now`: what the keyboard held when it was last read. Returns that with the changes in it, each of them checked.
pub fn apply(ch: &mut dyn Channel, board: &Keyboard, now: &DeviceState, changes: &[Change]) -> Result<DeviceState> {
    let mut state = now.clone();
    let (rows, cols) = (board.rows, board.cols);
    let layers = now.keymap.as_ref().map_or(0, |k| k.layers.len());
    // Check everything first, so a bad change cannot leave the rest half done.
    let (mut keys, mut lighting, mut plays) = (vec![], None, None);
    for change in changes {
        match *change {
            Change::Macro { index, ref value } => {
                value.check(false)?;
                if plays.is_none() {
                    let found = if version(ch, 3)? >= MACROS_SINCE { read_macros(ch)? } else { None };
                    let (count, memory) = found.ok_or("This keyboard has no macros")?;
                    // More than the 16 shown stay as they are.
                    let all = memory.iter().filter(|b| **b == 0).count().max(count);
                    plays = Some((count, memory.len(), macros::split(&memory, all)));
                }
                let (count, _, parts) = plays.as_mut().unwrap();
                *parts.get_mut(index).filter(|_| index < *count).ok_or("That macro does not exist on this keyboard")? = macros::to_via(value);
            }
            Change::Key { layer, row, col, code } if layer < layers && row < rows && col < cols => {
                keys.push((layer, row, col, code))
            }
            Change::Lighting(l) | Change::LightingPreview(l) => {
                check_lighting(&l, board.lighting.as_ref())?;
                lighting = Some((l, matches!(change, Change::Lighting(_))));
            }
            Change::Key { .. } => return Err("That key does not exist on this keyboard".into()),
            _ => return Err("This keyboard has no such setting".into()),
        }
    }
    if let Some((count, size, mut parts)) = plays {
        while parts.last().is_some_and(Vec::is_empty) {
            parts.pop();
        }
        let memory = macros::join(&parts, size)?;
        write_macros(ch, &memory)?;
        state = with_macros(state, &memory, count);
    }
    for (layer, row, col, code) in keys {
        let [hi, lo] = code.to_be_bytes();
        let [at_hi, at_lo] = (((layer * rows * cols + row * cols + col) * 2) as u16).to_be_bytes();
        let mut done = false;
        for _ in 0..3 {
            send(ch, &[SET_KEY, layer as u8, row as u8, col as u8, hi, lo])?;
            ch.pause(Duration::from_millis(30));
            // Some firmware answers single key commands wrongly, so read it back.
            let reply = ask(ch, &[READ_KEYMAP, at_hi, at_lo, 2], 3)?;
            if reply[4..6] == [hi, lo] {
                done = true;
                break;
            }
        }
        if !done {
            return Err(format!("The keyboard kept its old key at row {row}, column {col}"));
        }
        if let Some(k) = &mut state.keymap {
            k.layers[layer][row * cols + col] = code;
        }
    }
    if let Some((l, lasting)) = lighting {
        let old = if let Some(old) = now.lighting { old } else { read_lighting(ch)? };
        write_lighting(ch, old, &l, lasting)?;
        state.lighting = Some(l);
    }
    Ok(state)
}

pub fn restore(ch: &mut dyn Channel, board: &Keyboard, saved: &DeviceState) -> Result<()> {
    let (rows, cols) = (board.rows, board.cols);
    let now_all = read(ch, board)?;
    let old = saved.keymap.as_ref().ok_or("This backup has no keymap")?;
    let now = now_all.keymap.as_ref().ok_or("This keyboard has no layout")?;
    if (old.rows, old.cols, old.layers.len()) != (now.rows, now.cols, now.layers.len())
        || old.layers.iter().any(|l| l.len() != rows * cols)
    {
        return Err("This backup belongs to a different keyboard layout".into());
    }
    let mut changes = vec![];
    for (layer, (a, b)) in old.layers.iter().zip(&now.layers).enumerate() {
        for (i, (code, current)) in a.iter().zip(b).enumerate() {
            if code != current {
                changes.push(Change::Key { layer, row: i / cols, col: i % cols, code: *code });
            }
        }
    }
    // Backups from before lighting support hold none.
    if let (Some(l), true) = (saved.lighting, board.lighting.is_some()) {
        if now_all.lighting != Some(l) {
            changes.push(Change::Lighting(l));
        }
    }
    // Before the keys that play them. Backups from before macro support hold none.
    if let Some(text) = saved.raw.get("macros") {
        let memory = super::beken::unhex(text).filter(|m| !m.is_empty()).ok_or("This backup is damaged")?;
        // Memory that was never set up is written as empty.
        write_macros(ch, &if memory.ends_with(&[0]) { memory } else { vec![0; memory.len()] })?;
    }
    apply(ch, board, &now_all, &changes).map(|_| ())
}
