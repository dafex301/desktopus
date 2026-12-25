//! Ready-made looks. Brightness and contrast are percentages of the monitor's
//! own range. Tint is a percentage of the user's own colour balance, because
//! equal red, green and blue values do not mean white on every monitor.
use super::Feature::{self, *};
use super::{State, Stored};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub name: String,
    pub why: String,
    /// Saved by the user, so it can be removed.
    pub own: bool,
    pub percent: BTreeMap<Feature, u8>,
    pub tint: Option<[u8; 3]>,
    pub preset: Option<u16>,
}

pub fn ready_made() -> Vec<Scene> {
    let scene = |name: &str, why: &str, brightness, tint| Scene {
        name: name.into(),
        why: why.into(),
        own: false,
        percent: BTreeMap::from([(Brightness, brightness)]),
        tint: Some(tint),
        preset: None,
    };
    vec![
        scene("Day", "Bright, your own colors", 80, [100, 100, 100]),
        scene("Night", "Dim and warm", 15, [100, 86, 68]),
        scene("Movie", "Softer in a dark room", 40, [100, 100, 100]),
        scene("Gaming", "Bright, easier to see detail", 90, [100, 100, 100]),
        scene("Reading", "Calm and slightly warm", 45, [100, 95, 86]),
    ]
}

/// The current look as a scene that also fits monitors with another range.
pub fn from_state(name: &str, state: &State) -> Scene {
    let percent = state
        .settings
        .iter()
        .filter(|s| matches!(s.feature, Brightness | Contrast | Red | Green | Blue) && s.max > 0)
        .map(|s| (s.feature, ((s.value as u32 * 100 + s.max as u32 / 2) / s.max as u32).min(100) as u8))
        .collect();
    let preset = state.setting(Preset).map(|s| s.value);
    Scene { name: name.into(), why: "Your own".into(), own: true, percent, tint: None, preset }
}

/// The values to write on one monitor. Settings it does not have are left out.
pub fn resolve(scene: &Scene, state: &State, stored: &Stored) -> BTreeMap<Feature, u16> {
    let mut out = BTreeMap::new();
    let mut add = |feature, value: Option<u16>| {
        if let (Some(s), Some(v)) = (state.setting(feature), value) {
            out.insert(feature, v.clamp(s.min.min(v), s.max));
        }
    };
    let share = |of: u16, percent: u8| ((of as u32 * percent as u32 + 50) / 100) as u16;
    for (feature, percent) in &scene.percent {
        let value = state.setting(*feature).map(|s| share(s.max, *percent).max(s.min));
        add(*feature, value);
    }
    if let Some(tint) = scene.tint {
        // Changing gains can move a monitor to its user preset. The untinted
        // scenes bring the user's preset back; the others must leave it alone.
        if tint == [100; 3] {
            add(Preset, stored.balance.get(&Preset).copied());
        }
        for (feature, percent) in Feature::GAINS.into_iter().zip(tint) {
            add(feature, stored.balance.get(&feature).map(|v| share(*v, percent)));
        }
    }
    let offered = |p: &u16| state.setting(Preset).is_some_and(|s| s.options.iter().any(|o| o.value == *p));
    if let Some(p) = scene.preset.filter(offered) {
        add(Preset, Some(p));
    }
    out
}
