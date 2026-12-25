//! Live button presses of an 8BitDo controller, as Windows receives them.
use serde::Serialize;

const BUTTONS: [&str; 10] =
    ["A", "B", "X", "Y", "LB", "RB", "View", "Menu", "Left stick click", "Right stick click"];

/// One moment of the controller. Sticks go from -100 to 100, right and down
/// being positive. The two triggers share one value: LT positive, RT negative.
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Input {
    pub held: Vec<&'static str>,
    pub left: [i8; 2],
    pub right: [i8; 2],
    pub triggers: i8,
}

pub fn input(report: &[u8]) -> Option<Input> {
    let held = held(report)?;
    let axis = |i: usize| {
        let v = u16::from_le_bytes([report[i * 2], report[i * 2 + 1]]) as i32 - 0x8000;
        // A resting stick trembles a little; showing that would never stop.
        let percent = v * 100 / 0x7fff;
        if percent.abs() < 3 { 0 } else { percent.clamp(-100, 100) as i8 }
    };
    Some(Input { held, left: [axis(0), axis(1)], right: [axis(2), axis(3)], triggers: axis(4) })
}

/// Names what is held in one report: five 16-bit axes, the buttons, the D-pad.
pub fn held(report: &[u8]) -> Option<Vec<&'static str>> {
    if report.len() < 12 {
        return None;
    }
    let axis = |i: usize| u16::from_le_bytes([report[i * 2], report[i * 2 + 1]]) as i32 - 0x8000;
    let bits = u16::from_le_bytes([report[10], report[11]]);
    let mut out: Vec<_> = (0..10).filter(|i| bits >> i & 1 == 1).map(|i| BUTTONS[i]).collect();
    // The D-pad counts clockwise from up, 1 to 8.
    let pad = bits >> 10 & 15;
    for (name, positions) in
        [("D-pad up", [8, 1, 2]), ("D-pad right", [2, 3, 4]), ("D-pad down", [4, 5, 6]), ("D-pad left", [6, 7, 8])]
    {
        if positions.contains(&pad) {
            out.push(name);
        }
    }
    // Both triggers share the last axis.
    for (i, low, high) in [
        (0, "Left stick left", "Left stick right"),
        (1, "Left stick up", "Left stick down"),
        (2, "Right stick left", "Right stick right"),
        (3, "Right stick up", "Right stick down"),
        (4, "RT", "LT"),
    ] {
        match axis(i) {
            v if v < -0x4000 => out.push(low),
            v if v > 0x4000 => out.push(high),
            _ => {}
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::{held, input};

    #[test]
    fn names_reports_captured_from_a_real_pad() {
        let at = |axes: &str, keys: &str| {
            let hex = format!("{axes}{keys}");
            let bytes: Vec<u8> = (0..14).map(|i| u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).unwrap()).collect();
            held(&bytes).unwrap()
        };
        let rest = "0080ff7f008000800080";
        assert!(at(rest, "00000000").is_empty());
        assert_eq!(at(rest, "01000000"), ["A"]);
        assert_eq!(at(rest, "08000000"), ["Y"]);
        assert_eq!(at(rest, "00040000"), ["D-pad up"]);
        assert_eq!(at(rest, "000c0000"), ["D-pad right"]);
        assert_eq!(at(rest, "00140000"), ["D-pad down"]);
        assert_eq!(at(rest, "001c0000"), ["D-pad left"]);
        assert_eq!(at("0080ff7f3f4240480080", "00000000"), Vec::<&str>::new());
        assert_eq!(at("0080ff7f3f0240480080", "00000000"), ["Right stick left"]);
        assert_eq!(held(&[0; 4]), None);
        let bytes = |s: &str| (0..14).map(|i| u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).unwrap()).collect::<Vec<u8>>();
        let i = input(&bytes("0080ff7fffff0000008001000000")).unwrap();
        assert_eq!((i.left, i.right, i.triggers, i.held.contains(&"A")), ([0, 0], [100, -100], 0, true));
    }
}
