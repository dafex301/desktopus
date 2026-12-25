//! Presets: the ready-made ones, and reading and writing them as text.
use super::curve;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Peak,
    LowShelf,
    HighShelf,
    LowPass,
    HighPass,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Band {
    pub on: bool,
    pub kind: Kind,
    pub freq: f64,
    pub gain: f64,
    pub q: f64,
}

impl Band {
    pub fn new(kind: Kind, freq: f64, gain: f64, q: f64) -> Self {
        Band { on: true, kind, freq, gain, q }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preset {
    pub name: String,
    pub note: String,
    pub bands: Vec<Band>,
    /// The user's own level in dB. Desktopus goes lower by itself when a boost needs room.
    pub preamp: f64,
    /// The quick sliders, in dB.
    pub bass: f64,
    pub treble: f64,
}

pub const MOST_BANDS: usize = 32;

impl Preset {
    /// Every filter that is at work, with the quick sliders as two more shelves.
    pub fn filters(&self) -> Vec<Band> {
        let quick = [Band::new(Kind::LowShelf, 100.0, self.bass, 0.7), Band::new(Kind::HighShelf, 8000.0, self.treble, 0.7)];
        let works = |b: &Band| b.on && (b.gain != 0.0 || matches!(b.kind, Kind::LowPass | Kind::HighPass));
        self.bands.iter().copied().chain(quick).filter(works).collect()
    }

    /// The level that leaves room for the highest boost, so nothing clips.
    pub fn level(&self) -> f64 {
        // Rounded down to 0.1 dB, so rounding cannot take the room away.
        let room = ((-curve::peak(&self.filters()) + 0.005) * 10.0).floor() / 10.0;
        self.preamp.min(room)
    }

    pub fn check(&self) -> Result<()> {
        let within = |v: f64, low: f64, high: f64| v >= low && v <= high;
        if self.bands.len() > MOST_BANDS {
            return Err(format!("A preset holds at most {MOST_BANDS} bands"));
        }
        if !self.bands.iter().all(|b| within(b.freq, 10.0, 20000.0) && within(b.gain, -30.0, 30.0) && within(b.q, 0.1, 30.0)) {
            return Err("A band is out of range: 10 to 20000 Hz, -30 to 30 dB, Q 0.1 to 30".into());
        }
        if !within(self.preamp, -60.0, 0.0) || !within(self.bass, -12.0, 12.0) || !within(self.treble, -12.0, 12.0) {
            return Err("The level or a quick slider is out of range".into());
        }
        Ok(())
    }

    /// The lines Equalizer APO and AutoEq use. `level` is the Preamp value.
    pub fn text(&self, level: f64) -> String {
        let round = |v: f64| (v * 100.0).round() / 100.0;
        let mut out = format!("Preamp: {} dB\r\n", round(level));
        for (i, b) in self.filters().iter().enumerate() {
            let (freq, gain, q) = (round(b.freq), round(b.gain), round(b.q));
            let rest = match b.kind {
                Kind::Peak => format!("PK Fc {freq} Hz Gain {gain} dB Q {q}"),
                Kind::LowShelf => format!("LSC Fc {freq} Hz Gain {gain} dB Q {q}"),
                Kind::HighShelf => format!("HSC Fc {freq} Hz Gain {gain} dB Q {q}"),
                Kind::LowPass => format!("LPQ Fc {freq} Hz Q {q}"),
                Kind::HighPass => format!("HPQ Fc {freq} Hz Q {q}"),
            };
            out += &format!("Filter {}: ON {rest}\r\n", i + 1);
        }
        out
    }
}

pub fn built_in() -> Vec<Preset> {
    use Kind::*;
    let make = |name: &str, note: &str, bands: &[(Kind, f64, f64, f64)]| Preset {
        name: name.into(),
        note: note.into(),
        bands: bands.iter().map(|&(kind, freq, gain, q)| Band::new(kind, freq, gain, q)).collect(),
        ..Default::default()
    };
    vec![
        make("Flat", "No change. The starting point for your own sound.", &[]),
        make("Warm", "Fuller low end and softer highs, for long listening.", &[(LowShelf, 180.0, 2.0, 0.6), (Peak, 420.0, 1.0, 0.8), (HighShelf, 6000.0, -2.0, 0.6)]),
        make("Clear voice", "Brings speech forward, for calls, podcasts and lessons.", &[(HighPass, 80.0, 0.0, 0.7), (Peak, 250.0, -2.5, 1.0), (Peak, 2800.0, 3.0, 1.0)]),
        make("Bass lift", "More weight at the bottom without a boomy middle.", &[(LowShelf, 90.0, 5.0, 0.7), (Peak, 230.0, -1.5, 1.0)]),
        make("Movie", "Bigger effects, and dialogue that stays clear.", &[(LowShelf, 70.0, 3.5, 0.7), (Peak, 350.0, -1.5, 0.9), (Peak, 2400.0, 2.0, 0.9), (HighShelf, 9000.0, 1.0, 0.7)]),
        make("Late night", "Less bass through the walls, voices still easy to follow.", &[(LowShelf, 110.0, -6.0, 0.7), (Peak, 2500.0, 2.5, 0.8), (HighShelf, 9000.0, -2.0, 0.7)]),
        make("Footsteps", "Lifts small details in games and holds back rumble.", &[(LowShelf, 100.0, -4.0, 0.7), (Peak, 260.0, -2.0, 1.0), (Peak, 3000.0, 4.0, 0.9), (Peak, 6000.0, 2.0, 1.4)]),
        make("Small speakers", "For laptops and small desk speakers. Cuts bass they cannot play.", &[(HighPass, 70.0, 0.0, 0.7), (Peak, 150.0, 3.0, 1.0), (Peak, 500.0, -1.0, 1.0), (HighShelf, 9000.0, 2.0, 0.7)]),
    ]
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Import {
    pub preset: Preset,
    /// What the file holds that Desktopus cannot copy exactly, in plain words.
    pub skipped: Vec<String>,
}

/// Reads a Peace preset, an AutoEq file or other Equalizer APO text.
pub fn import(name: &str, text: &str) -> Result<Import> {
    let text = text.trim_start_matches('\u{feff}');
    let mut got = if text.lines().any(|l| l.trim() == "[Frequencies]") { peace(text) } else { apo(text)? };
    let level = got.preset.preamp;
    // A positive level would clip.
    got.preset.preamp = level.min(0.0);
    if level > 0.0 {
        got.skipped.push(format!("A level of +{level} dB, because it could distort"));
    }
    got.preset.bands.retain(|b| {
        let one = Preset { bands: vec![*b], ..Default::default() };
        let fits = one.check().is_ok();
        if !fits {
            got.skipped.push(format!("A band at {} Hz with {} dB and Q {}, which is out of range", b.freq, b.gain, b.q));
        }
        fits
    });
    got.preset.name = name.trim().chars().take(60).collect();
    got.preset.check()?;
    Ok(got)
}

fn number(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok().filter(|v: &f64| v.is_finite())
}

fn apo(text: &str) -> Result<Import> {
    let mut preset = Preset::default();
    let mut skipped = vec![];
    let (mut known, mut every_channel) = (false, true);
    for line in text.lines().map(str::trim).filter(|l| !l.starts_with('#')) {
        let Some((key, value)) = line.split_once(':') else { continue };
        let (key, value) = (key.trim().to_lowercase(), value.trim());
        match key.split_whitespace().next().unwrap_or("") {
            "channel" => every_channel = value.eq_ignore_ascii_case("all"),
            "device" if value.eq_ignore_ascii_case("all") => {}
            "preamp" | "filter" if !every_channel => skipped.push(format!("{line} (for one channel only)")),
            "preamp" => match number(value.to_lowercase().trim_end_matches("db")) {
                Some(v) => (preset.preamp, known) = (preset.preamp + v, true),
                None => skipped.push(line.into()),
            },
            "filter" => {
                known = true;
                match filter(value) {
                    Some(Some(b)) => preset.bands.push(b),
                    Some(None) => {}
                    None => skipped.push(line.into()),
                }
            }
            "graphiceq" | "convolution" | "include" | "copy" | "delay" | "device" | "stage" | "if" | "eval" => {
                skipped.push(line.chars().take(60).collect())
            }
            _ => {}
        }
    }
    if !known {
        return Err("Desktopus found no equalizer settings in this file. It reads Equalizer APO text, AutoEq's ParametricEQ files and Peace presets.".into());
    }
    Ok(Import { preset, skipped })
}

/// The part after "Filter 1:". None: cannot be copied exactly. Some(None): an empty slot.
fn filter(text: &str) -> Option<Option<Band>> {
    let words: Vec<String> = text.split_whitespace().map(str::to_uppercase).collect();
    let on = match words.first()?.as_str() {
        "ON" => true,
        "OFF" => false,
        _ => return None,
    };
    let kind = words.get(1)?.as_str();
    if kind == "NONE" {
        return Some(None);
    }
    let after = |name: &str| words.iter().position(|w| w == name).and_then(|i| number(words.get(i + 1)?));
    let (freq, gain, q) = (after("FC")?, after("GAIN"), after("Q"));
    let band = |kind, gain, q| Some(Some(Band { on, kind, freq, gain, q }));
    match kind {
        "PK" | "PEQ" | "MODAL" => band(Kind::Peak, gain?, q?),
        // Plain LS and HS place their frequency at the corner, not the centre.
        "LSC" => band(Kind::LowShelf, gain?, q?),
        "HSC" => band(Kind::HighShelf, gain?, q?),
        "LP" | "LPQ" => band(Kind::LowPass, 0.0, q.unwrap_or(0.71)),
        "HP" | "HPQ" => band(Kind::HighPass, 0.0, q.unwrap_or(0.71)),
        _ => None,
    }
}

/// Peace's own files list frequency, quality, gain and filter type by slot.
/// Types: none = peak, 14 = low shelf, 15 = high shelf. The two shelf numbers
/// were compared with the peace.txt that Peace writes for them.
fn peace(text: &str) -> Import {
    let mut values: BTreeMap<String, BTreeMap<String, &str>> = BTreeMap::new();
    let mut section = String::new();
    for line in text.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name.into();
        } else if let Some((key, value)) = line.split_once('=') {
            values.entry(section.clone()).or_default().insert(key.into(), value);
        }
    }
    let get = |section: &str, key: &str| values.get(section)?.get(key).copied();
    let mut skipped = vec![];
    let mut preset = Preset { preamp: get("General", "PreAmp").and_then(number).unwrap_or(0.0), ..Default::default() };
    for slot in 1..=MOST_BANDS {
        let value = |section: &str, key: &str| get(section, &format!("{key}{slot}")).and_then(number);
        let Some(freq) = value("Frequencies", "Frequency") else { continue };
        let gain = value("Gains", "Gain").unwrap_or(0.0);
        let kind = match value("Filters", "Filter").unwrap_or(0.0) as i64 {
            0 => Kind::Peak,
            14 => Kind::LowShelf,
            15 => Kind::HighShelf,
            other => {
                skipped.push(format!("Slot {slot} at {freq} Hz, filter type {other}"));
                continue;
            }
        };
        // Peace keeps unused slots at 0 dB.
        if gain == 0.0 {
            continue;
        }
        let Some(q) = value("Qualities", "Quality") else {
            skipped.push(format!("Slot {slot} at {freq} Hz has no quality value"));
            continue;
        };
        preset.bands.push(Band { on: value("Disabled", "Disabled") != Some(1.0), kind, freq, gain, q });
    }
    let one_speaker = |i: usize| {
        let gains = values.get(&format!("Gains{i}")).is_some_and(|g| g.values().any(|v| number(v).unwrap_or(0.0) != 0.0));
        gains || get("General", &format!("PreAmp{i}")).and_then(number).unwrap_or(0.0) != 0.0
    };
    if (1..=8).any(one_speaker) {
        skipped.push("Settings for single speakers. Desktopus uses the ones for all speakers".into());
    }
    Import { preset, skipped }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ready_made_presets_never_clip() {
        for p in built_in() {
            p.check().unwrap();
            assert!(p.level() + curve::peak(&p.filters()) <= 0.006, "{}", p.name);
            assert!(!p.note.is_empty());
        }
    }

    #[test]
    fn the_level_leaves_room_and_keeps_a_lower_one() {
        let mut p = Preset { bands: vec![Band::new(Kind::Peak, 1000.0, 6.0, 1.0)], ..Default::default() };
        assert_eq!(p.level(), -6.0);
        p.preamp = -9.0;
        assert_eq!(p.level(), -9.0);
        p.preamp = 0.0;
        p.bass = 9.0;
        assert!(p.level() < -8.9);
        assert_eq!(Preset::default().level(), 0.0);
    }

    #[test]
    fn reads_autoeq_text_and_writes_it_back() {
        let text = "Preamp: -6.4 dB\nFilter 1: ON LSC Fc 105 Hz Gain 6.0 dB Q 0.70\nFilter 2: ON PK Fc 2150,5 Hz Gain -3.1 dB Q 1.41\n\
                    Filter 3: OFF HSC Fc 10000 Hz Gain 2 dB Q 0.7\nFilter 4: ON None\nFilter 5: ON HP Fc 30 Hz\n";
        let got = import("Example", text).unwrap();
        assert!(got.skipped.is_empty(), "{:?}", got.skipped);
        let p = got.preset;
        assert_eq!((p.preamp, p.bands.len()), (-6.4, 4));
        assert_eq!(p.bands[1], Band::new(Kind::Peak, 2150.5, -3.1, 1.41));
        assert!(!p.bands[2].on);
        assert_eq!(p.bands[3], Band::new(Kind::HighPass, 30.0, 0.0, 0.71));
        let again = import("Example", &p.text(p.preamp)).unwrap().preset;
        assert_eq!((again.preamp, again.bands), (p.preamp, p.filters()));
    }

    #[test]
    fn names_what_it_cannot_copy() {
        let text = "Preamp: 2 dB\nGraphicEQ: 20 1; 30 2\nFilter 1: ON NO Fc 50 Hz\nFilter 2: ON PK Fc 50000 Hz Gain 2 dB Q 1\n\
                    Filter 3: ON LS 6dB Fc 100 Hz Gain 2 dB\nChannel: L\nFilter 4: ON PK Fc 100 Hz Gain 2 dB Q 1\nChannel: all\nFilter 5: ON PK Fc 200 Hz Gain 2 dB Q 1";
        let got = import("x", text).unwrap();
        assert_eq!(got.skipped.len(), 6, "{:?}", got.skipped);
        assert_eq!((got.preset.bands.len(), got.preset.preamp), (1, 0.0));
        assert!(import("x", "hello: world").is_err());
    }

    // Made up, in the layout Peace writes: CRLF, unused slots without a gain.
    const PEACE: &str = "[General]\r\nDescription=Made up for a test\r\nPreAmp=-4.5\r\n[Speakers]\r\nSpeakerId0=0\r\nSpeakerTargets0=all\r\n\
        [Frequencies]\r\nFrequency1=20\r\nFrequency2=75\r\nFrequency3=900\r\nFrequency4=5000\r\nFrequency5=12000\r\nFrequency6=15000\r\n\
        [Qualities]\r\nQuality1=1.41\r\nQuality2=0.8\r\nQuality3=2\r\nQuality4=1.41\r\nQuality5=0.9\r\nQuality6=1\r\n\
        [Gains]\r\nGain2=3\r\nGain3=-1.5\r\nGain4=2\r\nGain5=1\r\nGain6=1\r\n[Filters]\r\nFilter2=14\r\nFilter5=15\r\nFilter6=99\r\n\
        [Disabled]\r\nDisabled4=1\r\n[Configuration]\r\nHotKey=\r\n";

    #[test]
    fn reads_peace_presets() {
        let got = import("Mine", PEACE).unwrap();
        assert_eq!(got.preset.name, "Mine");
        assert_eq!(got.preset.preamp, -4.5);
        let off = Band { on: false, ..Band::new(Kind::Peak, 5000.0, 2.0, 1.41) };
        let want = [Band::new(Kind::LowShelf, 75.0, 3.0, 0.8), Band::new(Kind::Peak, 900.0, -1.5, 2.0), off, Band::new(Kind::HighShelf, 12000.0, 1.0, 0.9)];
        assert_eq!(got.preset.bands, want);
        assert_eq!(got.skipped, ["Slot 6 at 15000 Hz, filter type 99"]);
        let single = PEACE.replace("[Configuration]", "[Gains1]\r\nGain2=3\r\n[Configuration]");
        assert_eq!(import("Mine", &single).unwrap().skipped.len(), 2);
    }
}
