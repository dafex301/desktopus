// Speakers and headphones: equalizer, comparing, presets and volume.
import * as math from "../sound-math.js";
import { KINDS, isPass, limit, signed } from "./media-controls.js";
import { latest } from "./latest.js";
import { better, modelOf, names, outputKind, say } from "./names.js";

const MOST_BANDS = 32;
const ROUNDS = 10;
const CHIPS = 4;
const clone = (v) => structuredClone(v);
const same = (a, b) => ["bands", "preamp", "bass", "treble"].every((k) => JSON.stringify(a[k]) === JSON.stringify(b[k]));
const db = (v) => `${signed(v)} dB`;
/** Whether Desktopus' own equalizer is at work, alone. */
const ours = (state) => !["peace", "both", "neither"].includes(state.active);

export function create(app) {
  const { invoke, toast } = app;
  let queue = Promise.resolve(); // writes happen in order, also from page to page
  const volumes = latest();
  const next = (job) => (queue = queue.then(job).catch((e) => toast(say(e))));

  function open(device, view) {
    const id = device.id.slice("sound:".length);
    let state = null; // what the app reported
    let output = null;
    let tuning = null; // the output's settings, as edited here
    let band = 0; // the chosen band
    let problem = "";
    let notes = []; // what the last import could not copy
    let sides = ["now", "off"]; // what A and B stand for
    let playing = null; // "a" or "b" while comparing
    let engaged = false; // a comparison may be playing in place of the saved sound
    let levels = null;
    let quiz = null; // the blind test
    let peace = ""; // the Peace preset to copy
    let acting = false;
    let closed = false;
    let timer = null;

    const redraw = () => { if (!closed) view.redraw(); };
    const flat = () => clone(state.ready_made[0]);
    const allPresets = () => [...state.ready_made, ...state.settings.presets];
    /** Whether changes can be heard on this output right now. */
    const audible = () => ours(state) && output.attached === "yes";
    /** After a redraw, puts the keyboard on the first button of a row. */
    const focus = (item) => queueMicrotask(() => document.querySelector(`[data-item="${item}"] .option:not(:disabled)`)?.focus());

    /** With `quiet`, only when something changed, so a click in progress is not lost. */
    async function reload(quiet = false) {
      try {
        await queue;
        const got = await invoke("sound_state");
        if (closed) return;
        const facts = ({ active, folder, has_more, can_undo, outputs, peace_presets }) => JSON.stringify([active, folder, has_more, can_undo, outputs, peace_presets]);
        if (quiet && (timer || engaged || quiz || volumes.has(`${id} volume`) || (state && facts(got) === facts(state)))) return;
        state = got;
        output = state.outputs.find((o) => o.id === id) ?? null;
        problem = output ? "" : "This output is no longer connected.";
        tuning = clone(state.settings.outputs[id] ?? { on: true, preset: flat() });
        band = limit(band, 0, Math.max(0, tuning.preset.bands.length - 1));
      } catch (e) {
        if (!closed && !quiet) [state, problem] = [null, say(e)];
      }
      redraw();
    }

    /** Runs a command, then reads everything again. */
    async function act(command, args, done) {
      if (acting) return;
      acting = true;
      redraw();
      stopComparing();
      flush();
      await next(async () => {
        const got = await invoke(command, args);
        if (done) toast(typeof done === "function" ? done(got) : done);
      });
      acting = false;
      if (!closed) await reload();
    }

    function changed() {
      // Saving puts the saved sound back, which ends a comparison.
      [engaged, playing] = [false, null];
      clearTimeout(timer);
      timer = setTimeout(flush, 150);
      redraw();
    }
    function flush() {
      if (!timer) return queue;
      clearTimeout(timer);
      timer = null;
      const args = { output: id, tuning: clone(tuning) };
      state.settings.outputs[id] = args.tuning;
      return next(() => invoke("sound_save", args));
    }
    function stopComparing() {
      if (!engaged) return;
      [engaged, playing] = [false, null];
      next(() => invoke("sound_compare_end"));
    }

    // Peace or the Windows volume may have changed in the meantime.
    const back = () => { if (state && !timer && !engaged && !quiz) reload(true); };
    addEventListener("focus", back);
    addEventListener("pagehide", flush);

    // ---- presets ----
    function use(preset) {
      tuning = { on: true, preset: clone(preset) };
      band = 0;
      changed();
    }
    async function keepPreset(title) {
      try {
        await invoke("sound_keep_preset", { preset: clone({ ...tuning.preset, name: title, note: "" }) });
      } catch (e) { return toast(say(e)); }
      if (closed) return;
      Object.assign(tuning.preset, { name: title, note: "" });
      changed();
      await flush();
      toast("Preset saved.");
      if (!closed) reload();
    }
    async function bring(command, args) {
      await flush();
      try {
        const got = await invoke(command, args);
        const taken = new Set(allPresets().map((x) => x.name.toLowerCase()));
        const base = got.preset.name || "Imported";
        for (let i = 2; taken.has(got.preset.name.toLowerCase()) || !got.preset.name; i++) got.preset.name = `${base.slice(0, 55)} ${i}`;
        await invoke("sound_keep_preset", { preset: got.preset });
        if (closed) return;
        state.settings.presets = [...state.settings.presets.filter((x) => x.name !== got.preset.name), got.preset];
        notes = got.skipped;
        use(got.preset);
        toast(got.preset.bands.length ? `Imported ${got.preset.name}.` : `Imported ${got.preset.name}. It has a level but no bands.`);
      } catch (e) { toast(say(e)); }
    }
    async function bringFile(file) {
      if (file.size > 1e6) return toast("This file is too large for a preset.");
      bring("sound_import", { name: file.name.replace(/\.(txt|peace)$/i, "").replace(/ ParametricEQ$/i, ""), text: await file.text() });
    }
    const exportPreset = () => invoke("sound_export", { preset: clone(tuning.preset) }).then((got) => toast(`Saved as ${got.path}`), (e) => toast(say(e)));

    /** The preset the sound is exactly like, or nothing. */
    const current = () => { const p = allPresets().find((x) => x.name === tuning.preset.name); return p && same(p, tuning.preset) ? p : null; };
    const byName = (name) => { notes = []; use(allPresets().find((p) => p.name === name)); };

    // ---- the equalizer ----
    function equalizerTab() {
      const p = tuning.preset;
      const b = p.bands[band];
      const change = (more) => { Object.assign(p.bands[band], more); changed(); };
      const slider = (key, label, min, max, more) => ({ id: key, type: "slider", label, value: p[key], min, max, step: 0.5, show: db, set: (v) => { p[key] = v; changed(); }, commit: redraw, ...more });
      const now = math.level(p);
      const remove = (i) => { p.bands.splice(i, 1); band = limit(i, 0, Math.max(0, p.bands.length - 1)); changed(); };
      const more = { label: "Add band", disabled: p.bands.length >= MOST_BANDS, run: () => { p.bands.push({ on: true, kind: "peak", freq: 1000, gain: 0, q: 1 }); band = p.bands.length - 1; changed(); } };
      return [
        { id: "chips", type: "segmented", value: tuning.on ? current()?.name : null, options: state.ready_made.slice(0, CHIPS).map((x) => ({ id: x.name, label: x.name, note: x.note })), set: byName },
        { id: "curve", type: "eq", preset: p, band, pick: (i) => { band = i; redraw(); }, remove, edit: (i, to) => { Object.assign(p.bands[i], to); band = i; changed(); } },
        b ? { id: "band", type: "select", label: `Band ${band + 1}`, value: b.kind, options: Object.entries(KINDS).map(([k, label]) => ({ id: k, label })), set: (kind) => change({ kind, gain: kind.endsWith("pass") ? 0 : b.gain }), items: [
          { id: "exact", type: "fields", fields: [
            { id: "freq", label: "Hz", value: b.freq, min: 10, max: 20000, step: "any", set: (freq) => change({ freq }) },
            { id: "gain", label: "dB", value: b.gain, min: -30, max: 30, step: 0.1, disabled: isPass(b), set: (gain) => change({ gain }) },
            { id: "q", label: "Q", value: b.q, min: 0.1, max: 30, step: 0.01, set: (q) => change({ q }) }] },
          { id: "do", type: "actions", actions: [{ label: b.on ? "Turn off" : "Turn on", run: () => change({ on: !b.on }) }, { label: "Remove", run: () => remove(band) }, more] }] }
          : { id: "first", type: "actions", actions: [more] },
        slider("bass", "Bass", -12, 12), slider("treble", "Treble", -12, 12),
        slider("preamp", "Level", -24, 0, { note: now < p.preamp ? `Plays at ${db(now)}, so the boosts have room and nothing clips.` : "" }),
        { id: "on", type: "toggle", label: "Equalizer on for this output", value: tuning.on, set: (on) => { tuning.on = on; changed(); } }];
    }

    // ---- comparing ----
    /** What a side of the comparison stands for. null is no equalizer. */
    const side = (value) => (value === "off" ? null : value === "now" ? clone(tuning.preset) : clone(allPresets().find((p) => p.name === value.slice(1)) ?? flat()));
    const sideName = (value) => ({ off: "Equalizer off", now: "Your sound now" })[value] ?? value.slice(1);
    const inText = (value) => ({ off: "no equalizer", now: "your own sound" })[value] ?? value.slice(1);

    /** Plays one side of a comparison. Returns whether it worked. */
    async function hear(pair, second) {
      flush();
      engaged = true;
      let fine = false;
      await next(async () => {
        levels = await invoke("sound_compare", { output: id, a: pair[0], b: pair[1], second });
        fine = true;
      });
      return fine;
    }
    async function play(which) {
      if (!await hear(sides.map(side), which === "b") || closed || !engaged) return;
      playing = which;
      redraw();
    }
    function compareTab() {
      const ready = audible();
      const values = ["now", "off", ...allPresets().map((p) => `=${p.name}`)];
      sides = sides.map((s) => (values.includes(s) ? s : "off"));
      const pick = (i) => ({ id: `side-${i}`, type: "select", label: `Sound ${"AB"[i]}`, value: sides[i], options: values.map((v) => ({ id: v, label: sideName(v) })), set: (v) => { sides[i] = v; stopComparing(); redraw(); } });
      return [
        !ready && { id: "why", type: "note", text: ours(state) ? "Comparing needs an output that Equalizer APO is set up for." : "Comparing works once Desktopus' equalizer is the one in use." },
        pick(0), pick(1),
        { id: "listen", type: "actions", label: "Listen", disabled: !ready,
          note: playing ? `Equally loud: ${levels.map((l, i) => `${"AB"[i]} at ${db(l)}`).join(", ")}.` : "Start some music first. Both play equally loud, because louder usually sounds better.",
          actions: [...["a", "b"].map((s) => ({ label: s.toUpperCase(), pressed: playing === s, run: () => play(s) })), playing && { label: "Stop", run: () => { stopComparing(); redraw(); focus("listen"); } }] },
        { id: "blind", type: "actions", label: "Blind test", disabled: !ready || sides[0] === sides[1], note: `${ROUNDS} short rounds without knowing which sound is playing. Then you see what your ears prefer.`, actions: [{ label: "Start the blind test", run: startQuiz }] }];
    }
    function startQuiz() {
      const pair = sides.map(side);
      stopComparing();
      quiz = { pair, names: sides.map(inText), first: Array.from({ length: ROUNDS }, () => Math.random() < 0.5), picks: [], heard: new Set(), playing: null };
      redraw();
      focus("sounds");
    }
    function endQuiz() {
      stopComparing();
      quiz = null;
      redraw();
      focus("blind");
    }
    function quizTab() {
      const q = quiz;
      const round = q.picks.length;
      if (round === ROUNDS) {
        const wins = q.picks.filter((p) => p === 0).length;
        const { best, clear } = math.verdict(wins, ROUNDS);
        const winner = wins * 2 === ROUNDS ? null : wins * 2 > ROUNDS ? 0 : 1;
        const text = winner === null ? "You chose each one equally often. For your ears and this music they are equally good."
          : clear ? `You chose it in ${best} of ${ROUNDS} rounds, more than chance would give.`
            : `You chose ${q.names[winner]} in ${best} of ${ROUNDS} rounds. That can still be chance.`;
        const take = () => {
          quiz = null;
          if (q.pair[winner]) use(q.pair[winner]);
          else { tuning.on = false; changed(); }
        };
        return [{ id: "result", type: "step", rounds: ROUNDS, round, title: winner !== null && clear ? `You prefer ${q.names[winner]}` : "No clear winner", text },
          { id: "after", type: "actions", actions: [winner !== null && { label: q.pair[winner] ? `Use ${q.names[winner]}` : "Turn the equalizer off", primary: true, run: take }, { label: "Close", run: endQuiz }] }];
      }
      const listen = async (i) => {
        // Side A is sound 1 in about half of the rounds.
        const worked = await hear(q.pair, q.first[round] ? i === 1 : i === 0);
        if (closed || quiz !== q || !worked || q.picks.length !== round) return;
        q.playing = i + 1;
        q.heard.add(i);
        redraw();
      };
      const prefer = (i) => {
        q.picks.push(q.first[round] ? i : 1 - i);
        q.heard.clear();
        q.playing = null;
        const over = q.picks.length === ROUNDS;
        if (over) stopComparing();
        redraw();
        focus(over ? "after" : "sounds");
      };
      return [
        { id: "round", type: "step", rounds: ROUNDS, round, title: `Round ${round + 1} of ${ROUNDS}`, text: "Switch as often as you like. The two change places at random." },
        { id: "sounds", type: "actions", label: "Listen", actions: [0, 1].map((i) => ({ label: `Sound ${i + 1}`, pressed: q.playing === i + 1, run: () => listen(i) })) },
        { id: "prefer", type: "actions", label: "I prefer", note: q.heard.size === 2 ? "No difference? Choose either." : "Listen to both first.", disabled: q.heard.size < 2, actions: [0, 1].map((i) => ({ label: `Sound ${i + 1}`, primary: q.heard.size === 2, run: () => prefer(i) })) },
        { id: "stop", type: "actions", actions: [{ label: "Stop the test", run: endQuiz }] }];
    }

    // ---- presets and sound ----
    function presetsTab() {
      const own = state.settings.presets;
      const now = tuning.preset;
      const mine = own.some((x) => x.name === now.name);
      const cards = (list) => list.map((x) => ({ id: x.name, label: x.name, note: x.note, preset: x }));
      const files = state.peace_presets;
      if (!files.includes(peace)) peace = files[0] ?? "";
      return [
        notes.length > 0 && { id: "skipped", type: "step", title: "Not everything was copied", text: `Desktopus cannot do the same for: ${notes.join("; ")}` },
        own.length > 0 && { id: "yours", type: "curves", label: "Yours", value: current()?.name, options: cards(own), set: byName },
        { id: "ready", type: "curves", label: "Ready-made", value: current()?.name, note: current()?.note, options: cards(state.ready_made), set: byName },
        { id: "save", type: "entry", label: "Save your sound as a preset", placeholder: "Name", value: mine ? now.name : "", action: { label: "Save", run: keepPreset } },
        { id: "file", type: "file", label: "Import", note: "Reads AutoEq, Equalizer APO and Peace files.", accept: ".txt,.peace,text/plain", action: "Open a preset file", run: bringFile },
        files.length > 0 && { id: "peace", type: "select", label: "From Peace", value: peace, options: files.map((n) => ({ id: n, label: n })), set: (n) => { peace = n; redraw(); }, items: [{ id: "copy", type: "actions", actions: [{ label: "Copy this preset", run: () => bring("sound_import_peace", { name: peace }) }] }] },
        { id: "out", type: "actions", actions: [{ label: "Export your sound", run: exportPreset }, mine && { label: `Delete ${now.name}`, disabled: acting, run: () => act("sound_delete_preset", { name: now.name }, "Preset deleted. The sound stays until you choose another one.") }] }];
    }
    const part = device.kind === "headset" ? "right" : "ring";
    const send = (what, command, args) => volumes.put(`${id} ${what}`, { run: () => invoke(command, { output: id, ...args }), failed: (e, newest) => { toast(say(e)); if (newest) reload(true); } });
    const volume = () => ({ id: "volume", type: "slider", label: "Volume", part, value: Math.round(output.volume ?? 0), min: 0, max: 100, step: 1, unit: "%", disabled: output.volume === null,
      set: (v) => { output.volume = v; send("volume", "sound_volume", { percent: v }); }, commit: redraw });
    const mute = () => ({ id: "mute", type: "toggle", label: "Mute", value: output.muted, set: (muted) => { output.muted = muted; send("mute", "sound_mute", { muted }); redraw(); } });
    const useEqualizer = (withPeace) => act("sound_switch", { peace: withPeace }, withPeace ? "Peace's equalizer is in use." : "Desktopus' equalizer is in use.");
    const soundTab = () => [volume(), mute(),
      state.folder && state.has_peace && { id: "engine", type: "segmented", label: "Equalizer in use", value: ours(state) ? "own" : state.active, options: [{ id: "own", label: "Desktopus" }, { id: "peace", label: "Peace" }], disabled: acting,
        note: ours(state) ? "Starting Peace may switch it on again." : "", set: (v) => v !== (ours(state) ? "own" : state.active) && useEqualizer(v === "peace") },
      state.folder && state.has_more && { id: "more", type: "note", text: "Equalizer APO's config.txt holds more settings of its own. They work on top of this equalizer." },
      state.can_undo && { id: "undo", type: "actions", actions: [{ label: "Undo changes to config.txt", disabled: acting,
        run: () => act("sound_undo", {}, (exact) => (exact ? "config.txt is exactly as it was before Desktopus." : "Another program changed config.txt too, so Desktopus took out only its own changes.")) }] }];

    function notice() {
      if (problem) return { text: problem, action: { label: "Try again", run: () => reload() } };
      if (!state || quiz) return null;
      if (!state.folder) return { text: "The equalizer needs Equalizer APO, a free program. Install it, choose this output in its Device Selector, restart and come back.", action: { label: "Open its website", run: () => invoke("sound_site").catch((e) => toast(say(e))) } };
      if (state.active === "both") return { text: "Desktopus and Peace are both on, so their changes add up.", action: { label: "Use only Desktopus", run: () => useEqualizer(false) } };
      if (output.attached === "no") return { text: "The equalizer cannot be heard here yet. Open Device Selector from the Start menu, tick this output and restart the computer.", action: { label: "Check again", run: () => reload() } };
      if (output.attached === "enhancements_off") return { text: "Audio enhancements are off for this output, and that stops the equalizer. Turn them on in Windows under Settings, System, Sound.", action: { label: "Check again", run: () => reload() } };
      if (ours(state)) return null;
      return { text: state.active === "peace" ? "Peace is your equalizer now. Desktopus can take over: it keeps a copy of config.txt and only pauses Peace." : "The equalizer is off. Desktopus keeps a copy of config.txt before it adds its line.", action: { label: "Use Desktopus", run: () => useEqualizer(false) } };
    }

    reload();
    return {
      tabs() {
        if (!state || !output) return [{ id: "equalizer", label: "Equalizer", items: [!problem && { id: "reading", type: "note", text: "Reading settings…" }] }];
        if (quiz) return [{ id: "compare", label: "Blind test", items: quizTab() }];
        const sound = { id: "sound", label: "Sound", items: soundTab() };
        if (!state.folder) return [sound];
        return [
          { id: "equalizer", label: "Equalizer", items: equalizerTab(), reset: { label: "Reset equalizer", disabled: same(tuning.preset, state.ready_made[0]), run: () => use(state.ready_made[0]) } },
          { id: "compare", label: "Compare", items: compareTab() },
          { id: "presets", label: "Presets", items: presetsTab() },
          sound];
      },
      quick: () => (!state || !output ? [] : [volume(), state.folder && ours(state) ? { id: "preset", type: "select", label: "Equalizer", value: tuning.on ? current()?.name ?? "" : "", set: (name) => name && byName(name),
        options: [...(tuning.on && current() ? [] : [{ id: "", label: tuning.on ? "Your own sound" : "Off" }]), ...state.ready_made.map((p) => ({ id: p.name, label: p.name })), ...state.settings.presets.map((p) => ({ id: p.name, label: p.name, group: "Yours" }))] } : mute()]),
      notice,
      status: () => [device.connection, output && !output.default && "not in use now"].filter(Boolean).join(", "),
      scene: () => ({ on: !!output && !output.muted, level: output?.muted ? 0 : output?.volume ?? undefined }),
      backups: null,
      close() {
        closed = true;
        flush();
        stopComparing();
        quiz = null;
        removeEventListener("focus", back);
        removeEventListener("pagehide", flush);
      },
    };
  }

  return {
    async list() {
      const got = await invoke("sound_state");
      return got.outputs.map((o) => {
        const { title, detail } = names(o.name);
        const [kind, name] = [outputKind(o.name), better(title, got.usb)];
        return { id: `sound:${o.id}`, kind, name, also: title, maker: "", connection: kind === "interface" ? "Audio interface" : detail || "Sound output", battery: null, connected: true,
          // Most computers list many outputs, and only one plays.
          quiet: !o.default, model3d: modelOf(kind, name) };
      });
    },
    open,
  };
}
