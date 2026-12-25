// Macros: keys that one key or button plays. They are stored in the device.
import { add, row } from "../controls.js";
import { el } from "../dom.js";
import { choose, tab } from "./parts.js";

/** From the name a browser gives a key to its USB code, by place on the board and not by letter. */
export const USAGE = new Map([
  ...[..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"].map((c, i) => [`Key${c}`, 4 + i]),
  ...[..."1234567890"].map((c, i) => [`Digit${c}`, 0x1e + i]),
  ...["Enter", "Escape", "Backspace", "Tab", "Space", "Minus", "Equal", "BracketLeft", "BracketRight", "Backslash"].map((c, i) => [c, 0x28 + i]),
  ...["Semicolon", "Quote", "Backquote", "Comma", "Period", "Slash", "CapsLock"].map((c, i) => [c, 0x33 + i]),
  ...Array.from({ length: 12 }, (_, i) => [`F${i + 1}`, 0x3a + i]),
  ...["PrintScreen", "ScrollLock", "Pause", "Insert", "Home", "PageUp", "Delete", "End", "PageDown", "ArrowRight", "ArrowLeft", "ArrowDown", "ArrowUp",
    "NumLock", "NumpadDivide", "NumpadMultiply", "NumpadSubtract", "NumpadAdd", "NumpadEnter"].map((c, i) => [c, 0x46 + i]),
  ...[..."1234567890"].map((c, i) => [`Numpad${c}`, 0x59 + i]),
  ["NumpadDecimal", 0x63], ["IntlBackslash", 0x64], ["ContextMenu", 0x65],
  ...Array.from({ length: 12 }, (_, i) => [`F${i + 13}`, 0x68 + i]),
  ...["ControlLeft", "ShiftLeft", "AltLeft", "MetaLeft", "ControlRight", "ShiftRight", "AltRight", "MetaRight"].map((c, i) => [c, 0xe0 + i]),
]);
const CLICKS = ["Left click", "Right click", "Middle click", "Back", "Forward"];
/** A pause between two keys when the real ones are not kept. Shorter ones get lost in some programs. */
const SHORT = 20;
const LONGEST = 5000;

/** Turns key events into steps. Every key that went down also comes up again. */
export function recorder(pauses) {
  const steps = [];
  const held = new Set();
  let last = null;
  const step = (type, key, time) => {
    if (last !== null) steps.push({ type: "wait", ms: pauses ? Math.min(LONGEST, Math.max(10, Math.round((time - last) / 10) * 10)) : SHORT });
    last = time;
    steps.push({ type, key });
  };
  return {
    steps,
    down(code, time) { const key = USAGE.get(code); if (key && !held.has(key)) { held.add(key); step("down", key, time); } },
    up(code, time) { const key = USAGE.get(code); if (held.delete(key)) step("up", key, time); },
    stop() { for (const key of [...held].reverse()) step("up", key, last + SHORT); held.clear(); return steps; },
  };
}

/** The steps in a few words each. A key that goes down and up again is one word. */
export function shown(steps, name) {
  const out = [];
  for (let i = 0; i < steps.length; i++) {
    const s = steps[i];
    if (s.type === "text") out.push(`"${s.text.replaceAll("\n", "⏎").replaceAll("\t", "⇥")}"`);
    else if (s.type === "wait") { if (s.ms >= 50) out.push(s.ms < 1000 ? `${s.ms} ms` : `${s.ms / 1000} s`); }
    else {
      const next = steps[i + 1]?.type === "wait" && steps[i + 1].ms < 200 ? i + 2 : i + 1;
      const tap = s.type === "down" && steps[next]?.type === "up" && steps[next].key === s.key;
      out.push(tap ? name(s.key) : `${name(s.key)} ${s.type === "down" ? "↓" : "↑"}`);
      if (tap) i = next;
    }
  }
  return out;
}

// { label, words: [], pauses, disabled, done(steps), clear? }: records keys until "Stop"
add("recorder", (_, tools) => {
  const base = row(tools);
  const chips = el("div", { class: "chips" });
  const record = el("button", { class: "option primary", onclick: () => (take ? end(true) : begin()) });
  const clear = el("button", { class: "option", onclick: () => tools.item().clear() }, "Clear");
  base.head.after(el("div", { class: "inset recorder" }, chips, el("div", { class: "options" }, record, clear)));
  let take = null;
  const key = (e) => {
    e.preventDefault();
    e.stopPropagation();
    if (!base.node.isConnected) return end(false);
    if (e.repeat) return;
    take[e.type === "keydown" ? "down" : "up"](e.code, e.timeStamp);
    draw();
  };
  const away = () => end(true);
  const name = (k) => tools.item().name(k);
  function begin() {
    take = recorder(tools.item().pauses);
    for (const type of ["keydown", "keyup"]) addEventListener(type, key, true);
    addEventListener("blur", away);
    draw();
  }
  function end(keep) {
    if (!take) return;
    const steps = take.stop();
    take = null;
    for (const type of ["keydown", "keyup"]) removeEventListener(type, key, true);
    removeEventListener("blur", away);
    if (keep && steps.length) tools.item().done(steps);
    draw();
  }
  function draw() {
    const i = tools.item();
    const words = shown(take ? take.steps : i.steps, name);
    const none = take ? "Press the keys now" : i.foreign ? "Made in another app. It stays until you replace it." : "Empty";
    chips.replaceChildren(...(words.length ? words.map((w) => el("b", { class: "chip" }, w)) : [el("span", { class: "note" }, none)]));
    record.textContent = take ? "Stop" : words.length || i.foreign ? "Record again" : "Record";
    record.disabled = !!i.disabled;
    clear.hidden = !!take || !(words.length || i.foreign);
    clear.disabled = !!i.disabled;
  }
  return { node: base.node, close: () => end(false), update: (i) => { base.update(i); draw(); } };
});

const nameOf = (m, i) => m.name || `Macro ${i + 1}`;
/** The macros as choices, for the menus of keys and buttons. */
export const list = (s) => (s.now().macros?.slots ?? []).map((m, i) => ({ id: i, label: `${nameOf(m, i)}${m.steps.length || m.foreign ? "" : " (empty)"}` }));

async function load(s) {
  s.ui.loading = true;
  s.redraw();
  try {
    const got = await s.queue.alone(() => s.invoke("read_macros", { key: s.d.key }));
    s.state = got;
    if (s.base) s.base = { ...s.base, macros: got.macros, macros_unread: false, actions: got.actions };
  } catch (e) { s.toast(String(e?.message ?? e)); }
  s.ui.loading = false;
  s.redraw();
}

function items(s) {
  const { macros } = s.now();
  const mouse = s.d.kind === "mouse";
  if (!macros) return [
    { id: "why", type: "note", text: `Macros play several keys with one ${mouse ? "button" : "key"}. They are stored in the ${mouse ? "mouse, whose pointer can stop for a few seconds while they are read" : "keyboard"}.` },
    { id: "load", type: "actions", actions: [{ label: s.ui.loading ? "Reading…" : "Show macros", primary: true, disabled: s.ui.loading || !s.writable, run: () => load(s) }] },
  ];
  const index = (s.ui.macro = Math.min(s.ui.macro ?? 0, macros.slots.length - 1));
  const now = macros.slots[index];
  const disabled = !s.can("macros");
  const set = (part) => {
    const value = { name: now.name, steps: now.steps, mode: now.mode, times: Math.max(1, now.times), foreign: false, ...part };
    s.set({ type: "macro", index, value: macros.repeats ? value : { ...value, mode: 0, times: 0 } });
  };
  const full = now.steps.length > 0;
  return [
    choose({ id: "which", label: "Macro", value: index, options: list(s), set: (i) => { s.ui.macro = i; s.redraw(); } }),
    { id: `steps${index}`, type: "recorder", label: "Keys", steps: now.steps, foreign: now.foreign, pauses: !!s.ui.pauses, disabled, name: (k) => (k > 0xf0 ? CLICKS[k - 0xf1] ?? "Click" : s.names.get(k)?.name ?? `Key ${k}`),
      done: (steps) => set({ steps }), clear: () => set({ steps: [], name: "" }) },
    { id: "pauses", type: "toggle", label: "Record my pauses too", value: !!s.ui.pauses, disabled, set: (on) => { s.ui.pauses = on; s.redraw(); } },
    macros.text && { id: `text${index}`, type: "entry", label: "Or type a text", placeholder: "Text", most: 200, value: now.steps.length === 1 && now.steps[0].type === "text" ? now.steps[0].text : "", disabled,
      note: "Plain English letters, digits and signs.", action: { label: "Use", run: (text) => set({ steps: [{ type: "text", text }] }) } },
    macros.repeats && full && choose({ id: "mode", label: "Play it", value: now.mode, options: ["A set number of times", "Until another click", "While held"].map((label, id) => ({ id, label })), disabled, set: (mode) => set({ mode }) }),
    macros.repeats && full && now.mode === 0 && { id: "times", type: "slider", label: "Times", value: now.times, min: 1, max: Math.max(20, now.times), disabled, set: (times) => set({ times }) },
    macros.repeats && full && { id: `name${index}`, type: "entry", label: "Name", placeholder: `Macro ${index + 1}`, most: 20, value: now.name, disabled, action: { label: "Save", run: (name) => set({ name }) } },
    { id: "next", type: "note", text: `Choose it for a ${mouse ? "button under Buttons" : "key under Keys"}. Do not store passwords: anyone with the ${mouse ? "mouse" : "keyboard"} can play them.` },
  ];
}

export const tabs = (s) => (s.now().macros || (s.state.macros_unread && s.writable) ? [tab("macros", "Macros", () => items(s), () => s.undo((c) => c.type === "macro"))] : []);
export const quick = () => [];
