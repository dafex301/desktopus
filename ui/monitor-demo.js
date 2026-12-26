// Two made-up monitors for ui/demo.js. The second one holds its contrast in
// place, and a third is connected but not in use.
const range = (feature, value, max = 100, min = 0) => ({ feature, value, min, max, options: [] });
const pick = (feature, value, options) => ({ feature, value, min: 0, max: 20, options: options.map(([value, name]) => ({ value, name })) });
const INPUTS = [[15, "DisplayPort 1"], [17, "HDMI 1"]];
const make = () => [
  pick("preset", 5, [[1, "sRGB"], [5, "6500 K, normal"], [6, "7500 K"], [8, "9300 K, cool"], [11, "User 1"]]),
  range("brightness", 80), range("contrast", 50, 100, 20), range("red", 50, 100, 20), range("green", 44, 100, 20), range("blue", 41, 100, 20),
  range("sharpness", 50), range("volume", 50), pick("mute", 2, [[1, "Muted"], [2, "Sound on"]]), pick("input", 15, INPUTS)];
const monitors = [
  { key: "demo-1", name: "Demo 27", connection: "DisplayPort", hdr: false, built_in: false, in_use: true },
  { key: "demo-2", name: "Demo 24 HDR", connection: "HDMI", hdr: true, hdr_ready: true, built_in: false, in_use: true },
  { key: "demo-3", name: "Demo spare", connection: "HDMI", hdr: false, built_in: false, in_use: false },
];
const states = { "demo-1": { settings: make(), saved_at: null }, "demo-2": { settings: make().filter((s) => s.feature !== "volume" && s.feature !== "mute"), saved_at: null } };
const originals = structuredClone(states);
const ready = [["Day", "Bright, your own colors", 80, [100, 100, 100]], ["Night", "Dim and warm", 15, [100, 86, 68]], ["Movie", "Softer in a dark room", 40, [100, 100, 100]], ["Gaming", "Bright, easier to see detail", 90, [100, 100, 100]], ["Reading", "Calm and slightly warm", 45, [100, 95, 86]]];
let scenes = ready.map(([name, why, brightness, tint]) => ({ name, why, own: false, percent: { brightness }, tint, preset: null }));

const setting = (key, feature) => states[key].settings.find((s) => s.feature === feature);
function set(key, feature, value) {
  const s = setting(key, feature);
  const held = key === "demo-2" && feature === "contrast" && value !== s.value;
  if (!held) s.value = value;
  states[key].saved_at ??= Date.now();
  return { value: s.value, blocked: held };
}
function apply(key, values) {
  const blocked = Object.entries(values).filter(([f, v]) => setting(key, f) && set(key, f, v).blocked).map(([f]) => f);
  return { state: structuredClone(states[key]), blocked };
}
const all = (settings) => Object.fromEntries(settings.filter((s) => s.feature !== "input").map((s) => [s.feature, s.value]));

/** `emit` sends an event to the page, as the app does. */
export function monitorCalls(emit) {
  let waiting = null;
  return {
    monitor_list: () => structuredClone(monitors),
    monitor_hdr: ({ key, on }) => { monitors.find((m) => m.key === key).hdr = on; return structuredClone(monitors); },
    monitor_read: ({ key }) => {
      if (!states[key]) throw "This monitor is connected, but your computer is not showing a picture on it, so it cannot be reached. Extend or duplicate the desktop to it in the display settings, then come back.";
      return structuredClone(states[key]);
    },
    monitor_set: ({ key, feature, value }) => set(key, feature, value),
    monitor_apply: ({ key, values }) => apply(key, values),
    monitor_restore: ({ key }) => apply(key, all(originals[key].settings)),
    monitor_brightness_everywhere: ({ percent }) => Object.keys(states).map((key) => ({ key, outcome: set(key, "brightness", percent), problem: null })),
    monitor_scenes: () => scenes,
    monitor_scene: ({ key, name }) => {
      const s = scenes.find((s) => s.name === name);
      if (s.own) return apply(key, s.values);
      const gain = (feature, i) => [feature, Math.round((originals[key].settings.find((s) => s.feature === feature).value * s.tint[i]) / 100)];
      return apply(key, { brightness: s.percent.brightness, ...Object.fromEntries(["red", "green", "blue"].map(gain)) });
    },
    monitor_save_scene: ({ key, name }) => (scenes = [...scenes.filter((s) => s.name !== name.trim()), { name: name.trim(), why: "Your own", own: true, tint: null, preset: null, values: all(states[key].settings), percent: Object.fromEntries(["brightness", "contrast", "red", "green", "blue"].map((f) => [f, setting(key, f).value])) }]),
    monitor_remove_scene: ({ name }) => (scenes = scenes.filter((s) => s.name !== name)),
    monitor_switch_input: ({ key, value }) => {
      const [id, old] = [Date.now(), setting(key, "input").value];
      set(key, "input", value);
      waiting = id;
      setTimeout(() => {
        if (waiting !== id) return;
        waiting = null;
        set(key, "input", old);
        emit("monitor-input", "Nobody confirmed the new input, so Desktopus switched back.");
      }, 15000);
      return id;
    },
    monitor_keep_input: ({ id }) => { const kept = waiting === id; if (kept) waiting = null; return kept; },
  };
}
