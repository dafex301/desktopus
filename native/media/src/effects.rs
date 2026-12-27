//! What the microphone page offers. The names and limits are the ones OBS uses.
use desktopus_core::studio::obs::Effects;
use std::collections::BTreeMap;

pub struct Effect { pub id: &'static str, pub name: &'static str, pub note: &'static str, pub sliders: &'static [Slider] }
/// Setting, name, min, max, step, unit and usual value.
pub type Slider = (&'static str, &'static str, f64, f64, f64, &'static str, f64);

pub const EFFECTS: [Effect; 6] = [
    Effect { id: "suppress", name: "Noise suppression", note: "RNNoise. Removes fans, hum and keyboard noise.", sliders: &[] },
    Effect { id: "gate", name: "Noise gate", note: "Silence while you do not speak.", sliders: &[
        ("open_threshold", "Opens at", -80.0, 0.0, 1.0, "dB", -45.0), ("close_threshold", "Closes at", -80.0, 0.0, 1.0, "dB", -50.0),
        ("attack_time", "Attack", 1.0, 200.0, 1.0, "ms", 10.0), ("hold_time", "Hold", 0.0, 1000.0, 10.0, "ms", 250.0), ("release_time", "Release", 10.0, 1000.0, 10.0, "ms", 200.0)] },
    Effect { id: "eq", name: "Equalizer", note: "Low is below 800 Hz, high is above 5 kHz.", sliders: &[
        ("low", "Low", -20.0, 20.0, 0.5, "dB", 0.0), ("mid", "Middle", -20.0, 20.0, 0.5, "dB", 0.0), ("high", "High", -20.0, 20.0, 0.5, "dB", 0.0)] },
    Effect { id: "compressor", name: "Compressor", note: "Brings quiet and loud words closer together.", sliders: &[
        ("ratio", "Ratio", 1.0, 32.0, 0.5, ":1", 3.0), ("threshold", "Starts at", -60.0, 0.0, 1.0, "dB", -20.0),
        ("attack_time", "Attack", 1.0, 200.0, 1.0, "ms", 6.0), ("release_time", "Release", 1.0, 1000.0, 1.0, "ms", 80.0), ("output_gain", "Louder by", -12.0, 24.0, 0.5, "dB", 3.0)] },
    Effect { id: "gain", name: "Gain", note: "Makes everything louder or quieter.", sliders: &[("db", "Gain", -30.0, 30.0, 0.5, "dB", 0.0)] },
    Effect { id: "limiter", name: "Limiter", note: "Stops sudden loud sounds from clipping.", sliders: &[
        ("threshold", "Never above", -30.0, 0.0, 0.5, "dB", -3.0), ("release_time", "Release", 1.0, 1000.0, 1.0, "ms", 60.0)] },
];

/// An effect with its usual values, changed where `values` says so.
pub fn usual(id: &str, values: &[(&str, f64)]) -> BTreeMap<String, f64> {
    let all = EFFECTS.iter().find(|e| e.id == id).into_iter().flat_map(|e| e.sliders).map(|s| (s.0, s.6));
    all.chain(values.iter().copied()).map(|(k, v)| (k.into(), v)).collect()
}

pub struct Preset { pub id: &'static str, pub name: &'static str, effects: &'static [(&'static str, &'static [(&'static str, f64)])] }
impl Preset { pub fn effects(&self) -> Effects { self.effects.iter().map(|(id, v)| (id.to_string(), usual(id, v))).collect() } }

pub const PRESETS: [Preset; 4] = [
    Preset { id: "off", name: "Off", effects: &[] },
    Preset { id: "clean", name: "Clean voice", effects: &[("suppress", &[]), ("eq", &[("low", -2.0), ("high", 1.5)]), ("compressor", &[]), ("limiter", &[])] },
    Preset { id: "podcast", name: "Podcast", effects: &[("suppress", &[]), ("gate", &[]), ("eq", &[("low", 2.0), ("mid", -1.0), ("high", 2.5)]),
        ("compressor", &[("ratio", 4.0), ("threshold", -22.0), ("output_gain", 5.0)]), ("limiter", &[("threshold", -2.0)])] },
    Preset { id: "noisy", name: "Noisy room", effects: &[("suppress", &[]), ("gate", &[("open_threshold", -38.0), ("close_threshold", -44.0)]), ("eq", &[("low", -6.0), ("mid", 1.0)]),
        ("compressor", &[("threshold", -18.0)]), ("limiter", &[("threshold", -4.0)])] },
];

/// Which preset these effects are, if any.
pub fn preset_of(now: &Effects) -> Option<&'static str> {
    PRESETS.iter().find(|p| {
        let p = p.effects();
        p.len() == now.len() && p.iter().all(|(id, a)| now.get(id).is_some_and(|b| a.iter().all(|(k, v)| b.get(k).is_some_and(|w| (v - w).abs() < 1e-6))))
    }).map(|p| p.id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::looks::COLOR;
    #[test]
    fn presets_and_sliders_stay_inside_what_obs_allows() {
        let limits = |id: &str, key: &str| match (id, key) {
            ("gate", "open_threshold" | "close_threshold") => (-96.0, 0.0),
            ("gate", _) => (0.0, 1e4),
            ("eq", _) => (-20.0, 20.0),
            ("compressor", "ratio") => (1.0, 32.0),
            ("compressor" | "limiter", "threshold") => (-60.0, 0.0),
            ("compressor", "attack_time") => (1.0, 500.0),
            ("compressor" | "limiter", "release_time") => (1.0, 1000.0),
            ("compressor", "output_gain") => (-32.0, 32.0),
            ("gain", "db") => (-30.0, 30.0),
            other => panic!("{other:?}"),
        };
        for e in &EFFECTS { for (key, _, min, max, _, _, value) in e.sliders {
            let (low, high) = limits(e.id, key);
            assert!(low <= *min && *max <= high && min <= value && value <= max, "{} {key}", e.id);
        } }
        for p in &PRESETS {
            let all = p.effects();
            assert_eq!(preset_of(&all), Some(p.id));
            for (id, values) in &all { for s in EFFECTS.iter().find(|e| e.id == id).unwrap().sliders { assert!(values[s.0] >= s.2 && values[s.0] <= s.3); } }
            if let Some(g) = all.get("gate") { assert!(g["close_threshold"] <= g["open_threshold"]); }
        }
        assert_eq!(preset_of(&[("gain".to_string(), usual("gain", &[("db", 9.0)]))].into()), None);
        for (key, _, min, max) in COLOR { assert!([("brightness", 1.0), ("contrast", 4.0), ("gamma", 3.0), ("saturation", 1.0), ("hue_shift", 180.0)].iter().any(|(k, v)| *k == key && *v >= -min) && max > 0.0); }
    }
}
