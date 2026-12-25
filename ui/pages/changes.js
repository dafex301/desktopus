// Changes to a device: what they do to its state, and when they are written.
// No page access here, so node can test it.

/** One id for each thing that can change. A newer change with the same id replaces the older one. */
export function idOf(c) {
  switch (c.type) {
    case "dpi_stage": return `stage${c.index}`;
    case "stage_color": return `stage${c.index}color`;
    case "stage_enabled": return `stage${c.index}on`;
    case "button": return `button${c.slot}`;
    case "profile": return `profile${c.index}`;
    case "key": return `key${c.layer}.${c.row}.${c.col}`;
    case "setting": return `setting${c.id}`;
    case "macro": return `macro${c.index}`;
    default: return c.type;
  }
}

const at = (list, i, value) => list.map((old, n) => (n === i ? value(old) : old));
/** The state with one change in it. The old state stays as it was. */
export function put(state, change) {
  const { type, ...c } = change;
  const stage = (part) => ({ ...state, dpi: { ...state.dpi, stages: at(state.dpi.stages, c.index, (s) => ({ ...s, ...part })) } });
  switch (type) {
    case "dpi_stage": return stage({ dpi: c.dpi });
    case "stage_color": return stage({ color: c.color });
    case "stage_enabled": return stage({ enabled: c.enabled });
    case "active_stage": return { ...state, dpi: { ...state.dpi, active: c.index } };
    case "button": return { ...state, buttons: state.buttons.map((b) => (b.slot === c.slot ? { ...b, ...c, action: b.code === c.code ? b.action : state.actions.find((a) => a.code === c.code)?.name ?? "" } : b)) };
    case "polling": return { ...state, polling: { ...state.polling, hz: c.hz } };
    case "power": case "lighting": return { ...state, [type]: { ...state[type], ...c } };
    case "light": return { ...state, controller: { ...state.controller, light: c.code } };
    case "profile": return { ...state, controller: { ...state.controller, profiles: at(state.controller.profiles, c.index, (p) => ({ ...p, ...c.profile })) } };
    case "key": return { ...state, keymap: { ...state.keymap, layers: at(state.keymap.layers, c.layer, (l) => at(l, c.row * state.keymap.cols + c.col, () => c.code)) } };
    case "macro": return { ...state, macros: { ...state.macros, slots: at(state.macros.slots, c.index, () => c.value) } };
    case "setting": return { ...state, settings: state.settings.map((s) => (s.id === c.id ? { ...s, value: c.value } : s)) };
    default: throw new Error(`Unknown change ${type}`);
  }
}
export const equal = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** The changes that turn the state `now` back into `then`. */
export function back(now, then) {
  const out = [];
  const add = (differs, change) => differs && out.push(change);
  now.dpi?.stages.forEach((s, index) => {
    const old = then.dpi?.stages[index];
    if (!old) return;
    add(old.dpi !== null && s.dpi !== old.dpi, { type: "dpi_stage", index, dpi: old.dpi });
    add(s.color !== old.color, { type: "stage_color", index, color: old.color });
    add(s.enabled !== old.enabled, { type: "stage_enabled", index, enabled: old.enabled });
  });
  if (now.dpi && then.dpi) add(now.dpi.active !== then.dpi.active, { type: "active_stage", index: then.dpi.active });
  if (now.polling && then.polling) add(now.polling.hz !== then.polling.hz, { type: "polling", hz: then.polling.hz });
  for (const type of ["power", "lighting"]) if (now[type] && then[type]) add(!equal(now[type], then[type]), { type, ...then[type] });
  for (const b of now.buttons ?? []) {
    const old = then.buttons.find((o) => o.slot === b.slot);
    const what = ({ code, modifier, key }) => ({ code, modifier, key });
    if (old) add(!equal(what(b), what(old)), { type: "button", slot: b.slot, ...what(old) });
  }
  if (now.controller && then.controller) {
    add(now.controller.light !== then.controller.light, { type: "light", code: then.controller.light });
    now.controller.profiles.forEach((p, index) => { const old = then.controller.profiles[index]; add(!equal(p, old), { type: "profile", index, profile: old }); });
  }
  now.keymap?.layers.forEach((l, layer) => l.forEach((code, i) => {
    const old = then.keymap?.layers[layer]?.[i];
    add(old !== undefined && code !== old, { type: "key", layer, row: Math.floor(i / now.keymap.cols), col: i % now.keymap.cols, code: old });
  }));
  now.macros?.slots.forEach((m, index) => { const old = then.macros?.slots[index]; add(old && !old.foreign && !equal(m, old), { type: "macro", index, value: old }); });
  const before = new Map((then.settings ?? []).map((s) => [s.id, s]));
  for (const s of now.settings ?? []) {
    const old = before.get(s.id);
    if (s.kind.type !== "text" && old) add(!equal(s.value, old.value), { type: "setting", id: s.id, value: old.value });
  }
  return out;
}

const words = (e) => String(e?.message ?? e);
const SOON = 40;
/** The engine refuses a device that sleeps or is gone before it sends anything, so asking again is safe. */
export const isAway = (e) => /wake|no longer connected/i.test(words(e));

/**
 * Holds changes back until 500 ms after the last one and writes one batch at a time.
 * `write(changes, again)` does it; `again` is true when the device was away the last time.
 * `failed(error)` gets the device's real values back, `done(result)` keeps the new ones.
 * `tell()` runs after every step. A change that is `soon` does not wait for the last one, so a light follows its slider.
 */
export function createQueue({ write, done, failed, tell = () => {}, wait = 500, soon = () => false, retry = (tries) => (tries < 20 ? 1500 : 5000), clock = globalThis }) {
  let waiting = new Map();
  let sending = null;
  let held = false; // another job has the device
  let tries = 0;
  let away = null;
  let timer = null;
  let idle = [];

  const stop = () => { clock.clearTimeout(timer); timer = null; };
  const later = (ms) => { stop(); timer = clock.setTimeout(() => { timer = null; send(); }, ms); };
  const busy = () => !!(waiting.size || sending || held);
  // The last change goes last: two settings can be parts of one value.
  const insert = (map, id, change) => { map.delete(id); map.set(id, change); };
  function settle() {
    tell();
    if (!busy()) { const list = idle; idle = []; for (const f of list) f(); }
  }

  async function send() {
    if (sending || held || !waiting.size) return;
    stop();
    [sending, waiting] = [waiting, new Map()];
    tell();
    try {
      const got = await write([...sending.values()], !!away);
      [sending, away, tries] = [null, null, 0];
      done(got);
    } catch (e) {
      const tried = sending;
      sending = null;
      if (isAway(e)) {
        const newer = waiting;
        waiting = tried;
        for (const [id, c] of newer) insert(waiting, id, c);
        away = words(e);
        later(retry(tries++));
      } else {
        [away, tries] = [null, 0];
        held = true;
        try { await failed(e); } finally { held = false; }
      }
    }
    if (waiting.size && !timer) later(0);
    settle();
  }

  return {
    /** `same`: the device already holds this value. */
    set(change, same = false) {
      const id = idOf(change);
      if (same && !sending?.has(id)) waiting.delete(id);
      else insert(waiting, id, change);
      if (!waiting.size) { stop(); if (!sending) [away, tries] = [null, 0]; }
      else if (!away && soon(change)) timer || later(SOON);
      else if (!away) later(wait);
      settle();
    },
    /** All changes the device does not hold yet, oldest first. */
    get list() { return [...(sending?.values() ?? []), ...waiting.values()]; },
    get busy() { return busy(); },
    get writing() { return !!(sending || held); },
    /** Why the last write has to wait, or null. */
    get away() { return away; },
    /** Writes now. Resolves when nothing is left, which can take until the device wakes up. */
    flush() {
      if (!busy()) return Promise.resolve();
      const all = new Promise((r) => idle.push(r));
      if (!away) send();
      return all;
    },
    /** Runs `job` while nothing is written. When it works, it replaces the changes that were waiting. */
    async alone(job) {
      if (held) throw new Error("Wait until the last change is written.");
      while (sending) await new Promise((r) => clock.setTimeout(r, 50));
      held = true;
      tell();
      try {
        const got = await job();
        waiting.clear();
        stop();
        [away, tries] = [null, 0];
        return got;
      } finally {
        held = false;
        if (waiting.size && !timer) later(0);
        settle();
      }
    },
  };
}

// ---- colours: keyboards store hue and saturation as 0 to 255, brightness separately ----

export function toHex({ hue, saturation }) {
  const f = (n) => { const k = (n + (hue / 255) * 6) % 6; return Math.round(255 * (1 - (saturation / 255) * Math.max(0, Math.min(k, 4 - k, 1)))); };
  return "#" + [f(5), f(3), f(1)].map((v) => v.toString(16).padStart(2, "0")).join("");
}
export function fromHex(hex) {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  const h = !d ? 0 : max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return { hue: Math.round((h / 6) * 255), saturation: Math.round(max ? (d / max) * 255 : 0) };
}

// ---- key codes: QMK stores "Ctrl+C" as one code, the key in the low byte and modifiers above it ----

export const MODS = [["Ctrl", 0x100], ["Shift", 0x200], ["Alt", 0x400], ["Win", 0x800]];
export const isPlain = (code) => code >= 0x04 && code <= 0xa4;
export const modsOf = (code) => (code >= 0x100 && code < 0x1000 && isPlain(code & 0xff) ? code & 0xf00 : 0);
/** `names` is a Map of code -> { name }. */
export function keyName(names, code) {
  const mods = modsOf(code);
  if (mods) return [...MODS.filter(([, bit]) => mods & bit).map(([n]) => n), keyName(names, code & 0xff)].join("+");
  return names.get(code)?.name ?? `0x${code.toString(16).padStart(4, "0")}`;
}

/** DPI values this family of mice can store. */
export function snapDpi(raw, min, max) {
  const v = Math.min(max, Math.max(min, Number(raw) || min));
  const step = v > 10000 ? 100 : 50;
  return Math.min(max, Math.max(min, Math.round(v / step) * step));
}

/** Moves the start (0) or the end (1) of a range to a percentage, and keeps the start below the end. */
export function moveRange(pair, i, percent, max) {
  const out = [...pair];
  out[i] = Math.min(max, Math.max(0, Math.round((percent / 100) * max)));
  if (out[0] >= out[1]) out[i] = i ? out[0] + 1 : out[1] - 1;
  return out;
}
