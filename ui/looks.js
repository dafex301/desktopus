// Color maths for the camera page: ready-made looks, .cube files, and the same
// steps OBS takes, so the preview comes close to what OBS shows. No page access
// here, so node can test it.

const clamp = (v) => Math.min(1, Math.max(0, v));
const mix = (a, b, t) => a + (b - a) * t;
const luma = ([r, g, b]) => 0.2126 * r + 0.7152 * g + 0.0722 * b;
export const toLinear = (v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
export const toSrgb = (v) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);

// ---- building blocks for looks: a color in, a color out, each part 0 to 1 ----

/** More contrast around the middle. 0 changes nothing, 1 is a full S-curve. */
const punch = (c, t) => c.map((v) => mix(v, v * v * (3 - 2 * v), t));
/** Below 1 is paler, above 1 is stronger. */
const color = (c, t) => { const y = luma(c); return c.map((v) => mix(y, v, t)); };
/** Raises black and lowers white. */
const fade = (c, black, white) => c.map((v) => mix(black, white, v));
const lift = (c, power) => c.map((v) => clamp(v) ** power);
/** Adds one tint to the shadows and another to the highlights. */
const split = (c, dark, light) => { const y = clamp(luma(c)); return c.map((v, i) => v + dark[i] * (1 - y) ** 2 + light[i] * y * y); };
const warm = ([r, g, b], t) => [r * (1 + 0.1 * t), g * (1 + 0.015 * t), b * (1 - 0.14 * t)];

export const LOOKS = [
  { id: "portrait", name: "Portrait", note: "Soft light, healthy skin", make: (c) => warm(color(punch(lift(c, 0.9), 0.15), 1.05), 0.35) },
  { id: "warm", name: "Warm evening", note: "Like a lamp in the room", make: (c) => split(warm(c, 0.8), [0.02, 0, -0.01], [0.03, 0.01, -0.03]) },
  { id: "cool", name: "Cool daylight", note: "Clean and a little blue", make: (c) => punch(warm(c, -0.55), 0.2) },
  { id: "cinema", name: "Cinema", note: "Teal shadows, orange light", make: (c) => split(punch(color(c, 0.95), 0.4), [-0.035, 0.012, 0.045], [0.045, 0.01, -0.05]) },
  { id: "film", name: "Faded film", note: "Soft blacks, muted color", make: (c) => split(fade(color(punch(c, 0.25), 0.78), 0.075, 0.95), [0, 0.01, 0.02], [0.02, 0.012, -0.02]) },
  { id: "vivid", name: "Vivid", note: "Strong color and contrast", make: (c) => punch(color(c, 1.35), 0.35) },
  { id: "bright", name: "Dark room", note: "Opens up the shadows", make: (c) => color(lift(c, 0.72), 1.08) },
  { id: "mono", name: "Black and white", note: "Classic grey", make: (c) => { const y = 0.35 * c[0] + 0.5 * c[1] + 0.15 * c[2]; return punch([y, y, y], 0.3); } },
  { id: "noir", name: "Noir", note: "Hard black and white", make: (c) => { const y = 0.5 * c[0] + 0.4 * c[1] + 0.1 * c[2]; return punch(punch([y, y, y], 1), 0.5).map((v) => v * 0.97); } },
];

// ---- LUTs: { size, colors: Float32Array of r g b, red changing fastest } ----

export function makeLut(make, size = 33) {
  const colors = new Float32Array(size ** 3 * 3);
  let at = 0;
  for (let b = 0; b < size; b++) for (let g = 0; g < size; g++) for (let r = 0; r < size; r++) {
    for (const v of make([r, g, b].map((v) => v / (size - 1)))) colors[at++] = clamp(v);
  }
  return { size, colors };
}

export function toCube({ size, colors }) {
  const lines = [`LUT_3D_SIZE ${size}`];
  for (let i = 0; i < colors.length; i += 3) lines.push([...colors.subarray(i, i + 3)].map((v) => v.toFixed(6)).join(" "));
  return lines.join("\n") + "\n";
}

export function parseCube(text) {
  let size = 0;
  const colors = [];
  const three = (words) => {
    const v = words.map(Number);
    if (v.length !== 3 || !v.every(Number.isFinite)) throw new Error("The LUT file cannot be read");
    return v;
  };
  for (const raw of text.split(/\r?\n/)) {
    const line = raw.trim();
    if (!line || line.startsWith("#") || line.startsWith("TITLE")) continue;
    const [first, ...rest] = line.split(/\s+/);
    if (first === "LUT_1D_SIZE") throw new Error("This is a 1D LUT. Desktopus needs a 3D one");
    else if (first === "LUT_3D_SIZE") {
      size = Number(rest[0]);
      if (!Number.isInteger(size) || size < 2 || size > 65) throw new Error("The LUT size must be from 2 to 65");
    } else if (first === "DOMAIN_MIN" || first === "DOMAIN_MAX") {
      if (three(rest).some((v) => v !== (first === "DOMAIN_MIN" ? 0 : 1))) throw new Error("Desktopus only reads LUTs that go from 0 to 1");
    } else {
      if (colors.length >= 65 ** 3 * 3) throw new Error("The LUT file holds too many colors");
      colors.push(...three([first, ...rest]));
    }
  }
  if (!size || colors.length !== size ** 3 * 3) throw new Error("The LUT file is not complete");
  return { size, colors: Float32Array.from(colors) };
}

/** The LUT's colors as light, which is how OBS stores and blends them. */
export const linearColors = (lut) => (lut.linear ??= lut.colors.map((v) => toLinear(clamp(v))));

/** Looks a color up between the eight nearest entries. Returns light. */
export function sample(lut, c) {
  const { size } = lut;
  const colors = linearColors(lut);
  const at = c.map((v) => clamp(v) * (size - 1));
  const low = at.map((v) => Math.min(size - 2, Math.floor(v)));
  const part = at.map((v, i) => v - low[i]);
  const out = [0, 0, 0];
  for (let corner = 0; corner < 8; corner++) {
    const bit = [corner & 1, (corner >> 1) & 1, corner >> 2];
    const weight = bit.reduce((w, b, i) => w * (b ? part[i] : 1 - part[i]), 1);
    const index = ((low[2] + bit[2]) * size + low[1] + bit[1]) * size + low[0] + bit[0];
    for (let i = 0; i < 3; i++) out[i] += weight * colors[index * 3 + i];
  }
  return out;
}

// ---- the steps OBS takes ----

/** Setting, name, lowest and highest value here. OBS allows more, but nobody needs it. */
export const COLOR = [
  ["brightness", "Brightness", -0.3, 0.3],
  ["contrast", "Contrast", -1, 1],
  ["gamma", "Gamma", -1, 1],
  ["saturation", "Saturation", -1, 2],
  ["hue_shift", "Hue", -180, 180],
];

/** The color settings as a power, a matrix (rows) and an offset. */
export function correction({ brightness = 0, contrast = 0, gamma = 0, saturation = 0, hue_shift = 0 }) {
  const power = gamma < 0 ? 1 - gamma : 1 / (1 + gamma);
  const scale = contrast < 0 ? 1 / (1 - contrast) : 1 + contrast;
  const s = saturation + 1;
  const weight = [0.299, 0.587, 0.114];
  const vivid = [0, 1, 2].map((row) => weight.map((w, col) => (1 - s) * w + (row === col ? s : 0)));
  // A turn around the grey axis.
  const angle = (hue_shift * Math.PI) / 180;
  const [cos, side] = [Math.cos(angle), Math.sin(angle) / Math.sqrt(3)];
  const third = (1 - cos) / 3;
  const turn = [[cos + third, third - side, third + side], [third + side, cos + third, third - side], [third - side, third + side, cos + third]];
  const both = turn.map((row) => [0, 1, 2].map((col) => row.reduce((sum, v, k) => sum + v * vivid[k][col], 0)));
  return { power, matrix: both.map((row) => row.map((v) => v * scale)), offset: both.map((row) => brightness * (row[0] + row[1] + row[2])) };
}

/** One color through the whole look: { color, lut, amount }. */
export function grade(c, look) {
  const { power, matrix, offset } = correction(look.color ?? {});
  const light = c.map((v) => toLinear(v) ** power);
  let out = matrix.map((row, i) => clamp(row[0] * light[0] + row[1] * light[1] + row[2] * light[2] + offset[i]));
  if (look.lut) {
    const found = sample(look.lut, out.map(toSrgb));
    out = out.map((v, i) => mix(v, found[i], look.amount ?? 1));
  }
  return out.map((v) => clamp(toSrgb(v)));
}
