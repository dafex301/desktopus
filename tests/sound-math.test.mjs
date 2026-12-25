// node --test tests/sound-math.test.mjs
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { biquad, curve, gainAt, gainFor, level, verdict } from "../ui/sound-math.js";

const near = (got, want, by) => assert.ok(Math.abs(got - want) <= by, `${got} instead of ${want}`);
const preset = (bands, more) => ({ bands: bands.map(([kind, freq, gain, q]) => ({ on: true, kind, freq, gain, q })), preamp: 0, bass: 0, treble: 0, ...more });

test("filters match known values", () => {
  const cases = JSON.parse(readFileSync(new URL("./biquad.json", import.meta.url)));
  for (const { band, rate, coefficients } of cases) biquad(band, rate).forEach((v, i) => near(v, coefficients[i], 1e-9));
});

test("curves pass through the expected points", () => {
  near(curve(preset([["peak", 1000, 6, 1]]), [1000])[0], 6, 0.001);
  near(curve(preset([["low_shelf", 200, -4, 0.7]]), [200])[0], -2, 0.001);
  near(gainAt(biquad({ kind: "low_pass", freq: 1000, gain: 0, q: Math.SQRT1_2 }), 1000), -3.01, 0.01);
  near(curve(preset([], { bass: 5 }), [1])[0], 5, 0.01);
});

test("the level leaves room", () => {
  assert.equal(level(preset([])), 0);
  assert.equal(level(preset([["peak", 1000, 6, 1]])), -6);
  assert.equal(level(preset([["peak", 1000, 6, 1]], { preamp: -9 })), -9);
});

test("a preference has to beat guessing", () => {
  assert.equal(verdict(5, 10).chance, 1);
  near(verdict(9, 10).chance, 22 / 1024, 1e-12);
  assert.equal(verdict(1, 10).clear, true);
  assert.equal(verdict(8, 10).clear, false);
});

test("a dragged point ends up where the hand is", () => {
  const p = preset([["low_shelf", 90, 4, 0.7], ["peak", 120, -2, 1]]);
  p.bands[0].gain = gainFor(p, 0, 3, 12);
  near(curve(p, [90])[0], 3, 0.1);
  assert.equal(gainFor(p, 1, 40, 12), 12);
});
