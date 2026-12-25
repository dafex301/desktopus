// Settings that a protocol describes by itself, by group, as PeriHub's devices do.
import { equal } from "./changes.js";
import { HID_MODS } from "./mouse.js";
import { LIGHT_COLORS, choose, hold, tab } from "./parts.js";

const MANY = 14; // more settings than this are picked one at a time
/** The tab a group belongs on, its name, and what tells it from the other groups there. */
export function place(group) {
  const profile = /^Profile (\d+)(.*)$/.exec(group);
  if (profile) return { id: "profiles", label: "Profiles", part: `${profile[1]}${profile[2]}` };
  if (/^Keys held with /.test(group)) return { id: "keys", label: "Keys", part: group.replace(/^Keys held with (the )?/, "With ").replace(/ key$/, "") };
  if (group === "Keys") return { id: "keys", label: "Keys", part: "Alone" };
  if (/colou?rs$/i.test(group)) return { id: "colours", label: "Colors", part: group };
  const [first] = group.split(/[ ,:]/);
  return { id: first.toLowerCase(), label: first, part: group };
}
const ORDER = ["profiles", "keys", "lighting", "colours", "buttons", "options"];

/**
 * At most five tabs. When there are more, the first four stay and the rest become folds
 * under "More", which work their items out when they are opened. Tabs with one id become one.
 */
export function fit(tabs) {
  const all = [];
  for (const t of tabs) {
    const old = all.findIndex((x) => x.id === t.id);
    if (old < 0) all.push(t);
    else { const before = all[old]; all[old] = tab(t.id, before.label, () => [...before.items, ...t.items], () => before.reset ?? t.reset, before.camera); }
  }
  if (all.length <= 5) return all;
  const rest = all.slice(4);
  return [...all.slice(0, 4), tab("more", "More", () => rest.map((t) => ({ id: `fold-${t.id}`, type: "fold", label: t.label, items: () => t.items })),
    () => { const resets = rest.map((t) => t.reset).filter(Boolean); return resets.length ? { label: "Undo changes", disabled: resets.every((r) => r.disabled), run: () => resets.forEach((r) => r.disabled || r.run()) } : null; })];
}

const SHORTCUT = "shortcut";
const both = (bit) => bit | (bit << 4); // left or right, as in Ctrl 1 and right Ctrl 16

/** One setting as an item of the panel. */
export function item(s, x) {
  const disabled = !s.can("settings");
  const set = (value) => s.set({ type: "setting", id: x.id, value });
  const base = { id: x.id, label: x.name, disabled };
  if (x.kind.type === "text") return x.shown.length > 24 ? { id: x.id, type: "note", text: `${x.name}: ${x.shown}` } : { ...base, type: "text", value: x.shown };
  if (x.kind.type === "color") return { ...base, type: "lightColor", value: x.value, palette: LIGHT_COLORS, set };
  if (x.kind.type === "number") return { ...base, type: "slider", value: x.value, min: x.kind.min, max: x.kind.max, step: x.kind.step || 1, unit: /dpi/i.test(x.name) ? "DPI" : /brightness/i.test(x.name) && x.kind.max === 100 ? "%" : "", set };
  const all = s.now().choices[x.kind.list] ?? [];
  const at = all.findIndex((c) => equal(c.value, x.value));
  const button = x.kind.type === "button";
  const keys = button && at < 0 && x.value?.type === "key";
  const options = [
    // Something made in another app: shown, and gone once it is replaced.
    ...(at < 0 && !keys ? [{ id: -1, label: x.shown }] : []),
    ...all.map((c, id) => ({ id, label: c.name })),
    ...(button ? [{ id: SHORTCUT, label: "Keyboard shortcut" }] : []),
  ];
  const pick = (id) => { if (id === SHORTCUT) set({ type: "key", modifiers: 1, key: 6 }); else if (id >= 0) set(all[id].value); };
  if (!button) return choose({ ...base, value: at, options, set: pick });
  const plain = [...s.names.values()].filter((k) => k.code >= 4 && k.code <= 0x65).map((k) => ({ id: k.code, label: k.name, group: k.group }));
  return { ...base, type: "mapping", value: keys ? SHORTCUT : at, options, set: pick, items: !keys ? [] : [
    { id: "hold", type: "actions", label: "Hold together", disabled, actions: hold(HID_MODS, (bit) => x.value.modifiers & both(bit), (bit) => set({ ...x.value, modifiers: x.value.modifiers & both(bit) ? x.value.modifiers & ~both(bit) : x.value.modifiers | bit })) },
    { id: "key", type: "select", label: "Key", value: x.value.key, disabled, options: plain.some((k) => k.id === x.value.key) ? plain : [{ id: x.value.key, label: "Choose a key" }, ...plain], set: (key) => set({ ...x.value, key }) },
  ] };
}

/** Hundreds of keys or lights: pick one, then change it. */
function one(s, id, list) {
  const kind = list[0].kind.type;
  const now = list.find((x) => x.id === s.ui[id]);
  const pick = (to) => { s.ui[id] = to; s.redraw(); };
  if (kind === "color") return [
    { id: "which", type: "select", label: "Light", value: s.ui[id] ?? "", options: [...(now ? [] : [{ id: "", label: "Choose one" }]), ...list.map((x) => ({ id: x.id, label: x.name }))], set: pick },
    now && { ...item(s, now), id: "chosen", label: "Color" },
    now && { id: "all", type: "actions", actions: [{ label: "Use this color for all", disabled: !s.can("settings"), run: () => s.set(...list.map((x) => ({ type: "setting", id: x.id, value: now.value }))) }] },
  ];
  const all = s.now().choices[list[0].kind.list] ?? [];
  const jobOf = (x) => { const at = all.findIndex((c) => equal(c.value, x.value)); return { id: at, label: all[at]?.name ?? x.shown }; };
  const groupOf = new Map([...s.names.values()].map((k) => [k.name, k.group]));
  const changed = new Set(s.diff().map((c) => c.id));
  return [{ id: "keymap", type: "keymap", value: now?.id ?? null, name: now?.name, disabled: !s.can("settings"), keys: list.map((x) => ({ id: x.id, label: x.name })), pick, label: "Pressing this key does",
    job: now && jobOf(now), jobs: all.map((c, n) => ({ id: n, label: c.name, group: groupOf.get(c.name) ?? "Others" })), set: (n) => s.set({ type: "setting", id: now.id, value: all[n].value }),
    changed: list.filter((x) => changed.has(x.id)).map((x) => ({ id: x.id, label: x.name, job: jobOf(x).label })) }];
}

function group(s, id, list) {
  const open = list.filter((x) => x.kind.type !== "text");
  const alike = open.length > MANY && open.every((x) => x.kind.type === open[0].kind.type && x.kind.list === open[0].kind.list && x.kind.type !== "number" && x.kind.type !== "button");
  return alike ? [...one(s, id, open), ...list.filter((x) => x.kind.type === "text").map((x) => item(s, x))] : list.map((x) => item(s, x));
}

/** Facts about the device itself. They go with the firmware and the USB id. */
export const facts = (s) => (s.now().settings ?? []).filter((x) => x.group === "Device").map((x) => item(s, x));

export function tabs(s) {
  const found = new Map(); // tab id -> { label, parts: Map of part -> settings }
  for (const x of s.now().settings ?? []) {
    if (x.group === "Device") continue;
    const { id, label, part } = place(x.group);
    if (!found.has(id)) found.set(id, { label, parts: new Map() });
    const { parts } = found.get(id);
    parts.set(part, [...(parts.get(part) ?? []), x]);
  }
  const rank = ([id]) => { const n = ORDER.indexOf(id); return n < 0 ? 99 : n; };
  return [...found].sort((a, b) => rank(a) - rank(b)).map(([id, { label, parts }]) => tab(id, label, () => {
    const names = [...parts.keys()];
    const part = parts.has(s.ui[`part-${id}`]) ? s.ui[`part-${id}`] : names.find((n) => n.includes("in use")) ?? names[0];
    return [
      names.length > 1 && choose({ id: "part", label: id === "profiles" ? "Profile" : id === "keys" ? "Pressed" : "Group", value: part, options: names.map((n) => ({ id: n, label: n })), set: (n) => { s.ui[`part-${id}`] = n; s.redraw(); } }),
      ...group(s, `one-${id}-${part}`, parts.get(part)),
    ];
  }, () => {
    const mine = new Set([...parts.values()].flat().filter((x) => x.kind.type !== "text").map((x) => x.id));
    return mine.size ? s.undo((c) => c.type === "setting" && mine.has(c.id)) : null;
  }));
}
