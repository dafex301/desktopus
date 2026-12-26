// Mice, keyboards and controllers: everything that `scan` finds.
import { back, createQueue, equal, isAway, put } from "./changes.js";
import * as keyboard from "./keyboard.js";
import * as macros from "./macros.js";
import * as mouse from "./mouse.js";
import * as pad from "./pad.js";
import * as settings from "./settings.js";
import { live, tab } from "./parts.js";

const PAGES = [mouse, keyboard, macros, pad];
const FEATURES = { dpi: "DPI", polling: "polling rate", stage_colors: "DPI lights", mouse_buttons: "buttons", power: "power", keys: "keys", lighting: "lighting", lights: "lights",
  buttons: "buttons", sticks: "sticks", triggers: "triggers", vibration: "vibration", options: "swap and invert", gyro: "motion", curves: "stick response", macros: "macros", settings: "the settings by group" };
const WAKE = { keyboard: "Press any key on it", controller: "Press Home on it" };
/** How many buttons a controller of this family has, before it was read. */
const BUTTONS = { "8bitdo-ultimate-2-bt": 22, "8bitdo-ultimate-2-wireless": 22, "gamesir-cyclone-2": 20 };
const KEPT = ["name", "vendor", "kind", "status", "definition", "read_tested", "write_tested", "untried"];
const words = (e) => String(e?.message ?? e);
const load = (key) => { try { return JSON.parse(localStorage.getItem(key)) ?? {}; } catch { return {}; } };

/** Only what is sure. A name or a USB id often says nothing about the way a device is connected. */
export function connection(d, family) {
  if (d.status === "bluetooth" || d.key.startsWith("bluetooth:")) return "Bluetooth";
  if (d.connection) return d.connection;
  if (family === "beken-1d57" || /2\.4 ?GHz/.test(d.hint)) return "2.4 GHz receiver";
  // PeriHub adds the id of the device behind a receiver.
  if (/^perihub-\w+-\w+-\w+$/.test(d.definition ?? "") || /receiver/i.test(d.name)) return "Wireless receiver";
  if (family === "8bitdo-ultimate-2-bt" && d.status === "ready") return "USB";
  return "Connected";
}
/** Bluetooth devices only come with a name. */
export function kindOf(d) {
  if (d.kind) return d.kind;
  const names = [["headset", /head(set|phone)|earbud|\bbuds\b|airpods/i], ["speaker", /speaker|soundbar/i], ["keyboard", /keyboard/i], ["mouse", /mouse/i], ["controller", /controller|gamepad/i]];
  return names.find(([, test]) => test.test(d.name))?.[0] ?? "other";
}

const list = new Intl.ListFormat("en");
/** Why settings are closed until the user agrees, or null. */
export function consent(d) {
  if (!d.write_tested) return "Nobody has tried to change this model yet. Desktopus saves a backup first.";
  const open = [...new Set(d.untried.map((f) => FEATURES[f] ?? f))];
  return open.length ? `Not tried on this model yet: ${list.format(open)}. Desktopus saves a backup first.` : null;
}

export function create(app) {
  const { invoke, toast } = app;
  const sessions = new Map(); // device id -> what is known about it, also while its page is closed
  const seen = new Map(); // device id -> the last answer of `scan`
  let files = new Map();
  let names = null;
  let watched = null; // the controller whose input is shown
  let unsaved = false;

  const file = (id) => {
    if (!id) return null;
    if (!files.has(id)) files.set(id, invoke("definition", { id }).catch(() => null));
    return files.get(id);
  };
  // The window hides instead of closing while this is on.
  const tellUnsaved = () => {
    const on = [...sessions.values()].some((s) => s.queue.busy || s.fleeting);
    if (on !== unsaved) invoke("unsaved", { on: (unsaved = on) });
  };

  /** A sleeping device does not say what it is, so its last answer fills the gaps. */
  function remember(d) {
    const last = load("hid:last");
    if (d.status === "asleep") d = { ...d, ...last[d.key], status: "asleep", usual: last[d.key]?.status };
    else if (d.definition) localStorage.setItem("hid:last", JSON.stringify({ ...last, [d.key]: Object.fromEntries(KEPT.map((k) => [k, d[k]])) }));
    seen.set(d.key, d);
    return d;
  }

  const describe = (d, about) => {
    const state = sessions.get(d.key)?.state;
    const look = about?.controller ?? d.look;
    return {
      id: d.key, kind: kindOf(d), name: d.name, maker: d.vendor, connection: connection(d, about?.family), battery: d.battery ?? state?.battery ?? null,
      connected: true, quiet: d.status === "unknown", definition: d.definition, model3d: about?.model3d ?? null,
      model: { keys: about?.keyboard?.keys, labels: look?.labels, sticks: look?.sticks, buttons: state?.controller?.button_names.length ?? BUTTONS[about?.family] },
    };
  };

  function session(d) {
    const { key } = d;
    let now = null; // the state with all waiting changes in it
    let differs = null;
    const allowed = () => localStorage.getItem(`untested:${s.d.definition}`) === "yes";
    const s = {
      d, about: null, state: null, base: null, view: null, ui: {}, names: new Map(), input: null, live: null,
      problem: null, gaveUp: false, told: false, visit: 0, touched: false, invoke, toast,
      now: () => (now ??= s.state && s.queue.list.reduce(put, s.state)),
      /** What is different from when the page was opened, as the changes that go back. */
      diff: () => (differs ??= s.base ? back(s.now(), s.base) : []),
      isChanged: (type, test) => s.diff().some((c) => c.type === type && test(c)),
      get writable() { return (s.d.status === "asleep" ? s.d.usual : s.d.status) === "ready"; },
      tested: (feature) => allowed() || (s.d.write_tested && !s.d.untried.includes(feature)),
      can: (feature) => !!s.state && s.writable && !s.state.locked?.includes(feature) && s.tested(feature),
      set(...changes) {
        s.touched = true;
        // The mouse can move to another stage with its own button, so that one is always sent.
        for (const c of changes) s.queue.set(c, c.type !== "active_stage" && equal(put(s.state, c), s.state));
      },
      undo(test) {
        if (!s.writable) return null;
        const list = s.diff().filter(test);
        return { label: "Undo changes", disabled: !list.length, run: () => s.set(...list) };
      },
      redraw() { now = differs = null; s.view?.redraw(); },
      goTo(id, item) { s.redraw(); s.view?.goTab?.(id); if (item) s.view?.pick?.(item); },
      load: () => read(s, true),
      allow(on) { localStorage.setItem(`untested:${s.d.definition}`, on ? "yes" : "no"); s.redraw(); },
    };
    // A light follows the slider without being stored. Once it rests, it is stored a single time.
    s.store = () => {
      clearTimeout(s.fleeting);
      if (!s.fleeting) return;
      [s.fleeting, s.lasting] = [null, true];
      if (s.state?.lighting) s.queue.set({ type: "lighting", ...s.now().lighting });
    };
    s.queue = createQueue({
      soon: (c) => c.type === "lighting",
      async write(changes, again) {
        if (again) await check(s);
        const lasting = s.lasting;
        s.lasting = false;
        if (!lasting && changes.some((c) => c.type === "lighting")) {
          clearTimeout(s.fleeting);
          s.fleeting = setTimeout(s.store, 900);
          s.fleeting.unref?.();
          changes = changes.map((c) => (c.type === "lighting" ? { ...c, type: "lighting_preview" } : c));
        }
        return invoke("apply", { key, changes, definition: s.d.definition, acceptUntested: allowed() });
      },
      done(got) { s.state = got; },
      async failed(e) {
        toast(words(e));
        try { s.state = await invoke("read", { key }); } catch { /* The last known values stay. */ }
      },
      tell() {
        tellUnsaved();
        if (!s.queue.away) s.told = false;
        else if (!s.view && !s.told) { s.told = true; toast(`${s.d.name} is asleep. Your last changes apply when it wakes`); }
        s.redraw();
      },
    });
    sessions.set(key, s);
    return s;
  }

  /** After a sleep another device can sit behind the same receiver. It must not get these changes. */
  async function check(s) {
    const found = (await invoke("scan")).find((x) => x.key === s.d.key);
    if (!found) throw new Error("The device is no longer connected");
    if (found.status === "asleep") throw new Error("Asleep: wake it up");
    if (found.definition !== s.d.definition) {
      await meet(s, remember(found));
      throw new Error("Another device is connected now, so the last changes were not made.");
    }
    s.d = remember(found);
  }

  /** Gets the device file, and the names of all keys including the maker's own. */
  async function prepare(s) {
    names ??= invoke("key_names").catch(() => { names = null; return []; });
    const [codes, about] = await Promise.all([names, file(s.d.definition)]);
    const special = (about?.keyboard?.special_keys ?? []).map((k) => ({ code: parseInt(k.code, 16), name: k.name, group: "This keyboard" }));
    s.about = about;
    s.names = new Map([...codes, ...special].map((n) => [n.code, n]));
  }

  /** Takes over what a scan found. */
  async function meet(s, d) {
    const other = d.definition !== s.d.definition;
    s.d = d;
    if (!other) return;
    [s.state, s.base, s.ui, s.touched] = [null, null, {}, false];
    await prepare(s);
    if (s.view && readable(s)) read(s);
  }

  /** Reads the settings. Wireless devices sleep, so it keeps asking for a while. */
  async function read(s, fresh = false) {
    const mine = ++s.visit;
    [s.problem, s.gaveUp] = [null, false];
    if (!s.state && s.d.definition) {
      const last = await invoke("last_state", { key: s.d.key, definition: s.d.definition }).catch(() => null);
      if (mine !== s.visit) return;
      if (last && !s.state) s.state = s.base = last;
    }
    s.redraw();
    for (let i = 0; i < 40; i++) {
      try {
        const got = await invoke("read", { key: s.d.key, fresh });
        if (mine !== s.visit) return;
        // A write that runs now brings newer values itself.
        if (!s.queue.writing) s.state = got;
        if (!s.touched) s.base = got;
        s.problem = null;
        if (s.d.status === "asleep") app.refresh();
        return s.redraw();
      } catch (e) {
        if (mine !== s.visit) return;
        s.problem = words(e);
        s.redraw();
        await new Promise((r) => setTimeout(r, 1500));
        if (mine !== s.visit) return;
      }
    }
    s.gaveUp = true;
    s.redraw();
  }

  const readable = (s) => ["ready", "read_only", "asleep"].includes(s.d.status);

  function about(s) {
    const { d, state } = s;
    const sure = d.write_tested && !d.untried.length;
    return { id: "about", type: "fold", label: "About this device", items: () => [
      ...(state ? settings.facts(s) : []),
      state?.firmware && { id: "firmware", type: "text", label: "Firmware", value: state.firmware },
      { id: "usb", type: "text", label: "USB id", value: d.key },
      state && s.writable && !sure && { id: "allow", type: "toggle", label: "Allow what nobody has tried", value: allowedBy(d), set: (on) => s.allow(on) },
      state && ["beken-1d57", "via"].includes(s.about?.family) && { id: "again", type: "actions", actions: [{ label: "Read it again", run: () => read(s, true) }] },
      d.hint && { id: "hint", type: "note", text: d.hint },
      d.kind === "controller" && (s.about?.controller ?? d.look)?.labels === "nintendo" && { id: "names", type: "note", text: "Computers use Xbox names, so A and B can look swapped." },
      ...report(s),
    ] };
  }
  const allowedBy = (d) => localStorage.getItem(`untested:${d.definition}`) === "yes";
  const report = (s) => [
    { id: "report", type: "actions", actions: [{ label: "Save device report", run: async () => { try { toast(`Report saved to ${await invoke("save_report", { key: s.d.key })}`); } catch (e) { toast(words(e)); } } }] },
    { id: "private", type: "note", text: "It lists the USB id and channels. No serial number, nothing you typed." },
  ];
  const importLayout = { id: "layout", type: "file", label: "Key layout", accept: ".json,application/json", action: "Open its VIA file", run: async (f) => {
    try { toast(`Added ${(await invoke("import_definition", { text: await f.text() })).name}`); files = new Map(); await app.refresh(); } catch (e) { toast(words(e)); }
  } };

  function tabs(s) {
    const { d } = s;
    if (d.status === "bluetooth") return [];
    if (d.status === "needs_layout") return [tab("layout", "Layout", () => [importLayout, about(s)])];
    if (d.status === "unknown") return [tab("device", "Device", () => [d.hint && { id: "hint", type: "note", text: d.hint }, ...report(s)])];
    if (d.status === "recognised") {
      const shown = d.kind === "controller" ? pad.tabs(s) : [];
      return shown.length ? withAbout(s, shown) : [tab("device", "Device", () => [d.hint && { id: "hint", type: "note", text: d.hint }, ...report(s)])];
    }
    if (!s.state) return [];
    const all = settings.fit([...PAGES.flatMap((p) => p.tabs(s)), ...settings.tabs(s)]);
    return all.length ? withAbout(s, all) : [tab("device", "Device", () => about(s).items())];
  }
  function withAbout(s, all) {
    const last = all.at(-1);
    return [...all.slice(0, -1), tab(last.id, last.label, () => [...last.items, about(s)], () => last.reset, last.camera)];
  }

  function notice(s) {
    const { d } = s;
    const again = s.gaveUp ? { label: "Try again", run: () => read(s) } : undefined;
    if (d.status === "bluetooth") return { text: "Only the battery can be seen over Bluetooth. Use its cable or USB receiver to change settings." };
    if (d.status === "needs_layout") return { text: "Desktopus needs the layout of this keyboard. Its maker offers a VIA file for it." };
    if (d.status === "recognised" && d.kind === "controller") return { text: `Live view only. ${/To change settings,[^.]*\./.exec(d.hint) ?? "Settings cannot be changed here."}` };
    if (!readable(s)) return null;
    if (!s.state) {
      if (d.status === "asleep" || (s.problem && isAway(s.problem))) return { text: `Asleep. ${WAKE[d.kind] ?? "Move it"} to wake it up`, action: again };
      return { text: s.problem && !/no longer needed/i.test(s.problem) ? s.problem : "Reading its settings…", action: again };
    }
    if (s.queue.away) return { text: /no longer connected/i.test(s.queue.away) ? "Not connected. Changes apply when it is back" : "Asleep. Changes apply when it wakes" };
    if (d.status === "asleep") return { text: "Asleep. Changes apply when it wakes" };
    if (d.status === "read_only") return { text: "Read only. The settings of this model cannot be changed." };
    const text = !allowedBy(d) && consent(d);
    return text ? { text, action: { label: "Allow", run: () => s.allow(true) } } : null;
  }

  app.listen?.("pad-input", ({ payload }) => {
    if (!watched) return;
    watched.input = payload;
    watched.live.update(payload);
    if (watched.drawing) return;
    const s = watched;
    s.drawing = true;
    requestAnimationFrame(() => { s.drawing = false; if (s.view) (s.view.show ?? s.view.redraw)(); });
  });

  return {
    async list() {
      files = new Map();
      const found = await invoke("scan");
      return Promise.all(found.map(async (raw) => {
        const d = remember(raw);
        const s = sessions.get(d.key);
        if (s) { await meet(s, d); s.redraw(); }
        return describe(d, await file(d.definition));
      }));
    },

    open(device, view) {
      const d = seen.get(device.id);
      const s = sessions.get(d.key) ?? session(d);
      Object.assign(s, { d, view, input: null });
      // While changes still wait, "Undo changes" keeps the values from before them.
      if (!s.queue.busy) [s.base, s.touched] = [s.state, false];
      if (d.kind === "controller") s.live ??= live();
      prepare(s).then(() => {
        if (s.view !== view) return;
        s.redraw();
        if (readable(s)) read(s);
      });
      const watch = d.kind === "controller" && d.status !== "bluetooth" && !view.quick;
      if (watch) { watched = s; s.live.update(null); invoke("watch_input", { on: true, key: d.key }); }

      const page = {
        tabs: () => tabs(s),
        quick: () => (s.state ? PAGES.flatMap((p) => p.quick(s)).slice(0, 2) : []),
        notice: () => notice(s),
        status: () => {
          const battery = s.d.battery ?? s.state?.battery;
          return [s.d.status === "asleep" ? "Asleep" : connection(s.d, s.about?.family), battery && `battery ${battery.percent}%${battery.charging ? ", charging" : ""}`].filter(Boolean).join(", ");
        },
        scene: () => {
          if (s.d.kind === "controller") return pad.scene(s);
          if (!s.state) return {};
          return s.state.keymap || s.state.lighting ? keyboard.scene(s) : mouse.scene(s);
        },
        onPart: (part) => { if (s.state) (s.d.kind === "controller" ? pad : s.state.keymap ? keyboard : mouse).onPart(s, part); },
        get backups() {
          if (!s.state || !s.writable) return null;
          return {
            list: async () => (await invoke("backups", { key: d.key })).map((b) => ({ id: b.file, saved_at: b.saved_at })),
            save: () => invoke("backup", { key: d.key }),
            restore: async (id) => {
              s.state = await s.queue.alone(() => invoke("restore", { key: d.key, file: id, definition: s.d.definition, acceptUntested: allowedBy(s.d) }));
              clearTimeout(s.fleeting);
              [s.fleeting, s.touched] = [null, true];
              s.redraw();
            },
          };
        },
        /** What still waits is written now, or as soon as the device wakes up. `unsaved` stays on until then. */
        close() {
          s.visit++;
          s.store();
          if (s.view === view) s.view = null;
          if (watch && watched === s) { watched = null; invoke("watch_input", { on: false }); }
          return s.queue.flush();
        },
      };
      return page;
    },
  };
}
