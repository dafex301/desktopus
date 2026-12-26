// Monitors: picture, color, sound and input, all through the monitor itself.
import { svg } from "../dom.js";
import { add } from "../controls.js";
import { latest } from "./latest.js";
import { modelOf, say } from "./names.js";
import "./media-controls.js";

const GAINS = ["red", "green", "blue"];
const NAMES = { brightness: "Brightness", contrast: "Contrast", sharpness: "Sharpness", preset: "Color preset", red: "Red", green: "Green", blue: "Blue", volume: "Volume", mute: "Mute" };
const percent = (s) => Math.round((s.value / s.max) * 100);

export function create(app) {
  const { invoke, toast } = app;
  const infos = new Map(); // device id -> what the system says about the monitor
  const before = new Map(); // monitor key -> its values when it was first opened
  const pages = new Set();
  const queue = latest();
  let last = null;
  let waiting = null; // { id, key, name, until } while a new input waits for "Keep"
  let returning = Promise.resolve(); // the user's own values going back after a page closed
  let together = localStorage.getItem("monitors:together") === "yes";

  app.listen("monitor-input", ({ payload }) => {
    waiting = null;
    toast(payload);
    for (const p of pages) p.read();
    app.refresh();
  });

  function open(device, view) {
    const info = () => infos.get(device.id);
    const { key } = info();
    let state = null;
    let problem = "";
    let scenes = [];
    let scene = ""; // the one picked last, until something else changes
    let busy = null; // a change of several settings at once
    let comparing = null; // the user's own values while the earlier ones show
    let asking = null; // the input that waits for "Switch"
    let closed = false;
    let visit = 0;
    const blocked = new Set();
    const accepted = {}; // what the monitor confirmed last

    const get = (feature) => state?.settings.find((s) => s.feature === feature);
    /** Everything but the input, which only changes after a question. */
    const values = () => Object.fromEntries(state.settings.filter((s) => s.feature !== "input").map((s) => [s.feature, s.value]));
    const locked = () => busy !== null || comparing !== null;
    const redraw = () => { if (!closed) view.redraw(); };

    async function read() {
      const mine = ++visit;
      problem = "";
      redraw();
      try {
        await returning;
        await queue.idle();
        const [got, list] = await Promise.all([invoke("monitor_read", { key }), invoke("monitor_scenes")]);
        if (mine !== visit || closed) return;
        [state, scenes] = [got, list];
        Object.assign(accepted, values());
        if (!before.has(key)) before.set(key, values());
      } catch (e) {
        if (mine !== visit || closed) return;
        [state, problem] = [null, say(e)];
      }
      redraw();
    }

    /** A preset brings its own gains, a gain can change the preset, and after an error only the monitor knows. */
    const reread = () => queue.put(`${key} read`, {
      run: () => invoke("monitor_read", { key }),
      done(got) {
        if (closed || !state) return;
        for (const s of got.settings) {
          accepted[s.feature] = s.value;
          // Leave alone what the user moved in the meantime.
          if (get(s.feature) && !queue.has(`${key} ${s.feature}`)) Object.assign(get(s.feature), s);
        }
        state.saved_at = got.saved_at;
        redraw();
      },
      failed: (e) => toast(say(e)),
    });

    /** Shows a new value at once and sends it soon. */
    function change(feature, value) {
      const s = get(feature);
      if (!s || locked()) return;
      s.value = value;
      scene = "";
      const share = feature === "brightness" && together ? percent(s) : null;
      queue.put(`${key} ${feature}`, {
        async run() {
          if (share === null) return invoke("monitor_set", { key, feature, value });
          const all = await invoke("monitor_brightness_everywhere", { percent: share });
          const mine = all.find((r) => r.key === key);
          if (!mine?.outcome) throw mine?.problem ?? "This monitor is no longer connected.";
          const stuck = all.filter((r) => r.key !== key && r.outcome?.blocked).map((r) => last.find((m) => m.key === r.key)?.name);
          if (stuck.length) toast(`${stuck.join(", ")} did not take the new brightness.`);
          return mine.outcome;
        },
        done(out, newest) {
          accepted[feature] = out.value;
          if (closed || !state || !newest) return;
          get(feature).value = out.value;
          blocked[out.blocked ? "add" : "delete"](feature);
          state.saved_at ??= Date.now();
          if (feature === "preset" || GAINS.includes(feature)) reread();
          redraw();
        },
        failed(e, newest) {
          toast(say(e));
          if (closed || !state || !newest) return;
          get(feature).value = accepted[feature];
          reread();
          redraw();
        },
      });
      redraw();
    }

    /** For changes that touch several settings at once. */
    async function many(command, args, done) {
      if (busy) return false;
      queue.clear(`${key} `);
      const job = (async () => {
        await queue.idle();
        return invoke(command, { key, ...args });
      })();
      busy = job;
      redraw();
      try {
        const got = await job;
        if (closed) return true;
        state = got.state;
        Object.assign(accepted, values());
        blocked.clear();
        got.blocked.forEach((f) => blocked.add(f));
        if (blocked.size) toast(`The monitor kept its own value for: ${got.blocked.map((f) => NAMES[f].toLowerCase()).join(", ")}.`);
        else if (done) toast(done);
        return true;
      } catch (e) {
        toast(say(e));
        if (!closed) reread();
        return false;
      } finally {
        busy = null;
        redraw();
      }
    }

    /** The switch of the system, so the monitor's own menu is not needed. */
    async function turnHdr(on) {
      if (busy || comparing) return;
      busy = (async () => { await queue.idle(); return invoke("monitor_hdr", { key, on }); })();
      redraw();
      try {
        last = await busy;
        for (const m of last) infos.set(`monitor:${m.key}`, m);
        toast(`HDR is ${on ? "on" : "off"}.`);
      } catch (e) { return toast(say(e)); } finally { busy = null; redraw(); }
      // Monitors keep other values for HDR, so what was read before no longer counts.
      before.delete(key);
      blocked.clear();
      scene = "";
      if (!closed) await read();
      app.refresh();
    }
    const hdr = () => info().hdr_ready && { id: "hdr", type: "toggle", label: "HDR", value: info().hdr, disabled: locked(),
      note: info().hdr ? "For HDR games and films. Off gives you back brightness, contrast and color." : "", set: turnHdr };

    async function pickScene(name) {
      if (locked() || !await many("monitor_scene", { name })) return;
      scene = name;
      redraw();
    }
    async function compare() {
      if (busy) return;
      if (comparing) {
        if (await many("monitor_apply", { values: comparing })) comparing = null;
      } else {
        // Kept from the start, so leaving halfway also brings the user's values back.
        comparing = values();
        await many("monitor_apply", { values: before.get(key) });
      }
      redraw();
    }
    async function saveScene(name) {
      try {
        await queue.idle();
        scenes = await invoke("monitor_save_scene", { key, name });
        scene = name.trim();
        redraw();
      } catch (e) { toast(say(e)); }
    }
    async function removeScene(name) {
      try {
        scenes = await invoke("monitor_remove_scene", { name });
        if (scene === name) scene = "";
        redraw();
      } catch (e) { toast(say(e)); }
    }
    async function switchInput(value, name) {
      asking = null;
      try {
        const id = await invoke("monitor_switch_input", { key, value });
        waiting = { id, key, name, until: Date.now() + 15000 };
      } catch (e) { toast(say(e)); }
      redraw();
    }
    async function keepInput() {
      const { id, name } = waiting;
      const kept = await invoke("monitor_keep_input", { id }).catch(() => false);
      if (!kept) return toast("Too late, Desktopus is already switching back.");
      waiting = null;
      toast(`${name} stays on.`);
      read();
      app.refresh();
    }

    function why(feature) {
      if (!blocked.has(feature)) return "";
      const s = get(feature);
      const kept = s.options.length ? s.options.find((o) => o.value === s.value)?.name : `${percent(s)}%`;
      const reason = info().hdr ? "HDR is on, and most monitors lock this in HDR."
        : GAINS.includes(feature) && get("preset") ? "Many monitors only take this with a user color preset."
          : "Its picture mode locks this. Choose another mode, often called Standard or User, with the buttons on the monitor.";
      return `The monitor kept ${kept}. ${reason}`;
    }
    const slider = (feature, more) => {
      const s = get(feature);
      return s && { id: feature, type: "slider", label: NAMES[feature], value: s.value, min: s.min, max: s.max, step: 1, show: (v) => `${Math.round((v / s.max) * 100)}%`,
        note: why(feature), disabled: locked(), set: (v) => change(feature, v), commit: redraw, ...more };
    };
    /** A few short names fit on buttons. Longer lists get a menu. */
    const pick = (id, s, set, more) => ({ id, type: s.options.length > 3 || s.options.some((o) => o.name.length > 14) ? "select" : "segmented", value: s.value, options: s.options.map((o) => ({ id: o.value, label: o.name })), set, ...more });

    const picture = () => ({ id: "screen", type: "screen", start: before.get(key), get });
    const compareButton = () => {
      const same = Object.entries(before.get(key)).every(([f, v]) => get(f)?.value === v);
      return { id: "compare", type: "actions", actions: [{ label: comparing ? "Back to your changes" : "Show before", pressed: !!comparing, disabled: !!busy || (!comparing && same), run: compare }] };
    };
    const sceneCards = () => ({ id: "scene", type: "looks", label: "Scene", value: scene, disabled: locked(), options: scenes.map((s) => ({ id: s.name, label: s.name, note: s.why, swatch: swatch(s) })), set: pickScene });
    const reset = () => ({ label: "Restore original values", disabled: locked() || !state.saved_at,
      run: async () => { if (await many("monitor_restore", {}, "Original values restored.")) { scene = ""; redraw(); } } });

    function pictureTab() {
      const several = get("brightness") && last.filter((m) => m.in_use).length > 1;
      const own = scenes.filter((s) => s.own);
      return [picture(), compareButton(), hdr(), sceneCards(), slider("brightness"),
        several && { id: "together", type: "toggle", label: "Brightness of all monitors together", value: together, set: (on) => { together = on; localStorage.setItem("monitors:together", on ? "yes" : "no"); redraw(); } },
        slider("contrast"), slider("sharpness"),
        { id: "own", type: "fold", label: "Your own scenes", items: [
          { id: "save", type: "entry", label: "Save the picture as it is now", placeholder: "Name", most: 24, disabled: locked(), action: { label: "Save", run: saveScene } },
          own.length > 0 && { id: "remove", type: "actions", disabled: locked(), actions: own.map((s) => ({ label: `Remove ${s.name}`, run: () => removeScene(s.name) })) }] }];
    }
    function colorTab() {
      const s = get("preset");
      return [picture(), compareButton(), s?.options.length > 1 && pick("preset", s, (v) => change("preset", v), { label: NAMES.preset, note: why("preset"), disabled: locked() }), ...GAINS.map((g) => slider(g))];
    }
    const soundTab = () => [slider("volume", { note: why("volume") || "For the monitor's own speakers or headphone jack." }),
      get("mute") && { id: "mute", type: "toggle", label: "Mute", value: get("mute").value === 1, note: why("mute"), disabled: locked(), set: (on) => change("mute", on ? 1 : 2) }];
    function inputTab() {
      const input = get("input");
      const name = (v) => input.options.find((o) => o.value === v)?.name;
      return [
        pick("input", { ...input, value: asking ?? input.value }, (v) => { asking = v === input.value ? null : v; redraw(); }, { label: "Input", disabled: locked(), note: asking === null ? "The monitor does not say which inputs have something connected." : "" }),
        asking !== null && { id: "sure", type: "step", title: `Switch to ${name(asking)}?`, text: "If nothing is connected there, the screen goes black. Desktopus switches back after 15 seconds unless you keep it. If the monitor stops listening, use its own buttons." },
        asking !== null && { id: "switch", type: "actions", actions: [{ label: `Switch to ${name(asking)}`, primary: true, run: () => switchInput(asking, name(asking)) }, { label: "Cancel", run: () => { asking = null; redraw(); } }] }];
    }

    const page = { read };
    pages.add(page);
    read();
    return {
      tabs() {
        // Nothing else matters while the monitor waits for an answer.
        if (waiting?.key === key) {
          return [{ id: "input", label: "Input", items: [
            { id: "waiting", type: "countdown", title: `Do you see the picture from ${waiting.name}?`, until: waiting.until, action: { label: "Keep this input", run: keepInput } }] }];
        }
        if (!state) return [{ id: "picture", label: "Picture", items: [problem && hdr(), !problem && { id: "reading", type: "note", text: "Reading settings…" }] }];
        const has = (...features) => features.some(get);
        return [
          { id: "picture", label: "Picture", items: pictureTab(), reset: reset() },
          (has(...GAINS) || get("preset")?.options.length > 1) && { id: "color", label: "Color", items: colorTab(), reset: reset() },
          has("volume", "mute") && { id: "sound", label: "Sound", items: soundTab(), reset: reset() },
          get("input")?.options.length > 1 && { id: "input", label: "Input", items: inputTab() },
        ].filter(Boolean);
      },
      quick: () => (!state ? [] : [slider("brightness"), info().hdr && hdr(), scenes.length > 0 && { id: "scene", type: scenes.length > 5 ? "select" : "segmented", label: "Scene", value: scene, disabled: locked(),
        options: [...(scenes.length > 5 && !scene ? [{ id: "", label: "Choose" }] : []), ...scenes.map((s) => ({ id: s.name, label: s.name }))], set: (name) => name && pickScene(name) }].filter(Boolean)),
      notice() {
        if (waiting?.key === key) return null;
        if (problem) return { text: problem, action: { label: "Try again", run: read } };
        if (!info().hdr) return null;
        return info().hdr_ready ? { text: "HDR is on. Many monitors then ignore brightness, contrast and color.", action: { label: "Turn HDR off", run: () => turnHdr(false) } }
          : { text: "HDR is on. Many monitors then ignore brightness, contrast and color. Turn HDR off in the display settings if nothing happens." };
      },
      status: () => about(info()),
      scene: () => ({ on: info().in_use, level: get("brightness") ? percent(get("brightness")) : undefined }),
      backups: null,
      close() {
        closed = true;
        pages.delete(page);
        if (!comparing) return;
        // Do not leave the monitor on the earlier look.
        const mine = comparing;
        returning = Promise.resolve(busy).catch(() => {}).then(() => invoke("monitor_apply", { key, values: mine })).catch((e) => toast(say(e)));
      },
    };
  }

  return {
    async list() {
      // The list changes while a monitor moves to another input. Keep the last one until that is settled.
      if (!waiting || !last) last = await invoke("monitor_list");
      return last.map((m) => {
        const id = `monitor:${m.key}`;
        infos.set(id, m);
        return { id, kind: "monitor", name: m.name, maker: m.maker ?? "", words: m.maker || (m.built_in ? "" : m.name), connection: about(m), battery: null, connected: true, quiet: false, model3d: modelOf("monitor", m.name) };
      });
    },
    open,
  };
}

const about = (m) => (m.in_use ? [m.connection, m.hdr && "HDR on"].filter(Boolean).join(", ") || "Built in" : "Not in use");

// ---- pictures of a look ----
/** What common color presets do to white, as red, green and blue. */
const TINTS = { 3: [1, 0.82, 0.62], 4: [1, 0.9, 0.78], 6: [0.95, 0.97, 1], 7: [0.92, 0.96, 1], 8: [0.88, 0.94, 1], 9: [0.86, 0.93, 1], 10: [0.83, 0.91, 1] };
const PALETTE = { sky: "#6fa8dc", sun: "#fff3cf", far: "#7f9fb8", hill: "#5c9a5f", near: "#35694a", roof: "#d95a45" };
const glow = (share) => 0.3 + 0.7 * share;

/** A few typical colors as this scene shows them. */
function swatch({ percent: p = {}, tint }) {
  const light = glow((p.brightness ?? 60) / 100);
  const top = Math.max(p.red ?? 1, p.green ?? 1, p.blue ?? 1);
  const gain = tint?.map((v) => v / 100) ?? GAINS.map((g) => (p[g] ?? top) / top);
  const colors = [PALETTE.sky, PALETTE.sun, PALETTE.roof, PALETTE.hill, PALETTE.near].map((c) => `rgb(${[1, 3, 5].map((at, i) => Math.round(parseInt(c.slice(at, at + 2), 16) * light * gain[i])).join(" ")})`);
  return `linear-gradient(90deg, ${colors.map((c, i) => `${c} ${i * 20}% ${i * 20 + 20}%`).join(", ")})`;
}

// { start: values at first, get(feature) }: a small landscape that follows the sliders
add("screen", () => {
  const curve = GAINS.map((g) => svg(`feFunc${g[0].toUpperCase()}`, { type: "linear" }));
  const shape = (d, fill) => svg("path", { d, fill });
  const greys = Array.from({ length: 8 }, (_, i) => svg("rect", { x: i * 50, y: 132, width: 50.5, height: 18, fill: `rgb(${Array(3).fill(Math.round(i * 36.4)).join(" ")})` }));
  const node = svg("svg", { class: "screen", viewBox: "0 0 400 150", role: "img", "aria-label": "Sample picture that follows the settings" },
    svg("filter", { id: "screen-look", "color-interpolation-filters": "sRGB", x: 0, y: 0, width: 1, height: 1 }, svg("feComponentTransfer", {}, ...curve)),
    svg("g", { filter: "url(#screen-look)" }, shape("M0 0H400V150H0z", PALETTE.sky), svg("circle", { cx: 292, cy: 42, r: 20, fill: PALETTE.sun }),
      shape("M0 104 88 40l58 44 50-32 92 60 112-46v66H0z", PALETTE.far), shape("M0 112q92-38 200-6t200-12v56H0z", PALETTE.hill), shape("M0 130q110-20 220-2t180-6v28H0z", PALETTE.near),
      shape("M92 104l16-13 16 13v15H92z", PALETTE.roof), ...greys));
  return { node, update({ start, get }) {
    const share = (f, usual) => (get(f) ? get(f).value / get(f).max : usual);
    const light = glow(share("brightness", 1));
    const contrast = 0.4 + 1.2 * share("contrast", 0.5);
    curve.forEach((c, i) => {
      const g = GAINS[i];
      const k = light * (get(g) && start[g] ? Math.min(1.5, get(g).value / start[g]) : 1) * (TINTS[get("preset")?.value]?.[i] ?? 1);
      c.setAttribute("slope", (contrast * k).toFixed(3));
      c.setAttribute("intercept", ((0.5 - 0.5 * contrast) * k).toFixed(3));
    });
  } };
});
