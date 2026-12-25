//! Names for the QMK key codes VIA keyboards store.
use serde::Serialize;

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct KeyName {
    pub code: u16,
    pub name: String,
    pub group: &'static str,
}

/// The key that plays the first macro.
pub const MACRO: u16 = 0x7700;

const LISTS: [(&str, u16, &str); 9] = [
    ("Letters", 0x04, "A B C D E F G H I J K L M N O P Q R S T U V W X Y Z"),
    ("Numbers", 0x1e, "1 2 3 4 5 6 7 8 9 0"),
    ("Editing", 0x28, "Enter Esc Backspace Tab Space - = [ ] \\ # ; ' ` , . / Caps"),
    ("Function", 0x3a, "F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12"),
    ("Navigation", 0x46, "PrtSc ScrLk Pause Insert Home PgUp Delete End PgDn Right Left Down Up"),
    ("Function", 0x68, "F13 F14 F15 F16 F17 F18 F19 F20 F21 F22 F23 F24"),
    ("Media", 0xa8, "Mute Vol+ Vol- Next Previous Stop Play"),
    ("Modifiers", 0xe0, "Ctrl Shift Alt Win RCtrl RShift RAlt RWin"),
    ("Lighting", 0x7820, "Light Mode+ Mode- Hue+ Hue- Sat+ Sat- Bright+ Bright- Speed+ Speed-"),
];

pub fn all() -> Vec<KeyName> {
    let mut out = vec![
        KeyName { code: 0, name: "None".into(), group: "Special" },
        KeyName { code: 1, name: "Pass through".into(), group: "Special" },
        KeyName { code: 0x65, name: "Menu".into(), group: "Modifiers" },
    ];
    for (group, first, names) in LISTS {
        out.extend(names.split(' ').enumerate().map(|(i, n)| KeyName { code: first + i as u16, name: n.into(), group }));
    }
    // Right for VIA 11 and newer, the ones whose macros Desktopus changes.
    out.extend((0..16).map(|n| KeyName { code: MACRO + n, name: format!("Macro {}", n + 1), group: "Macros" }));
    // Hold for layer. This range is right for VIA 11 and 12.
    out.extend((0..4).map(|n| KeyName { code: 0x5220 + n, name: format!("Hold layer {n}"), group: "Special" }));
    out
}
