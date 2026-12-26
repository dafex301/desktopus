//! Macros: what a key or button plays. Stored in the device, so they work without Desktopus.
//! This file only turns them into bytes and back. The families do the sending.
use crate::Result;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Macros {
    pub slots: Vec<Macro>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Macro {
    pub steps: Vec<Step>,
    /// Holds something that `steps` cannot show. It stays as it is until it is replaced.
    #[serde(default)]
    pub foreign: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Step {
    /// A USB key code.
    Down { key: u8 },
    Up { key: u8 },
    Wait { ms: u32 },
    Text { text: String },
}
use Step::*;

const LONGEST_WAIT: u32 = 50_000;

impl Macro {
    /// A macro may not leave a key pressed: the computer would keep typing it.
    pub fn check(&self) -> Result<()> {
        let mut held = vec![];
        for step in &self.steps {
            match step {
                Down { key } | Up { key } if !matches!(key, 4..=0xa4 | 0xe0..=0xe7) => {
                    return Err("The macro holds a key this device cannot press".into())
                }
                Down { key } if held.contains(key) => return Err("The macro presses a key that is still down".into()),
                Down { key } => held.push(*key),
                Up { key } if !held.contains(key) => return Err("The macro lets go of a key it never pressed".into()),
                Up { key } => held.retain(|k| k != key),
                Wait { ms } if !(1..=LONGEST_WAIT).contains(ms) => return Err("A pause lasts at most 50 seconds".into()),
                Text { text } if !text.bytes().all(|b| matches!(b, b' '..=b'~' | b'\n' | b'\t')) => {
                    return Err("Only plain English letters, digits and signs can be typed".into())
                }
                _ => {}
            }
        }
        if !held.is_empty() {
            return Err("The macro leaves a key pressed".into());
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
    fn a_macro_never_leaves_a_key_pressed() {
        let check = |steps: &[Step]| Macro { steps: steps.into(), ..Default::default() }.check();
        assert!(check(&copy()).is_ok());
        for bad in [&[Down { key: 4 }][..], &[Up { key: 4 }], &[Down { key: 4 }, Down { key: 4 }], &[Down { key: 1 }, Up { key: 1 }], &[Wait { ms: 60_000 }], &[Down { key: 0xf1 }, Up { key: 0xf1 }], &[Text { text: "é".into() }]] {
            assert!(check(bad).is_err(), "{bad:?}");
        }
    }
}
