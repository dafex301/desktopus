// The curve of an equalizer, for drawing. core/src/sound/curve.rs has the same
// formulas and decides the real level; tests/biquad.json checks both.

/** One band as filter numbers [b0, b1, b2, a1, a2], from the audio EQ cookbook. */
export function biquad({ kind, freq, gain, q }, rate = 48000) {
  const w = (2 * Math.PI * Math.min(freq, rate * 0.499)) / rate;
  const cos = Math.cos(w), alpha = Math.sin(w) / (2 * q);
  const a = 10 ** (gain / 40), s = 2 * Math.sqrt(a) * alpha, up = a + 1, down = a - 1;
  const [b0, b1, b2, a0, a1, a2] = {
    peak: () => [1 + alpha * a, -2 * cos, 1 - alpha * a, 1 + alpha / a, -2 * cos, 1 - alpha / a],
    low_shelf: () => [a * (up - down * cos + s), 2 * a * (down - up * cos), a * (up - down * cos - s), up + down * cos + s, -2 * (down + up * cos), up + down * cos - s],
    high_shelf: () => [a * (up + down * cos + s), -2 * a * (down + up * cos), a * (up + down * cos - s), up - down * cos + s, 2 * (down - up * cos), up - down * cos - s],
    low_pass: () => [(1 - cos) / 2, 1 - cos, (1 - cos) / 2, 1 + alpha, -2 * cos, 1 - alpha],
    high_pass: () => [(1 + cos) / 2, -1 - cos, (1 + cos) / 2, 1 + alpha, -2 * cos, 1 - alpha],
  }[kind]();
  return [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
}

/** Gain in dB of one filter at one frequency. */
export function gainAt([b0, b1, b2, a1, a2], freq, rate = 48000) {
  const w = (2 * Math.PI * freq) / rate;
  const size = (x, y, z) => Math.hypot(x + y * Math.cos(w) + z * Math.cos(2 * w), y * Math.sin(w) + z * Math.sin(2 * w));
  return 20 * Math.log10(Math.max(size(b0, b1, b2) / size(1, a1, a2), 1e-9));
}

/** Every band at work, with the quick sliders as two more shelves. */
export function filters(preset) {
  const quick = [{ on: true, kind: "low_shelf", freq: 100, gain: preset.bass, q: 0.7 }, { on: true, kind: "high_shelf", freq: 8000, gain: preset.treble, q: 0.7 }];
  return [...preset.bands, ...quick].filter((b) => b.on && (b.gain || b.kind.endsWith("pass")));
}

/** The whole preset at these frequencies, in dB, without its level. */
export function curve(preset, freqs) {
  const all = filters(preset).map((b) => biquad(b));
  return freqs.map((f) => all.reduce((sum, c) => sum + gainAt(c, f), 0));
}

/** The gain that brings the whole curve to `target` dB at this band, as far as the limit allows. */
export function gainFor(preset, i, target, limit) {
  const band = { ...preset.bands[i], on: true };
  const trial = { ...preset, bands: preset.bands.with(i, band) };
  // The curve only ever rises with the gain, so halving the range finds it.
  let [low, high] = [-limit, limit];
  for (let n = 0; n < 14; n++) {
    band.gain = (low + high) / 2;
    if (curve(trial, [band.freq])[0] < target) low = band.gain;
    else high = band.gain;
  }
  return Math.round(((low + high) / 2) * 10) / 10;
}

export const spread = (from, to, count) => Array.from({ length: count }, (_, i) => from * (to / from) ** (i / (count - 1)));

/** The level that leaves room for the highest boost. */
export function level(preset) {
  const top = Math.max(0, ...curve(preset, [...spread(5, 23900, 600), ...preset.bands.map((b) => b.freq)]));
  return Math.min(preset.preamp, Math.floor((-top + 0.005) * 10) / 10) || 0;
}

/** How a preference test came out. `chance` is how often guessing gives a result at least this clear. */
export function verdict(first, rounds) {
  const best = Math.max(first, rounds - first);
  let ways = 0;
  for (let k = best, c; k <= rounds; k++) {
    c = 1;
    for (let i = 0; i < k; i++) c = (c * (rounds - i)) / (i + 1);
    ways += c;
  }
  const chance = Math.min(1, (2 * ways) / 2 ** rounds);
  return { best, chance, clear: chance < 0.05 };
}
