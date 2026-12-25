//! VIA keyboards. Only the version, layer count, keymap read, single key write
//! and lighting commands are used; reset and bootloader commands are never sent.
use crate::definition::{Keyboard, LightingInfo};
use crate::hid::{Bus, Channel, Interface};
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

fn write_lighting(ch: &mut dyn Channel, new: &Lighting) -> Result<()> {
    let old = read_lighting(ch)?;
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
    if read_lighting(ch)? != *new {
        return Err("The keyboard kept its old lighting".into());
    }
    // Without this the change is lost when the keyboard switches off.
    ask(ch, &[SAVE_LIGHT, LIGHTS], 3)?;
    Ok(())
}

pub fn read(ch: &mut dyn Channel, board: &Keyboard) -> Result<DeviceState> {
    let version = version(ch, 3)?;
    let keymap = read_keymap(ch, board.rows, board.cols)?;
    let lighting = if board.lighting.is_some() { Some(read_lighting(ch)?) } else { None };
    Ok(DeviceState { firmware: Some(format!("VIA {version}")), keymap: Some(keymap), lighting, ..Default::default() })
}

pub fn apply(ch: &mut dyn Channel, board: &Keyboard, changes: &[Change]) -> Result<()> {
    let (rows, cols) = (board.rows, board.cols);
    let layers = ask(ch, &[LAYER_COUNT], 3)?[1] as usize;
    // Check everything first, so a bad change cannot leave the rest half done.
    let (mut keys, mut lighting) = (vec![], None);
    for change in changes {
        match *change {
            Change::Key { layer, row, col, code } if layer < layers && row < rows && col < cols => {
                keys.push((layer, row, col, code))
            }
            Change::Lighting(l) => {
                check_lighting(&l, board.lighting.as_ref())?;
                lighting = Some(l);
            }
            Change::Key { .. } => return Err("That key does not exist on this keyboard".into()),
            _ => return Err("This keyboard has no such setting".into()),
        }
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
    }
    if let Some(l) = lighting {
        write_lighting(ch, &l)?;
    }
    Ok(())
}

pub fn restore(ch: &mut dyn Channel, board: &Keyboard, saved: &DeviceState) -> Result<()> {
    let (rows, cols) = (board.rows, board.cols);
    let old = saved.keymap.as_ref().ok_or("This backup has no keymap")?;
    let now = read_keymap(ch, rows, cols)?;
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
        if read_lighting(ch)? != l {
            changes.push(Change::Lighting(l));
        }
    }
    apply(ch, board, &changes)
}
