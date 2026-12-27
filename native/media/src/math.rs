//! The curve of an equalizer, for drawing. The formulas and the real level are in `desktopus_core::sound::curve`.
use desktopus_core::sound::curve::{biquad, gain};
use desktopus_core::sound::preset::{Band, Kind, Preset};

const RATE: f64 = 48000.0;
pub const LOW: f64 = 20.0;
pub const HIGH: f64 = 20000.0;

pub fn is_pass(b: &Band) -> bool { matches!(b.kind, Kind::LowPass | Kind::HighPass) }
pub fn tenth(v: f64) -> f64 { (v * 10.0).round() / 10.0 }
pub fn signed(v: f64) -> String { let v = tenth(v) + 0.0; format!("{}{}", if v > 0.0 { "+" } else { "" }, kit::item::plain(v)) }

pub fn spread(from: f64, to: f64, count: usize) -> Vec<f64> { (0..count).map(|i| from * (to / from).powf(i as f64 / (count - 1) as f64)).collect() }

/// The whole preset at these frequencies, in dB, without its level.
pub fn curve(p: &Preset, freqs: &[f64]) -> Vec<f64> {
    let all: Vec<_> = p.filters().iter().map(|b| biquad(b, RATE)).collect();
    freqs.iter().map(|f| all.iter().map(|c| gain(c, *f, RATE)).sum()).collect()
}

/// The gain that brings the whole curve to `target` dB at this band, as far as the limit allows.
pub fn gain_for(p: &Preset, i: usize, target: f64, limit: f64) -> f64 {
    let mut trial = p.clone();
    trial.bands[i].on = true;
    // The curve only ever rises with the gain, so halving the range finds it.
    let (mut low, mut high) = (-limit, limit);
    for _ in 0..14 {
        let middle = (low + high) / 2.0;
        trial.bands[i].gain = middle;
        if curve(&trial, &[trial.bands[i].freq])[0] < target { low = middle; } else { high = middle; }
    }
    tenth((low + high) / 2.0)
}

/// How a preference test came out: rounds won by the better side, how often guessing gives a result at least this
/// clear, and whether that is rare enough.
pub fn verdict(first: usize, rounds: usize) -> (usize, f64, bool) {
    let best = first.max(rounds - first);
    let ways: f64 = (best..=rounds).map(|k| (0..k).fold(1.0, |c, i| c * (rounds - i) as f64 / (i + 1) as f64)).sum();
    let chance = (2.0 * ways / 2f64.powi(rounds as i32)).min(1.0);
    (best, chance, chance < 0.05)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn near(got: f64, want: f64, by: f64) { assert!((got - want).abs() <= by, "{got} instead of {want}"); }
    fn preset(bands: &[(Kind, f64, f64, f64)]) -> Preset { Preset { bands: bands.iter().map(|b| Band::new(b.0, b.1, b.2, b.3)).collect(), ..Default::default() } }

    // The filters themselves are checked with tests/biquad.json in core.
    #[test]
    fn curves_pass_through_the_expected_points() {
        near(curve(&preset(&[(Kind::Peak, 1000.0, 6.0, 1.0)]), &[1000.0])[0], 6.0, 0.001);
        near(curve(&preset(&[(Kind::LowShelf, 200.0, -4.0, 0.7)]), &[200.0])[0], -2.0, 0.001);
        near(curve(&preset(&[(Kind::LowPass, 1000.0, 0.0, 0.5f64.sqrt())]), &[1000.0])[0], -3.01, 0.01);
        near(curve(&Preset { bass: 5.0, ..Default::default() }, &[1.0])[0], 5.0, 0.01);
    }
    #[test]
    fn the_level_leaves_room() {
        let p = preset(&[(Kind::Peak, 1000.0, 6.0, 1.0)]);
        assert_eq!((Preset::default().level(), p.level(), Preset { preamp: -9.0, ..p.clone() }.level()), (0.0, -6.0, -9.0));
    }
    #[test]
    fn a_preference_has_to_beat_guessing() {
        assert_eq!(verdict(5, 10).1, 1.0);
        near(verdict(9, 10).1, 22.0 / 1024.0, 1e-12);
        assert!(verdict(1, 10).2 && !verdict(8, 10).2);
    }
    #[test]
    fn a_dragged_point_ends_up_where_the_hand_is() {
        let mut p = preset(&[(Kind::LowShelf, 90.0, 4.0, 0.7), (Kind::Peak, 120.0, -2.0, 1.0)]);
        p.bands[0].gain = gain_for(&p, 0, 3.0, 12.0);
        near(curve(&p, &[90.0])[0], 3.0, 0.1);
        assert_eq!(gain_for(&p, 1, 40.0, 12.0), 12.0);
    }
    #[test]
    fn numbers_have_a_sign() { assert_eq!([1.25, -0.01, 0.0, -3.0].map(signed), ["+1.3", "0", "0", "-3"]); }
}
