// Stands in for the app when ui/index.html is opened in a normal browser, so the
// interface can be worked on without a device. The app never loads this file.
import { monitorCalls } from "./monitor-demo.js";
import { calls as sound } from "./sound-demo.js";
import { studioCalls } from "./studio-demo.js";
import { put } from "./pages/changes.js";
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const base = { hint: "", definition: null, read_tested: true, write_tested: true, untried: [], battery: null };
const devices = [
  { ...base, key: "1d57:fa60", name: "Ignix F7", vendor: "VortexSeries", kind: "mouse", status: "ready", definition: "mouse", untried: ["mouse_buttons", "power", "stage_colors"], hint: "The original F7, not the V2 or Pro.", battery: { percent: 79, charging: false } },
  { ...base, key: "320f:5088", name: "Rainy 75", vendor: "WOBKEY", kind: "keyboard", status: "ready", definition: "keyboard", hint: "Other products use the same USB id, so check that the name is right." },
  { ...base, key: "2dc8:310b", name: "Ultimate 2 Bluetooth", vendor: "8BitDo", kind: "controller", status: "ready", definition: "pad", untried: ["triggers", "vibration", "options", "gyro"], hint: "A profile starts working after you press the profile button, in the middle at the bottom of the controller." },
  { ...base, key: "bluetooth:Demo Headset", name: "Demo Headset", vendor: "", kind: null, status: "bluetooth", hint: "Connected over Bluetooth, so Desktopus shows its battery only.", battery: { percent: 15, charging: false } },
  { ...base, key: "3537:1053", name: "Cyclone 2", vendor: "GameSir", kind: "controller", status: "ready", definition: "cyclone", write_tested: false, hint: "Works on the cable and on its receiver." },
  { ...base, key: "054c:0ce6", name: "DualSense", vendor: "Sony", kind: "controller", status: "recognised", look: { sticks: "symmetric", labels: "playstation" }, hint: "Live view only: the buttons and sticks work, but Desktopus cannot change the settings of this controller." },
  { ...base, key: "2dc8:0000", name: "Ultimate 2 Bluetooth on its receiver", vendor: "8BitDo", kind: "controller", status: "recognised", definition: "pad", hint: "Connected over 2.4 GHz. The buttons and sticks work. To change settings, connect the controller with a USB cable; a charging dock does not count." },
  { ...base, key: "demo:pad1", name: "Offset pad", vendor: "Demo", kind: "controller", status: "recognised", definition: "offset", hint: "" },
  { ...base, key: "demo:pad2", name: "Symmetric pad", vendor: "Demo", kind: "controller", status: "recognised", definition: "symmetric", hint: "" },
  { ...base, key: "046d:c099", name: "Profile mouse", vendor: "Demo", kind: "mouse", status: "ready", definition: "perihub-046d-c099", write_tested: false, hint: "Support comes from PeriHub, where it counts as experimental." },
  { ...base, key: "1b1c:1b55", name: "Many keys", vendor: "Demo", kind: "keyboard", status: "ready", definition: "perihub-1b1c-1b55", hint: "Support comes from PeriHub, where someone tested it on the real device." },
  { ...base, key: "1b1c:1bdc", name: "Read only mouse", vendor: "Demo", kind: "mouse", status: "read_only", definition: "perihub-1b1c-1bdc-1b9b", write_tested: false, hint: "Support comes from PeriHub, which only reads this model.", battery: { percent: 34, charging: true } },
  { ...base, key: "demo:mouse", name: "Plain mouse", vendor: "Demo", kind: "mouse", status: "ready", definition: "plainMouse" },
  { ...base, key: "demo:keyboard", name: "Plain keyboard", vendor: "Demo", kind: "keyboard", status: "ready", definition: "plainKeyboard" },
  { ...base, key: "demo:sleeper", name: "Sleepy mouse", vendor: "Demo", kind: "mouse", status: "ready", definition: "plainMouse" },
  { ...base, key: "demo:stubborn", name: "Stubborn mouse", vendor: "Demo", kind: "mouse", status: "ready", definition: "plainMouse" },
  { ...base, key: "demo:via", name: "Unknown keyboard", vendor: "Demo", kind: "keyboard", status: "needs_layout", hint: "This keyboard supports VIA 12. Import its VIA JSON file to change keys." },
  { ...base, key: "ffff:0001", name: "Example Microphone", vendor: "", kind: null, status: "unknown", hint: "Has a private settings channel that Desktopus does not know yet. Save a device report to get it added." },
];
/** Test pages can put a device to sleep: demoSleep("demo:mouse"), and wake it: demoSleep("demo:mouse", false). */
const asleep = new Set(["demo:sleeper"]);
window.demoSleep = (key, on = true) => (on ? asleep.add(key) : asleep.delete(key));
setTimeout(() => asleep.delete("demo:sleeper"), 12000);
const awake = (key) => { if (asleep.has(key)) throw "The mouse did not answer. Move it to wake it up, then try again."; };
const found = (d) => (asleep.has(d.key) ? { ...base, key: d.key, name: "2.4G Receiver", vendor: "", kind: d.kind, status: "asleep", write_tested: false, hint: "Move the mouse to wake it up, then scan again." } : d);
const LISTS = [["Letters", 0x04, "A B C D E F G H I J K L M N O P Q R S T U V W X Y Z"], ["Numbers", 0x1e, "1 2 3 4 5 6 7 8 9 0"], ["Editing", 0x28, "Enter Esc Backspace Tab Space - = [ ] \\ # ; ' ` , . / Caps"], ["Function", 0x3a, "F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12"], ["Navigation", 0x46, "PrtSc ScrLk Pause Insert Home PgUp Delete End PgDn Right Left Down Up"], ["Function", 0x68, "F13 F14 F15 F16 F17 F18 F19 F20 F21 F22 F23 F24"], ["Lighting", 0x7820, "Light Mode+ Mode- Hue+ Hue- Sat+ Sat- Bright+ Bright- Speed+ Speed-"], ["Media", 0xa8, "Mute Vol+ Vol- Next Previous Stop Play"], ["Modifiers", 0xe0, "Ctrl Shift Alt Win RCtrl RShift RAlt RWin"]];
const names = [{ code: 0, name: "None", group: "Special" }, { code: 1, name: "Pass through", group: "Special" }, { code: 0x5221, name: "Hold layer 1", group: "Special" },
  ...LISTS.flatMap(([group, first, text]) => text.split(" ").map((name, i) => ({ code: first + i, name, group })))];
const colors = ["#ff0000", "#00ff00", "#0000ff", "#ffff00", "#00ffff", "#ff00ff", "#ff4000", "#ffffff"];
const ROWS = ["Esc F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 Delete Home", "` 1 2 3 4 5 6 7 8 9 0 - = Backspace PgUp", "Tab Q W E R T Y U I O P [ ] \\ PgDn", "Caps A S D F G H J K L ; ' _ Enter _ End", "Shift _ Z X C V B N M , . / _ RShift Up", "Ctrl Win Alt _ _ _ _ _ Space _ RAlt Hold+layer+1 _ Left Down Right"];
const first = Array(128).fill(0);
ROWS.forEach((r, row) => r.split(" ").forEach((n, col) => { first[row * 16 + col] = names.find((k) => k.name === n.replaceAll("+", " ") || k.name === n)?.code ?? 0; }));
first[2 * 16 + 14] = 0; first[3 * 16 + 14] = 0x4e; // this board wires PgDn to row 3
const states = {
  "2dc8:310b": { firmware: "2.01", dpi: null, polling: null, buttons: [], keymap: null, controller: {"profiles":[{"enabled":false,"buttons":null,"sticks":null,"triggers":null,"vibration":null,"options":null,"gyro":null},{"enabled":false,"buttons":null,"sticks":null,"triggers":null,"vibration":null,"options":null,"gyro":null},{"enabled":false,"buttons":null,"sticks":null,"triggers":null,"vibration":null,"options":null,"gyro":null}],"active":null,"always_on":false,"curves":[],"button_names":["A","B","X","Y","L","R","ZL","ZR","Left stick","Right stick","Minus","Plus","Star","Home","Up","Down","Left","Right","Back right","Back left","L4","R4"],"usual_buttons":[4096,8192,32,16,1024,2048,16384,32768,2,4,8,1,65536,131072,512,256,128,64,0,0,0,0],"outputs":[{"code":0,"name":"Nothing"},{"code":8192,"name":"A"},{"code":4096,"name":"B"},{"code":16,"name":"X"},{"code":32,"name":"Y"},{"code":1024,"name":"LB"},{"code":2048,"name":"RB"},{"code":16384,"name":"LT"},{"code":32768,"name":"RT"},{"code":2,"name":"Left stick click"},{"code":4,"name":"Right stick click"},{"code":8,"name":"View"},{"code":1,"name":"Menu"},{"code":131072,"name":"Home"},{"code":512,"name":"D-pad up"},{"code":256,"name":"D-pad down"},{"code":128,"name":"D-pad left"},{"code":64,"name":"D-pad right"},{"code":134217744,"name":"Left stick up"},{"code":134217760,"name":"Left stick down"},{"code":134217792,"name":"Left stick left"},{"code":134217856,"name":"Left stick right"},{"code":134217729,"name":"Right stick up"},{"code":134217730,"name":"Right stick down"},{"code":134217732,"name":"Right stick left"},{"code":134217736,"name":"Right stick right"},{"code":4194304,"name":"Screenshot"},{"code":65536,"name":"Star button"}],"options":[{"code":1,"name":"Invert left stick X"},{"code":2,"name":"Invert left stick Y"},{"code":4,"name":"Invert right stick X"},{"code":8,"name":"Invert right stick Y"},{"code":16,"name":"Swap sticks"},{"code":128,"name":"Swap triggers"},{"code":256,"name":"Swap left stick and D-pad"}],"light":3,"lights":[{"code":2,"name":"Light tracing"},{"code":3,"name":"Fire ring"},{"code":4,"name":"Rainbow or custom"},{"code":5,"name":"Off"}],"gyro_buttons":[{"code":16384,"name":"ZL"},{"code":32768,"name":"ZR"}],"stick_max":128,"trigger_max":255} },
  "1d57:fa60": { firmware: "1.13", polling: { hz: 1000, options: [125, 250, 500, 1000] }, keymap: null,
    dpi: { active: 2, min: 50, max: 12000, stages: [800, 1600, 2400, 3200, 8000, 24000, null, null].map((dpi, i) => ({ dpi, enabled: i < 6, color: colors[i] })) },
    power: { sleep_seconds: 30, debounce_ms: 8 },
    actions: [[2, "Left click"], [3, "Right click"], [4, "Middle click"], [5, "Back"], [6, "Forward"], [9, "Scroll up"], [10, "Scroll down"], [13, "Next DPI stage"], [17, "Keyboard shortcut"], [24, "Play or pause"], [1, "Nothing"]].map(([code, name]) => ({ code, name })),
    buttons: [[0, 2, "Left click"], [1, 3, "Right click"], [2, 4, "Middle click"], [3, 13, "Next DPI stage"], [4, 5, "Back"], [5, 6, "Forward"], [16, 10, "Scroll down"], [17, 9, "Scroll up"]].map(([slot, code, action]) => ({ slot, code, action, modifier: 0, key: 0 })) },
  "320f:5088": { firmware: "VIA 11", dpi: null, polling: null, buttons: [], lighting: { effect: 4, brightness: 3, speed: 0, hue: 7, saturation: 0 }, keymap: { rows: 8, cols: 16, layers: [first, Array(128).fill(1), Array(128).fill(1), Array(128).fill(1)] } },
};
{
  const pad = states["2dc8:310b"].controller;
  const profile = { enabled: true, buttons: null, sticks: { left: [10, 100], right: [10, 100] }, triggers: { left: [5, 95], right: [5, 95] }, vibration: [75, 75], options: 0, gyro: null, curves: [0, 3] };
  const jobs = ["A", "B", "X", "Y", ...pad.outputs.slice(5, 13).map((o) => o.name), "Screenshot", "Home", "D-pad up", "D-pad down", "D-pad left", "D-pad right", "Nothing", "Nothing"];
  states["3537:1053"] = { firmware: "3.5.2", battery: { percent: 64, charging: true }, dpi: null, polling: { hz: 1000, options: [250, 500, 1000] }, buttons: [], keymap: null, controller: { ...pad, always_on: true, active: 0,
    profiles: [profile, profile, { ...profile, enabled: false }, profile], button_names: ["A", "B", "X", "Y", "LB", "RB", "LT", "RT", "Left stick", "Right stick", "View", "Menu", "Capture", "Home", "Up", "Down", "Left", "Right", "R4", "L4"],
    usual_buttons: jobs.map((n) => pad.outputs.find((o) => o.name === n).code), stick_max: 100, trigger_max: 100, gyro_buttons: [], light: 0, lights: [1, 2, 3, 4].map((n, code) => ({ code, name: `Effect ${n}` })),
    curves: ["Straight", "Finer near the centre", "Quicker near the centre"].map((name, code) => ({ code, name })) } };
}
const keyboard = {"rows":8,"cols":16,"keys":[{"row":0,"col":0,"x":0,"y":0,"w":1},{"row":0,"col":1,"x":1.3,"y":0,"w":1},{"row":0,"col":2,"x":2.3,"y":0,"w":1},{"row":0,"col":3,"x":3.3,"y":0,"w":1},{"row":0,"col":4,"x":4.3,"y":0,"w":1},{"row":0,"col":5,"x":5.6,"y":0,"w":1},{"row":0,"col":6,"x":6.6,"y":0,"w":1},{"row":0,"col":7,"x":7.6,"y":0,"w":1},{"row":0,"col":8,"x":8.6,"y":0,"w":1},{"row":0,"col":9,"x":9.8,"y":0,"w":1},{"row":0,"col":10,"x":10.8,"y":0,"w":1},{"row":0,"col":11,"x":11.8,"y":0,"w":1},{"row":0,"col":12,"x":12.8,"y":0,"w":1},{"row":0,"col":13,"x":14,"y":0,"w":1},{"row":0,"col":14,"x":15,"y":0,"w":1},{"row":1,"col":0,"x":0,"y":1.1,"w":1},{"row":1,"col":1,"x":1,"y":1.1,"w":1},{"row":1,"col":2,"x":2,"y":1.1,"w":1},{"row":1,"col":3,"x":3,"y":1.1,"w":1},{"row":1,"col":4,"x":4,"y":1.1,"w":1},{"row":1,"col":5,"x":5,"y":1.1,"w":1},{"row":1,"col":6,"x":6,"y":1.1,"w":1},{"row":1,"col":7,"x":7,"y":1.1,"w":1},{"row":1,"col":8,"x":8,"y":1.1,"w":1},{"row":1,"col":9,"x":9,"y":1.1,"w":1},{"row":1,"col":10,"x":10,"y":1.1,"w":1},{"row":1,"col":11,"x":11,"y":1.1,"w":1},{"row":1,"col":12,"x":12,"y":1.1,"w":1},{"row":1,"col":13,"x":13,"y":1.1,"w":2},{"row":1,"col":14,"x":15,"y":1.1,"w":1},{"row":2,"col":0,"x":0,"y":2.1,"w":1.65},{"row":2,"col":1,"x":1.65,"y":2.1,"w":1},{"row":2,"col":2,"x":2.65,"y":2.1,"w":1},{"row":2,"col":3,"x":3.65,"y":2.1,"w":1},{"row":2,"col":4,"x":4.65,"y":2.1,"w":1},{"row":2,"col":5,"x":5.65,"y":2.1,"w":1},{"row":2,"col":6,"x":6.65,"y":2.1,"w":1},{"row":2,"col":7,"x":7.65,"y":2.1,"w":1},{"row":2,"col":8,"x":8.65,"y":2.1,"w":1},{"row":2,"col":9,"x":9.65,"y":2.1,"w":1},{"row":2,"col":10,"x":10.65,"y":2.1,"w":1},{"row":2,"col":11,"x":11.65,"y":2.1,"w":1},{"row":2,"col":12,"x":12.65,"y":2.1,"w":1},{"row":2,"col":13,"x":13.65,"y":2.1,"w":1.35},{"row":3,"col":0,"x":0,"y":3.1,"w":1.85},{"row":3,"col":1,"x":1.85,"y":3.1,"w":1},{"row":3,"col":2,"x":2.85,"y":3.1,"w":1},{"row":3,"col":3,"x":3.85,"y":3.1,"w":1},{"row":3,"col":4,"x":4.85,"y":3.1,"w":1},{"row":3,"col":5,"x":5.85,"y":3.1,"w":1},{"row":3,"col":6,"x":6.85,"y":3.1,"w":1},{"row":3,"col":7,"x":7.85,"y":3.1,"w":1},{"row":3,"col":8,"x":8.85,"y":3.1,"w":1},{"row":3,"col":9,"x":9.85,"y":3.1,"w":1},{"row":3,"col":10,"x":10.85,"y":3.1,"w":1},{"row":3,"col":11,"x":11.85,"y":3.1,"w":1},{"row":3,"col":13,"x":12.85,"y":3.1,"w":2.15},{"row":3,"col":15,"x":15,"y":3.1,"w":1},{"row":4,"col":0,"x":0,"y":4.1,"w":2.25},{"row":4,"col":2,"x":2.25,"y":4.1,"w":1},{"row":4,"col":3,"x":3.25,"y":4.1,"w":1},{"row":4,"col":4,"x":4.25,"y":4.1,"w":1},{"row":4,"col":5,"x":5.25,"y":4.1,"w":1},{"row":4,"col":6,"x":6.25,"y":4.1,"w":1},{"row":4,"col":7,"x":7.25,"y":4.1,"w":1},{"row":4,"col":8,"x":8.25,"y":4.1,"w":1},{"row":4,"col":9,"x":9.25,"y":4.1,"w":1},{"row":4,"col":10,"x":10.25,"y":4.1,"w":1},{"row":4,"col":11,"x":11.25,"y":4.1,"w":1},{"row":4,"col":13,"x":12.25,"y":4.1,"w":1.75},{"row":4,"col":14,"x":14,"y":4.1,"w":1},{"row":5,"col":0,"x":0,"y":5.1,"w":1.3},{"row":5,"col":1,"x":1.3,"y":5.1,"w":1.3},{"row":5,"col":2,"x":2.6,"y":5.1,"w":1.3},{"row":5,"col":8,"x":3.9,"y":5.1,"w":6.2},{"row":5,"col":10,"x":10.1,"y":5.1,"w":1.3},{"row":5,"col":11,"x":11.4,"y":5.1,"w":1.3},{"row":5,"col":13,"x":13,"y":5.1,"w":1},{"row":5,"col":14,"x":14,"y":5.1,"w":1},{"row":5,"col":15,"x":15,"y":5.1,"w":1},{"row":3,"col":14,"x":15,"y":2.1,"w":1}]};
keyboard.lighting = { effects: ["Off", "Wave", "Vortex", "Streams", "Color shift", "Breathing", "Solid", "Fade after key press", "Ripple from key press"], max_brightness: 9, max_speed: 4, hint: "If the keys stay dark, press Fn + Backspace." };
keyboard.special_keys = [{ code: "7f09", name: "Show battery" }];
keyboard.keys.forEach((k) => (k.h = 1));
const inputs = new EventTarget();
/** Test pages send: demoInput(["A"], [100, 0], [0, 0], 40) and demoInput([]). */
window.demoInput = (held, left = [0, 0], right = [0, 0], triggers = 0) => inputs.dispatchEvent(new CustomEvent("pad-input", { detail: { held, left, right, triggers } }));
export const listen = (name, f) => inputs.addEventListener(name, (e) => f({ payload: e.detail }));

const mouse_buttons = [[0, "left"], [1, "right"], [2, "wheel"], [3, "top"], [4, "side_back"], [5, "side_front"], [16, "wheel_down"], [17, "wheel_up"]].map(([slot, place]) => ({ slot, place }));
const definitions = {
  cyclone: { family: "gamesir-cyclone-2", controller: { sticks: "offset", labels: "xbox" } },
  keyboard: { keyboard, model3d: "wobkey-rainy-75" }, mouse: { family: "beken-1d57", mouse_buttons, model3d: "vortexseries-ignix-f7" },
  pad: { family: "8bitdo-ultimate-2-bt", controller: { sticks: "offset", labels: "nintendo" }, model3d: "8bitdo-ultimate-2" },
  offset: { controller: { sticks: "offset", labels: "xbox" } }, symmetric: { controller: { sticks: "symmetric", labels: "playstation" } },
  plainMouse: { mouse_buttons }, plainKeyboard: { keyboard: { ...keyboard, keys: keyboard.keys.filter((k) => k.row > 0).map((k) => ({ ...k, y: k.y - 1.1 })) } },
};
const press = (button) => ({ type: "mouse", button });
const one = (group, id, name, value, shown, kind) => ({ id, group, name, value, shown, kind });
const text = (group, name, shown) => one(group, `${group}/${name}`, name, shown, shown, { type: "text" });
states["046d:c099"] = {
  ...states["1d57:fa60"], buttons: [], power: null, dpi: { active: 1, min: 100, max: 25600, stages: [800, 1600, 3200].map((dpi) => ({ dpi, enabled: true, color: "" })) },
  choices: { rates: [1, 2, 4, 8].map((v) => ({ value: v, name: `${1000 / v} Hz` })), actions: ["Left click", "Right click", "Middle click", "Back", "Forward"].map((name, i) => ({ value: press(i + 1), name })) },
  settings: [0, 1, 2].flatMap((p) => {
    const [group, at] = [`Profile ${p + 1}${p === 0 ? ", in use" : p === 2 ? ", switched off" : ""}`, `/mouse/profiles/${p}/`];
    return [p && one(group, `${at}rate`, "Polling rate", 1, "1000 Hz", { type: "choice", list: "rates" }), p && one(group, `${at}dpi`, "DPI level 1", 800, "800", { type: "number", min: 100, max: 25600, step: 50 }),
      one(group, `${at}b0`, "Button 1", press(1), "Left click", { type: "button", list: "actions" }), one(group, `${at}b4`, "Button 5", { type: "key", modifiers: 1, key: 6 }, "Ctrl+C", { type: "button", list: "actions" }),
      one(group, `${at}b5`, "Button 6", { type: "macro", at: 3 }, "Macro", { type: "button", list: "actions" }), one(group, `${at}led`, "Logo: colour", "#33aaff", "#33aaff", { type: "color" })].filter(Boolean);
  }).concat(text("Device", "Memory", "On the mouse")),
};
{
  const plain = names.filter((k) => k.code >= 4 && k.code < 0xa5);
  const key = (k) => ({ type: "key", usage: k.code });
  states["1b1c:1b55"] = {
    firmware: "2.4", dpi: null, buttons: [], keymap: null, polling: { hz: 1000, options: [125, 250, 500, 1000, 2000, 4000, 8000] },
    choices: { keys: plain.map((k) => ({ value: key(k), name: k.name })), modes: ["Static", "Wave", "Off"].map((name, value) => ({ value, name })), onoff: ["Off", "On"].map((name, value) => ({ value, name })) },
    settings: [...plain.map((k, i) => one("Keys", `/peripheral/settings/keys/${i}`, k.name, key(k), k.name, { type: "choice", list: "keys" })),
      ...plain.slice(0, 20).map((k, i) => one("Keys held with the SteelSeries key", `/apex/layers/1/${i}`, k.name, key(k), k.name, { type: "choice", list: "keys" })),
      one("Lighting", "/leds/0/mode", "Keys: mode", 0, "Static", { type: "choice", list: "modes" }), one("Lighting", "/leds/0/brightness", "Keys: brightness", 80, "80", { type: "number", min: 0, max: 100, step: 5 }),
      ...plain.map((k, i) => one("Key colors", `/key_colors/${i}`, k.name, "#2f6bff", "#2f6bff", { type: "color" })),
      one("Options", "/options/winlock", "Windows key off in games", 0, "Off", { type: "choice", list: "onoff" }),
      text("Buttons", "Volume wheel", "Volume"), text("Device", "Profile in use", "1")],
  };
}
states["1b1c:1bdc"] = { firmware: "5.6", dpi: { active: 0, min: 1200, max: 1200, stages: [{ dpi: 1200, enabled: true, color: "" }] }, polling: { hz: 1000, options: [] }, buttons: [], keymap: null, locked: ["dpi", "polling"],
  settings: [text("Device", "In use by another program", "Its own settings are not active now.")] };
for (const key of ["1d57:fa60", "320f:5088"]) states[key].macros_unread = true;
for (const key of ["demo:mouse", "demo:sleeper", "demo:stubborn"]) states[key] = structuredClone(states["1d57:fa60"]);
states["demo:keyboard"] = states["320f:5088"];
const saves = {}; // device -> [{ file, saved_at, state }]
const save = (key) => { const b = { file: `${Date.now()}`, saved_at: Date.now(), state: structuredClone(states[key]) }; (saves[key] ??= []).unshift(b); return b; };
const calls = {
  ...monitorCalls((name, detail) => inputs.dispatchEvent(new CustomEvent(name, { detail }))),
  ...sound,
  unsaved: () => {},
  watch_input: ({ on }) => { if (on) window.demoInput([]); },
  active_profile: () => window.demoProfile ?? null,
  scan: () => devices.map(found), key_names: () => names, definition: ({ id }) => definitions[id] ?? null,
  backups: ({ key }) => saves[key] ?? [], backup: ({ key }) => { awake(key); return save(key); },
  last_state: () => null,
  read_macros: ({ key }) => {
    awake(key);
    const mouse = !states[key].keymap;
    const none = { name: "", steps: [], mode: 0, times: 0, foreign: false };
    const copy = [["down", 0xe0], ["down", 6], ["up", 6], ["up", 0xe0]].flatMap(([type, key]) => [{ type, key }, { type: "wait", ms: 20 }]);
    const macros = { slots: Array.from({ length: mouse ? 3 : 16 }, (_, i) => (i ? none : { ...none, name: mouse ? "Copy" : "", steps: copy, times: mouse ? 1 : 0 })), text: !mouse, repeats: mouse };
    states[key] = { ...states[key], macros_unread: false, macros, actions: mouse ? [...states[key].actions, { code: 0x12, name: "Macro" }] : states[key].actions };
    return structuredClone(states[key]);
  },
  read: ({ key }) => { awake(key); return structuredClone(states[key]); },
  restore: ({ key, file }) => { awake(key); save(key); states[key] = structuredClone(saves[key].find((b) => b.file === file).state); return structuredClone(states[key]); },
  save_report: ({ key }) => `reports/${key.replace(":", "-")}.json`, import_definition: ({ text }) => JSON.parse(text),
  battery_alerts: () => true, set_battery_alerts: () => {}, autostart: () => false, set_autostart: () => {}, model_list: () => [], model_save: () => {}, model_remove: () => {}, take_open_device: () => null, window_theme: () => {},
  apply: ({ key, changes }) => {
    awake(key);
    if (key === "demo:stubborn") throw "The mouse kept its old settings";
    save(key);
    changes = changes.map((c) => (c.type === "lighting_preview" ? { ...c, type: "lighting" } : c));
    states[key] = changes.reduce(put, states[key]);
    return structuredClone(states[key]);
  },
};
export async function invoke(command, args = {}) {
  await wait(120);
  return (calls[command] ?? studioCalls[command])(args);
}
