//! Macros: what a key or button plays. Stored in the device, so they work without Desktopus.
//! This file only turns them into bytes and back. The families do the sending.
use crate::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Macros {
    pub slots: Vec<Macro>,
    /// Steps may hold text.
    pub text: bool,
    /// `mode` and `times` have a meaning.
    pub repeats: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Macro {
    #[serde(default)]
    pub name: String,
    pub steps: Vec<Step>,
    /// 0 plays it `times` times, 1 until another button, 2 while the button is held.
    #[serde(default)]
    pub mode: u8,
    #[serde(default)]
    pub times: u8,
    /// Holds something that `steps` cannot show. It stays as it is until it is replaced.
    #[serde(default)]
    pub foreign: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Step {
    /// A USB key code, or f1 to f5 for the buttons of a mouse.
    Down { key: u8 },
    Up { key: u8 },
    Wait { ms: u32 },
    Text { text: String },
}
use Step::*;

const LONGEST_WAIT: u32 = 50_000;

impl Macro {
    /// A macro may not leave a key pressed: the computer would keep typing it.
    pub fn check(&self, mouse: bool) -> Result<()> {
        let mut held = vec![];
        for step in &self.steps {
            match step {
                Down { key } | Up { key } if !(matches!(key, 4..=0xa4 | 0xe0..=0xe7) || mouse && matches!(key, 0xf1..=0xf5)) => {
                    return Err("The macro holds a key this device cannot press".into())
                }
                Down { key } if held.contains(key) => return Err("The macro presses a key that is still down".into()),
                Down { key } => held.push(*key),
                Up { key } if !held.contains(key) => return Err("The macro lets go of a key it never pressed".into()),
                Up { key } => held.retain(|k| k != key),
                Wait { ms } if !(1..=LONGEST_WAIT).contains(ms) => return Err("A pause lasts at most 50 seconds".into()),
                Text { .. } if mouse => return Err("This mouse has no room for text. Record the keys instead.".into()),
                Text { text } if !text.bytes().all(|b| matches!(b, b' '..=b'~' | b'\n' | b'\t')) => {
                    return Err("Only plain English letters, digits and signs can be typed".into())
                }
                _ => {}
            }
        }
        if !held.is_empty() {
            return Err("The macro leaves a key pressed".into());
        }
        if mouse && (self.mode > 2 || self.mode == 0 && self.times == 0 && !self.steps.is_empty()) {
            return Err("That way to repeat does not exist".into());
        }
        Ok(())
    }
}

// ---- keyboards: VIA 11 and newer, one text for each macro, with a zero after it ----

const CODE: u8 = 1;
const TAP: u8 = 1;
const DOWN: u8 = 2;
const UP: u8 = 3;
const DELAY: u8 = 4;

pub fn to_via(m: &Macro) -> Vec<u8> {
    let mut out = vec![];
    for step in &m.steps {
        match step {
            Down { key } => out.extend([CODE, DOWN, *key]),
            Up { key } => out.extend([CODE, UP, *key]),
            Wait { ms } => {
                out.extend([CODE, DELAY]);
                out.extend(ms.to_string().bytes());
                out.push(b'|');
            }
            Text { text } => out.extend(text.bytes()),
        }
    }
    out
}

pub fn from_via(bytes: &[u8]) -> Macro {
    steps_from_via(bytes).map_or(Macro { foreign: true, ..Default::default() }, |steps| Macro { steps, ..Default::default() })
}

fn steps_from_via(mut b: &[u8]) -> Option<Vec<Step>> {
    let mut steps = vec![];
    while let [first, rest @ ..] = b {
        b = rest;
        if *first != CODE {
            let c = matches!(first, b' '..=b'~' | b'\n' | b'\t').then_some(*first as char)?;
            match steps.last_mut() {
                Some(Text { text }) => text.push(c),
                _ => steps.push(Text { text: c.into() }),
            }
            continue;
        }
        match b {
            [TAP, key, rest @ ..] => {
                steps.extend([Down { key: *key }, Up { key: *key }]);
                b = rest;
            }
            [DOWN, key, rest @ ..] => {
                steps.push(Down { key: *key });
                b = rest;
            }
            [UP, key, rest @ ..] => {
                steps.push(Up { key: *key });
                b = rest;
            }
            [DELAY, rest @ ..] => {
                let end = rest.iter().position(|c| *c == b'|')?;
                steps.push(Wait { ms: std::str::from_utf8(&rest[..end]).ok()?.parse().ok()? });
                b = &rest[end + 1..];
            }
            _ => return None,
        }
    }
    Some(steps)
}

/// The macros in a keyboard's memory. A last byte other than zero marks memory that was never set up.
pub fn split(memory: &[u8], count: usize) -> Vec<Vec<u8>> {
    let good = memory.last() == Some(&0);
    let mut parts = memory.split(|b| *b == 0).filter(|_| good).map(<[u8]>::to_vec);
    (0..count).map(|_| parts.next().unwrap_or_default()).collect()
}

pub fn join(parts: &[Vec<u8>], size: usize) -> Result<Vec<u8>> {
    let mut out: Vec<u8> = parts.iter().flat_map(|p| p.iter().copied().chain([0])).collect();
    if out.len() > size {
        return Err(format!("The macros need {} bytes, and the keyboard has room for {size}. Make one shorter.", out.len()));
    }
    out.resize(size, 0);
    Ok(out)
}

// ---- Beken mice: 126 bytes from the way to repeat up to the last step ----
// Facts from attack-shark-x11-driver (MIT), see CREDITS.md. No code was copied.

pub const BODY: usize = 126;
const NAME: std::ops::Range<usize> = 5..25;
const COUNT: usize = 25;
const STEPS: usize = 26;
/// The last 6 bytes travel in a part whose checksum is not certain, so they stay empty.
const ROOM: usize = 94;

/// Memory of a macro that was never set up.
pub fn blank(body: &[u8]) -> bool {
    body.iter().all(|b| *b == 0xff)
}

/// `old` keeps the bytes this app does not set, such as the light during the macro.
pub fn to_beken(m: &Macro, old: &[u8]) -> Result<Vec<u8>> {
    let mut steps: Vec<(u8, u32)> = vec![];
    for step in &m.steps {
        match step {
            Down { key } | Up { key } if *key == 0 => return Err("The macro holds a key this device cannot press".into()),
            Down { key } => steps.push((*key, 0)),
            Up { key } => steps.push((*key, 0)),
            // A pause belongs to the step before it, and the first one has none.
            Wait { ms } => if let Some(s) = steps.last_mut() { s.1 += ms },
            Text { .. } => return Err("This mouse has no room for text. Record the keys instead.".into()),
        }
    }
    let ups = m.steps.iter().filter(|s| matches!(s, Down { .. } | Up { .. })).map(|s| matches!(s, Up { .. }));
    let mut bytes = vec![];
    for ((key, ms), up) in steps.into_iter().zip(ups) {
        let units = (ms.min(LONGEST_WAIT) / 10).max(1);
        let flag = if up { 0x80 } else { 0 };
        if units <= 0x7f {
            bytes.extend([flag | units as u8, key]);
        } else {
            bytes.extend([flag | (units % 20) as u8, key, (units / 20) as u8, 3]);
        }
    }
    if bytes.len() > ROOM {
        return Err("This macro is too long for the mouse. It has room for about 23 key presses.".into());
    }
    let mut out = if blank(old) { vec![0; BODY] } else { old.to_vec() };
    (out[0], out[4]) = (m.mode, m.times);
    out[NAME].fill(0);
    let mut end = m.name.len().min(NAME.len());
    while !m.name.is_char_boundary(end) {
        end -= 1;
    }
    out[NAME.start..NAME.start + end].copy_from_slice(&m.name.as_bytes()[..end]);
    out[COUNT] = (bytes.len() / 2) as u8;
    out[STEPS..].fill(0);
    out[STEPS..STEPS + bytes.len()].copy_from_slice(&bytes);
    Ok(out)
}

pub fn from_beken(body: &[u8]) -> Macro {
    if blank(body) {
        return Macro::default();
    }
    let name = body[NAME].split(|b| *b == 0).next().unwrap_or_default();
    let (mut steps, mut b) = (vec![], &body[STEPS..]);
    while let [first, key, rest @ ..] = b {
        if (*first, *key) == (0, 0) {
            break;
        }
        let mut ms = (*first & 0x7f) as u32 * 10;
        b = rest;
        if let [blocks, 3, rest @ ..] = b {
            ms += *blocks as u32 * 200;
            b = rest;
        }
        steps.push(if *first & 0x80 == 0 { Down { key: *key } } else { Up { key: *key } });
        if ms > 0 {
            steps.push(Wait { ms });
        }
    }
    Macro { name: String::from_utf8_lossy(name).into(), steps, mode: body[0], times: body[4], foreign: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn copy() -> Vec<Step> {
        vec![Down { key: 0xe0 }, Wait { ms: 50 }, Down { key: 6 }, Wait { ms: 1500 }, Up { key: 6 }, Wait { ms: 20 }, Up { key: 0xe0 }, Wait { ms: 10 }]
    }

    #[test]
    fn keyboards_get_back_what_was_stored() {
        let mut steps = copy();
        steps.push(Text { text: "Hi there!\n".into() });
        let m = Macro { steps, ..Default::default() };
        let bytes = to_via(&m);
        assert!(!bytes.contains(&0), "a zero would end the macro");
        assert_eq!(&bytes[..9], [1, 2, 0xe0, 1, 4, b'5', b'0', b'|', 1]);
        assert_eq!(from_via(&bytes), m);
        assert_eq!(from_via(&[1, 1, 4]).steps, [Down { key: 4 }, Up { key: 4 }]);
        for strange in [&[1u8, 9, 9][..], &[200], &[1, 4, b'5'], &[1]] {
            assert!(from_via(strange).foreign, "{strange:?}");
        }
    }

    #[test]
    fn one_macro_changes_without_touching_the_others() {
        let memory = [b"ab\0\0cd\0".to_vec(), vec![0; 5]].concat();
        let mut parts = split(&memory, 4);
        assert_eq!(parts, [b"ab".to_vec(), vec![], b"cd".to_vec(), vec![]]);
        assert_eq!(join(&parts, 12).unwrap(), memory);
        parts[1] = vec![b'x'; 9];
        assert!(join(&parts, 12).is_err());
        assert_eq!(split(&[0xff; 12], 2), vec![Vec::<u8>::new(); 2], "memory that was never set up is empty");
    }

    #[test]
    fn mice_get_back_what_was_stored() {
        let m = Macro { name: "Copy".into(), steps: copy(), mode: 0, times: 1, foreign: false };
        let mut old = vec![0; BODY];
        old[1..4].fill(9);
        let body = to_beken(&m, &old).unwrap();
        // 1500 ms are 7 blocks of 200 ms and 100 ms more.
        assert_eq!(body[STEPS..STEPS + 10], [5, 0xe0, 10, 6, 7, 3, 0x82, 6, 0x81, 0xe0]);
        assert_eq!((body[COUNT], &body[1..4]), (5, &[9, 9, 9][..]));
        assert_eq!(from_beken(&body), m);
        let long = Macro { steps: (0..24).flat_map(|_| [Down { key: 4 }, Up { key: 4 }]).collect(), times: 1, ..Default::default() };
        assert!(to_beken(&long, &old).is_err());
    }

    #[test]
    fn a_macro_never_leaves_a_key_pressed() {
        let check = |steps: &[Step]| Macro { steps: steps.into(), times: 1, ..Default::default() }.check(true);
        assert!(check(&copy()).is_ok() && check(&[Down { key: 0xf1 }, Up { key: 0xf1 }]).is_ok());
        for bad in [&[Down { key: 4 }][..], &[Up { key: 4 }], &[Down { key: 4 }, Down { key: 4 }], &[Down { key: 1 }, Up { key: 1 }], &[Wait { ms: 60_000 }], &[Text { text: "a".into() }]] {
            assert!(check(bad).is_err(), "{bad:?}");
        }
        let click = Macro { steps: vec![Down { key: 0xf1 }, Up { key: 0xf1 }], ..Default::default() };
        assert!(click.check(false).is_err(), "a keyboard has no mouse buttons");
        assert!(Macro { steps: vec![Text { text: "é".into() }], ..Default::default() }.check(false).is_err());
    }
}
