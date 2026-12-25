// Run with: node --test tests/hid.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { back, createQueue, equal, fromHex, idOf, isAway, keyName, modsOf, moveRange, put, snapDpi, toHex } from "../ui/pages/changes.js";
import { connection, consent, create, kindOf } from "../ui/pages/hid.js";
import { readyLooks } from "../ui/pages/keyboard.js";
import { USAGE, recorder, shown } from "../ui/pages/macros.js";
import { switchStage } from "../ui/pages/mouse.js";
import { heldParts, optionTab } from "../ui/pages/pad.js";
import { choose, curvePath, search, steps, tab } from "../ui/pages/parts.js";
import { fit, place } from "../ui/pages/settings.js";

const turn = () => new Promise((r) => setImmediate(r));
/** Time that only moves when told to. */
function makeClock() {
  let now = 0, n = 0;
  const timers = new Map();
  return {
    setTimeout: (f, ms) => (timers.set(++n, { f, at: now + ms }), n),
    clearTimeout: (id) => timers.delete(id),
    async pass(ms) {
      const end = now + ms;
      for (;;) {
        await turn();
        const next = [...timers].filter(([, t]) => t.at <= end).sort((a, b) => a[1].at - b[1].at)[0];
        if (!next) break;
        timers.delete(next[0]);
        now = next[1].at;
        next[1].f();
      }
      now = end;
      await turn();
    },
  };
}
/** A queue on a device that answers when the test says so. */
function setUp() {
  const clock = makeClock();
  const calls = [];
  const log = { done: [], failed: [], calls };
  const queue = createQueue({ clock, write: (changes, again) => new Promise((yes, no) => calls.push({ changes, again, yes, no })), done: (x) => log.done.push(x), failed: async (e) => { log.failed.push(String(e)); } });
  return { clock, calls, log, queue };
}
const hz = (v) => ({ type: "polling", hz: v });
const stage = (index, dpi) => ({ type: "dpi_stage", index, dpi });
const ASLEEP = "The mouse did not answer. Move it to wake it up, then try again.";

test("rapid changes become one write, 500 ms after the last one", async () => {
  const { clock, calls, queue } = setUp();
  for (let dpi = 100; dpi <= 1000; dpi += 100) { queue.set(stage(0, dpi)); await clock.pass(50); }
  queue.set(hz(500));
  await clock.pass(499);
  assert.equal(calls.length, 0);
  assert.ok(queue.busy);
  await clock.pass(1);
  assert.deepEqual(calls.map((c) => c.changes), [[stage(0, 1000), hz(500)]]);
  calls[0].yes();
  await clock.pass(0);
  assert.equal(queue.busy, false);
  await clock.pass(5000);
  assert.equal(calls.length, 1);
});

test("a change back to what the device holds is not written", async () => {
  const { clock, calls, queue } = setUp();
  queue.set(hz(500));
  queue.set(hz(1000), true);
  assert.equal(queue.busy, false);
  await clock.pass(1000);
  assert.equal(calls.length, 0);
});

test("changes made during a write are kept and follow in one more, never at the same time", async () => {
  const { clock, calls, queue } = setUp();
  queue.set(hz(500));
  await clock.pass(500);
  queue.set(hz(250));
  queue.set(stage(1, 800));
  // The device held 1000 before, but the running write changes that.
  queue.set(hz(1000), true);
  await clock.pass(2000);
  assert.equal(calls.length, 1);
  assert.deepEqual(queue.list, [hz(500), stage(1, 800), hz(1000)]);
  calls[0].yes();
  await clock.pass(0);
  assert.equal(calls.length, 2);
  assert.deepEqual(calls[1].changes, [stage(1, 800), hz(1000)]);
});

test("a refused write is dropped, and what came after it still goes out", async () => {
  const { clock, calls, log, queue } = setUp();
  queue.set(hz(500));
  await clock.pass(500);
  queue.set(stage(0, 900));
  calls[0].no("The mouse kept its old settings");
  await clock.pass(500);
  assert.deepEqual(log.failed, ["The mouse kept its old settings"]);
  assert.deepEqual(calls[1].changes, [stage(0, 900)]);
  calls[1].yes("state");
  await clock.pass(0);
  assert.deepEqual(log.done, ["state"]);
  assert.equal(queue.busy, false);
});

test("a sleeping device gets everything once it wakes up, with the newest values", async () => {
  const { clock, calls, log, queue } = setUp();
  queue.set(hz(500));
  queue.set(stage(0, 900));
  await clock.pass(500);
  assert.equal(calls[0].again, false);
  calls[0].no(ASLEEP);
  await clock.pass(0);
  assert.equal(queue.away, ASLEEP);
  queue.set(hz(125));
  for (let i = 1; i < 30; i++) {
    await clock.pass(i <= 20 ? 1500 : 5000);
    assert.equal(calls.length, i + 1);
    assert.ok(calls[i].again && queue.busy);
    calls[i].no(ASLEEP);
  }
  await clock.pass(5000);
  assert.deepEqual(calls.at(-1).changes, [stage(0, 900), hz(125)]);
  calls.at(-1).yes("state");
  await clock.pass(0);
  assert.deepEqual([queue.away, queue.busy, log.failed.length], [null, false, 0]);
});

test("closing writes at once and resolves when nothing waits", async () => {
  const { clock, calls, queue } = setUp();
  let closed = false;
  queue.set(hz(500));
  queue.flush().then(() => { closed = true; });
  await clock.pass(0);
  assert.equal(calls.length, 1);
  queue.set(hz(250));
  calls[0].yes();
  await clock.pass(100);
  assert.equal(closed, false);
  await clock.pass(500);
  calls[1].yes();
  await clock.pass(0);
  assert.equal(closed, true);
  await queue.flush();
});

test("a restore waits for the running write, and drops waiting changes only when it works", async () => {
  const { clock, calls, queue } = setUp();
  queue.set(hz(500));
  await clock.pass(500);
  queue.set(stage(0, 900));
  let ran = 0;
  const first = queue.alone(async () => { ran++; throw new Error("no"); }).catch((e) => e.message);
  await clock.pass(100);
  assert.equal(ran, 0);
  calls[0].yes();
  await clock.pass(100);
  assert.equal(await first, "no");
  await clock.pass(500);
  assert.deepEqual(calls[1].changes, [stage(0, 900)]);
  calls[1].yes();
  await clock.pass(0);
  queue.set(stage(0, 1000));
  assert.equal(await queue.alone(async () => "restored"), "restored");
  await clock.pass(1000);
  assert.deepEqual([calls.length, queue.busy], [2, false]);
});

const STATE = {
  dpi: { active: 1, min: 50, max: 12000, stages: [{ dpi: 800, enabled: true, color: "#ff0000" }, { dpi: 1600, enabled: true, color: "#00ff00" }, { dpi: 2400, enabled: false, color: "#0000ff" }, { dpi: null, enabled: false, color: "#ffffff" }] },
  polling: { hz: 1000, options: [500, 1000] }, power: { sleep_seconds: 30, debounce_ms: 8 }, lighting: { effect: 1, brightness: 3, speed: 2, hue: 7, saturation: 9 },
  buttons: [{ slot: 4, action: "Back", code: 5, modifier: 0, key: 0 }], actions: [{ code: 5, name: "Back" }, { code: 6, name: "Forward" }],
  keymap: { rows: 2, cols: 2, layers: [[4, 5, 6, 7], [1, 1, 1, 1]] },
  controller: { light: 2, profiles: [{ enabled: false, buttons: null, sticks: null }] },
  settings: [{ id: "/a/0", kind: { type: "color" }, value: "#000000" }, { id: "x", kind: { type: "text" }, value: "y" }],
};
const CHANGES = [stage(0, 900), { type: "stage_color", index: 0, color: "#123456" }, { type: "stage_enabled", index: 2, enabled: true }, { type: "active_stage", index: 0 }, hz(500),
  { type: "power", sleep_seconds: 60, debounce_ms: 8 }, { type: "lighting", effect: 2, brightness: 3, speed: 2, hue: 7, saturation: 9 }, { type: "light", code: 3 },
  { type: "button", slot: 4, code: 6, modifier: 0, key: 0 }, { type: "profile", index: 0, profile: { enabled: true, buttons: [1], sticks: null } }, { type: "key", layer: 1, row: 1, col: 0, code: 9 }, { type: "setting", id: "/a/0", value: "#ffffff" }];

test("every change shows in the state, leaves the old one alone, and can be taken back", () => {
  const before = JSON.stringify(STATE);
  for (const c of CHANGES) {
    const now = put(STATE, c);
    assert.ok(!equal(now, STATE), c.type);
    assert.equal(back(now, STATE).length, 1, c.type);
    assert.ok(equal(put(now, back(now, STATE)[0]), STATE), c.type);
  }
  const all = CHANGES.reduce(put, STATE);
  assert.equal(back(all, STATE).length, CHANGES.length);
  assert.ok(equal(back(all, STATE).reduce(put, all), STATE));
  assert.equal(JSON.stringify(STATE), before);
  assert.deepEqual(back(STATE, STATE), []);
  assert.equal(new Set(CHANGES.map(idOf)).size, CHANGES.length);
});

test("the stage in use hands over before it is switched off", () => {
  assert.deepEqual(switchStage(STATE.dpi, 1, false), [{ type: "active_stage", index: 0 }, { type: "stage_enabled", index: 1, enabled: false }]);
  assert.deepEqual(switchStage(STATE.dpi, 0, false), [{ type: "stage_enabled", index: 0, enabled: false }]);
  assert.deepEqual(switchStage({ active: 0, stages: [{ dpi: 800, enabled: true }, { dpi: null, enabled: true }] }, 0, false), []);
});

test("numbers stay in the range and steps of the device", () => {
  assert.deepEqual([snapDpi("1234", 50, 12000), snapDpi(10040, 50, 12000), snapDpi(99999, 50, 12000), snapDpi("", 100, 12000)], [1250, 10000, 12000, 100]);
  assert.deepEqual(moveRange([0, 128], 0, 50, 128), [64, 128]);
  assert.deepEqual(moveRange([60, 70], 0, 90, 100), [69, 70]);
  assert.deepEqual(moveRange([60, 70], 1, 10, 100), [60, 61]);
  const slider = steps({ value: 90, list: [30, 60, 120], show: (v) => `${v} s`, set: (v) => v });
  assert.deepEqual([slider.value, slider.max, slider.show(2), slider.set(3)], [2, 3, "90 s", 120]);
});

test("colours and key codes", () => {
  for (const hex of ["#ff0000", "#00ff00", "#0000ff", "#ffffff"]) assert.equal(toHex(fromHex(hex)), hex);
  const names = new Map([[6, { name: "C" }], [0x7f09, { name: "Show battery" }]]);
  assert.deepEqual([keyName(names, 0x306), keyName(names, 0x7f09), keyName(names, 0x5300)], ["Ctrl+Shift+C", "Show battery", "0x5300"]);
  assert.deepEqual([modsOf(0x106), modsOf(0x5221), modsOf(6)], [0x100, 0, 0]);
});

test("ready-made looks use the effects and limits of the keyboard", () => {
  const info = { effects: ["Off", "Wave", "Solid"], max_brightness: 9, max_speed: 4 };
  const looks = readyLooks(info, { hue: 5, saturation: 6 });
  assert.deepEqual(looks.map((l) => l.id), ["Warm desk", "Clear white", "Night", "Rainbow", "Battery saver"]);
  assert.ok(looks.every((l) => l.light.effect < 3 && l.light.brightness <= 9 && l.light.speed <= 4));
  assert.deepEqual(looks.at(-1).light, { effect: 0, brightness: 0, speed: 0, hue: 5, saturation: 6 });
});

test("jobs are found by name and group, best match first", () => {
  const jobs = [{ label: "Backspace", group: "Editing" }, { label: "Page back", group: "Media" }, { label: "Back", group: "Media" }];
  assert.deepEqual(search(jobs, " back ").map((j) => j.label), ["Back", "Backspace", "Page back"]);
  assert.deepEqual(search(jobs, "media page").map((j) => j.label), ["Page back"]);
  assert.equal(search(jobs, "").length, 3);
});

test("groups become tabs, and what does not fit goes under More without being built", () => {
  assert.deepEqual([place("Profile 2, in use").part, place("Keys held with the SteelSeries key").part, place("Key colours").label], ["2, in use", "With SteelSeries", "Colors"]);
  let built = 0;
  const make = (id) => tab(id, id, () => { built++; return [{ id }]; });
  assert.deepEqual(fit(["a", "b", "c", "d", "e"].map(make)).map((t) => t.id), ["a", "b", "c", "d", "e"]);
  const many = fit(["a", "b", "c", "d", "e", "f"].map(make));
  assert.deepEqual(many.map((t) => t.id), ["a", "b", "c", "d", "more"]);
  const folds = many[4].items;
  assert.deepEqual([folds.map((f) => f.label), built], [["e", "f"], 0]);
  assert.deepEqual(folds[1].items(), [{ id: "f" }]);
  assert.deepEqual(fit([make("a"), make("a")])[0].items.length, 2);
  assert.equal(choose({ options: Array.from({ length: 6 }, (_, id) => ({ id, label: "x" })) }).type, "select");
});

test("controllers: options find their tab, and a job lights up every button that has it", () => {
  assert.deepEqual(["Swap triggers", "Invert left stick X", "Swap sticks", "Swap left stick and D-pad", "D-pad without diagonals"].map(optionTab), ["triggers", "sticks", "sticks", "buttons", "buttons"]);
  assert.deepEqual([...heldParts({ held: ["A"] }, 4, (i) => ["A", "", "B", "A"][i])], ["0", "3"]);
  assert.equal(heldParts(null, 4, () => "A").size, 0);
  assert.match(curvePath(0.1, 0.9, [[0, 0], [0.4, 0.1], [1, 1]]), /^M0\.0 160\.0L38\.0 160\.0C.*L380\.0 10\.0$/);
});

test("the connection is only named when it is known", () => {
  const d = (x) => ({ key: "1:2", name: "", hint: "", status: "ready", ...x });
  assert.equal(connection(d({ key: "bluetooth:X", status: "bluetooth" })), "Bluetooth");
  assert.equal(connection(d(), "beken-1d57"), "2.4 GHz receiver");
  assert.equal(connection(d({ definition: "perihub-046d-c547-4099" })), "Wireless receiver");
  assert.equal(connection(d({ definition: "perihub-046d-c099" })), "Connected");
  assert.equal(kindOf({ kind: null, name: "WH-1000 Headphones" }), "headset");
  assert.equal(kindOf({ kind: null, name: "Thing" }), "other");
});

// ---- the whole page, on a device made here ----

/** `device` is what a scan finds, `on(command, args)` answers instead of the usual when it returns something. */
function world(device, on = () => undefined) {
  const kept = new Map();
  globalThis.localStorage = { getItem: (k) => kept.get(k) ?? null, setItem: (k, v) => kept.set(k, String(v)) };
  let state = structuredClone(STATE);
  delete state.controller; delete state.keymap; delete state.lighting; delete state.settings;
  const calls = [];
  const toasts = [];
  const usual = {
    scan: () => [device], definition: () => ({ family: "test", mouse_buttons: [{ slot: 4, place: "side_back" }] }), key_names: () => [], read: () => structuredClone(state),
    apply: ({ changes }) => structuredClone((state = changes.reduce(put, state))), unsaved: () => {},
  };
  const invoke = async (command, args) => {
    calls.push([command, structuredClone(args)]);
    const other = on(command, args);
    return other !== undefined ? other : usual[command](args);
  };
  const app = { invoke, toast: (t) => toasts.push(t), refresh: () => hid.list() };
  const hid = create(app);
  const of = (name) => calls.filter(([c]) => c === name).map(([, a]) => a);
  return { hid, calls, toasts, of, view: { redraw() {}, goTab() {}, pick() {} } };
}
const DEVICE = { key: "1:2", name: "Test", vendor: "Maker", kind: "mouse", status: "ready", hint: "", definition: "test", read_tested: true, write_tested: true, untried: ["power"], battery: null };
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const open = async (w) => { const [d] = await w.hid.list(); const page = w.hid.open(d, w.view); await pause(5); return page; };
const item = (page, tabId, id) => page.tabs().find((t) => t.id === tabId).items.find((i) => i.id === id);

test("a change shows at once, is written once, and Undo takes it back", async () => {
  const w = world(DEVICE);
  const page = await open(w);
  item(page, "pointer", "polling").set(500);
  assert.equal(item(page, "pointer", "polling").value, 500);
  assert.deepEqual([w.of("apply").length, w.of("unsaved")], [0, [{ on: true }]]);
  await page.close();
  assert.deepEqual(w.of("apply"), [{ key: "1:2", changes: [hz(500)], definition: "test", acceptUntested: false }]);
  assert.deepEqual(w.of("unsaved"), [{ on: true }, { on: false }]);
  const { reset } = page.tabs()[0];
  assert.deepEqual([reset.label, reset.disabled], ["Undo changes", false]);
  reset.run();
  assert.equal(item(page, "pointer", "polling").value, 1000);
  await page.close();
});

test("settings nobody has tried stay closed until the user agrees", async () => {
  const w = world(DEVICE);
  const page = await open(w);
  assert.equal(item(page, "power", "sleep").disabled, true);
  assert.equal(item(page, "pointer", "polling").disabled, false);
  assert.match(page.notice().text, /^Not tried on this model yet: power\./);
  page.notice().action.run();
  assert.equal(page.notice(), null);
  assert.equal(localStorage.getItem("untested:test"), "yes");
  item(page, "power", "sleep").set(2);
  await page.close();
  assert.equal(w.of("apply")[0].acceptUntested, true);
  assert.match(consent({ write_tested: false, untried: [] }), /^Nobody has tried/);
  assert.equal(consent({ write_tested: true, untried: [] }), null);
});

test("a failed write says so and shows what the device holds", async () => {
  const w = world(DEVICE, (c) => { if (c === "apply") throw "The mouse kept its old settings"; });
  const page = await open(w);
  item(page, "pointer", "polling").set(500);
  await page.close();
  assert.deepEqual(w.toasts, ["The mouse kept its old settings"]);
  assert.equal(item(page, "pointer", "polling").value, 1000);
  assert.deepEqual(w.of("unsaved").at(-1), { on: false });
});

test("a page closed over a sleeping mouse keeps its changes until it wakes up", async () => {
  let asleep = true;
  const w = world(DEVICE, (c) => { if (c === "apply" && asleep) throw ASLEEP; });
  const page = await open(w);
  item(page, "pointer", "polling").set(500);
  const closed = page.close();
  await pause(20);
  assert.equal(w.toasts.length, 1);
  assert.match(w.toasts[0], /asleep/);
  assert.deepEqual(w.of("unsaved"), [{ on: true }]);
  const again = await open(w);
  assert.equal(again.notice().text, "Asleep. Changes apply when it wakes");
  assert.equal(item(again, "pointer", "polling").value, 500);
  asleep = false;
  await closed;
  assert.equal(w.of("apply").length, 2);
  assert.deepEqual(w.of("unsaved").at(-1), { on: false });
  assert.equal(item(again, "pointer", "polling").value, 500);
});

test("changes for one mouse never reach another behind the same receiver", async () => {
  let found = DEVICE;
  const w = world(DEVICE, (c) => { if (c === "apply") throw ASLEEP; if (c === "scan") return [found]; });
  const page = await open(w);
  item(page, "pointer", "polling").set(500);
  found = { ...DEVICE, definition: "other", name: "Other" };
  await page.close();
  assert.equal(w.of("apply").length, 1);
  assert.match(w.toasts.at(-1), /^Another device/);
});

test("a sleeping device keeps the name it had", async () => {
  let found = DEVICE;
  const w = world(DEVICE, (c) => (c === "scan" ? [found] : undefined));
  await w.hid.list();
  found = { ...DEVICE, name: "2.4G Receiver", definition: null, status: "asleep", hint: "Move the mouse to wake it up" };
  const [d] = await w.hid.list();
  assert.deepEqual([d.name, d.quiet, d.connected], ["Test", false, true]);
});

test("only refusals before anything is sent count as asleep", () => {
  assert.ok(isAway(ASLEEP) && isAway(new Error("The device is no longer connected")));
  assert.ok(!isAway("The mouse kept its old settings"));
});

// ---- light that follows a slider, and macros ----

const LIGHT = { effect: 1, brightness: 3, speed: 1, hue: 10, saturation: 255 };
const board = { family: "via", keyboard: { rows: 1, cols: 2, keys: [{ row: 0, col: 0, x: 0, y: 0, w: 1 }], lighting: { effects: ["Off", "Solid"], max_brightness: 9, max_speed: 4 } } };

test("a light follows its slider without being stored, and is stored once when it rests", async () => {
  let state = { firmware: "VIA 11", buttons: [], keymap: { rows: 1, cols: 2, layers: [[4, 5]] }, lighting: LIGHT };
  const w = world({ ...DEVICE, kind: "keyboard" }, (c, a) => {
    if (c === "definition") return board;
    if (c === "read") return structuredClone(state);
    if (c === "apply") return structuredClone((state = a.changes.map((x) => ({ ...x, type: "lighting" })).reduce(put, state)));
  });
  const page = await open(w);
  for (const v of [4, 5, 6, 7]) { item(page, "lighting", "brightness").set(v); await pause(60); }
  const moving = w.of("apply").flatMap((a) => a.changes);
  assert.ok(moving.length >= 2, `${moving.length} writes while it moves`);
  assert.ok(moving.every((c) => c.type === "lighting_preview"));
  await page.close();
  const all = w.of("apply").flatMap((a) => a.changes);
  assert.deepEqual([all.filter((c) => c.type === "lighting").length, all.at(-1)], [1, { type: "lighting", ...LIGHT, brightness: 7 }]);
  await pause(0);
  assert.deepEqual(w.of("unsaved").at(-1), { on: false });
});

test("the last settings show at once, before the device answers", async () => {
  let answer;
  const { controller, keymap, lighting, settings, ...plain } = STATE;
  const w = world(DEVICE, (c) => (c === "last_state" ? structuredClone(plain) : c === "read" ? new Promise((r) => (answer = r)) : undefined));
  const page = await open(w);
  assert.equal(item(page, "pointer", "polling").value, 1000);
  answer({ ...structuredClone(plain), polling: { hz: 500, options: [500, 1000] } });
  await pause(5);
  assert.equal(item(page, "pointer", "polling").value, 500);
  await page.close();
});

test("a recording lets go of every key and keeps pauses only when asked", () => {
  const take = (pauses) => {
    const r = recorder(pauses);
    r.down("ControlLeft", 0); r.down("KeyC", 100); r.down("KeyC", 120); r.up("KeyC", 163); r.down("Nothing", 170); r.up("KeyZ", 180);
    return r.stop();
  };
  const keys = [["down", 0xe0], ["down", 6], ["up", 6], ["up", 0xe0]];
  const steps = take(false);
  assert.deepEqual(steps.filter((s) => s.type !== "wait").map((s) => [s.type, s.key]), keys);
  assert.deepEqual(steps.filter((s) => s.type === "wait").map((s) => s.ms), [20, 20, 20]);
  assert.deepEqual(take(true).filter((s) => s.type === "wait").map((s) => s.ms), [100, 60, 20]);
  const name = (k) => (k === 6 ? "C" : "Ctrl");
  assert.deepEqual(shown(steps, name), ["Ctrl ↓", "C", "Ctrl ↑"]);
  assert.deepEqual(shown([{ type: "text", text: "Hi" }, { type: "wait", ms: 1500 }], name), ['"Hi"', "1.5 s"]);
  assert.equal(new Set(USAGE.values()).size, USAGE.size);
  assert.deepEqual(["KeyA", "KeyZ", "Digit0", "Slash", "F12", "ArrowUp", "NumpadEnter", "Numpad0", "F24", "MetaRight"].map((k) => USAGE.get(k)), [4, 0x1d, 0x27, 0x38, 0x45, 0x52, 0x58, 0x62, 0x73, 0xe7]);
});

test("macros are read only when asked for, and an undo brings the old one back", async () => {
  const none = { name: "", steps: [], mode: 0, times: 0, foreign: false };
  const macros = { slots: [none, none], text: false, repeats: true };
  const { controller, keymap, lighting, settings, ...plain } = structuredClone(STATE);
  let state = { ...plain, macros_unread: true };
  const w = world({ ...DEVICE, untried: [] }, (c, a) => {
    if (c === "read_macros") return structuredClone((state = { ...state, macros_unread: false, macros }));
    if (c === "read") return structuredClone(state);
    if (c === "apply") return structuredClone((state = a.changes.reduce(put, state)));
  });
  const page = await open(w);
  assert.equal(w.of("read_macros").length, 0);
  item(page, "macros", "load").actions[0].run();
  await pause(60);
  const steps = [{ type: "down", key: 4 }, { type: "wait", ms: 20 }, { type: "up", key: 4 }];
  item(page, "macros", "steps0").done(steps);
  assert.deepEqual(item(page, "macros", "which").options.map((o) => o.label), ["Macro 1", "Macro 2 (empty)"]);
  const { reset } = page.tabs().find((t) => t.id === "macros");
  assert.equal(reset.disabled, false);
  await w.hid.list();
  await page.close();
  assert.deepEqual(w.of("apply")[0].changes, [{ type: "macro", index: 0, value: { ...none, steps, times: 1 } }]);
});
