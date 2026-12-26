// node --test tests/media.test.mjs
import test from "node:test";
import assert from "node:assert/strict";

const store = new Map();
globalThis.localStorage = { getItem: (k) => store.get(k) ?? null, setItem: (k, v) => store.set(k, String(v)) };
globalThis.document = Object.assign(new EventTarget(), { hidden: false, querySelector: () => null });
globalThis.addEventListener ??= () => {};
globalThis.removeEventListener ??= () => {};
const { latest } = await import("../ui/pages/latest.js");
const { names, made, isHeadset } = await import("../ui/pages/names.js");
const monitor = await import("../ui/pages/monitor.js");
const sound = await import("../ui/pages/sound.js");
const studio = await import("../ui/pages/studio.js");

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const until = async (f) => { for (let i = 0; i < 300; i++) { if (f()) return; await wait(5); } assert.fail(`never: ${f}`); };

test("only the newest value is sent, one write at a time", async () => {
  const q = latest({ first: 5, gap: 5 });
  const sent = [];
  const told = [];
  let busy = 0;
  const put = (id, v) => q.put(id, { run: async () => { assert.equal(++busy, 1); await wait(15); busy--; sent.push([id, v]); return v; }, done: (out, newest) => told.push([out, newest]) });
  for (let v = 0; v < 20; v++) put("a", v);
  put("b", 1);
  await until(() => busy);
  put("a", 20);
  put("a", 21);
  await q.idle();
  assert.deepEqual(sent, [["a", 19], ["b", 1], ["a", 21]]);
  assert.deepEqual(told[0], [19, false]);
  assert.deepEqual(told.at(-1), [21, true]);
});

test("a failure does not hold up the rest, and the queue starts again later", async () => {
  const q = latest({ first: 0, gap: 0 });
  const seen = [];
  q.put("a", { run: async () => { throw "no"; }, failed: (e, newest) => seen.push(e, newest) });
  q.put("b", { run: async () => 1, done: (v) => seen.push(v) });
  await q.idle();
  q.put("b", { run: async () => 2, done: (v) => seen.push(v) });
  q.put("x c", { run: async () => seen.push("cleared") });
  q.clear("x ");
  await q.idle();
  assert.deepEqual(seen, ["no", true, 1, 2]);
});

test("names people know", () => {
  assert.deepEqual(names("Speakers (2- Focusrite USB Audio)"), { title: "Focusrite USB Audio", detail: "Speakers" });
  assert.equal(names("DELL U2720Q (NVIDIA High Definition Audio)").title, "DELL U2720Q");
  assert.equal(names("Webcam").title, "Webcam");
  assert.ok(made("OBS Virtual Camera") && !made("StreamCam"));
  assert.ok(isHeadset("Headphones (X)") && !isHeadset("Speakers (X)"));
});

/** An app whose commands are functions here, and which writes down every call. */
function fake(commands) {
  const calls = [], toasts = [];
  const app = { calls, toasts, el: null, refresh() {}, listen() {}, toast: (t) => toasts.push(t),
    async invoke(name, args) { calls.push([name, structuredClone(args)]); await wait(1); return structuredClone(await commands[name](args ?? {})); } };
  return app;
}
const items = (page, tab) => page.tabs().find((t) => t.id === tab)?.items.flat().filter(Boolean) ?? [];
const item = (page, tab, id) => items(page, tab).find((i) => i.id === id);

async function monitorPage(more = {}) {
  const now = { brightness: 50, contrast: 40 };
  const state = () => ({ saved_at: null, settings: Object.entries(now).map(([feature, value]) => ({ feature, value, min: 0, max: 100, options: [] })) });
  const app = fake({
    monitor_list: () => [{ key: "a", name: "A", connection: "HDMI", hdr: false, built_in: false, in_use: true }],
    monitor_read: state,
    monitor_scenes: () => [],
    monitor_set: ({ feature, value }) => { now[feature] = value; return { value, blocked: false }; },
    monitor_apply: ({ values }) => { Object.assign(now, values); return { state: state(), blocked: [] }; },
    ...more,
  });
  const source = monitor.create(app);
  const [device] = await source.list();
  const page = source.open(device, { redraw() {} });
  await until(() => item(page, "picture", "brightness"));
  return { app, page, now, value: (id) => item(page, "picture", id).value, move: (id, v) => item(page, "picture", id).set(v) };
}

test("a monitor slider shows every value but sends few", async () => {
  const { app, now, value, move } = await monitorPage();
  for (let v = 51; v <= 90; v++) { move("brightness", v); assert.equal(value("brightness"), v); }
  move("contrast", 10);
  await until(() => now.contrast === 10);
  assert.deepEqual(app.calls.filter(([n]) => n === "monitor_set").map(([, a]) => a.value), [90, 10]);
});

test("HDR turns off from the page, and the settings are read again", async () => {
  let on = true;
  const list = () => [{ key: "a", name: "A", connection: "HDMI", hdr: on, hdr_ready: true, built_in: false, in_use: true }];
  const { app, page, now } = await monitorPage({ monitor_list: list, monitor_hdr: (a) => { on = a.on; now.brightness = 77; return list(); } });
  assert.equal(item(page, "picture", "hdr").value, true);
  assert.equal(page.notice().action.label, "Turn HDR off");
  await page.notice().action.run();
  assert.deepEqual(app.calls.find(([n]) => n === "monitor_hdr")[1], { key: "a", on: false });
  assert.equal(page.notice(), null);
  assert.equal(item(page, "picture", "hdr").value, false);
  assert.equal(item(page, "picture", "brightness").value, 77);
});

test("a failed monitor write goes back to what the monitor holds", async () => {
  const { app, page, value, move } = await monitorPage({ monitor_set() { throw "The monitor does not answer"; } });
  move("brightness", 80);
  await until(() => app.toasts.length);
  assert.equal(value("brightness"), 50);
  assert.deepEqual(app.toasts, ["The monitor does not answer"]);
  await until(() => app.calls.filter(([n]) => n === "monitor_read").length === 2);
  page.close();
});

test("a value the monitor keeps is shown with the reason", async () => {
  const { page, value, move } = await monitorPage({ monitor_set: () => ({ value: 40, blocked: true }) });
  move("contrast", 90);
  await until(() => item(page, "picture", "contrast").note);
  assert.equal(value("contrast"), 40);
  assert.match(item(page, "picture", "contrast").note, /kept 40%/);
});

test("leaving in the middle of Show before brings the user's values back", async () => {
  const { app, page, now, move } = await monitorPage();
  move("brightness", 70);
  await until(() => now.brightness === 70);
  item(page, "picture", "compare").actions[0].run();
  page.close();
  await until(() => app.calls.filter(([n]) => n === "monitor_apply").length === 2);
  await until(() => now.brightness === 70);
  assert.equal(app.calls.findLast(([n]) => n === "monitor_apply")[1].values.brightness, 70);
});

test("a comparison ends when the page closes or the sound changes", async () => {
  const flat = { name: "Flat", note: "", bands: [{ on: true, kind: "peak", freq: 1000, gain: 3, q: 1 }], preamp: 0, bass: 0, treble: 0 };
  const app = fake({
    sound_state: () => ({ supported: true, folder: "x", active: "renamed", has_peace: false, has_more: false, can_undo: true, outputs: [{ id: "o", name: "Speakers (X)", default: true, attached: "yes", volume: 50, muted: false }], settings: { outputs: {}, presets: [] }, ready_made: [flat], peace_presets: [] }),
    sound_save() {}, sound_compare: () => [0, -3], sound_compare_end() {},
  });
  const source = sound.create(app);
  const [device] = await source.list();
  assert.equal(device.kind, "speaker");
  const page = source.open(device, { redraw() {} });
  await until(() => items(page, "compare").length);
  const listen = () => item(page, "compare", "listen").actions;
  listen()[0].run();
  await until(() => listen()[0].pressed);
  item(page, "equalizer", "bass").set(4);
  assert.equal(listen()[0].pressed, false);
  await until(() => app.calls.at(-1)[0] === "sound_save");
  assert.equal(app.calls.at(-1)[1].tuning.preset.bass, 4);
  // Saving a moment before comparing has to come first.
  item(page, "equalizer", "bass").set(5);
  listen()[1].run();
  await until(() => listen()[1].pressed);
  assert.deepEqual(app.calls.slice(-2).map(([n]) => n), ["sound_save", "sound_compare"]);
  page.close();
  await until(() => app.calls.at(-1)[0] === "sound_compare_end");
});

test("a microphone page only reads until something is moved", async () => {
  const app = fake({ studio_devices: () => [{ key: "microphone:1", name: "Desktop Microphone (Mini)", kind: "microphone", hardware: true }, { key: "camera:1", name: "OBS Virtual Camera", kind: "camera", hardware: true }],
    microphone_read: () => ({ percent: 70, muted: false, saved: false }), microphone_set: (a) => ({ percent: a.percent, muted: a.muted, saved: true }) });
  const source = studio.create(app);
  const [mic, camera] = await source.list();
  assert.deepEqual([mic.kind, mic.name, mic.quiet, camera.kind, camera.quiet], ["mic", "Mini", false, "webcam", true]);
  const page = source.open(mic, { redraw() {}, quick: true });
  await until(() => page.quick().length === 2);
  assert.deepEqual(app.calls.map(([n]) => n), ["studio_devices", "microphone_read"]);
  page.quick()[0].commit(60);
  page.quick()[1].set(true);
  await until(() => app.calls.at(-1)[0] === "microphone_set");
  assert.deepEqual(app.calls.at(-1)[1], { key: "microphone:1", percent: 60, muted: true });
  // The gate must close below the point where it opens.
  item(page, "effects", "gate").set(true);
  item(page, "effects", "gate").items[1].set(-10);
  assert.equal(item(page, "effects", "gate").items[1].value, item(page, "effects", "gate").items[0].value);
});
