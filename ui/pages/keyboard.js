// A keyboard with VIA: what each key does on each layer, and its light.
import { MODS, fromHex, isPlain, keyName, modsOf, toHex } from "./changes.js";
import { list as macros } from "./macros.js";
import { LIGHT_COLORS, choose, hold, tab } from "./parts.js";

const NOTHING = 0;
const MACRO = 0x7700; // and up: the key plays that macro
const PASS = 1; // the key does what the layer below says
const partOf = (k) => `${k.row}.${k.col}`;
const layerName = (n) => (n ? String(n) : "Base");

/** Looks that work well, by effect name, so they fit any keyboard that has the effect. */
export const LOOKS = [
  { name: "Warm desk", why: "Calm light for long work", effect: "Solid", brightness: 0.45, speed: 0.5, color: "#ff9a3c" },
  { name: "Clear white", why: "Best to read the keys", effect: "Solid", brightness: 0.7, speed: 0.5, color: "#ffffff" },
  { name: "Night", why: "Dim red, easy on the eyes", effect: "Solid", brightness: 0.15, speed: 0.5, color: "#ff2a00" },
  { name: "Quiet typing", why: "Lights up what you press", effect: "Fade after key press", brightness: 0.6, speed: 0.5, color: "#5ad1ff" },
  { name: "Slow breath", why: "Soft, in one color", effect: "Breathing", brightness: 0.5, speed: 0.25, color: "#7a5cff" },
  { name: "Ripple", why: "A wave from each key", effect: "Ripple from key press", brightness: 0.7, speed: 0.5, color: "#28e0a0" },
  { name: "Rainbow", why: "Moving colors", effect: "Wave", brightness: 0.6, speed: 0.5, color: "#ff3c8c", many: true },
  { name: "Battery saver", why: "No light at all", effect: "Off", brightness: 0, speed: 0, color: "#000000" },
];
const RAINBOW = "linear-gradient(90deg, #ff5d5d, #ffd60a, #5be08a, #4dd2ff, #7a5cff)";
const LIGHT_KEYS = ["effect", "brightness", "speed", "hue", "saturation"];

/** The ready-made looks this keyboard can show, with its own numbers. A look without light keeps the colour. */
export function readyLooks({ effects, max_brightness, max_speed }, now) {
  return LOOKS.filter((l) => effects.includes(l.effect)).map((l) => ({ id: l.name, label: l.name, note: l.why, swatch: l.many ? RAINBOW : l.effect === "Off" ? undefined : l.color,
    light: { effect: effects.indexOf(l.effect), brightness: Math.round(l.brightness * max_brightness), speed: Math.round(l.speed * max_speed),
      ...(l.effect === "Off" ? { hue: now.hue, saturation: now.saturation } : fromHex(l.color)) } }));
}
const sameLight = (a, b) => LIGHT_KEYS.every((k) => a[k] === b[k]);

const looksKey = (s) => `looks:${s.d.definition}`;
const ownLooks = (s) => { try { return JSON.parse(localStorage.getItem(looksKey(s))) ?? []; } catch { return []; } };
const allLooks = (s) => {
  const info = s.about.keyboard.lighting;
  const now = s.now().lighting;
  return [...readyLooks(info, now), ...ownLooks(s).map((l) => ({ id: `own:${l.name}`, own: l.name, label: l.name, note: info.effects[l.light.effect] ?? "", swatch: toHex(l.light), light: l.light }))];
};
const setLight = (s, part) => s.set({ type: "lighting", ...s.now().lighting, ...part });
const brightness = (s) => {
  const max = s.about.keyboard.lighting.max_brightness;
  return { id: "brightness", type: "slider", label: "Brightness", value: s.now().lighting.brightness, min: 0, max, show: (v) => `${Math.round((v / max) * 100)}%`, disabled: !s.can("lighting"), set: (v) => setLight(s, { brightness: v }) };
};

function lighting(s) {
  const { effects, max_speed, hint } = s.about.keyboard.lighting;
  const now = s.now().lighting;
  const disabled = !s.can("lighting");
  const looks = allLooks(s);
  const look = looks.find((l) => sameLight(l.light, now));
  const keep = (list) => { localStorage.setItem(looksKey(s), JSON.stringify(list)); s.redraw(); };
  return [
    { id: "looks", type: "looks", label: "Looks", value: look?.id, options: looks.map(({ id, label, note, swatch }) => ({ id, label, note, swatch })), disabled, set: (id) => setLight(s, looks.find((l) => l.id === id).light) },
    choose({ id: "effect", label: "Effect", value: now.effect, options: effects.map((label, id) => ({ id, label })), disabled, set: (effect) => setLight(s, { effect }) }),
    { id: "color", type: "lightColor", label: "Color", value: toHex(now), palette: LIGHT_COLORS, disabled, set: (hex) => setLight(s, fromHex(hex)) },
    brightness(s),
    max_speed > 0 && { id: "speed", type: "slider", label: "Speed", value: now.speed, min: 0, max: max_speed, show: (v) => `${Math.round((v / max_speed) * 100)}%`, disabled, set: (speed) => setLight(s, { speed }) },
    look?.own ? { id: "drop", type: "actions", actions: [{ label: `Remove ${look.own}`, run: () => keep(ownLooks(s).filter((l) => l.name !== look.own)) }] }
      : !look && { id: "keep", type: "entry", label: "Keep this look", placeholder: "Name", most: 24, action: { label: "Save", run: (name) => keep([...ownLooks(s).filter((l) => l.name !== name), { name, light: Object.fromEntries(LIGHT_KEYS.map((k) => [k, now[k]])) }]) } },
    hint && now.brightness > 0 && effects[now.effect] !== "Off" && { id: "hint", type: "note", text: hint },
  ];
}

/** A row in the menu of all keys: what the key is on the base layer, or where it sits. */
const keyLabel = (s, k) => { const code = s.now().keymap.layers[0][k.row * s.now().keymap.cols + k.col]; return code > PASS ? keyName(s.names, code) : `Key ${k.col + 1} in row ${k.row + 1}`; };

function keys(s) {
  const { layers, cols } = s.now().keymap;
  const layer = (s.ui.layer = Math.min(s.ui.layer ?? 0, layers.length - 1));
  const board = s.about.keyboard.keys;
  const picked = board.find((k) => partOf(k) === s.ui.key);
  const code = picked && layers[layer][picked.row * cols + picked.col];
  const disabled = !s.can("keys");
  const mods = picked ? modsOf(code) : 0;
  const plain = mods ? code & 0xff : code;
  const set = (to) => s.set({ type: "key", layer, row: picked.row, col: picked.col, code: to });
  const plays = macros(s);
  const jobs = [...s.names.values()].filter((n) => n.group !== "Macros" || n.code - MACRO < plays.length).map((n) => ({ id: n.code, label: n.group === "Macros" ? plays[n.code - MACRO].label : n.name, group: n.group }));
  return [
    layers.length > 1 && choose({ id: "layer", label: "Layer", value: layer, options: layers.map((_, id) => ({ id, label: layerName(id) })), set: (n) => { s.ui.layer = n; s.redraw(); } }),
    { id: "keymap", type: "keymap", value: picked ? partOf(picked) : null, name: picked && keyLabel(s, picked), disabled,
      keys: board.map((k) => ({ id: partOf(k), label: keyLabel(s, k), group: `Row ${k.row + 1}` })), pick: (id) => { s.ui.key = id; s.redraw(); },
      label: "Pressing this key does", job: picked && { id: plain, label: keyName(s.names, code) }, jobs, set: (to) => set(isPlain(to) ? mods | to : to),
      hold: picked && isPlain(plain) ? hold(MODS, (bit) => mods & bit, (bit) => set((mods ^ bit) | plain)) : null,
      changed: s.diff().filter((c) => c.type === "key" && c.layer === layer).map((c) => ({ id: `${c.row}.${c.col}`, label: keyLabel(s, c), job: keyName(s.names, layers[layer][c.row * cols + c.col]) })),
      hint: picked ? "" : "Click a key on the 3D keyboard to change it" },
  ];
}

const has = (s) => ({ keys: s.now().keymap && s.about?.keyboard, light: s.now().lighting && s.about?.keyboard?.lighting });
export function tabs(s) {
  const { keys: board, light } = has(s);
  return [
    board && tab("keys", "Keys", () => keys(s), () => s.undo((c) => c.type === "key")),
    light && tab("lighting", "Lighting", () => lighting(s), () => s.undo((c) => c.type === "lighting")),
  ].filter(Boolean);
}

export function quick(s) {
  if (!has(s).light) return [];
  const looks = allLooks(s);
  const now = s.now().lighting;
  const look = looks.find((l) => sameLight(l.light, now));
  return [brightness(s), { id: "look", type: "select", label: "Look", value: look?.id ?? "", disabled: !s.can("lighting"),
    options: [...(look ? [] : [{ id: "", label: "Your own" }]), ...looks], set: (id) => id && setLight(s, looks.find((l) => l.id === id).light) }];
}

export function scene(s) {
  const { keys: board, light } = has(s);
  const out = {};
  if (board) {
    const { layers, cols } = s.now().keymap;
    const layer = s.ui.layer ?? 0;
    out.names = new Map(board.keys.map((k) => { const code = layers[layer][k.row * cols + k.col]; return [partOf(k), code === NOTHING ? "" : code === PASS ? "▽" : keyName(s.names, code)]; }));
    out.changed = new Set(s.diff().filter((c) => c.type === "key" && c.layer === layer).map(partOf));
    out.picked = s.ui.key;
  }
  if (light) {
    const now = s.now().lighting;
    out.on = light.effects[now.effect] !== "Off" && now.brightness > 0;
    out.light = out.on ? toHex(now) : null;
    out.level = out.on ? Math.round((now.brightness / light.max_brightness) * 100) : 0;
  }
  return out;
}

export function onPart(s, part) {
  if (!has(s).keys?.keys.some((k) => partOf(k) === part)) return;
  s.ui.key = s.ui.key === part ? null : part;
  s.goTo("keys");
}
