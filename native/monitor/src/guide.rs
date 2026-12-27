//! What the guide knows without a monitor or a window: its steps, its numbers, what changed and how to go back.
use desktopus_core::monitor::{Choice, Feature::{self, *}, Setting, State, Values};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Step { Room, Brightness, Contrast, White, Gamma, Sharpness, Colors, Match, Finish }

/// All the guide may change. Never the input, and nothing that could turn the picture off.
pub const TOUCHED: [Feature; 7] = [Preset, Brightness, Contrast, Red, Green, Blue, Sharpness];
/// Room light, and the brightness in percent that is a good start in it.
pub const ROOMS: [(&str, &str, u32); 3] = [("dark", "Dark room", 20), ("normal", "Normal room", 45), ("bright", "Bright room", 75)];
/// Greys of 255 for the smallest differences.
pub fn patches(dark: bool) -> Vec<u8> { if dark { (1..=10).collect() } else { (245..=254).collect() } }
/// Pairs of lines, and the gammas shown on them.
pub const LINES: [(u8, u8); 3] = [(0, 128), (0, 255), (128, 255)];
pub const GAMMAS: [f64; 5] = [1.8, 2.0, 2.2, 2.4, 2.6];
/// The grey that looks as bright as lines of `a` and `b` in turn.
pub fn grey(a: u8, b: u8, gamma: f64) -> u8 {
    let light = |v: u8| (v as f64 / 255.0).powf(gamma);
    (((light(a) + light(b)) / 2.0).powf(1.0 / gamma) * 255.0).round() as u8
}

/// `screens`: how many monitors show a picture.
pub fn steps(state: &State, screens: usize) -> Vec<Step> {
    use Step::*;
    let has = |f| state.setting(f).is_some();
    [(Room, true), (Brightness, has(Feature::Brightness)), (Contrast, has(Feature::Contrast)), (White, whites(state).len() > 1 || Feature::GAINS.into_iter().any(has)), (Gamma, true),
        (Sharpness, has(Feature::Sharpness)), (Colors, true), (Match, screens > 1), (Finish, true)].into_iter().filter(|s| s.1).map(|s| s.0).collect()
}
/// The presets that can lead to a neutral white, or to the user's own gains, and the one that is on.
pub fn whites(state: &State) -> Vec<Choice> {
    state.setting(Preset).map_or(vec![], |s| s.options.iter().filter(|o| matches!(o.value, 1 | 5 | 11..=13) || o.value == s.value).cloned().collect())
}
pub fn at_percent(s: &Setting, percent: u32) -> u16 { (((s.max as u32 * percent + 50) / 100) as u16).clamp(s.min, s.max) }
pub fn percent(s: &Setting) -> u32 { if s.max == 0 { 0 } else { (s.value as f64 / s.max as f64 * 100.0).round() as u32 } }

pub fn values(state: &State) -> Values { state.settings.iter().filter(|s| TOUCHED.contains(&s.feature)).map(|s| (s.feature, s.value)).collect() }
/// Brightness and gains of another monitor, as the same share of this one's range.
pub fn copied(from: &State, to: &State) -> Values {
    [Brightness, Red, Green, Blue].into_iter().filter_map(|f| Some((f, at_percent(to.setting(f)?, percent(from.setting(f)?))))).collect()
}

/// What to go back to. Kept in the window's memory until the user says that the new picture stays.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Before {
    /// First the values from before the guide, then the gains each other preset had when the guide first saw it.
    pub values: Vec<Values>,
    /// The guide turned HDR off.
    pub hdr: bool,
}
impl Before {
    pub fn protect(&mut self, state: &State) { if self.values.is_empty() { self.values.push(values(state)); } }
    /// The user picked a preset, and `state` is what it brought.
    pub fn seen(&mut self, state: &State) {
        let gains: Values = values(state).into_iter().filter(|(f, _)| *f == Preset || Feature::GAINS.contains(f)).collect();
        if gains.len() > 1 && gains.contains_key(&Preset) && !self.values.is_empty() && self.values.iter().all(|v| v.get(&Preset) != gains.get(&Preset)) { self.values.push(gains); }
    }
    /// What to write, in this order: the other presets first, so that the monitor ends on the one from before.
    pub fn way_back(&self) -> Vec<Values> { self.values.iter().rev().cloned().collect() }
    /// Old and new value of all that is different now.
    pub fn changes(&self, state: &State) -> Vec<(Feature, u16, u16)> {
        let Some(first) = self.values.first() else { return vec![] };
        first.iter().filter_map(|(f, old)| { let now = state.setting(*f)?.value; (now != *old).then_some((*f, *old, now)) }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(list: &[(Feature, u16, u16)]) -> State {
        let options = |f: Feature, v: u16| if f == Preset { [1, 2, 4, 5, 11, v].into_iter().collect::<std::collections::BTreeSet<_>>().into_iter().map(|value| Choice { value, name: f.value_name(value) }).collect() } else { vec![] };
        State { settings: list.iter().map(|&(feature, value, max)| Setting { feature, value, min: feature.lowest(max), max, options: options(feature, value) }).collect(), saved_at: None }
    }
    #[test]
    fn a_step_exists_only_when_the_monitor_offers_its_control() {
        use Step::*;
        let all = state(&[(Preset, 5, 11), (Feature::Brightness, 50, 100), (Feature::Contrast, 50, 100), (Red, 50, 100), (Green, 50, 100), (Blue, 50, 100), (Feature::Sharpness, 50, 100)]);
        assert_eq!(steps(&all, 2), [Room, Brightness, Contrast, White, Gamma, Sharpness, Colors, Match, Finish]);
        assert_eq!(steps(&state(&[(Feature::Brightness, 50, 100), (Feature::Contrast, 50, 100)]), 1), [Room, Brightness, Contrast, Gamma, Colors, Finish]);
        assert_eq!(steps(&state(&[(Feature::Brightness, 50, 100)]), 1), [Room, Brightness, Gamma, Colors, Finish]);
        assert!(!TOUCHED.contains(&Input) && !TOUCHED.contains(&Volume));
    }
    #[test]
    fn the_patches_and_greys_are_exact() {
        assert_eq!((patches(true)[2], patches(true).len(), patches(false)[0], patches(false)[9]), (3, 10, 245, 254));
        assert_eq!(LINES.map(|(a, b)| grey(a, b, 2.2)), [93, 186, 204]);
        assert_eq!(grey(0, 255, 1.0), 128);
        for (a, b) in LINES { assert!(GAMMAS.windows(2).all(|g| grey(a, b, g[0]) < grey(a, b, g[1]))); }
    }
    #[test]
    fn the_start_fits_the_room_and_the_range() {
        let s = state(&[(Brightness, 200, 200), (Contrast, 50, 100)]);
        assert_eq!(ROOMS.map(|r| at_percent(s.setting(Brightness).unwrap(), r.2)), [40, 90, 150]);
        assert_eq!(at_percent(s.setting(Contrast).unwrap(), 0), 20, "never a black screen");
    }
    #[test]
    fn only_a_neutral_white_or_the_users_own_is_offered() {
        let names = |v| whites(&state(&[(Preset, v, 11)])).iter().map(|o| o.value).collect::<Vec<_>>();
        assert_eq!((names(5), names(4)), (vec![1, 5, 11], vec![1, 4, 5, 11]));
    }
    #[test]
    fn a_copy_is_the_same_share_of_another_range() {
        let (a, b) = (state(&[(Brightness, 50, 200), (Red, 40, 100), (Contrast, 70, 100)]), state(&[(Brightness, 90, 100), (Contrast, 50, 100)]));
        assert_eq!(copied(&a, &b), Values::from([(Brightness, 25)]));
    }
    #[test]
    fn the_way_back_ends_on_the_first_preset() {
        let first = [(Preset, 5, 11), (Brightness, 80, 100), (Red, 50, 100)];
        let mut b = Before::default();
        assert!(b.changes(&state(&first)).is_empty());
        b.protect(&state(&first));
        b.seen(&state(&first));
        b.seen(&state(&[(Preset, 11, 11), (Brightness, 40, 100), (Red, 61, 100)]));
        let last = state(&[(Preset, 11, 11), (Brightness, 40, 100), (Red, 70, 100)]);
        b.protect(&last);
        b.seen(&last);
        assert_eq!(b.way_back(), [Values::from([(Preset, 11), (Red, 61)]), Values::from([(Preset, 5), (Brightness, 80), (Red, 50)])]);
        assert_eq!(b.changes(&last), [(Preset, 5, 11), (Brightness, 80, 40), (Red, 50, 70)]);
        assert_eq!(serde_json::from_value::<Before>(serde_json::to_value(&b).unwrap()).unwrap(), b);
    }
}
