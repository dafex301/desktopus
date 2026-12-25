// A controller: one profile at a time. A part that is not changed (null) follows the
// controller's normal behaviour, and Reset goes back to that.
import { moveRange } from "./changes.js";
import { choose, live, tab } from "./parts.js";
import { rate } from "./mouse.js";

/** What the computer receives for each button without a profile, in button order. */
const FACES = { nintendo: ["B", "A", "Y", "X"], xbox: ["A", "B", "X", "Y"], playstation: ["A", "B", "X", "Y"] };
const USUAL = ["LB", "RB", "LT", "RT", "Left stick click", "Right stick click", "View", "Menu", "", "Home", "D-pad up", "D-pad down", "D-pad left", "D-pad right"];
const EXTRA = 18; // from here on: buttons that do nothing until a profile gives them a job
const TILT = { left: false, button: 0x4000, toggle: false, sensitivity: 10, dead_zone: 40 };
const SIDES = ["left", "right"];
/** The points the controller stores for its own curves, 0 to 1. */
const CURVES = [
  [/^finer/i, [[0, 0], [0.369, 0.09], [0.69, 0.31], [0.91, 0.631], [1, 1]]],
  [/^quicker/i, [[0, 0], [0.157, 0.302], [0.502, 0.502], [0.843, 0.702], [1, 1]]],
];

/** Which tab an option such as "Swap triggers" belongs on. */
export const optionTab = (name) => (/trigger/i.test(name) ? "triggers" : /^invert .*stick|^swap sticks/i.test(name) ? "sticks" : "buttons");
const jobGroup = (name) => (/stick (up|down|left|right)$/.test(name) ? "Move a stick" : name.startsWith("D-pad") ? "D-pad" : "Buttons");

const pad = (s) => s.now().controller;
const index = (s) => (s.ui.profile ??= pad(s).active ?? 0);
const profile = (s) => pad(s).profiles[index(s)];
/** Changing something in a profile also switches that profile on. */
const edit = (s, part) => s.set({ type: "profile", index: index(s), profile: { ...profile(s), enabled: true, ...part } });
/** Settings of a profile that cannot be read cannot be changed. */
const can = (s, feature) => s.can(feature) && (profile(s).enabled || !pad(s).always_on);
const jobs = (s) => profile(s).buttons ?? pad(s).usual_buttons;
const nameOf = (c, code) => c.outputs.find((o) => o.code === code)?.name ?? `0x${code.toString(16)}`;

function which(s) {
  const c = pad(s);
  const n = index(s) + 1;
  return [
    { id: "profile", type: "segmented", label: "Profile", value: index(s), options: c.profiles.map((_, i) => ({ id: i, label: i === c.active ? `${i + 1}, in use` : String(i + 1) })), set: (i) => { s.ui.profile = i; s.redraw(); } },
    c.always_on && !profile(s).enabled && { id: "closed", type: "note", text: `Profile ${n} can only be read while the controller uses it. Switch to it on the controller, then look again under Buttons.` },
  ];
}
function options(s, place) {
  const now = profile(s).options ?? 0;
  const side = s.ui.side ?? "left";
  return pad(s).options.filter((o) => optionTab(o.name) === place && (!/^invert/i.test(o.name) || o.name.includes(` ${side} `))).map((o) => ({
    id: `option${o.code}`, type: "toggle", label: /^invert/i.test(o.name) ? (/ X$/.test(o.name) ? "Invert left and right" : "Invert up and down") : o.name,
    value: !!(now & o.code), disabled: !can(s, "options"), set: () => edit(s, { options: (now ^ o.code) >>> 0 }) }));
}
/** Goes back to the normal behaviour for the parts of one tab. */
function reset(s, name, parts) {
  return () => {
    const p = profile(s);
    const bits = parts.includes("options") ? pad(s).options.filter((o) => optionTab(o.name) === name).reduce((all, o) => all | o.code, 0) : 0;
    const left = ((p.options ?? 0) & ~bits) >>> 0;
    const next = Object.fromEntries(parts.map((k) => [k, k === "options" ? left || (pad(s).always_on ? 0 : null) : null]));
    const usual = parts.every((k) => (k === "options" ? !((p.options ?? 0) & bits) : p[k] == null));
    const free = parts.every((k) => can(s, k));
    // `curves` is missing on controllers that have none.
    return { label: `Reset ${name}`, disabled: usual || !free, run: () => s.set({ type: "profile", index: index(s), profile: { ...p, ...Object.fromEntries(Object.entries(next).filter(([k]) => k in p)) } }) };
  };
}

const range = (s, key, max) => profile(s)[key] ?? { left: [0, max], right: [0, max] };
function rangeSlider(s, key, max, side, i, item) {
  const now = range(s, key, max);
  const percent = Math.round((now[side][i] / max) * 100);
  const [min, most] = i ? [Math.min(50, percent), 100] : [0, Math.max(50, percent)];
  const outer = item.outer; // counted from the edge inwards
  return { id: `${key}-${side}-${i}`, type: "slider", unit: "%", ...item, value: outer ? 100 - percent : percent, min: outer ? 0 : min, max: outer ? 100 - min : most, disabled: !can(s, key),
    set: (v) => edit(s, { [key]: { ...range(s, key, max), [side]: moveRange(range(s, key, max)[side], i, outer ? 100 - v : v, max) } }) };
}

function sticks(s) {
  const c = pad(s);
  const side = (s.ui.side ??= "left");
  const n = SIDES.indexOf(side);
  const [from, to] = range(s, "sticks", c.stick_max)[side].map((v) => v / c.stick_max);
  const curves = profile(s).curves ?? [0, 0];
  const curve = c.curves?.find((o) => o.code === curves[n]);
  return [
    ...which(s),
    { id: "side", type: "segmented", label: "Stick", part: `stick_${side}`, value: side, options: [{ id: "left", label: "Left" }, { id: "right", label: "Right" }], set: (v) => { s.ui.side = v; s.redraw(); } },
    { id: "graph", type: "curve", from, to, points: CURVES.find(([name]) => curve && name.test(curve.name))?.[1] },
    c.curves?.length > 0 && { ...choose({ id: "curve", label: "Response", value: curves[n], options: c.curves.map((o) => ({ id: o.code, label: o.name.replace(/ near the centre$/, ""), note: o.name })), disabled: !can(s, "curves"),
      set: (code) => edit(s, { curves: curves.map((v, i) => (i === n ? code : v)) }) }), note: curve ? "" : "In use now: a curve made in another app." },
    rangeSlider(s, "sticks", c.stick_max, side, 0, { label: "Inner dead zone" }),
    rangeSlider(s, "sticks", c.stick_max, side, 1, { label: "Outer dead zone", outer: true }),
    ...options(s, "sticks"),
  ];
}

function motors(s) {
  // 75 is what the one controller with fixed profiles comes with.
  const now = profile(s).vibration ?? (pad(s).always_on ? [75, 75] : [100, 100]);
  return ["Left motor", "Right motor"].map((label, i) => ({ id: `motor${i}`, type: "slider", label, value: now[i], min: 0, max: 100, unit: "%", disabled: !can(s, "vibration"),
    set: (v) => edit(s, { vibration: now.map((old, k) => (k === i ? v : (profile(s).vibration?.[k] ?? old))) }) }));
}
const triggers = (s) => [...which(s), ...SIDES.flatMap((side) => {
  const name = side === "left" ? "Left" : "Right";
  return [rangeSlider(s, "triggers", pad(s).trigger_max, side, 0, { label: `${name} starts at`, part: `trigger_${side}` }), rangeSlider(s, "triggers", pad(s).trigger_max, side, 1, { label: `${name} full press at` })];
}), ...options(s, "triggers")];

function buttons(s) {
  const c = pad(s);
  const n = index(s);
  const now = jobs(s);
  const disabled = !can(s, "buttons");
  const known = c.outputs.map((o) => ({ id: o.code, label: o.name, group: jobGroup(o.name) })).sort((a, b) => ["Buttons", "D-pad", "Move a stick"].indexOf(a.group) - ["Buttons", "D-pad", "Move a stick"].indexOf(b.group));
  // Buttons on the back come first: they do nothing until they get a job here.
  const order = c.button_names.map((_, i) => i).sort((a, b) => (b >= EXTRA) - (a >= EXTRA) || a - b);
  return [
    { id: "live", type: "node", node: s.live.node },
    ...which(s),
    !c.always_on && { id: "use", type: "toggle", label: `Use profile ${n + 1}`, value: profile(s).enabled, disabled, set: (enabled) => s.set({ type: "profile", index: n, profile: { ...profile(s), enabled } }),
      note: profile(s).enabled && c.active !== n ? "Press the profile button on the controller to switch to it." : "" },
    { id: "active", type: "check", label: "In use now", value: c.active === null ? "Normal" : `Profile ${c.active + 1}`, action: { label: "Look again", disabled: s.queue.busy, run: () => again(s) } },
    ...order.map((i) => ({ id: `button${i}`, type: "mapping", label: c.button_names[i], part: String(i), value: now[i], disabled,
      options: known.some((o) => o.id === now[i]) ? known : [{ id: now[i], label: nameOf(c, now[i]) }, ...known],
      set: (code) => edit(s, { buttons: jobs(s).map((b, k) => (k === i ? code : b)) }) })),
    ...options(s, "buttons"),
    s.now().polling && rate(s),
  ];
}
async function again(s) {
  try {
    const active = await s.invoke("active_profile", { key: s.d.key });
    if (!s.state?.controller) return;
    const news = active !== s.state.controller.active;
    s.state = { ...s.state, controller: { ...s.state.controller, active } };
    if (news && active !== null) s.ui.profile = active;
    // A profile that was closed can be read now.
    if (active !== null && !s.state.controller.profiles[active].enabled && s.state.controller.always_on) s.load();
    s.redraw();
  } catch (e) { s.toast(String(e)); }
}

function motion(s) {
  const g = profile(s).gyro;
  const disabled = !can(s, "gyro");
  const set = (part) => edit(s, { gyro: { ...profile(s).gyro, ...part } });
  const pair = (id, label, value, a, b, go) => ({ id, type: "segmented", label, value, options: [{ id: false, label: a }, { id: true, label: b }], disabled, set: go });
  return [
    ...which(s),
    { id: "gyro", type: "toggle", label: "Aim by tilting", value: !!g, disabled, set: (on) => edit(s, { gyro: on ? TILT : null }) },
    ...(!g ? [] : [
      pair("left", "Tilting moves", g.left, "Right stick", "Left stick", (left) => set({ left })),
      pair("toggle", "Active", g.toggle, "While you hold", "After you press", (toggle) => set({ toggle })),
      choose({ id: "trigger", label: "Button", value: g.button, options: pad(s).gyro_buttons.map((b) => ({ id: b.code, label: b.name })), disabled, set: (button) => set({ button }) }),
      { id: "sensitivity", type: "slider", label: "Sensitivity", value: g.sensitivity, min: 1, max: 10, disabled, set: (sensitivity) => set({ sensitivity }) },
      { id: "dead", type: "slider", label: "Dead zone compensation", value: g.dead_zone, min: 0, max: 100, unit: "%", disabled, set: (dead_zone) => set({ dead_zone }) },
    ]),
  ];
}

const light = (s) => choose({ id: "light", label: "Lights around the sticks", value: pad(s).light, options: pad(s).lights.map((l) => ({ id: l.code, label: l.name })), disabled: !s.can("lights"), set: (code) => s.set({ type: "light", code }) });

/** What the computer gets for button `i` now, in words. */
function sends(s, i) {
  const c = s.state?.controller;
  if (!c) return [...(FACES[look(s)?.labels] ?? FACES.xbox), ...USUAL][i] ?? "";
  const active = c.active === null ? null : c.profiles[c.active];
  return i < c.button_names.length ? nameOf(c, ((active?.enabled && active.buttons) || c.usual_buttons)[i]) : "";
}
const look = (s) => s.about?.controller ?? s.d.look;

export function tabs(s) {
  const c = s.state && pad(s);
  if (!c) return s.d.kind === "controller" && s.d.status === "recognised" ? [tab("buttons", "Buttons", () => [{ id: "live", type: "node", node: s.live.node }])] : [];
  const tilt = c.gyro_buttons.length > 0;
  return [
    tab("sticks", "Sticks", () => sticks(s), reset(s, "sticks", ["sticks", ...(c.curves?.length ? ["curves"] : []), "options"])),
    // Without motion control there is room for vibration on a tab of its own.
    tab("triggers", "Triggers", () => [...triggers(s), ...(tilt ? motors(s) : [])], reset(s, "triggers", ["triggers", ...(tilt ? ["vibration"] : []), "options"]), { azimuth: 2.733, polar: 0.95 }),
    tab("buttons", "Buttons", () => buttons(s), reset(s, "buttons", ["buttons", "options"])),
    tilt ? tab("motion", "Motion", () => motion(s), reset(s, "motion", ["gyro"])) : tab("vibration", "Vibration", () => [...which(s), ...motors(s)], reset(s, "vibration", ["vibration"])),
    c.light !== null && tab("lights", "Lights", () => [light(s)], () => s.undo((x) => x.type === "light")),
  ].filter(Boolean);
}

export function quick(s) {
  const c = s.state && pad(s);
  if (!c) return [];
  return [{ id: "active", type: "text", label: "In use now", value: c.active === null ? "Normal settings" : `Profile ${c.active + 1}` }, c.light !== null && light(s)].filter(Boolean);
}

/** The computer gets the job, not the button, so every button with that job lights up. */
export function heldParts(input, count, jobOf) {
  return new Set(input ? Array.from({ length: count }, (_, i) => i).filter((i) => jobOf(i) && input.held.includes(jobOf(i))).map(String) : []);
}

export function scene(s) {
  const c = s.state?.controller && pad(s);
  const count = c?.button_names.length ?? EXTRA;
  const out = { held: heldParts(s.input, count, (i) => sends(s, i)) };
  const { left, right, triggers: pull } = s.input ?? { left: [0, 0], right: [0, 0], triggers: 0 };
  // Both triggers share one value: left positive, right negative.
  const share = (v) => Math.max(0, v) / 100;
  out.values = { stick_left: left.map((v) => v / 100), stick_right: right.map((v) => v / 100), trigger_left: share(pull), trigger_right: share(-pull) };
  if (!c) {
    out.names = new Map(Array.from({ length: count }, (_, i) => [String(i), sends(s, i)]));
    return out;
  }
  const old = s.base?.controller?.profiles[index(s)]?.buttons ?? c.usual_buttons;
  out.names = new Map(jobs(s).map((code, i) => [String(i), `${c.button_names[i]}: ${nameOf(c, code)}`]));
  out.changed = new Set(jobs(s).flatMap((code, i) => (code !== old[i] ? [String(i)] : [])));
  out.light = c.lights.find((l) => l.code === c.light)?.name ?? null;
  return out;
}

export function onPart(s, part) {
  if (!s.state?.controller) return;
  const [what, side] = part.split("_");
  if (what === "stick") { s.ui.side = side; s.goTo("sticks", "side"); } else if (what === "trigger") s.goTo("triggers", `triggers-${side}-0`);
  else if (Number(part) < pad(s).button_names.length) s.goTo("buttons", `button${part}`);
}
