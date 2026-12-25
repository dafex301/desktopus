use crate::macros::{Macro, Macros};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;

/// Everything the UI needs to draw one device.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DeviceState {
    pub firmware: Option<String>,
    pub battery: Option<Battery>,
    pub dpi: Option<Dpi>,
    pub polling: Option<Polling>,
    pub buttons: Vec<Button>,
    /// What a mouse button can be set to.
    #[serde(default)]
    pub actions: Vec<Named>,
    #[serde(default)]
    pub power: Option<Power>,
    pub keymap: Option<Keymap>,
    #[serde(default)]
    pub lighting: Option<Lighting>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macros: Option<Macros>,
    /// It can have macros, but they were not read yet: that takes long, and a mouse stops moving meanwhile.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub macros_unread: bool,
    #[serde(default)]
    pub controller: Option<Controller>,
    /// Settings with no place of their own above, in the order to show them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<Setting>,
    /// The values a setting can take, by the name in its `kind`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub choices: BTreeMap<String, Vec<Choice>>,
    /// Parts above that are shown but cannot be changed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub locked: Vec<Feature>,
    /// Untouched reports as hex, or a protocol's own text. This is what a backup stores.
    pub raw: BTreeMap<String, String>,
}

/// One setting a protocol describes by itself, so that a new device needs no new code in the UI.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Setting {
    /// Goes back unchanged in `Change::Setting`.
    pub id: String,
    pub group: String,
    pub name: String,
    pub value: Value,
    /// The value in words.
    pub shown: String,
    pub kind: SettingKind,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SettingKind {
    /// Only shown.
    Text,
    /// "#rrggbb".
    Color,
    Number { min: u32, max: u32, step: u32 },
    /// One of `DeviceState::choices[list]`.
    Choice { list: String },
    /// The same, or a shortcut: `{"type":"key","modifiers":1,"key":6}`, with Ctrl 1, Shift 2, Alt 4, Win 8,
    /// the right-hand ones 16 to 128, and a USB key code.
    Button { list: String },
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Choice {
    pub value: Value,
    pub name: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Dpi {
    pub stages: Vec<DpiStage>,
    /// 0-based.
    pub active: usize,
    pub min: u16,
    pub max: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct DpiStage {
    /// `None` when the stored code is outside the range we can translate.
    pub dpi: Option<u16>,
    pub enabled: bool,
    pub color: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Polling {
    pub hz: u16,
    pub options: Vec<u16>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Button {
    pub slot: usize,
    pub action: String,
    #[serde(default)]
    pub code: u8,
    /// For a keyboard shortcut: Ctrl 1, Shift 2, Alt 4, Win 8.
    #[serde(default)]
    pub modifier: u8,
    /// For a keyboard shortcut: the USB key code.
    #[serde(default)]
    pub key: u8,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Power {
    /// How long the mouse waits without movement before it sleeps.
    pub sleep_seconds: u16,
    /// How long a click must last to count, so a worn switch does not click twice.
    pub debounce_ms: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Keymap {
    pub rows: usize,
    pub cols: usize,
    /// layers[layer][row * cols + col]
    pub layers: Vec<Vec<u16>>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Lighting {
    /// Index into the effect names of the device definition.
    pub effect: u8,
    pub brightness: u8,
    pub speed: u8,
    /// Both 0 to 255.
    pub hue: u8,
    pub saturation: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Controller {
    pub profiles: Vec<Profile>,
    /// `None` while the controller uses its normal settings.
    pub active: Option<usize>,
    pub button_names: Vec<String>,
    /// What each button does without a profile.
    pub usual_buttons: Vec<u32>,
    pub outputs: Vec<Named>,
    pub options: Vec<Named>,
    /// The light mode in use, for all profiles. `None` when it has no lights.
    #[serde(default)]
    pub light: Option<u8>,
    #[serde(default)]
    pub lights: Vec<Named>,
    /// Buttons that can switch motion control on.
    #[serde(default)]
    pub gyro_buttons: Vec<Named>,
    pub stick_max: u8,
    pub trigger_max: u8,
    /// The profiles cannot be switched off. One that is off could not be read.
    #[serde(default)]
    pub always_on: bool,
    /// How a stick answers to being moved. Empty when that cannot change.
    #[serde(default)]
    pub curves: Vec<Named>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Named {
    pub code: u32,
    pub name: String,
}

/// `None` means the controller's normal behaviour for that part.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub enabled: bool,
    pub buttons: Option<Vec<u32>>,
    pub sticks: Option<Range>,
    pub triggers: Option<Range>,
    /// Left and right motor, in percent.
    pub vibration: Option<[u8; 2]>,
    pub options: Option<u32>,
    #[serde(default)]
    pub gyro: Option<Gyro>,
    /// Left and right stick, codes from `Controller::curves`. Others were made elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub curves: Option<[u8; 2]>,
}

/// Moves a stick by tilting the controller.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Gyro {
    /// The left stick instead of the right one.
    pub left: bool,
    pub button: u32,
    /// Press once to switch on and off, instead of holding the button.
    pub toggle: bool,
    pub sensitivity: u8,
    pub dead_zone: u8,
}

/// Where movement starts to count and where it reaches full, per side.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
pub struct Range {
    pub left: [u8; 2],
    pub right: [u8; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Change {
    DpiStage { index: usize, dpi: u16 },
    ActiveStage { index: usize },
    StageColor { index: usize, color: String },
    StageEnabled { index: usize, enabled: bool },
    Button { slot: usize, code: u8, modifier: u8, key: u8 },
    Power(Power),
    Polling { hz: u16 },
    Lighting(Lighting),
    /// Shows it at once, for a slider that still moves. It is gone after a restart of the keyboard
    /// unless `Lighting` follows, because each lasting change wears out its memory a little.
    LightingPreview(Lighting),
    Light { code: u8 },
    Profile { index: usize, profile: Profile },
    Key { layer: usize, row: usize, col: usize, code: u16 },
    /// Replaces one macro in the device.
    Macro { index: usize, value: Macro },
    /// One of `DeviceState::settings`.
    Setting { id: String, value: Value },
}

/// Parts of a device that a definition can mark as not yet tried on hardware.
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    Dpi,
    StageColors,
    Polling,
    MouseButtons,
    Power,
    Keys,
    Lighting,
    Lights,
    Buttons,
    Sticks,
    Triggers,
    Vibration,
    Options,
    Gyro,
    Curves,
    Macros,
    Settings,
}

impl Change {
    /// The parts this change touches. A profile only counts the parts that differ.
    pub fn features(&self, now: &DeviceState) -> Vec<Feature> {
        match self {
            Change::DpiStage { .. } | Change::ActiveStage { .. } => vec![Feature::Dpi],
            Change::StageColor { .. } | Change::StageEnabled { .. } => vec![Feature::StageColors],
            Change::Button { .. } => vec![Feature::MouseButtons],
            Change::Power(_) => vec![Feature::Power],
            Change::Polling { .. } => vec![Feature::Polling],
            Change::Lighting(_) | Change::LightingPreview(_) => vec![Feature::Lighting],
            Change::Light { .. } => vec![Feature::Lights],
            Change::Key { .. } => vec![Feature::Keys],
            Change::Macro { .. } => vec![Feature::Macros],
            Change::Setting { .. } => vec![Feature::Settings],
            Change::Profile { index, profile: new } => {
                let old = now.controller.as_ref().and_then(|c| c.profiles.get(*index)).cloned().unwrap_or_default();
                [
                    (new.buttons != old.buttons, Feature::Buttons),
                    (new.sticks != old.sticks, Feature::Sticks),
                    (new.triggers != old.triggers, Feature::Triggers),
                    (new.vibration != old.vibration, Feature::Vibration),
                    (new.options != old.options, Feature::Options),
                    (new.gyro != old.gyro, Feature::Gyro),
                    (new.curves != old.curves, Feature::Curves),
                ]
                .into_iter()
                .filter_map(|(differs, f)| differs.then_some(f))
                .collect()
            }
        }
    }
}
