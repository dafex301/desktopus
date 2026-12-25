// Cameras and microphones. Nothing here turns one on without a click.
import { el } from "../dom.js";
import { COLOR, LOOKS, grade, makeLut, parseCube, toCube } from "../looks.js";
import { EFFECTS, PRESETS, presetOf, usual } from "../effects.js";
import { Preview, Sound } from "../media.js";
import { latest } from "./latest.js";
import { made, modelOf, names, say } from "./names.js";
import { obs } from "./obs.js";
import "./media-controls.js";

const NO_LOOK = { id: null, amount: 1, color: {}, sharpness: 0 };
const load = (what, key, empty) => { try { return { ...empty, ...JSON.parse(localStorage.getItem(`${what}:${key}`)) }; } catch { return { ...empty }; } };
const keep = (what, key, value) => localStorage.setItem(`${what}:${key}`, JSON.stringify(value));
const percent = (v) => `${Math.round(v * 100)}%`;
const plus = (v) => `${v > 0 ? "+" : ""}${Math.round(v * 100)}`;
const shutter = (v) => (v < 0 ? `1/${2 ** -v} s` : `${2 ** v} s`);

// A few typical colors, sent through the look, tell more than a name.
const TYPICAL = [[0.12, 0.13, 0.16], [0.35, 0.45, 0.28], [0.8, 0.58, 0.45], [0.45, 0.65, 0.85], [0.95, 0.94, 0.92]];
const strip = (change) => `linear-gradient(90deg, ${TYPICAL.map((c, i) => `rgb(${change(c).map((v) => Math.round(Math.min(1, Math.max(0, v)) * 255)).join(" ")}) ${i * 20}% ${i * 20 + 20}%`).join(", ")})`;

export function create(app) {
  const { invoke, toast } = app;
  const found = new Map(); // device id -> what the system says
  const pages = new Set();
  const own = new Map(); // LUTs the user opened, until the app closes
  const ready = new Map();
  const obsPage = obs(app);
  // One after the other, so a slow camera is never asked two things at once.
  const queue = latest({ first: 0 });

  const known = (id) => own.has(id) || LOOKS.some((l) => l.id === id);
  const lutOf = (id) => {
    if (!id) return null;
    if (own.has(id)) return own.get(id).lut;
    if (!ready.has(id)) ready.set(id, makeLut(LOOKS.find((l) => l.id === id).make));
    return ready.get(id);
  };

  const quiet = () => { if (document.hidden) for (const p of pages) p.stop(); };
  document.addEventListener("visibilitychange", quiet);
  addEventListener("pagehide", () => { for (const p of pages) p.stop(); });

  // ---- cameras ----
  function camera(device, view) {
    const info = found.get(device.id);
    const { key } = info;
    const name = info.hardware ? info.name : "";
    const consent = `camera-ok:${device.id}`;
    const look = load("look", key, NO_LOOK);
    // An own LUT is gone after a restart.
    if (look.id && !known(look.id)) look.id = null;
    let hardware = null; // { controls, saved } from the camera
    let problem = "";
    let allowed = localStorage.getItem(consent) === "yes";
    let before = false;
    let starting = false;
    let closed = false;
    const redraw = () => { if (!closed) view.redraw(); };

    const canvas = el("canvas", { role: "img", ariaLabel: "Preview of the look" });
    const says = el("span");
    const frame = el("div", { class: "preview" }, canvas, says);
    const preview = new Preview(canvas, invoke);
    preview.onend = redraw;
    const show = () => preview.show({ color: look.color, lut: lutOf(look.id), amount: look.amount, sharpness: look.sharpness }, before);
    const update = () => { show(); keep("look", key, look); };
    show();

    async function start() {
      starting = true;
      redraw();
      try { await preview.start(name); } catch (e) { toast(say(e)); }
      starting = false;
      redraw();
    }
    const stop = () => { preview.stop(); redraw(); };
    /** The camera's own settings have no earlier look to compare with. */
    const previewItems = (compare = true) => {
      const on = !!preview.stream;
      says.textContent = on ? "Live, nothing is recorded" : "Test picture";
      return [{ id: "preview", type: "node", node: frame },
        { id: "camera", type: "actions", actions: [on ? { label: "Stop the camera", run: stop } : { label: "Show my camera", primary: true, disabled: starting, run: start },
          compare && { label: "Show before", pressed: before, run: () => { before = !before; show(); redraw(); } }] }];
    };

    // ---- looks and colors ----
    async function openCube(file) {
      try {
        if (file.size > 16e6) throw new Error("This file is too large for a LUT");
        const lut = parseCube(await file.text());
        const label = file.name.replace(/\.cube$/i, "");
        const id = `own-${label.toLowerCase().replace(/[^a-z0-9]+/g, "-")}`;
        own.set(id, { name: label, lut, swatch: strip((c) => grade(c, { lut })) });
        look.id = id;
        if (closed) return;
        update();
        redraw();
      } catch (e) { toast(say(e)); }
    }
    const lookTab = () => [...previewItems(),
      { id: "looks", type: "looks", label: "Look", value: look.id ?? "", note: LOOKS.find((l) => l.id === look.id)?.note, set: (id) => { look.id = id || null; update(); redraw(); },
        options: [{ id: "", label: "No look", swatch: strip((c) => c) }, ...LOOKS.map((l) => ({ id: l.id, label: l.name, swatch: strip(l.make) })), ...[...own].map(([id, o]) => ({ id, label: o.name, swatch: o.swatch }))] },
      look.id && { id: "amount", type: "slider", label: "Strength", value: look.amount, min: 0, max: 1, step: 0.01, show: percent, set: (v) => { look.amount = v; update(); }, commit: redraw },
      { id: "file", type: "file", label: "Your own look", note: "Any 3D LUT, until Desktopus closes.", accept: ".cube", action: "Open a .cube file", run: openCube },
      { id: "where", type: "note", text: "Apps see the look through OBS." },
      { id: "go", type: "actions", actions: [{ label: "Send it to OBS", run: () => view.goTab?.("obs") }] }];
    const colorTab = () => [...previewItems(),
      ...COLOR.map(([id, label, min, max]) => ({ id, type: "slider", label, value: look.color[id] ?? 0, min, max, step: id === "hue_shift" ? 1 : 0.01, show: id === "hue_shift" ? (v) => `${v}°` : plus,
        set: (v) => { look.color = { ...look.color, [id]: v }; update(); }, commit: redraw })),
      { id: "sharpness", type: "slider", label: "Sharpen", value: look.sharpness, min: 0, max: 0.5, step: 0.01, show: percent, set: (v) => { look.sharpness = v; update(); }, commit: redraw }];
    const recolored = () => Object.values(look.color).some((v) => v) || look.sharpness > 0;

    // ---- the camera's own settings ----
    const take = (got) => {
      if (closed) return;
      const old = hardware;
      hardware = got;
      problem = "";
      // Leave alone what still waits to be sent.
      for (const c of got.controls) if (queue.has(`${key} ${c.id}`)) Object.assign(c, old?.controls.find((o) => o.id === c.id));
      redraw();
    };
    const read = () => queue.put(`${key} read`, { run: () => invoke("camera_read", { key }), done: take, failed: (e) => { if (!closed) { [hardware, problem] = [null, say(e)]; redraw(); } } });
    function change(c, value, auto) {
      if (!allowed) return;
      Object.assign(c, { value, auto });
      queue.put(`${key} ${c.id}`, { run: () => invoke("camera_set", { key, id: c.id, value, auto }), done: take, failed: (e) => { toast(say(e)); if (!closed) read(); } });
      redraw();
    }
    const restore = () => allowed && queue.put(`${key} restore`, { run: () => invoke("camera_restore", { key }), done: (got) => { take(got); toast("The camera is back to how it was."); }, failed: (e) => { toast(say(e)); if (!closed) read(); } });
    // Only Windows counts exposure in powers of two, and those stay small.
    const shown = (c) => (c.id === "exposure" && c.min >= -20 && c.max <= 10 ? shutter : c.id === "white_balance" ? (v) => `${v} K` : undefined);
    function cameraTab() {
      if (!hardware) return [...previewItems(false), problem ? { id: "problem", type: "actions", label: "The camera does not answer", note: problem, actions: [{ label: "Try again", run: () => { problem = ""; read(); redraw(); } }] } : { id: "reading", type: "note", text: "Reading settings…" }];
      if (!hardware.controls.length) return [...previewItems(false), { id: "none", type: "note", text: "This camera has no settings of its own." }];
      return [...previewItems(false), ...hardware.controls.flatMap((c) => [
        c.can_auto && { id: `${c.id}-auto`, type: "toggle", label: `Automatic ${c.name.toLowerCase()}`, value: c.auto, disabled: !allowed || !c.can_manual, set: (on) => change(c, c.value, on) },
        !c.auto && { id: c.id, type: "slider", label: c.name, part: c.id === "zoom" ? "lens" : undefined, value: c.value, min: c.min, max: c.max, step: c.step, show: shown(c), disabled: !allowed || !c.can_manual, commit: (v) => change(c, v, false) }])];
    }

    const obsTab = obsPage("camera", { device: device.name, name: info.name, hardware: info.hardware, action: "Put this look in OBS", redraw,
      before: () => preview.stream && { id: "live", type: "actions", note: "Two programs often cannot use one camera, so stop the preview before OBS opens it.", actions: [{ label: "Stop the camera", run: stop }] },
      wanted() {
        const effects = {};
        if (Object.values(look.color).some((v) => v)) effects.color = Object.fromEntries(COLOR.map(([k]) => [k, look.color[k] ?? 0]));
        if (look.id) effects.lut = { clut_amount: look.amount };
        if (look.sharpness) effects.sharpen = { sharpness: look.sharpness };
        return { effects, lut: look.id ? { name: look.id, text: toCube(lutOf(look.id)) } : null };
      },
      found({ effects, lut }) {
        const id = lut?.split(".")[0] ?? null;
        if (id && !known(id)) toast("OBS uses a LUT that is no longer open here. Open its .cube file again.");
        Object.assign(look, { id: id && known(id) ? id : null, amount: effects.lut?.clut_amount ?? 1, color: effects.color ?? {}, sharpness: effects.sharpen?.sharpness ?? 0 });
        update();
        redraw();
      } });

    if (info.hardware) read();
    return {
      stop,
      tabs: () => [
        { id: "look", label: "Look", items: lookTab(), reset: { label: "Reset look", disabled: !look.id && look.amount === 1, run: () => { Object.assign(look, { id: null, amount: 1 }); update(); redraw(); } } },
        { id: "color", label: "Color", items: colorTab(), reset: { label: "Reset color", disabled: !recolored(), run: () => { Object.assign(look, { color: {}, sharpness: 0 }); update(); redraw(); } } },
        info.hardware && { id: "camera", label: "Camera", items: cameraTab(), reset: { label: "Restore original settings", disabled: !allowed || !hardware?.saved, run: restore } },
        { id: "obs", label: "OBS", items: obsTab() }].filter(Boolean),
      /** `tab` is the open one, when the window tells. */
      notice: (tab = "camera") => (tab !== "camera" || allowed || !hardware?.controls.length ? null
        : { text: "Desktopus saves the current settings first, before it changes anything in this camera.", action: { label: "Allow changes", run: () => { allowed = true; localStorage.setItem(consent, "yes"); redraw(); } } }),
      scene: () => ({ on: !!preview.stream }),
      close() { closed = true; preview.close(); },
    };
  }

  // ---- microphones ----
  function microphone(device, view) {
    const info = found.get(device.id);
    const { key } = info;
    let level = null; // { percent, muted, saved }
    let problem = "";
    let effects = load("effects", key, { effects: PRESETS[1].effects }).effects;
    let starting = false;
    let listening = false;
    let closed = false;
    const redraw = () => { if (!closed) view.redraw(); };
    const sound = new Sound(invoke);
    const stop = () => { sound.stop(); listening = false; redraw(); };
    sound.onend = stop;

    const read = () => queue.put(`${key} read`, { run: () => invoke("microphone_read", { key }), done: (got) => { if (!queue.has(`${key} level`)) [level, problem] = [got, ""]; redraw(); }, failed: (e) => { [level, problem] = [null, say(e)]; redraw(); } });
    function change(more) {
      level = { ...level, ...more };
      const { percent, muted } = level;
      queue.put(`${key} level`, { run: () => invoke("microphone_set", { key, percent, muted }), done: (got, newest) => { if (newest) level = got; redraw(); }, failed: (e) => { toast(say(e)); if (!closed) read(); } });
      redraw();
    }
    const restore = () => queue.put(`${key} restore`, { run: () => invoke("microphone_restore", { key }), done: (got) => { level = got; toast("The level is back to how it was."); redraw(); }, failed: (e) => { toast(say(e)); if (!closed) read(); } });
    async function start() {
      starting = true;
      redraw();
      try { await sound.start(info.hardware ? info.name : ""); } catch (e) { toast(say(e)); }
      starting = false;
      redraw();
    }
    const slider = () => ({ id: "level", type: "slider", label: "Input level", part: "knob", value: level.percent, min: 0, max: 100, step: 1, unit: "%", commit: (v) => change({ percent: v }) });
    const mute = () => ({ id: "mute", type: "toggle", label: "Mute in every app", part: "led", value: level.muted, set: (muted) => change({ muted }) });

    function inputTab() {
      const on = !!sound.stream;
      return [
        { id: "meter", type: "meter", label: "Level now", live: on, note: on ? "Live, nothing is recorded." : info.hardware ? "Moves when an app uses the microphone." : "The microphone is off.",
          peak: async () => (sound.stream ? sound.peak() : info.hardware && !document.hidden ? invoke("microphone_peak", { key }) : 0) },
        { id: "test", type: "actions", actions: [on ? { label: "Stop the microphone", run: stop } : { label: "Test my microphone", primary: true, disabled: starting, run: start }] },
        on && { id: "listen", type: "toggle", label: "Hear myself", value: listening, note: "Without the effects. Put on headphones first, or the speakers will howl.", set: (v) => { listening = v; sound.listen(v); redraw(); } },
        ...(level ? [slider(), mute()] : []),
        problem && { id: "problem", type: "actions", label: "The microphone does not answer", note: problem, actions: [{ label: "Try again", run: () => { problem = ""; read(); redraw(); } }] },
        !info.hardware && { id: "elsewhere", type: "note", text: "Change the level in the system's sound settings." }];
    }
    const set = (next) => { effects = next; keep("effects", key, { effects }); redraw(); };
    const effectsTab = () => [
      { id: "presets", type: "segmented", value: presetOf(effects), options: PRESETS.map((p) => ({ id: p.id, label: p.name })), set: (id) => set(structuredClone(PRESETS.find((p) => p.id === id).effects)) },
      ...EFFECTS.map((e) => {
        const values = effects[e.id];
        return { id: e.id, type: "effect", label: e.name, note: e.note, value: !!values,
          set(on) {
            const next = { ...effects };
            if (on) next[e.id] = usual(e.id);
            else delete next[e.id];
            set(next);
          },
          items: values && e.sliders.map(([id, label, min, max, step, unit]) => ({ id, type: "slider", label, value: values[id], min, max, step, show: (v) => `${v} ${unit}`.replace(" :", ":"), commit: redraw, set(v) {
            const now = { ...effects[e.id], [id]: v };
            // The gate must close below the point where it opens.
            if (e.id === "gate" && now.close_threshold > now.open_threshold) now[id] = id === "close_threshold" ? now.open_threshold : now.close_threshold;
            set({ ...effects, [e.id]: now });
          } })) };
      }),
      { id: "where", type: "note", text: "OBS applies these, in its recordings and streams. Other apps still get the plain microphone." },
      { id: "go", type: "actions", actions: [{ label: "Send them to OBS", run: () => view.goTab?.("obs") }] }];
    const obsTab = obsPage("microphone", { device: device.name, name: info.name, hardware: info.hardware, action: "Put these effects in OBS", redraw,
      wanted: () => ({ effects, lut: null }),
      found: (applied) => set(Object.fromEntries(Object.entries(applied.effects).map(([id, values]) => [id, usual(id, values)]))) });

    if (info.hardware) read();
    return {
      stop,
      tabs: () => [
        { id: "input", label: "Input", items: inputTab(), reset: info.hardware ? { label: "Restore original level", disabled: !level?.saved, run: restore } : undefined },
        { id: "effects", label: "Effects", items: effectsTab() },
        { id: "obs", label: "OBS", items: obsTab() }],
      quick: () => (level ? [slider(), mute()] : []),
      scene: () => ({ on: !level?.muted, level: level?.percent }),
      close() { closed = true; sound.stop(); },
    };
  }

  return {
    /** Lists cameras and microphones. Turns nothing on. */
    async list() {
      return (await invoke("studio_devices")).map((d) => {
        found.set(d.key, d);
        const { title, detail } = names(d.name);
        const camera = d.kind === "camera";
        const [kind, name] = camera ? ["webcam", title.replace(/ Stream ?Camera$/i, "")] : ["mic", title];
        return { id: d.key, kind, name, maker: "", connection: detail || (camera ? "Camera" : "Microphone"), battery: null, connected: true, quiet: made(d.name), model3d: modelOf(kind, name) };
      });
    },
    open(device, view) {
      const webcam = device.kind === "webcam";
      // The tray has nothing to show for a camera, and drawing a preview there would be waste.
      if (webcam && view.quick) return { tabs: () => [], quick: () => [], notice: () => null, scene: () => ({}), backups: null, close() {} };
      const page = (webcam ? camera : microphone)(device, view);
      pages.add(page);
      const { close } = page;
      return { quick: () => [], notice: () => null, backups: null, ...page, close() { pages.delete(page); close(); } };
    },
  };
}
