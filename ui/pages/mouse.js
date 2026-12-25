// A mouse: pointer speed, buttons and power.
import { snapDpi } from "./changes.js";
import { list as macros } from "./macros.js";
import { LIGHT_COLORS, choose, hold, steps, tab } from "./parts.js";

const PLACES = { left: "Left button", right: "Right button", wheel: "Wheel press", side_front: "Side front", side_back: "Side back", top: "DPI button", wheel_up: "Wheel up", wheel_down: "Wheel down" };
const ON_MODEL = new Set(["left", "right", "wheel", "side_front", "side_back", "top"]);
const SHORTCUT = 0x11;
const EMPTY = 0x3c;
const PLAY = 0x12; // its key is the number of a macro, from 1
export const HID_MODS = [["Ctrl", 1], ["Shift", 2], ["Alt", 4], ["Win", 8]];

const chosen = (s) => { const { stages, active } = s.now().dpi; return stages[s.ui.stage]?.dpi != null ? s.ui.stage : active; };
/** Some mice only change the stage in use with their own button. */
const canSwitch = (s) => !s.d.definition?.startsWith("perihub-") || s.now().settings?.some((x) => x.id.startsWith("/mouse/"));

/** Switches a stage on or off. The stage in use cannot go off, so the next one takes over first. */
export function switchStage({ stages, active }, index, enabled) {
  const next = index === active && !enabled ? stages.findIndex((s, i) => i !== index && s.enabled && s.dpi != null) : active;
  if (next < 0) return [];
  return [...(next !== active ? [{ type: "active_stage", index: next }] : []), { type: "stage_enabled", index, enabled }];
}

function pointer(s) {
  const { dpi, polling } = s.now();
  const items = [];
  if (dpi) {
    const index = chosen(s);
    const stages = dpi.stages.map((x, i) => ({ index: i, dpi: x.dpi, color: x.color, on: x.enabled })).filter((x) => x.dpi != null);
    const stage = dpi.stages[index];
    if (stages.length === 1 && s.state.locked?.includes("dpi")) items.push({ id: "dpi", type: "text", label: "Speed", value: `${stages[0].dpi} DPI` });
    else if (stage) {
      items.push({ id: "dpi", type: "dpiStages", label: stages.length > 1 ? "DPI stages" : "", value: index, stages, min: dpi.min, max: dpi.max, disabled: !s.can("dpi"),
        note: stage.dpi > dpi.max ? `Only up to ${dpi.max.toLocaleString("en")} DPI can be changed here.` : "",
        pick: (i) => {
          s.ui.stage = i;
          if (dpi.stages[i].enabled && s.can("dpi") && canSwitch(s)) s.set({ type: "active_stage", index: i });
          s.redraw();
        },
        set: (v) => s.set({ type: "dpi_stage", index, dpi: snapDpi(v, dpi.min, dpi.max) }) });
      // Mice whose stages have no light also cannot leave one out.
      if (stage.color) items.push(
        { id: "on", type: "toggle", label: `Use stage ${index + 1}`, value: stage.enabled, disabled: !s.can("stage_colors") || (stage.enabled && !switchStage(dpi, index, false).length), set: (on) => { s.ui.stage = index; s.set(...switchStage(dpi, index, on)); } },
        { id: "color", type: "lightColor", label: `Light of stage ${index + 1}`, value: stage.color, palette: LIGHT_COLORS, disabled: !s.can("stage_colors") || !stage.enabled, set: (color) => s.set({ type: "stage_color", index, color }) });
    }
  }
  if (polling) items.push(rate(s));
  return items;
}

export function rate(s) {
  const { hz, options } = s.now().polling;
  if (!options.length) return { id: "polling", type: "text", label: "Polling rate", value: `${hz} Hz` };
  return choose({ id: "polling", label: "Polling rate, Hz", value: hz, options: options.map((o) => ({ id: o, label: String(o) })), disabled: !s.can("polling"), set: (v) => s.set({ type: "polling", hz: v }) });
}

function buttons(s) {
  const now = s.now();
  const { buttons: list, actions } = now;
  const placed = s.about?.mouse_buttons ?? [];
  const order = Object.keys(PLACES);
  const place = (b) => placed.find((m) => m.slot === b.slot)?.place;
  const rank = (b) => { const n = order.indexOf(place(b)); return n < 0 ? 99 : n; };
  const disabled = !s.can("mouse_buttons");
  const keys = [...s.names.values()].filter((n) => n.code >= 0x04 && n.code <= 0xa4).map((n) => ({ id: n.code, label: n.name, group: n.group }));
  return list.filter((b) => b.code !== EMPTY).sort((a, b) => rank(a) - rank(b)).map((b) => {
    const at = place(b);
    const set = (part) => { const { code, modifier, key } = { ...b, ...part }; s.set({ type: "button", slot: b.slot, code, modifier: code === SHORTCUT ? modifier : 0, key: code === SHORTCUT || code === PLAY ? key : 0 }); };
    const known = actions.some((a) => a.code === b.code);
    return { id: `button${b.slot}`, type: "mapping", label: PLACES[at] ?? `Button ${b.slot + 1}`, part: ON_MODEL.has(at) ? at : undefined, value: b.code, disabled,
      options: [...(known ? [] : [{ id: b.code, label: b.action }]), ...actions.map((a) => ({ id: a.code, label: a.name }))],
      set: (code) => set(code === SHORTCUT ? { code, modifier: 1, key: 0x06 } : code === PLAY ? { code, key: 1 } : { code }),
      items: b.code === SHORTCUT ? [
        { id: "hold", type: "actions", label: "Hold together", disabled, actions: hold(HID_MODS, (bit) => b.modifier & bit, (bit) => set({ modifier: b.modifier ^ bit })) },
        { id: "key", type: "select", label: "Key", value: b.key, options: keys.some((k) => k.id === b.key) ? keys : [{ id: b.key, label: "Choose a key" }, ...keys], disabled, set: (key) => set({ key }) },
      ] : b.code === PLAY && now.macros ? [{ id: "macro", type: "select", label: "Which one", value: b.key, options: macros(s).map((m) => ({ ...m, id: m.id + 1 })), disabled, set: (key) => set({ key }) }] : [] };
  });
}

const time = (s) => (s < 60 ? `${s} s` : `${s / 60} min`);
function power(s) {
  const now = s.now().power;
  const one = (id, label, key, list, show, note) => steps({ id, label, note, value: now[key], list, show, disabled: !s.can("power"), set: (v) => s.set({ type: "power", ...s.now().power, [key]: v }) });
  return [
    one("sleep", "Sleep after", "sleep_seconds", [30, 60, 120, 180, 300, 600, 900, 1800], time),
    one("delay", "Click delay", "debounce_ms", [4, 6, 8, 10, 12, 16, 20, 30], (v) => `${v} ms`, "Raise it only if one click counts as two."),
  ];
}

const POINTER = new Set(["dpi_stage", "stage_color", "stage_enabled", "active_stage", "polling"]);
export function tabs(s) {
  const now = s.now();
  return [
    (now.dpi || (now.polling && !now.controller)) && tab("pointer", "Pointer", () => pointer(s), () => s.undo((c) => POINTER.has(c.type))),
    now.buttons.length > 0 && tab("buttons", "Buttons", () => buttons(s), () => s.undo((c) => c.type === "button")),
    now.power && tab("power", "Power", () => power(s), () => s.undo((c) => c.type === "power")),
  ].filter(Boolean);
}

export function quick(s) {
  const { dpi, polling } = s.now();
  const stages = dpi?.stages.map((x, index) => ({ ...x, index })).filter((x) => x.enabled && x.dpi != null) ?? [];
  return [
    stages.length > 1 && canSwitch(s) && choose({ id: "stage", label: "DPI", value: dpi.active, options: stages.map((x) => ({ id: x.index, label: String(x.dpi) })), disabled: !s.can("dpi"), set: (index) => s.set({ type: "active_stage", index }) }),
    polling && rate(s),
  ].filter(Boolean);
}

export function scene(s) {
  const { dpi, buttons: list, actions } = s.now();
  const names = new Map();
  const changed = new Set();
  for (const { slot, place } of s.about?.mouse_buttons ?? []) {
    const b = list.find((x) => x.slot === slot);
    if (!b || !ON_MODEL.has(place)) continue;
    names.set(place, `${PLACES[place]}: ${actions.find((a) => a.code === b.code)?.name ?? b.action}`);
    if (s.isChanged("button", (c) => c.slot === slot)) changed.add(place);
  }
  return { names, changed, light: dpi?.stages[chosen(s)]?.color || null };
}

export function onPart(s, part) {
  const slot = s.about?.mouse_buttons?.find((m) => m.place === part)?.slot;
  if (slot !== undefined && s.now().buttons.some((b) => b.slot === slot)) s.goTo("buttons", `button${slot}`);
}
