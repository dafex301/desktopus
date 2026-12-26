// One list of everything on the desk, from all sources, with a look and a colour for each.
import * as hid from "./pages/hid.js";
import * as monitor from "./pages/monitor.js";
import * as sound from "./pages/sound.js";
import * as studio from "./pages/studio.js";
import { resolve } from "./view3d/viewer.js";
import { cardColors } from "./theme.js";
import { gather } from "./gather.js";

const load = (key) => { try { return JSON.parse(localStorage.getItem(key)) ?? {}; } catch { return {}; } };
const keep = (key, value) => localStorage.setItem(key, JSON.stringify(value));

export async function sources(app) {
  const all = [hid, monitor, sound, studio].map((s) => s.create(app));
  let found = [];
  const looks = new Map();
  let colors = new Map();
  const saved = load("card-colors");
  const shown = load("shown"); // id -> the user's own choice
  const visible = (d) => shown[d.id] ?? !d.quiet;

  async function dress() {
    await Promise.all(found.map(async (d) => looks.set(d.id, await resolve(d))));
    const seen = found.filter(visible);
    colors = cardColors([...seen, ...found.filter((d) => !visible(d))].map((d) => ({ id: d.id, kind: d.kind, look: looks.get(d.id) })), saved);
    keep("card-colors", saved);
  }
  const problems = [];
  return {
    /** What goes on the grid. Failed sources are in `problems`, and keep their last answer. */
    async list() {
      problems.length = 0;
      const lists = await Promise.all(all.map((s) => s.list().catch((e) => (problems.push(String(e?.message ?? e)), null))));
      const known = load("known");
      found = gather(lists, known, found);
      for (const d of found) if (d.connected && visible(d)) {
        const { id, kind, name, maker, words, connection, model3d, model, source } = d;
        known[id] = { id, kind, name, maker, words, connection, model3d, model, source };
      }
      keep("known", known);
      await dress();
      return found.filter(visible);
    },
    problems,
    get shown() { return found.filter(visible); },
    /** Found, but not on the grid. */
    get others() { return found.filter((d) => !visible(d)); },
    look: (d) => looks.get(d.id),
    color: (d) => colors.get(d.id),
    dress,
    async show(d, on) {
      shown[d.id] = on;
      keep("shown", shown);
      if (!on) { const known = load("known"); delete known[d.id]; keep("known", known); }
      await dress();
    },
    open(d, view) {
      if (d.connected) return all[d.source].open(d, view);
      return { tabs: () => [], notice: () => ({ text: "Not connected. Plug it in or wake it up.", action: { label: "Reconnect", run: app.refresh } }), close() {} };
    },
  };
}
