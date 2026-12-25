// Run with: node --test tests/ui.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { COLOR, LOOKS, correction, grade, makeLut, parseCube, sample, toCube, toLinear, toSrgb } from "../ui/looks.js";
import { EFFECTS, PRESETS, presetOf, usual } from "../ui/effects.js";

const near = (a, b, within = 1e-3) => a.forEach((v, i) => assert.ok(Math.abs(v - b[i]) <= within, `${a} is not ${b}`));
const COLORS = [[0, 0, 0], [1, 1, 1], [0.5, 0.5, 0.5], [0.8, 0.58, 0.45], [0.1, 0.4, 0.9], [1, 0, 0]];

test("light and stored values turn into each other", () => {
  for (const v of [0, 0.02, 0.2, 0.5, 1]) near([toSrgb(toLinear(v))], [v], 1e-9);
});

test("a look that does nothing changes nothing", () => {
  const lut = makeLut((c) => c);
  for (const c of COLORS) {
    near(grade(c, {}), c, 1e-6);
    near(grade(c, { lut }), c, 6e-3);
  }
});

test("colours are looked up between entries, red first", () => {
  const lut = makeLut(([r, g, b]) => [g, b, r], 5);
  near([...lut.colors.subarray(3, 6)], [0, 0, 0.25]);
  near(sample(lut, [0.25, 0.5, 1]), [toLinear(0.5), 1, toLinear(0.25)], 1e-6);
  const two = makeLut((c) => c, 2);
  near(sample(two, [0.5, 0.25, 0]), [0.5, 0.25, 0], 1e-6);
});

test("strength blends between the plain and the full look", () => {
  const lut = makeLut(() => [1, 1, 1], 2);
  near(grade([0, 0, 0], { lut, amount: 0 }), [0, 0, 0]);
  near(grade([0, 0, 0], { lut, amount: 0.5 }).map(toLinear), [0.5, 0.5, 0.5]);
});

test("colour settings follow the steps OBS takes", () => {
  const grey = [0.5, 0.5, 0.5];
  const light = toLinear(0.5);
  near(grade(grey, { color: { contrast: 1 } }).map(toLinear), Array(3).fill(light * 2));
  near(grade(grey, { color: { contrast: -1 } }).map(toLinear), Array(3).fill(light / 2));
  near(grade(grey, { color: { brightness: 0.1 } }).map(toLinear), Array(3).fill(light + 0.1));
  near(grade(grey, { color: { gamma: 1 } }).map(toLinear), Array(3).fill(Math.sqrt(light)));
  near(grade(grey, { color: { gamma: -1 } }).map(toLinear), Array(3).fill(light ** 2));
  near(grade(grey, { color: { saturation: 1, hue_shift: 90 } }), grey);
  near(grade([1, 0, 0], { color: { saturation: -1 } }).map(toLinear), Array(3).fill(0.299));
  // A third of a turn moves red to green.
  near(grade([1, 0, 0], { color: { hue_shift: 120 } }), [0, 1, 0]);
  assert.deepEqual(correction({}).offset, [0, 0, 0]);
});

test("every ready-made look is a complete, valid LUT that changes something", () => {
  assert.equal(new Set(LOOKS.map((l) => l.id)).size, LOOKS.length);
  for (const l of LOOKS) {
    // The id becomes part of a file name, and "own-" marks the user's files.
    assert.match(l.id, /^(?!own)[a-z]+$/);
    const lut = makeLut(l.make);
    const back = parseCube(toCube(lut));
    assert.equal(back.size, 33);
    near([...back.colors.subarray(300, 330)], [...lut.colors.subarray(300, 330)], 1e-5);
    assert.ok(lut.colors.every((v) => v >= 0 && v <= 1), l.id);
    assert.ok(COLORS.some((c) => l.make(c).some((v, i) => Math.abs(v - c[i]) > 0.02)), l.id);
    // Brighter in stays brighter out, or skies and faces get bands.
    let last = -1;
    for (let v = 0; v <= 1; v += 0.05) {
      const sum = grade([v, v, v], { lut }).reduce((a, b) => a + b);
      assert.ok(sum >= last - 1e-6, `${l.id} at ${v}`);
      last = sum;
    }
  }
});

test("broken LUT files are refused", () => {
  const good = toCube(makeLut((c) => c, 2));
  assert.equal(parseCube(`TITLE "a"\r\n# b\r\n${good.replaceAll("\n", "\r\n")}`).size, 2);
  for (const bad of ["", "LUT_3D_SIZE 2\n0 0 0", "LUT_1D_SIZE 2", "LUT_3D_SIZE 999", good + "0 0 0", good.replace("1.000000", "x"), "DOMAIN_MAX 2 2 2\n" + good]) {
    assert.throws(() => parseCube(bad), Error);
  }
});

test("presets and sliders stay inside what OBS allows", () => {
  const limits = { gate: { open_threshold: [-96, 0], close_threshold: [-96, 0], attack_time: [0, 1e4], hold_time: [0, 1e4], release_time: [0, 1e4] }, eq: { low: [-20, 20], mid: [-20, 20], high: [-20, 20] },
    compressor: { ratio: [1, 32], threshold: [-60, 0], attack_time: [1, 500], release_time: [1, 1000], output_gain: [-32, 32] }, gain: { db: [-30, 30] }, limiter: { threshold: [-60, 0], release_time: [1, 1000] }, suppress: {} };
  for (const e of EFFECTS) for (const [key, , min, max, , , value] of e.sliders) {
    assert.ok(limits[e.id][key][0] <= min && max <= limits[e.id][key][1], `${e.id} ${key}`);
    assert.ok(min <= value && value <= max, `${e.id} ${key}`);
  }
  for (const p of PRESETS) {
    assert.equal(presetOf(structuredClone(p.effects)), p.id);
    for (const [id, values] of Object.entries(p.effects)) for (const s of EFFECTS.find((e) => e.id === id).sliders) assert.ok(values[s[0]] >= s[2] && values[s[0]] <= s[3]);
    const gate = p.effects.gate;
    if (gate) assert.ok(gate.close_threshold <= gate.open_threshold);
  }
  assert.equal(presetOf({ gain: usual("gain", { db: 9 }) }), undefined);
  for (const [key, , min, max] of COLOR) assert.ok({ brightness: 1, contrast: 4, gamma: 3, saturation: 1, hue_shift: 180 }[key] >= -min && max > 0);
});
