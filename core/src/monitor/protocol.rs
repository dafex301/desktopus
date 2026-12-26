//! What every system shares: the settings Desktopus may touch, the capabilities
//! text, the name inside an EDID, and the DDC/CI messages used on Linux.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The complete list of settings Desktopus reads or changes. Power, factory reset,
/// firmware and maker codes are missing on purpose: no code path can send them.
/// The order is the order of writing. A colour preset brings its own gains, so
/// it goes first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    Preset,
    Brightness,
    Contrast,
    Red,
    Green,
    Blue,
    Sharpness,
    Volume,
    Mute,
    Input,
}
use Feature::*;

impl Feature {
    pub const ALL: [Feature; 10] = [Preset, Brightness, Contrast, Red, Green, Blue, Sharpness, Volume, Mute, Input];
    pub const GAINS: [Feature; 3] = [Red, Green, Blue];

    pub fn code(self) -> u8 {
        match self {
            Brightness => 0x10,
            Contrast => 0x12,
            Preset => 0x14,
            Red => 0x16,
            Green => 0x18,
            Blue => 0x1a,
            Input => 0x60,
            Volume => 0x62,
            Sharpness => 0x87,
            Mute => 0x8d,
        }
    }

    /// A choice from a list, not a range. The high byte then means something
    /// else or is noise, so only the low byte counts.
    pub fn is_choice(self) -> bool {
        matches!(self, Preset | Mute | Input)
    }

    /// Sliders stop here, because a screen without contrast or colour is black
    /// and leaves no way to find the slider again.
    pub fn lowest(self, max: u16) -> u16 {
        if self == Contrast || Self::GAINS.contains(&self) { max.div_ceil(5) } else { 0 }
    }

    pub fn value_name(self, value: u16) -> String {
        let known = match (self, value) {
            (Preset, 1) => "sRGB",
            (Preset, 2) => "Native",
            (Preset, 3) => "4000 K",
            (Preset, 4) => "5000 K, warm",
            (Preset, 5) => "6500 K, normal",
            (Preset, 6) => "7500 K",
            (Preset, 7) => "8200 K",
            (Preset, 8) => "9300 K, cool",
            (Preset, 9) => "10000 K",
            (Preset, 10) => "11500 K",
            (Preset, 11) => "User 1",
            (Preset, 12) => "User 2",
            (Preset, 13) => "User 3",
            (Mute, 1) => "Muted",
            (Mute, 2) => "Sound on",
            (Input, 1) => "VGA 1",
            (Input, 2) => "VGA 2",
            (Input, 3) => "DVI 1",
            (Input, 4) => "DVI 2",
            (Input, 5) => "Composite 1",
            (Input, 6) => "Composite 2",
            (Input, 7) => "S-Video 1",
            (Input, 8) => "S-Video 2",
            (Input, 9..=11) => return format!("TV tuner {}", value - 8),
            (Input, 12..=14) => return format!("Component {}", value - 11),
            (Input, 15) => "DisplayPort 1",
            (Input, 16) => "DisplayPort 2",
            (Input, 17) => "HDMI 1",
            (Input, 18) => "HDMI 2",
            // Not in the standard, but most monitors with USB-C use it.
            (Input, 27) => "USB-C",
            _ => return format!("Number {value}"),
        };
        known.into()
    }
}

/// The settings a monitor says it has, with the values it lists for each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Capabilities {
    pub codes: BTreeMap<u8, Vec<u8>>,
}

/// Reads `vcp(10 12 14(05 08 0B) ...)`. Monitors leave out spaces and closing
/// brackets, so this takes what it can and skips the rest.
pub fn parse_capabilities(text: &str) -> Capabilities {
    let mut caps = Capabilities::default();
    let lower = text.to_ascii_lowercase();
    // "vcp" must start a word: some monitors also have "vcpname(...)".
    let start = lower.match_indices("vcp").find_map(|(i, _)| {
        let rest = &lower[i + 3..];
        let gap = rest.len() - rest.trim_start().len();
        rest.trim_start().starts_with('(').then_some(i + 3 + gap + 1)
    });
    let Some(start) = start else { return caps };
    let (mut depth, mut code, mut digits) = (0, None, String::new());
    for c in lower[start..].chars() {
        if c.is_ascii_hexdigit() {
            digits.push(c);
            if digits.len() < 2 {
                continue;
            }
            let value = u8::from_str_radix(&digits, 16).expect("two hex digits");
            digits.clear();
            match (depth, code) {
                (0, _) => {
                    caps.codes.entry(value).or_default();
                    code = Some(value);
                }
                (1, Some(code)) => caps.codes.entry(code).or_default().push(value),
                _ => {}
            }
            continue;
        }
        digits.clear();
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => break,
            ')' => depth -= 1,
            _ => {}
        }
    }
    caps
}

/// The model name, or the maker's three letters and product number.
pub fn edid_name(edid: &[u8]) -> Option<String> {
    let id = edid_id(edid)?;
    // Four descriptors of 18 bytes. Type 0xFC holds the name.
    let name = edid.get(54..126)?.chunks(18).find(|d| d[..4] == [0, 0, 0, 0xfc]).map(|d| {
        let text: String = d[5..].iter().take_while(|b| **b != 0x0a).map(|b| *b as char).filter(|c| !c.is_control()).collect();
        text.trim().to_string()
    });
    Some(name.filter(|n| !n.is_empty()).unwrap_or(id))
}

/// For example `AOCB442`, the same id Windows shows.
pub fn edid_id(edid: &[u8]) -> Option<String> {
    if edid.len() < 128 || edid[..8] != [0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0] {
        return None;
    }
    let maker = u16::from_be_bytes([edid[8], edid[9]]);
    let letters: String = [10, 5, 0].iter().map(|s| (b'@' + (maker >> s & 0x1f) as u8) as char).collect();
    Some(format!("{letters}{:02X}{:02X}", edid[11], edid[10]))
}

/// The brand behind the three letters an id starts with. Empty when it is not in this list.
pub fn brand(id: &str) -> &'static str {
    match id.get(..3).unwrap_or_default().to_ascii_uppercase().as_str() {
        "ACI" | "AUS" => "ASUS",
        "ACR" => "Acer",
        "AOC" => "AOC",
        "APP" => "Apple",
        "BNQ" => "BenQ",
        "DEL" => "Dell",
        "EIZ" | "ENC" => "EIZO",
        "GBT" => "GIGABYTE",
        "GSM" => "LG",
        "HPN" | "HWP" => "HP",
        "HWV" => "HUAWEI",
        "IVM" => "iiyama",
        "LEN" => "Lenovo",
        "MSI" => "MSI",
        "NEC" => "NEC",
        "PHL" => "Philips",
        "SAM" => "Samsung",
        "SNY" => "Sony",
        "VSC" => "ViewSonic",
        "XMI" => "Xiaomi",
        _ => "",
    }
}

fn checksum(first: u8, bytes: &[u8]) -> u8 {
    bytes.iter().fold(first, |sum, b| sum ^ b)
}

/// A request as it goes to I2C address 0x37.
pub fn request(data: &[u8]) -> Vec<u8> {
    let mut packet = vec![0x51, 0x80 | data.len() as u8];
    packet.extend(data);
    packet.push(checksum(0x6e, &packet));
    packet
}

/// The data inside a reply, once length and checksum are right.
pub fn reply(bytes: &[u8]) -> Result<&[u8], String> {
    let len = (*bytes.get(1).ok_or("The answer was empty")? & 0x7f) as usize;
    let whole = bytes.get(..len + 3).ok_or("The answer was cut off")?;
    if bytes[1] & 0x80 == 0 || checksum(0x50, &whole[..len + 2]) != whole[len + 2] {
        return Err("The answer was damaged".into());
    }
    Ok(&whole[2..len + 2])
}

/// Current value and maximum from a reply, or None when the monitor says it
/// does not have this setting.
pub fn value(data: &[u8], code: u8) -> Result<Option<(u16, u16)>, String> {
    match *data {
        [0x02, 0, c, _, mh, ml, sh, sl] if c == code => Ok(Some((u16::from_be_bytes([sh, sl]), u16::from_be_bytes([mh, ml])))),
        [0x02, 1, ..] => Ok(None),
        _ => Err("The monitor answered something else".into()),
    }
}
