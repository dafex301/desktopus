//! What an equalizer does to the sound, in numbers. ui/sound-math.js has the same
//! formulas for drawing; tests/biquad.json checks both.
use super::preset::{Band, Kind};
use std::f64::consts::TAU;

/// A normalised filter: b0, b1, b2, a1, a2.
pub type Biquad = [f64; 5];

/// Robert Bristow-Johnson's audio EQ cookbook, which Equalizer APO follows too.
pub fn biquad(b: &Band, rate: f64) -> Biquad {
    let w = TAU * b.freq.min(rate * 0.499) / rate;
    let (cos, alpha) = (w.cos(), w.sin() / (2.0 * b.q));
    let a = 10f64.powf(b.gain / 40.0);
    let s = 2.0 * a.sqrt() * alpha;
    let (up, down) = (a + 1.0, a - 1.0);
    let [b0, b1, b2, a0, a1, a2] = match b.kind {
        Kind::Peak => [1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a, 1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a],
        Kind::LowShelf => [
            a * (up - down * cos + s), 2.0 * a * (down - up * cos), a * (up - down * cos - s),
            up + down * cos + s, -2.0 * (down + up * cos), up + down * cos - s,
        ],
        Kind::HighShelf => [
            a * (up + down * cos + s), -2.0 * a * (down + up * cos), a * (up + down * cos - s),
            up - down * cos + s, 2.0 * (down - up * cos), up - down * cos - s,
        ],
        Kind::LowPass => [(1.0 - cos) / 2.0, 1.0 - cos, (1.0 - cos) / 2.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha],
        Kind::HighPass => [(1.0 + cos) / 2.0, -1.0 - cos, (1.0 + cos) / 2.0, 1.0 + alpha, -2.0 * cos, 1.0 - alpha],
    };
    [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0]
}

/// Gain in dB at one frequency.
pub fn gain(c: &Biquad, freq: f64, rate: f64) -> f64 {
    let w = TAU * freq / rate;
    let size = |x: f64, y: f64, z: f64| (x + y * w.cos() + z * (2.0 * w).cos()).hypot(y * w.sin() + z * (2.0 * w).sin());
    20.0 * (size(c[0], c[1], c[2]) / size(1.0, c[3], c[4])).max(1e-9).log10()
}

fn steps(from: f64, to: f64, count: usize) -> impl Iterator<Item = f64> {
    (0..count).map(move |i| from * (to / from).powf(i as f64 / (count - 1) as f64))
}

/// The highest point of the curve in dB, never below 0. Checked at the usual
/// sample rates, because the curve near 20 kHz depends on the rate.
pub fn peak(bands: &[Band]) -> f64 {
    let mut top: f64 = 0.0;
    for rate in [44100.0, 48000.0, 96000.0] {
        let filters: Vec<Biquad> = bands.iter().map(|b| biquad(b, rate)).collect();
        // The centre of a narrow band can fall between two steps.
        for f in steps(5.0, rate * 0.499, 600).chain(bands.iter().map(|b| b.freq)) {
            top = top.max(filters.iter().map(|c| gain(c, f, rate)).sum());
        }
    }
    top
}

/// ITU-R BS.1770: how sensitive the ear is, as two filters at 48 kHz.
const EAR: [Biquad; 2] = [
    [1.53512485958697, -2.69169618940638, 1.19839281085285, -1.69065929318241, 0.73248077421585],
    [1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621],
];

/// How much louder pink noise gets, in dB. Pink noise has the same power in
/// every octave, much like music. The method comes from Fletcher, see CREDITS.md.
pub fn loudness(bands: &[Band]) -> f64 {
    let filters: Vec<Biquad> = bands.iter().map(|b| biquad(b, 48000.0)).collect();
    let (mut with, mut without) = (0.0, 0.0);
    for f in steps(10.0, 23500.0, 600) {
        let ear: f64 = EAR.iter().map(|c| gain(c, f, 48000.0)).sum();
        let eq: f64 = filters.iter().map(|c| gain(c, f, 48000.0)).sum();
        without += 10f64.powf(ear / 10.0);
        with += 10f64.powf((ear + eq) / 10.0);
    }
    10.0 * (with / without).log10()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(serde::Deserialize)]
    struct Case {
        band: Band,
        rate: f64,
        coefficients: Biquad,
    }

    #[test]
    fn filters_match_known_values() {
        let cases: Vec<Case> = serde_json::from_str(include_str!("../../../tests/biquad.json")).unwrap();
        assert!(cases.len() >= 5);
        for c in cases {
            for (got, want) in biquad(&c.band, c.rate).iter().zip(c.coefficients) {
                assert!((got - want).abs() < 1e-9, "{:?}: {got} instead of {want}", c.band);
            }
        }
    }

    #[test]
    fn curves_pass_through_the_expected_points() {
        let at = |kind, freq, gain_db, q, f| gain(&biquad(&Band::new(kind, freq, gain_db, q), 48000.0), f, 48000.0);
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.02, "{a} instead of {b}");
        near(at(Kind::Peak, 1000.0, 6.0, 1.0, 1000.0), 6.0);
        near(at(Kind::Peak, 1000.0, 6.0, 1.0, 1.0), 0.0);
        near(at(Kind::LowShelf, 200.0, -4.0, 0.7, 1.0), -4.0);
        near(at(Kind::LowShelf, 200.0, -4.0, 0.7, 200.0), -2.0);
        near(at(Kind::HighShelf, 2000.0, 5.0, 0.7, 23900.0), 5.0);
        near(at(Kind::HighShelf, 2000.0, 5.0, 0.7, 2000.0), 2.5);
        near(at(Kind::LowPass, 1000.0, 0.0, 0.5f64.sqrt(), 1000.0), -3.01);
        near(at(Kind::HighPass, 1000.0, 0.0, 0.5f64.sqrt(), 1000.0), -3.01);
    }

    #[test]
    fn peak_and_loudness() {
        assert_eq!(peak(&[]), 0.0);
        assert_eq!(peak(&[Band::new(Kind::Peak, 1000.0, -6.0, 1.0)]), 0.0);
        assert!((peak(&[Band::new(Kind::Peak, 1234.5, 9.0, 30.0)]) - 9.0).abs() < 0.01);
        assert!(loudness(&[]).abs() < 1e-9);
        // A shelf far below the audible range lifts everything by its full gain.
        assert!((loudness(&[Band::new(Kind::HighShelf, 10.0, 6.0, 0.7)]) - 6.0).abs() < 0.1);
        assert!(loudness(&[Band::new(Kind::HighShelf, 2000.0, 6.0, 0.7)]) > loudness(&[Band::new(Kind::LowShelf, 60.0, 6.0, 0.7)]));
    }
}
