//! Device definitions: plain JSON files that say which device it is and which
//! built-in protocol family it speaks. They hold data only, never commands, so
//! importing one from a stranger cannot make Desktopus send something new.
use crate::model::Feature;
use crate::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;

pub const SCHEMA: u32 = 1;
const MAX_FILE: usize = 1024 * 1024;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Definition {
    pub schema: u32,
    pub id: String,
    pub name: String,
    pub vendor: String,
    pub kind: Kind,
    pub family: Family,
    #[serde(rename = "match")]
    pub matches: Vec<Match>,
    #[serde(default)]
    pub support: Support,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyboard: Option<Keyboard>,
    /// Which stored button belongs where on the drawing of the mouse.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mouse_buttons: Vec<MouseButton>,
    /// How the controller looks, for its drawing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub controller: Option<ControllerLook>,
    /// Which 3D model the app shows. Without it, the app takes one that fits the kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model3d: Option<String>,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub credits: Vec<String>,
    /// The user added this file. Known from where it lies, never from what it says.
    #[serde(skip)]
    pub own: bool,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Mouse,
    Keyboard,
    Controller,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Family {
    /// Beken mice on 1d57 receivers: Attack Shark X11, Vortex Ignix and others.
    #[serde(rename = "beken-1d57")]
    Beken1d57,
    /// Keyboards with VIA support.
    Via,
    /// 8BitDo Ultimate 2 Bluetooth on its cable.
    #[serde(rename = "8bitdo-ultimate-2-bt")]
    Bitdo,
    /// 8BitDo Ultimate 2 Wireless, on its cable or its receiver.
    #[serde(rename = "8bitdo-ultimate-2-wireless")]
    BitdoWireless,
    /// GameSir Cyclone 2, on its cable or its receiver.
    #[serde(rename = "gamesir-cyclone-2")]
    Gamesir,
    /// Known through PeriHub, never from a file.
    Perihub,
    /// Recognised by name only.
    DetectOnly,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Match {
    /// Four hex digits.
    pub vid: String,
    pub pid: String,
    /// Needed when several models share one USB id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_byte: Option<u8>,
    /// What the device calls itself, four hex digits. For 8BitDo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reported_id: Option<String>,
    /// Several products use this id and nothing tells them apart.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared_id: bool,
    /// How it is connected when it shows this id. Only where that is certain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connection: Option<Connection>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Connection {
    #[serde(rename = "USB")]
    Usb,
    Bluetooth,
    #[serde(rename = "2.4 GHz receiver")]
    Receiver,
}

impl Match {
    pub fn is(&self, vid: u16, pid: u16) -> bool {
        hex16(&self.vid) == Ok(vid) && hex16(&self.pid) == Ok(pid)
    }
}

/// What somebody has actually tried on real hardware.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Support {
    pub read_tested: bool,
    pub write_tested: bool,
    /// Parts nobody has tried yet, on a device that is otherwise tested.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub untried: Vec<Feature>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct MouseButton {
    /// The place in the button table as the mouse reports it, starting at 0.
    pub slot: usize,
    pub place: Place,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Left,
    Right,
    Wheel,
    WheelUp,
    WheelDown,
    Top,
    SideFront,
    SideBack,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct ControllerLook {
    pub sticks: Sticks,
    pub labels: Labels,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Sticks {
    /// Left stick above the D-pad, as on Xbox and Switch controllers.
    Offset,
    /// Both sticks at the bottom, as on PlayStation controllers.
    Symmetric,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Labels {
    /// A on the right.
    Nintendo,
    /// A at the bottom.
    Xbox,
    Playstation,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Keyboard {
    pub rows: usize,
    pub cols: usize,
    pub keys: Vec<Key>,
    /// Names for the maker's own key codes, such as switching to Bluetooth.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub special_keys: Vec<SpecialKey>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lighting: Option<LightingInfo>,
}

/// Lighting reached through VIA channel 3.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct LightingInfo {
    /// In the order the keyboard numbers them, starting at 0.
    pub effects: Vec<String>,
    pub max_brightness: u8,
    pub max_speed: u8,
    #[serde(default)]
    pub hint: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct SpecialKey {
    /// Four hex digits.
    pub code: String,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Key {
    pub row: usize,
    pub col: usize,
    pub x: f32,
    pub y: f32,
    #[serde(default = "one")]
    pub w: f32,
    #[serde(default = "one")]
    pub h: f32,
}

fn one() -> f32 {
    1.0
}

pub fn hex16(text: &str) -> Result<u16> {
    let t = text.trim().trim_start_matches("0x").trim_start_matches("0X");
    if t.is_empty() || t.len() > 4 {
        return Err(format!("\"{text}\" is not a USB id"));
    }
    u16::from_str_radix(t, 16).map_err(|_| format!("\"{text}\" is not a USB id"))
}

/// Text from a file ends up on screens, on the website, in a terminal and before AI assistants. So it is one short line that shows
/// all it holds: no line breaks, nothing invisible, no marks that mean something to a web page or a table, no address.
fn plain(what: &str, text: &str, most: usize) -> Result<()> {
    let hidden = |c: char| c.is_control() || matches!(c as u32, 0xad | 0x34f | 0x61c | 0x115f | 0x1160 | 0x17b4 | 0x17b5 | 0x180e | 0x200b..=0x200f | 0x2028..=0x202e | 0x2060..=0x206f | 0x3164 | 0xfeff | 0xffa0 | 0xfff9..=0xfffb | 0xe0000..=0xe0fff);
    if text.chars().count() > most {
        return Err(format!("{what} may have at most {most} characters"));
    }
    if text.contains("://") || text.chars().any(|c| hidden(c) || "<>`|".contains(c)) {
        return Err(format!("{what} may hold only plain text: one line, no address and no hidden characters"));
    }
    Ok(())
}

impl Definition {
    pub fn validate(&self) -> Result<()> {
        if self.schema != SCHEMA {
            return Err(format!("This file uses format {}, but this version of Desktopus reads format {SCHEMA}", self.schema));
        }
        let id_ok = !self.id.is_empty()
            && self.id.len() <= 80
            && self.id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        if !id_ok {
            return Err("The device id may only hold lowercase letters, digits and dashes".into());
        }
        if self.name.trim().is_empty() || self.name.len() > 120 {
            return Err("The device needs a name of at most 120 characters".into());
        }
        plain("The name", &self.name, 120)?;
        plain("The maker's name", &self.vendor, 80)?;
        plain("The note", &self.notes, 400)?;
        if self.credits.len() > 30 {
            return Err("The file names more than 30 sources".into());
        }
        // The one place for an address. Nothing opens it.
        self.credits.iter().try_for_each(|c| plain("A source", &c.replace("https://", ""), 200))?;
        if self.matches.is_empty() {
            return Err("The file lists no USB ids".into());
        }
        // A file is for one product. One that names many would like to be everything.
        if self.matches.len() > 40 {
            return Err("The file lists more than 40 USB ids".into());
        }
        for m in &self.matches {
            hex16(&m.vid)?;
            hex16(&m.pid)?;
            m.reported_id.as_deref().map(hex16).transpose()?;
        }
        if let Some(k) = &self.keyboard {
            if k.rows == 0 || k.cols == 0 || k.rows > 32 || k.cols > 32 {
                return Err("The key matrix must be between 1x1 and 32x32".into());
            }
            if k.keys.len() > 2048 || k.special_keys.len() > 256 {
                return Err("The keyboard has more keys than any real one".into());
            }
            if let Some(l) = &k.lighting {
                plain("The hint about the light", &l.hint, 300)?;
                l.effects.iter().try_for_each(|e| plain("The name of an effect", e, 60))?;
            }
            if k.keys.iter().any(|key| key.row >= k.rows || key.col >= k.cols) {
                return Err("A key lies outside the key matrix".into());
            }
            if k.keys.iter().any(|key| ![key.x, key.y, key.w, key.h].iter().all(|v| v.is_finite() && (0.0..=64.0).contains(v))) {
                return Err("A key has an impossible position or size".into());
            }
            if k.lighting.as_ref().is_some_and(|l| l.effects.is_empty() || l.effects.len() > 64) {
                return Err("The lighting needs 1 to 64 effects".into());
            }
            for s in &k.special_keys {
                plain("The name of a special key", &s.name, 40)?;
                // The maker's own range; anything lower is a standard key.
                if hex16(&s.code)? < 0x7e00 || s.name.trim().is_empty() || s.name.len() > 40 {
                    return Err("A special key needs a code from 7e00 up and a name of at most 40 characters".into());
                }
            }
        }
        if self.model3d.as_ref().is_some_and(|m| m.is_empty() || m.len() > 80) {
            return Err("The name of the 3D model must be 1 to 80 characters".into());
        }
        if self.mouse_buttons.iter().any(|b| b.slot >= 18) {
            return Err("A mouse button slot must be between 0 and 17".into());
        }
        if self.family == Family::Perihub {
            return Err("The PeriHub family is not for device files".into());
        }
        if self.family == Family::Via && self.keyboard.is_none() {
            return Err("A VIA keyboard needs its key layout".into());
        }
        Ok(())
    }

    /// What this file says about how to talk to the device. Another name or another shape changes nothing about that.
    pub fn mark(&self) -> String {
        use sha2::{Digest, Sha256};
        let what = serde_json::json!([self.kind, self.family, self.matches, self.keyboard, self.mouse_buttons]).to_string();
        Sha256::digest(what.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect()
    }

    /// Whether some device could be taken for either of the two.
    pub fn meets(&self, other: &Definition) -> bool {
        let both = |a: &Option<String>, b: &Option<String>| match (a, b) { (Some(a), Some(b)) => hex16(a) == hex16(b), _ => true };
        self.matches.iter().any(|a| other.matches.iter().any(|b| {
            hex16(&a.vid) == hex16(&b.vid) && hex16(&a.pid) == hex16(&b.pid) && both(&a.reported_id, &b.reported_id)
                && (a.model_byte.is_none() || b.model_byte.is_none() || a.model_byte == b.model_byte)
        }))
    }

    pub fn find_match(&self, vid: u16, pid: u16, model: Option<u8>, reported: Option<u16>) -> Option<&Match> {
        self.matches.iter().find(|m| {
            m.is(vid, pid)
                && (m.model_byte.is_none() || m.model_byte == model)
                && m.reported_id.as_deref().is_none_or(|id| hex16(id).ok() == reported)
        })
    }
}

/// Checks a file and keeps what it says about testing.
pub fn check(text: &str) -> Result<Definition> {
    let checked = import(text)?;
    Ok(serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or(checked))
}

/// Accepts a Desktopus definition or a VIA keyboard definition.
pub fn import(text: &str) -> Result<Definition> {
    if text.len() > MAX_FILE {
        return Err("The file is larger than 1 MB".into());
    }
    let value: Value =
        serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| format!("This is not a valid JSON file: {e}"))?;
    let mut def = if value.get("schema").is_some() {
        serde_json::from_value::<Definition>(value).map_err(|e| format!("This device file has a problem: {e}"))?
    } else if value.get("matrix").is_some() && value.get("layouts").is_some() {
        from_via(&value)?
    } else {
        return Err("This is neither a Desktopus device file nor a VIA keyboard file".into());
    };
    // Tested flags describe someone else's unit; an import starts out untested.
    def.support = Support::default();
    def.validate()?;
    Ok(def)
}

fn from_via(v: &Value) -> Result<Definition> {
    let name = v["name"].as_str().unwrap_or("VIA keyboard").trim().to_string();
    let (vid, pid) = match (&v["vendorId"], &v["productId"], v["vendorProductId"].as_u64()) {
        (Value::String(a), Value::String(b), _) => (hex16(a)?, hex16(b)?),
        (_, _, Some(both)) => ((both >> 16) as u16, both as u16),
        _ => return Err("The VIA file has no vendor and product id".into()),
    };
    let size = |k: &str| v["matrix"][k].as_u64().map(|n| n as usize).ok_or("The VIA file has no matrix size");
    let (rows, cols) = (size("rows")?, size("cols")?);
    let keymap = v["layouts"]["keymap"].as_array().ok_or("The VIA file has no key layout")?;
    let mut slug: String =
        name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    slug.truncate(60);
    Ok(Definition {
        schema: SCHEMA,
        id: format!("via-{}-{vid:04x}-{pid:04x}", slug.trim_matches('-')),
        vendor: String::new(),
        name,
        kind: Kind::Keyboard,
        family: Family::Via,
        matches: vec![Match { vid: format!("{vid:04x}"), pid: format!("{pid:04x}"), model_byte: None, reported_id: None, shared_id: false, connection: None }],
        support: Support::default(),
        keyboard: Some(Keyboard { rows, cols, keys: kle_keys(keymap), special_keys: vec![], lighting: None }),
        mouse_buttons: vec![],
        controller: None,
        model3d: None,
        notes: "Imported from a VIA file.".into(),
        credits: vec![],
        own: false,
    })
}

/// Keyboard Layout Editor rows: objects adjust the next key, strings are keys.
/// Rotation is ignored, and for alternative layouts only option 0 is kept.
fn kle_keys(rows: &[Value]) -> Vec<Key> {
    let num = |v: &Value| v.as_f64().map(|n| n as f32);
    let (mut keys, mut y) = (vec![], 0.0);
    for row in rows.iter().filter_map(Value::as_array) {
        let (mut x, mut w, mut h, mut decal) = (0.0, 1.0, 1.0, false);
        for item in row {
            if let Some(text) = item.as_str() {
                let labels: Vec<&str> = text.split('\n').collect();
                let other_option = labels
                    .get(3)
                    .and_then(|o| o.split_once(','))
                    .is_some_and(|(_, choice)| choice.trim() != "0");
                let pos = labels[0].split_once(',').and_then(|(r, c)| Some((r.trim().parse().ok()?, c.trim().parse().ok()?)));
                if let (Some((row, col)), false, false) = (pos, other_option, decal) {
                    keys.push(Key { row, col, x, y, w, h });
                }
                x += w;
                (w, h, decal) = (1.0, 1.0, false);
            } else if item.is_object() {
                x += num(&item["x"]).unwrap_or(0.0);
                y += num(&item["y"]).unwrap_or(0.0);
                w = num(&item["w"]).unwrap_or(w);
                h = num(&item["h"]).unwrap_or(h);
                decal = item["d"].as_bool().unwrap_or(false);
            }
        }
        y += 1.0;
    }
    keys
}
