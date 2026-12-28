// 3D models are data: ui/models/<id>.json. This file knows the plain bodies,
// every field a model file may hold, and how a file changes the model it extends.
// It needs no browser, so tests/models.test.mjs uses the same rules.
// docs/adding-a-3d-model.md explains the fields.

/** Bodies for devices without their own model. All sizes in millimetres. */
export const BODIES = {
  mouse: {
    kind: "mouse",
    size: { length: 122, width: 66, height: 40.6 },
    outline: [[0.6, 12], [2, 18.5], [5, 23.5], [10, 27.4], [18, 29.8], [30, 30.6], [44, 30], [58, 30.4], [74, 32.4], [88, 33], [100, 31], [110, 26], [117, 17.5], [120.5, 9]],
    left_outline: null,
    profile: [[0, 15], [8, 19.4], [22, 27], [36, 34], [48, 38.2], [60, 40.6], [70, 40.6], [84, 38], [98, 32.4], [110, 24], [118, 15], [122, 9]],
    waist: [[0, 12.5], [14, 12], [40, 11], [90, 9.5], [122, 7]],
    roundness: 1, lean: 0,
    buttons: { length: 60, bend: 5, sides: [[0, 11.2], [9, 12.2], [18, 14.2], [30, 18.2], [40, 22], [46, 26], [52, 33], [60, 40]] },
    spine: 0,
    wheel: { at: 24, radius: 11.8, height: 22.4, width: 8 },
    side_front: { at: 49, height: 19, length: 19.2, width: 6.4, tilt: 11.5 },
    side_back: { at: 70.5, height: 21.6, length: 20, width: 6.4, tilt: 2.9 },
    dpi: { on: "top", at: 46.5, across: 0, width: 6.2, length: 10.8 },
    light: { at: 63.5, width: 1.6, length: 1.6 },
    underside: { front_foot: 29, back_foot: 88, sensor: 62, receiver: 98, switch: true },
    details: [],
    finishes: {
      Black: { body: "#424242", side: { color: "#282828", gloss: true }, base: "#242424", feet: "#e9e9ea", wheel: "#1c1c1c", rim: { color: "#cfd2d8", metalness: 0.9 }, accent: "#6f747d" },
      White: { body: "#e4e5e8", side: { color: "#282828", gloss: true }, base: "#292929", feet: "#f0f0f0", wheel: "#1c1c1c", rim: "#f0f1f3", accent: "#8a8f98" },
    },
  },
  "controller-offset": {
    kind: "controller",
    size: { width: 153.6, height: 100, depth: 54 },
    outline: [[0, 47], [18, 47.6], [32, 48.5], [46, 48], [57, 44], [65, 35], [70, 21], [74, 4], [76.8, -14], [76.6, -32], [73, -45], [66, -51.5], [57.5, -50], [51, -40], [45, -28], [38, -20], [29, -16.5], [14, -16]],
    thickness: 32, grips: { from: 27, to: 54 },
    sticks: [[-45, 25], [20, 0.5]], stick_lights: false,
    dpad: { at: [-21.5, 0.5], arm: 11.8, dish: 14.8 },
    face: { at: [44.5, 25], step: 11 },
    select: { at: [-10, 24], radius: 3.1, icon: "view" },
    start: { at: [10, 24], radius: 3.1, icon: "menu" },
    extra: { at: [0, 14.5], radius: 2.8, icon: "up" },
    home: { at: [0, 37], radius: 6.2, icon: "home" },
    others: [], profile_button: null, leds: [], touchpad: null,
    bumpers: { at: [43, 13.6], width: 32, height: 14.4 },
    triggers: { at: [46.5, 32], width: 24.6, height: 20.8 },
    extra_bumpers: { at: [33, 21.9], width: 11.4, height: 8.6 },
    paddles: { from: [44.5, 5], to: [33.6, -4], radius: [9.6, 5.4] },
    shoulder_text: { bumpers: ["L", "R"], triggers: ["LT", "RT"], extra_bumpers: ["L4", "R4"] },
    details: [],
    finishes: {
      // Dark greys stay free of any tint: the tone curve would turn a little blue into navy.
      Black: { body: "#484848", key: "#4f4f4f", mark: "#85878c", ring: "#3e4a66", seam: "#0a0a0a", stick: "#3b3b3b", neck: { color: "#181818", roughness: 0.62 }, dpad: { color: "#373737", roughness: 0.36 }, face: "#1d1d1d", accent: "#2c2c2c" },
      White: { body: "#e6e7ea", key: "#e2e3e6", mark: "#a9adb5", ring: "#6f7a90", seam: "#8b8f96", stick: "#3b3b3b", neck: { color: "#181818", roughness: 0.62 }, dpad: { color: "#373737", roughness: 0.36 }, face: "#1d1d1d", accent: "#dcdde0" },
    },
  },
  keyboard: {
    kind: "keyboard",
    case: { sides: 6.4, back: 6.6, front: 8.2, corner: 5.5, thickness: 13, rim: 3.6, tilt: 6 },
    // Height in the middle and slope for each row, from the back: caps are sculpted to the fingers.
    caps: { rows: [[9.4, 0.13], [9.2, 0.11], [8, 0.07], [7.4, 0.01], [7.6, -0.07], [7.7, -0.09]], taper: [2.75, 2.6], hollow: 0.95 },
    cable: 46.4, modifiers: null, accents: [], details: [],
    finishes: {
      White: { frame: { color: "#cbccce", metalness: 0.45, roughness: 0.4 }, cap: "#ecebe8", modifier: "#ecebe8", accent: "#1d1d1d", ink: "#1c1c1c", ink_modifier: "#1c1c1c", ink_accent: "#f1f1f1", inlay: { color: "#c9ccd1", metalness: 1, roughness: 0.16 } },
      Black: { frame: { color: "#565656", metalness: 0.55, roughness: 0.45 }, cap: "#363636", modifier: "#55565a", accent: "#b9ac96", ink: "#d1a777", ink_modifier: "#f0f0f0", ink_accent: "#1b1b1b", inlay: { color: "#4d6fb5", metalness: 1, roughness: 0.16 } },
    },
  },
};
BODIES["controller-symmetric"] = {
  ...BODIES["controller-offset"],
  size: { width: 160.8, height: 103.5, depth: 52 },
  outline: [[0, 43], [20, 43.4], [36, 45], [52, 45.5], [64, 42], [72, 32], [76.5, 17], [79.5, -2], [80.4, -22], [79, -42], [74, -54], [66.5, -58], [59, -54], [53, -42], [47, -28], [39.5, -19.5], [30, -16], [14, -15.5]],
  thickness: 30, grips: { from: 30, to: 58 },
  sticks: [[-26.5, -1], [26.5, -1]],
  dpad: { at: [-52, 22.5], arm: 12.2, dish: 0 },
  face: { at: [52, 22.5], step: 11.4 },
  select: { at: [-36.5, 36.5], radius: 2.3, icon: "tall" },
  start: { at: [36.5, 36.5], radius: 2.3, icon: "tall" },
  extra: { at: [0, -8.5], radius: 2.6, icon: "bar" },
  home: { at: [0, -1], radius: 3.4, icon: "home" },
  touchpad: { at: [0, 26], width: 54, height: 29 },
};
Object.assign(BODIES, {
  webcam: {
    kind: "webcam",
    size: { width: 60, height: 40, depth: 24 }, corner: 6,
    lens: { at: [0, 0], radius: 13, length: 5 },
    light: { at: [23, 12], width: 2.4, height: 2.4 }, mics: [[-23, -12], [23, -12]],
    clip: { width: 40, height: 12 },
    finishes: {
      Black: { body: "#2a2c2f", lens: "#17181a", ring: "#5a5e66", clip: "#1b1c1e" },
      White: { body: "#eeeeec", lens: "#1b1c1e", ring: "#8d9198", clip: "#1b1c1e" },
    },
  },
  mic: {
    kind: "mic",
    size: { width: 54, height: 108, depth: 48 }, standing: 145, corner: 20, grille: 64,
    knob: { height: 16, radius: 6 }, foot: { radius: 45, thickness: 9 }, bow: { height: 52, width: 11 },
    finishes: {
      Black: { body: "#232427", grille: "#3a3c40", stand: "#1f2022", knob: "#17181a", mark: "#d9dadc" },
      White: { body: "#ecebe8", grille: "#c9cbce", stand: "#e6e5e2", knob: "#d6d7d9", mark: "#4a4d52" },
    },
  },
  monitor: {
    kind: "monitor",
    size: { width: 540, height: 325, depth: 50 }, standing: 480, corner: 4,
    bezel: { sides: 6, top: 6, bottom: 16 }, buttons: 0,
    stand: { shape: "plate", width: 60, depth: 36, length: 190, spread: 250, thick: 24, accent: 0, window: null },
    finishes: {
      Black: { body: "#1d1e20", back: "#26282b", stand: "#1d1e20", foot: "#1d1e20", accent: "#26282b" },
      White: { body: "#e9e9e7", back: "#e2e2e0", stand: "#e9e9e7", foot: "#e9e9e7", accent: "#c9cbce" },
    },
  },
  interface: {
    kind: "interface",
    size: { width: 140, height: 46, depth: 100 }, corner: 6, rim: 2,
    controls: [
      { type: "xlr", at: [-50, 0], radius: 11 }, { type: "knob", at: [-24, 6], radius: 6 }, { type: "button", at: [-24, -11], radius: 3 },
      { type: "jack", at: [-3, 0], radius: 4.6 }, { type: "line", at: [12, 0], radius: 1 },
      { type: "knob", name: "knob", at: [31, 0], radius: 12.5 }, { type: "jack", at: [56, 0], radius: 4.6 },
    ],
    finishes: {
      Black: { body: "#34363a", front: "#17181a", knob: "#2a2c30", cap: { color: "#a9adb3", metalness: 0.9, roughness: 0.35 }, mark: "#e4e5e7" },
      Silver: { body: { color: "#c9ccd1", metalness: 0.7, roughness: 0.4 }, front: "#17181a", knob: "#2a2c30", cap: { color: "#a9adb3", metalness: 0.9, roughness: 0.35 }, mark: "#e4e5e7" },
    },
  },
  laptop: {
    kind: "laptop",
    size: { width: 312.6, height: 15.5, depth: 221.2 },
    corner: 10,
    lid: 3.8,
    feet: 1.6,
    open: 108,
    dip: 55,
    keyboard: { width: 274, depth: 112, from_back: 19 },
    trackpad: { width: 130, depth: 80, from_front: 3.6 },
    speakers: { width: 8.75, depth: 110, across: 147.2 },
    bezel: { sides: 5.5, top: 7, bottom: 16.8, corner: 0 },
    notch: null,
    ports: [{ side: "left", from_back: 28, width: 17.5, height: 3.6 }, { side: "left", from_back: 46.3, width: 8.4, height: 2.7 }, { side: "left", from_back: 61, width: 8.4, height: 2.7 }, { side: "left", from_back: 74, width: 3.9, height: 3.9 }, { side: "right", from_back: 27.7, width: 14.7, height: 4.6 }, { side: "right", from_back: 46.3, width: 8.4, height: 2.7 }, { side: "right", from_back: 71, width: 26, height: 2.4 }],
    finishes: { Silver: { body: { color: "#d3d5d7", metalness: 0.55, roughness: 0.42 }, well: "#040405", key: "#09090b", ink: "#f2f3f5", trackpad: { color: "#cfd1d3", metalness: 0.4, roughness: 0.36 } } },
  },
});
/** The body a file starts from when it does not say. */
const USUAL = { mouse: "mouse", controller: "controller-offset", keyboard: "keyboard", webcam: "webcam", mic: "mic", monitor: "monitor", interface: "interface", laptop: "laptop" };

// What a field may hold. `axis` names the side of `size` a length belongs to:
// a new size stretches everything along it.
const num = (min, max, axis) => ({ min, max, axis });
const pair = (...each) => ({ each });
const list = (of, least, most, more) => ({ of, least, most, ...more });
const one = (...options) => ({ options });
const text = (most) => ({ text: most });
const off = (rule) => ({ ...rule, off: true });
const box = (fields) => ({ fields });
const color = { color: true };
const paint = { paint: true };
const [L, W, H, D] = ["length", "width", "height", "depth"];

const sides = { mouse: ["top", "underside", "left", "right"], controller: ["front", "back", "top"], keyboard: ["top"] };
const details = (kind) => list(box({ on: one(...sides[kind]), at: pair(num(-300, 300), num(-150, 150)), size: pair(num(0.3, 200), num(0.3, 120)), corner: num(0, 60), height: num(0.05, 40), paint: { paint: true, named: true } }), 0, 24);
const line = (a, b) => list(pair(num(0, 200, L), num(0, 100, a)), b, 40, { rising: true });
const thumb = off(box({ at: num(5, 160, L), height: num(3, 70, H), length: num(4, 50, L), width: num(2, 25), tilt: num(-60, 60) }));
const spot = pair(num(-110, 110, W), num(-100, 100, H));
const on = (a, b) => pair(num(-250, 250, a), num(-80, 80, b));
const small = { at: spot, radius: num(1, 10), icon: one("none", "minus", "plus", "square", "star", "grid", "home", "view", "menu", "up", "bar", "tall") };
const shoulder = { at: pair(num(10, 100, W), num(0, 80, D)), width: num(4, 70, W), height: num(3, 40, D) };
const words = pair(text(4), text(4));
const keys = (rule) => list({ key: true }, 0, 120, rule);
const colors = (names, inks = []) => Object.fromEntries([...names.map((n) => [n, paint]), ...inks.map((n) => [n, color])]);

const COMMON = { id: text(80), kind: one("mouse", "controller", "keyboard", "webcam", "mic", "monitor", "interface", "laptop"), extends: text(80), author: text(60), notes: text(300) };
const FINISH = {
  mouse: colors(["body", "side", "base", "feet", "wheel", "rim", "accent"]),
  controller: colors(["body", "key", "ring", "seam", "stick", "neck", "dpad", "accent"], ["mark", "face"]),
  keyboard: { ...colors(["frame", "cap", "modifier", "accent", "inlay"], ["ink", "ink_modifier", "ink_accent"]), accents: keys() },
  webcam: colors(["body", "lens", "ring", "clip"]),
  mic: colors(["body", "grille", "stand", "knob"], ["mark"]),
  monitor: colors(["body", "back", "stand", "foot", "accent"]),
  interface: colors(["body", "front", "knob", "cap"], ["mark"]),
  laptop: colors(["body", "well", "key", "trackpad"], ["ink"]),
};
const FIELDS = {
  mouse: {
    size: box({ length: num(60, 180), width: num(35, 110), height: num(15, 90) }),
    outline: line(W, 5), left_outline: off(line(W, 5)), profile: line(H, 4), waist: line(H, 2),
    roundness: num(0.4, 1.6), lean: num(-15, 15),
    buttons: box({ length: num(25, 140, L), bend: num(-20, 20), sides: line(H, 2) }),
    spine: num(0, 30, W),
    wheel: box({ at: num(8, 80, L), radius: num(5, 18), height: num(5, 60, H), width: num(3, 16) }),
    side_front: thumb, side_back: thumb,
    dpi: off(box({ on: one("top", "underside"), at: num(5, 160, L), across: num(-40, 40, W), width: num(2, 25), length: num(2, 30) })),
    light: off(box({ at: num(1, 170, L), width: num(0.5, 20), length: num(0.5, 20) })),
    underside: box({ front_foot: num(8, 80, L), back_foot: num(40, 170, L), sensor: num(20, 140, L), receiver: off(num(20, 160, L)), switch: { bool: true } }),
  },
  controller: {
    size: box({ width: num(80, 220), height: num(50, 180), depth: num(40, 90) }),
    outline: list(pair(num(0, 110, W), num(-100, 100, H)), 8, 40),
    thickness: num(24, 70, D), grips: box({ from: num(5, 90, W), to: num(15, 105, W) }),
    sticks: pair(spot, spot), stick_lights: { bool: true },
    dpad: box({ at: spot, arm: num(7, 18), dish: num(0, 20) }),
    face: box({ at: spot, step: num(8, 16) }),
    select: off(box(small)), start: off(box(small)), extra: off(box(small)), home: off(box({ ...small, ring: { bool: true } })),
    others: list(box(small), 0, 8), profile_button: off(spot), leds: list(spot, 0, 12),
    touchpad: off(box({ at: spot, width: num(10, 90, W), height: num(8, 60, H) })),
    bumpers: box(shoulder), triggers: box(shoulder), extra_bumpers: off(box(shoulder)),
    paddles: off(box({ from: spot, to: spot, radius: pair(num(2, 16), num(2, 16)) })),
    shoulder_text: box({ bumpers: words, triggers: words, extra_bumpers: words }),
  },
  keyboard: {
    case: box({ sides: num(1, 60), back: num(1, 90), front: num(1, 90), corner: num(0.5, 30), thickness: num(5, 40), rim: num(-2, 12), tilt: num(0, 15) }),
    caps: box({ rows: list(pair(num(2, 16), num(-0.4, 0.4)), 6, 6), taper: pair(num(0.3, 4), num(0.3, 4)), hollow: num(-1, 2) }),
    cable: off(num(6, 500)), modifiers: off(keys()), accents: keys(),
  },
  webcam: {
    size: box({ width: num(20, 200), height: num(15, 120), depth: num(8, 120) }), corner: num(1, 60),
    lens: box({ at: on(W, H), radius: num(3, 40), length: num(0.5, 40, D) }),
    light: box({ at: on(W, H), width: num(0.8, 40), height: num(0.8, 20) }), mics: list(on(W, H), 0, 8),
    clip: off(box({ width: num(10, 120, W), height: num(5, 60) })),
  },
  mic: {
    size: box({ width: num(20, 160), height: num(40, 320), depth: num(20, 160) }), standing: num(60, 450, H), corner: num(2, 80), grille: num(10, 250, H),
    knob: box({ height: num(3, 200, H), radius: num(2, 25) }), foot: box({ radius: num(20, 120), thickness: num(3, 30) }), bow: box({ height: num(10, 200, H), width: num(4, 40) }),
  },
  monitor: {
    size: box({ width: num(250, 1400), height: num(150, 800), depth: num(15, 200) }), standing: num(180, 1100, H), corner: num(1, 30),
    bezel: box({ sides: num(1, 40), top: num(1, 40), bottom: num(1, 60) }), buttons: num(0, 8),
    stand: box({ shape: one("plate", "legs"), width: num(15, 200), depth: num(10, 120), length: num(60, 400), spread: num(5, 600), thick: num(5, 80), accent: num(0, 300), window: off(box({ at: pair(num(-60, 60), num(0, 400)), width: num(6, 80), height: num(6, 150) })) }),
  },
  interface: {
    size: box({ width: num(60, 500), height: num(20, 150), depth: num(40, 350) }), corner: num(1, 30), rim: num(0.5, 10),
    controls: list(box({ type: one("xlr", "jack", "knob", "button", "light", "line"), name: text(20), label: text(16), at: on(W, H), radius: num(0.5, 25) }), 0, 40),
  },
  laptop: {
    size: box({ width: num(200, 450), height: num(8, 40), depth: num(150, 350) }), corner: num(2, 30), lid: num(2, 12), feet: num(0.2, 5), open: num(70, 150), dip: num(0, 150),
    keyboard: box({ width: num(150, 420, W), depth: num(60, 180, D), from_back: num(3, 120, D) }), trackpad: box({ width: num(40, 220, W), depth: num(30, 150, D), from_front: num(1, 60, D) }),
    speakers: off(box({ width: num(2, 60), depth: num(10, 200, D), across: num(60, 220, W) })),
    bezel: box({ sides: num(1, 40), top: num(1, 40), bottom: num(1, 60), corner: num(0, 20) }), notch: off(box({ width: num(5, 120), height: num(2, 15) })),
    ports: list(box({ side: one("left", "right"), from_back: num(3, 340, D), width: num(1, 60), height: num(1, 20) }), 0, 20),
  },
};
const HEX = /^#[0-9a-f]{6}$/i;
const ID = /^[a-z0-9]+(-[a-z0-9]+)*$/;
const isMap = (v) => v !== null && typeof v === "object" && !Array.isArray(v);

function look(value, rule, path, say, finish) {
  if (value === null && rule.off) return;
  const more = rule.off ? ", or null to leave the part out" : "";
  if ("min" in rule) {
    if (typeof value !== "number" || !Number.isFinite(value)) say(path, `must be a number${more}`);
    else if (value < rule.min || value > rule.max) say(path, `is ${value}, but must be between ${rule.min} and ${rule.max}`);
  } else if (rule.bool) {
    if (typeof value !== "boolean") say(path, "must be true or false");
  } else if (rule.options) {
    if (!rule.options.includes(value)) say(path, `must be one of: ${rule.options.join(", ")}`);
  } else if (rule.text) {
    if (typeof value !== "string" || !value.trim() || value.length > rule.text) say(path, `must be text of 1 to ${rule.text} characters`);
    else if (/[<>]|:\/\/|www\.|javascript:|data:/i.test(value)) say(path, "must be plain text, without links or code");
  } else if (rule.key) {
    if (!/^\d{1,2}\.\d{1,2}$/.test(value)) say(path, 'must be "row.col" of a key in the device file, such as "3.13"');
  } else if (rule.color) {
    if (!HEX.test(value)) say(path, 'must be a colour such as "#1c1c1c"');
  } else if (rule.paint) {
    const named = rule.named ? Object.keys(finish).filter((k) => finish[k].paint || finish[k].color) : [];
    if (rule.named && named.includes(value)) return;
    if (isMap(value)) look(value, box({ color, roughness: num(0, 1), metalness: num(0, 1), gloss: { bool: true } }), path, say);
    if (isMap(value) ? !("color" in value) : !HEX.test(value)) {
      say(path, `must be a colour such as "#1c1c1c", or {"color": "#1c1c1c", "roughness": 0.5, "metalness": 0, "gloss": false}${rule.named ? `, or one of: ${named.join(", ")}` : ""}`);
    }
  } else if (rule.each) {
    if (!Array.isArray(value) || value.length !== rule.each.length) say(path, `must be a list of ${rule.each.length}`);
    else value.forEach((v, i) => look(v, rule.each[i], `${path}[${i}]`, say, finish));
  } else if (rule.of) {
    if (!Array.isArray(value) || value.length < rule.least || value.length > rule.most) return say(path, `must be a list of ${rule.least} to ${rule.most}${more}`);
    value.forEach((v, i) => {
      look(v, rule.of, `${path}[${i}]`, say, finish);
      if (rule.rising && i && !(v?.[0] > value[i - 1]?.[0])) say(`${path}[${i}]`, "must be further from the front than the point before it");
    });
  } else if (!isMap(value)) say(path, `must be an object${more}`);
  else for (const [k, v] of Object.entries(value)) {
    const at = path ? `${path}.${k}` : k;
    if (Object.hasOwn(rule.fields, k)) look(v, rule.fields[k], at, say, finish);
    else say(at, `is not a known field. Known here: ${Object.keys(rule.fields).join(", ")}`);
  }
}

/** Everything wrong with a model file, in words. Empty when it is fine. */
export function check(file, id) {
  if (!isMap(file)) return ["the file must hold one JSON object"];
  const out = [];
  const say = (path, problem) => out.push(`${path} ${problem}`);
  if (!Object.hasOwn(FIELDS, file.kind)) return [`kind must be one of: ${Object.keys(FIELDS).join(", ")}`];
  if (typeof file.id !== "string" || !ID.test(file.id)) say("id", "must be lowercase letters, digits and dashes");
  else if (Object.hasOwn(BODIES, file.id)) say("id", "is the name of a plain body, choose another");
  else if (id !== undefined && file.id !== id) say("id", `is "${file.id}", but the file is called ${id}.json`);
  if ("extends" in file && !ID.test(file.extends)) say("extends", "must be the id of a model or a plain body");
  const { finishes, ...rest } = file;
  // Every item of `details` needs these; everything else has a fallback.
  const finish = FINISH[file.kind];
  look(rest, box({ ...COMMON, ...FIELDS[file.kind], ...(sides[file.kind] && { details: details(file.kind) }) }), "", say, finish);
  if (Array.isArray(file.details)) file.details.forEach((d, i) => { for (const k of ["on", "at", "size", "height", "paint"]) if (isMap(d) && !(k in d)) say(`details[${i}]`, `needs "${k}"`); });
  if (finishes !== undefined) {
    if (!isMap(finishes) || !Object.keys(finishes).length || Object.keys(finishes).length > 12) say("finishes", "must hold 1 to 12 named finishes");
    else for (const [name, f] of Object.entries(finishes)) {
      look(name, text(30), "the name of a finish", say);
      look(f, box(finish), `finishes.${name}`, say, finish);
    }
  }
  return out;
}

/** Scales every length of a model along the sides whose size changes. */
function stretch(value, rule, by) {
  if (value === null || value === undefined || !rule) return value;
  if (rule.axis) return value * (by[rule.axis] ?? 1);
  if (rule.each) return value.map((v, i) => stretch(v, rule.each[i], by));
  if (rule.of) return value.map((v) => stretch(v, rule.of, by));
  if (rule.fields) return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, stretch(v, rule.fields[k], by)]));
  return value;
}
const merge = (a, b) => (isMap(a) && isMap(b) ? { ...a, ...Object.fromEntries(Object.entries(b).map(([k, v]) => [k, merge(a[k], v)])) } : b);

function apply(parent, { finishes, extends: _, ...file }) {
  const by = Object.fromEntries(Object.entries(file.size ?? {}).map(([k, v]) => [k, v / parent.size[k]]));
  const model = merge({ ...stretch(parent, box(FIELDS[parent.kind]), by), size: parent.size }, file);
  if (finishes) {
    const old = parent.finishes;
    model.finishes = Object.fromEntries(Object.entries(finishes).map(([name, f]) => [name, { ...(Object.hasOwn(old, name) ? old[name] : Object.values(old)[0]), ...f }]));
  }
  return model;
}

/**
 * The complete model `id`. `read(id)` gives the content of a model file.
 * Throws when a file is missing, broken or of another kind.
 */
export async function load(id, read, kind) {
  const files = [];
  let next = id;
  while (!Object.hasOwn(BODIES, next)) {
    if (files.length === 5) throw new Error(`${id}: extends more than 4 models, or itself`);
    if (!ID.test(next)) throw new Error(`"${next}" is not the id of a model`);
    const file = await read(next);
    const wrong = check(file, next);
    if (wrong.length) throw new Error(`${next}.json: ${wrong.join("; ")}`);
    files.unshift(file);
    next = file.extends ?? USUAL[file.kind];
  }
  const body = { id: next, ...BODIES[next] };
  for (const f of [...files.slice().reverse(), body]) if (f.kind !== (kind ?? files.at(-1)?.kind ?? body.kind)) throw new Error(`${f.id} is a ${f.kind}, not a ${kind ?? files.at(-1).kind}`);
  return files.reduce(apply, body);
}

/** What does not add up in a complete model, in words. It can still be shown. */
export function misfits(m) {
  const out = [];
  const same = (what, is, name) => { if (Math.abs(is - m.size[name]) > Math.max(1.5, m.size[name] * 0.02)) out.push(`${what} is ${is.toFixed(1)} mm, but size.${name} says ${m.size[name]}`); };
  const most = (points, i) => Math.max(...points.map((p) => p[i]));
  // The height of a line of points at a distance from the front.
  const height = (points, x) => {
    const i = Math.max(1, points.findIndex((p) => p[0] >= x));
    const [[x0, y0], [x1, y1]] = [points[i - 1], points[i]];
    return y0 + ((y1 - y0) * (x - x0)) / (x1 - x0);
  };
  if (m.kind === "mouse") {
    for (const [x, y] of m.waist) if (x <= most(m.profile, 0) && y > height(m.profile, x) - 1) out.push(`waist is not below profile ${x.toFixed(0)} mm from the front`);
    same("the width of outline", most(m.outline, 1) + most(m.left_outline ?? m.outline, 1), "width");
    same("the highest point of profile", most(m.profile, 1), "height");
    for (const name of ["outline", "left_outline", "profile"]) if (m[name]) same(`the end of ${name}`, most(m[name], 0), "length");
    for (const [name, at] of Object.entries({ "wheel.at": m.wheel.at, "buttons.length": m.buttons.length, "side_front.at": m.side_front?.at, "side_back.at": m.side_back?.at, "dpi.at": m.dpi?.at, "light.at": m.light?.at })) if (at > m.size.length) out.push(`${name} is behind the end of the mouse`);
    if (m.side_front && m.side_back && m.side_front.at >= m.side_back.at) out.push("side_front must be nearer to the front than side_back");
  }
  if (m.kind === "controller") {
    same("the width of outline", most(m.outline, 0) * 2, "width");
    same("the height of outline", most(m.outline, 1) - Math.min(...m.outline.map((p) => p[1])), "height");
    if (m.outline[0][0] !== 0) out.push("outline must start at the top middle, so with 0");
    if (m.thickness > m.size.depth) out.push("thickness is more than size.depth, the deepest point of the grips");
    if (m.grips.from >= m.grips.to) out.push("grips.from must be less than grips.to");
  }
  return out;
}
