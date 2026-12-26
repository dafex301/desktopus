// The window: the grid of devices, and one screen for the device that is open.
import { invoke, isDark, listen, mode, onTheme, setMode } from "./bridge.js";
import { el, icon } from "./dom.js";
import { appTheme, deviceTheme, wear } from "./theme.js";
import { draw } from "./controls.js";
import { sources } from "./devices.js";
import { cards, modelFile, shippedModel, viewer } from "./view3d/viewer.js";
import { chain, MOST, nameKey, pack, same, unpack } from "./share.js";

const $ = (id) => document.getElementById(id);
const WIDE = new Set(["keyboard", "tablet"]);
const LOW = 40;

let toastTimer;
function toast(text, action) {
  $("toast").replaceChildren(el("span", {}, text), ...(action ? [el("button", { onclick: () => { $("toast").classList.remove("on"); action.run(); } }, action.label)] : []));
  $("toast").classList.add("on");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $("toast").classList.remove("on"), 6000);
}

const round = (name, label, onclick) => el("button", { class: "round", ariaLabel: label, title: label, onclick }, icon(name));
const themeButton = () => {
  const b = round("moon", "", () => setMode(isDark() ? "light" : "dark"));
  onTheme((dark) => { b.replaceChildren(icon(dark ? "sun" : "moon")); b.title = b.ariaLabel = dark ? "Switch to light mode" : "Switch to dark mode"; });
  return b;
};

// ---- the grid ----
const desk = await sources({ invoke, listen, toast, el, refresh: () => refresh() });
const nodes = new Map(); // device id -> its card
let scanning = null;

function refresh() {
  return (scanning ??= (async () => {
    $("home").classList.add("busy");
    try {
      await desk.list();
      drawGrid();
      if (desk.problems.length) toast(desk.problems[0]);
      // What was away may be back, or gone.
      const again = open && desk.shown.find((d) => d.id === open.device.id);
      if (again && again.connected !== open.device.connected) await show(again);
      else if (again) { open.device = again; drawScreen(); }
    } finally {
      $("home").classList.remove("busy");
      scanning = null;
    }
  })());
}

function card(onclick, extra) {
  const canvas = el("canvas", { ariaHidden: "true" });
  const picture = el("img", { alt: "", src: "" });
  const node = el("button", { class: "card", onclick: () => onclick(node.device, node) }, picture, canvas,
    el("b", {}), el("span", { class: "sub" }), el("span", { class: "battery" }), extra);
  node.onpointermove = (e) => {
    if (e.pointerType === "touch" || open || !node.device.connected) return;
    const r = node.getBoundingClientRect();
    cards.hover(canvas, desk.look(node.device), ((e.clientX - r.left) / r.width) * 2 - 1, ((e.clientY - r.top) / r.height) * 2 - 1);
  };
  node.onpointerleave = () => cards.leave(canvas);
  return node;
}
function fillCard(node, d) {
  node.device = d;
  const look = desk.look(d);
  wear(node, deviceTheme(desk.color(d), isDark()));
  node.classList.toggle("wide", WIDE.has(d.kind));
  node.classList.toggle("away", !d.connected);
  const [picture, canvas, name, sub, battery] = node.children;
  name.textContent = d.name;
  sub.textContent = d.connected ? d.connection : "Not connected";
  battery.hidden = !d.battery || !d.connected;
  if (d.battery) {
    battery.textContent = `${d.battery.percent}%${d.battery.charging ? " charging" : ""}`;
    battery.classList.toggle("low", d.battery.percent < LOW && !d.battery.charging);
  }
  const want = `${look.key} ${look.choice} ${node.clientWidth}`;
  if (node.painted === want) return;
  node.painted = want;
  picture.src = look.still ?? "";
  picture.hidden = !look.still;
  cards.paint(canvas, look).then((done) => { if (done !== false) picture.hidden = true; }, (e) => console.warn("Card picture:", e));
}
function drawGrid() {
  const list = desk.shown;
  const away = list.filter((d) => !d.connected).length;
  $("count").textContent = list.length ? `${list.length - away} connected${away ? `, ${away} not connected` : ""}` : "";
  for (const [id, n] of nodes) if (!list.some((d) => d.id === id)) { n.remove(); nodes.delete(id); }
  for (const d of list) if (!nodes.has(d.id)) nodes.set(d.id, card(show));
  const order = list.map((d) => nodes.get(d.id));
  if (list.length) $("grid").replaceChildren(...order, addCard);
  else $("grid").replaceChildren(empty());
  const more = desk.others.length;
  addCard.querySelector(".sub").textContent = more ? `${more} more found` : "Plug in or pair one";
  list.forEach((d, i) => fillCard(order[i], d));
}

const addCard = el("button", { class: "card plus", onclick: () => addDevice() }, el("i", {}, icon("plus")), el("b", {}, "Add device"), el("span", { class: "sub" }));
const empty = () => el("div", { class: "empty" }, el("h2", {}, "Connect your first device"), el("p", {}, "Plug in a mouse, keyboard, controller, camera or microphone, or pair it over Bluetooth."),
  el("div", { class: "options" }, el("button", { class: "option primary", onclick: refresh }, "Look again"), desk.others.length ? el("button", { class: "option", onclick: () => addDevice() }, "Show what was found") : null));

// What was found but is not on the grid, behind the card with the plus.
const picks = el("div", { class: "picks" });
const noPicks = el("p", { class: "none" });
const picker = el("input", { type: "file", accept: ".json", hidden: true, ariaLabel: "Open a shared file", onchange: async () => { const [f] = picker.files; picker.value = ""; if (f && await openFile(f)) $("add").close(); } });
$("add").append(el("header", {}, el("h2", {}, "Add device"), round("close", "Close", () => $("add").close())), noPicks, picks,
  el("footer", {}, el("p", {}, "Not here? Plug it in, wake it up or pair it over Bluetooth."), picker, el("button", { class: "option", onclick: () => picker.click() }, "Open a shared file"), el("button", { class: "option", onclick: async () => { await refresh(); drawPicks(); } }, "Look again")));
$("add").onclick = (e) => { if (e.target === $("add")) $("add").close(); };
function drawPicks() {
  const list = desk.others;
  noPicks.hidden = !!list.length;
  noPicks.textContent = "Everything that was found is already on your desk.";
  const add = async (d) => {
    await desk.show(d, true);
    drawGrid();
    if (desk.others.length) { drawPicks(); picks.firstChild?.focus(); } else $("add").close();
  };
  picks.replaceChildren(...list.map((d) => {
    const node = card(add, el("i", {}, icon("plus")));
    node.setAttribute("aria-label", `Add ${d.name}`);
    return node;
  }));
  list.forEach((d, i) => fillCard(picks.children[i], d));
}
function addDevice() { $("add").showModal(); drawPicks(); }

let sizing;
new ResizeObserver(() => { clearTimeout(sizing); sizing = setTimeout(() => { if (!open) for (const n of nodes.values()) fillCard(n, n.device); }, 150); }).observe($("grid"));

// ---- the device screen ----
let open = null; // { device, page, tab, picked, view, history }
const marks = new Map();

/** The box the model sits in, next to the panel or above it. */
const area = (w, h) => (w > 900 ? { x: (w - 480) * 0.07, y: h * 0.19, w: (w - 480) * 0.86, h: h * 0.64 } : { x: 10, y: 130, w: w - 20, h: Math.max(110, h * 0.42 - 140) });
const boxOf = (node) => {
  if (!node?.isConnected) return null;
  const [r, s] = [node.getBoundingClientRect(), $("screen").getBoundingClientRect()];
  return { x: r.left - s.left, y: r.top - s.top, w: r.width, h: r.height };
};

function enter(mine) {
  const alive = () => open === mine && mine.page;
  mine.page = desk.open(mine.device, {
    quick: false,
    redraw: () => { if (alive()) drawScreen(); },
    show: () => { if (alive()) drawScene(); },
    goTab: (id) => { if (open === mine) goTab(id); },
    pick: (id) => { if (open === mine) pick(id); },
  });
}
function clearItems() {
  $("items").controls?.forEach((c) => { c.close?.(); c.node.remove(); });
  $("items").controls = undefined;
}

async function show(d, from) {
  if (open && from) return;
  const [first, step] = [!open, open && desk.shown.findIndex((x) => x.id === d.id) - desk.shown.findIndex((x) => x.id === open.device.id)];
  open?.page.close();
  clearItems();
  $("items").scrollTop = 0;
  const mine = (open = { device: d, tab: null, picked: null, view: "Angle", history: null, page: null });
  enter(mine);
  localStorage.setItem("lastDevice", d.id);
  $("screen").hidden = false;
  $("home").inert = true;
  wear($("screen"), deviceTheme(desk.color(d), isDark()));
  drawScreen();
  if (first) { $("screen").classList.add("moving"); $("back").focus({ preventScroll: true }); }
  const look = desk.look(d);
  $("still").hidden = viewer.available;
  $("still").src = viewer.available ? "" : look.still ?? "";
  try {
    if (viewer.available) await (first ? viewer.open({ host: $("screen"), look, from: boxOf(from), area }) : viewer.swap(look, step < 0 ? -1 : 1));
  } catch (e) { console.warn("3D view:", e); flat(); }
  if (open !== mine) return;
  $("screen").classList.remove("moving");
  drawScreen();
}

async function close() {
  if (!open) return;
  const { device, page } = open;
  open = null;
  page.close();
  $("screen").classList.add("moving");
  drawGrid();
  const node = nodes.get(device.id);
  node?.scrollIntoView({ block: "nearest" });
  if (viewer.available) await viewer.close(boxOf(node)).catch((e) => console.warn("3D view:", e));
  if (open) return;
  $("screen").hidden = true;
  $("home").inert = false;
  node?.focus({ preventScroll: true });
}

function flat() {
  $("still").hidden = false;
  if (open) $("still").src = desk.look(open.device).still ?? "";
  drawScreen();
}
viewer.onLost = flat;
viewer.onTurn = () => { if (open?.view) { open.view = null; drawBar(); } };
viewer.onPart = (part) => {
  if (!open) return;
  const item = now().items.find((i) => i?.part === part);
  if (item) pick(item.id);
  else open.page.onPart?.(part);
};

/** The open tab, or an empty one for a device without settings. */
function now() {
  const tabs = open.page.tabs();
  const tab = tabs.find((t) => t.id === open.tab) ?? tabs[0];
  open.tab = tab?.id ?? null;
  return { tabs, tab, items: (tab?.items ?? []).flat().filter(Boolean) };
}
function goTab(id) {
  Object.assign(open, { tab: id, picked: null, history: null });
  $("items").scrollTop = 0;
  const { tab } = now();
  if (tab?.camera) { open.view = null; viewer.pose(tab.camera); }
  else if (open.view !== "Angle") { open.view = "Angle"; viewer.look("Angle"); }
  drawScreen();
}
function pick(id) {
  const item = now().items.find((i) => i.id === id);
  if (!item) return;
  Object.assign(open, { picked: id, view: null });
  if (item.part) viewer.face(item.part);
  drawScreen();
  $("items").querySelector(`[data-item="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "nearest" });
}

/** Only the model, for what a controller sends many times a second. */
function drawScene() {
  if (!viewer.available) return;
  const scene = open.page.scene?.() ?? {};
  viewer.set({ ...scene, picked: scene.picked ?? open.part, accent: deviceTheme(desk.color(open.device), isDark()).accent });
}

function drawScreen() {
  if (!open?.page) return;
  const { device: d, page } = open;
  const { tabs, tab, items } = now();
  $("name").textContent = d.name;
  $("name").classList.toggle("long", d.name.length > 18);
  $("status").textContent = page.status?.() ?? (d.connected ? [d.connection, d.battery && `battery ${d.battery.percent}%`].filter(Boolean).join(", ") : "Not connected");
  $("screen").classList.toggle("away", !d.connected);

  $("tabs").hidden = tabs.length < 2;
  buttons($("tabs"), tabs.map((t) => ({ id: t.id, label: t.label, on: t === tab && !open.history, run: () => goTab(t.id) })));
  const notice = page.notice?.(open.tab);
  const text = notice?.text ?? "";
  if ($("notice").firstChild?.textContent !== text || $("notice").action !== notice?.action?.label) {
    $("notice").action = notice?.action?.label;
    $("notice").replaceChildren(el("p", {}, text), ...(notice?.action ? [el("button", { class: "option primary", onclick: () => open?.page.notice?.(open.tab)?.action?.run() }, notice.action.label)] : []));
  }
  $("notice").hidden = !text;

  // Numbers tie a row to a place on the model.
  const known = new Set(viewer.available ? viewer.parts() : []);
  const numbered = open.history ? [] : items.filter((i) => i.part && (known.has(i.part) || !viewer.available));
  const numbers = new Map(numbered.map((i, n) => [i.id, n + 1]));
  draw($("items"), open.history ?? items, { numbers, picked: open.picked, pick });
  for (const [id, m] of marks) if (!numbers.has(id)) { m.remove(); marks.delete(id); }
  // A controller has more than twenty.
  $("marks").classList.toggle("many", numbered.length > 8);
  for (const i of numbered) {
    let m = marks.get(i.id);
    if (!m) { m = el("button", { class: "mark", onclick: () => pick(i.id) }); marks.set(i.id, m); $("marks").append(m); }
    m.textContent = numbers.get(i.id);
    m.ariaLabel = i.label;
    m.setAttribute("aria-pressed", String(open.picked === i.id));
  }
  if (viewer.available) {
    viewer.marks(numbered.map((i) => ({ part: i.part, node: marks.get(i.id) })));
    open.part = items.find((i) => i.id === open.picked)?.part;
    drawScene();
  }

  const foot = [round("trash", `Remove ${d.name}`, remove)];
  if (d.connected) foot.push(round("share", "Share this device as a file", share));
  if (page.backups) foot.push(round("history", "Backups", backups));
  if (open.history) foot.push(el("button", { class: "option", onclick: () => { open.history = null; drawScreen(); } }, "Back to settings"));
  else if (tab?.reset) foot.push(el("button", { class: "option", disabled: !!tab.reset.disabled, onclick: () => tab.reset.run() }, tab.reset.label));
  const sign = foot.map((b) => `${b.ariaLabel ?? b.textContent}${b.disabled}`).join();
  if ($("foot").sign !== sign) { $("foot").sign = sign; $("foot").replaceChildren(...foot); }
  else if (tab?.reset && !open.history) $("foot").lastChild.onclick = foot.at(-1).onclick;
  drawBar();
}

/** A row of buttons that keeps its nodes, and so the keyboard focus, while the choices stay the same. */
function buttons(box, list) {
  const sign = list.map((b) => b.id).join("\n");
  if (box.sign !== sign) {
    box.sign = sign;
    box.replaceChildren(...list.map((b, i) => el("button", { onclick: () => box.list[i].run() })));
  }
  box.list = list;
  list.forEach((b, i) => {
    const node = box.children[i];
    if (b.color) { node.className = "dot"; node.ariaLabel = node.title = b.label; node.style.setProperty("--dot", b.color); } else if (node.textContent !== b.label) node.textContent = b.label;
    node.setAttribute("aria-pressed", String(b.on));
  });
}
const views = el("div", { role: "group", ariaLabel: "View" });
const versions = el("div", { role: "group" });
$("bar").append(views, versions);

function drawBar() {
  const look = desk.look(open.device);
  buttons(views, ["Angle", "Front", "Side", "Back", "Top"].map((v) => ({ id: v, label: v, on: open.view === v, run: () => { Object.assign(open, { view: v, picked: null }); viewer.look(v); drawScreen(); } })));
  versions.ariaLabel = look.exact ? "Your version" : "Color of the model";
  versions.hidden = look.choices.length < 2;
  buttons(versions, look.choices.map((c) => ({ id: c.id, label: c.name, color: c.color, on: c.id === look.choice, run: async () => {
    look.choose(c.id);
    await desk.dress();
    if (!open) return;
    wear($("screen"), deviceTheme(desk.color(open.device), isDark()));
    drawScreen();
    await viewer.swap(desk.look(open.device), 0).catch((e) => { console.warn("3D view:", e); flat(); });
  } })));
  $("bar").hidden = !viewer.available;
}

async function remove() {
  const { device } = open;
  await desk.show(device, false);
  await close();
  toast(`${device.name} removed`, { label: "Undo", run: async () => { await desk.show(device, true); await refresh(); } });
}

async function backups() {
  const mine = open;
  const { page } = mine;
  const fill = async () => {
    const list = await page.backups.list();
    if (open !== mine) return;
    mine.history = [
      { id: "save", type: "actions", label: "Backups", note: "Desktopus also saves one before it changes anything.", actions: [{ label: "Save one now", run: () => act(page.backups.save, "Backup saved") }] },
      ...list.map((b) => ({ id: `b${b.id}`, type: "actions", label: new Date(b.saved_at).toLocaleString([], { dateStyle: "medium", timeStyle: "short" }), actions: [{ label: "Go back to this", run: () => act(() => page.backups.restore(b.id), "Backup restored") }] })),
      !list.length && { id: "none", type: "note", text: "No backups yet." },
    ].filter(Boolean);
    drawScreen();
  };
  const act = async (job, done) => { try { await job(); toast(done); await fill(); } catch (e) { toast(String(e?.message ?? e)); } };
  if (mine.history) { mine.history = null; return drawScreen(); }
  await fill().catch((e) => toast(String(e?.message ?? e)));
}

const step = (by) => { const list = desk.shown; const at = list.findIndex((d) => d.id === open.device.id); if (list.length > 1) show(list[(at + by + list.length) % list.length]); };
$("back").append(icon("back"), "All devices");
$("back").onclick = close;
$("steps").append(round("back", "Previous device", () => step(-1)), round("next", "Next device", () => step(1)), themeButton());
addEventListener("keydown", (e) => { if (e.key === "Escape" && open && !$("settings").open && !$("add").open && !e.defaultPrevented) close(); });

// ---- settings of the app ----
const userModels = () => JSON.parse(localStorage.getItem("models:user") ?? "{}");
async function loadModels() {
  const list = await invoke("model_list");
  localStorage.setItem("models:user", JSON.stringify(Object.fromEntries(list.map((m) => [m.id, JSON.parse(m.text)]))));
}
// Models that came in a shared file find their device by its name, also when it is plugged in later.
const named = () => JSON.parse(localStorage.getItem("models:name") ?? "{}");
const unname = (id) => localStorage.setItem("models:name", JSON.stringify(Object.fromEntries(Object.entries(named()).filter(([, v]) => v !== id))));

/** Any file Desktopus can take. Everything is checked before the first part of it is kept. */
async function openFile(f) {
  try {
    if (f.size > MOST) throw new Error("The file is too large.");
    const { name, kind, definition, models } = unpack(await f.text());
    const { check, load } = await import("./view3d/model.js");
    for (const m of models) { const wrong = check(m); if (wrong.length) throw new Error(`Its 3D model cannot be used: ${wrong[0]}`); }
    const of = (id) => models.find((m) => m.id === id) ?? modelFile(id);
    if (models.length) await load(models[0].id, of, kind);
    // A model the user already has under this name, but another one, is not replaced without a word.
    const own = userModels();
    const fresh = [];
    for (const m of models) {
      if (same(await shippedModel(m.id), m) || (Object.hasOwn(own, m.id) && same(own[m.id], m))) continue;
      if (Object.hasOwn(own, m.id) && name) throw new Error(`You already have another 3D model called ${m.id}. Remove it in the settings first.`);
      fresh.push(m);
    }
    const def = definition && await invoke("import_definition", { text: JSON.stringify(definition) });
    for (const m of fresh) await invoke("model_save", { id: m.id, text: JSON.stringify(m) });
    if (fresh.length) await loadModels();
    if (models.length && name && def?.model3d !== models[0].id) localStorage.setItem("models:name", JSON.stringify({ ...named(), [nameKey({ kind, name })]: models[0].id }));
    await refresh();
    for (const n of nodes.values()) n.painted = null;
    drawGrid();
    const title = name ?? def?.name;
    const here = title && desk.shown.some((d) => nameKey(d) === nameKey({ kind, name: title }));
    toast(title ? (here ? `Added ${title}` : `Added ${title}. It appears when you connect it.`) : "Model added. Choose its device in the settings.");
    return true;
  } catch (e) { toast(String(e?.message ?? e)); return false; }
}

/** The open device as one file in the Downloads folder. */
async function share() {
  const { device } = open;
  try {
    const about = device.definition && !device.definition.startsWith("perihub-") ? await invoke("definition", { id: device.definition }) : null;
    const look = desk.look(device);
    const models = look.exact ? await chain(look.model.id, modelFile, device.kind) : [];
    const file = await invoke("save_share", { name: device.name, text: pack(device, about, models) });
    toast(`Saved in Downloads as ${file}. Anyone can open it in Desktopus.`);
  } catch (e) { toast(String(e?.message ?? e)); }
}

async function drawSettings() {
  const start = await invoke("autostart").catch(() => null);
  const alerts = await invoke("battery_alerts").catch(() => null);
  const models = userModels();
  const chosen = JSON.parse(localStorage.getItem("models:for") ?? "{}");
  const redo = async () => { await desk.dress(); for (const n of nodes.values()) n.painted = null; drawGrid(); drawSettings(); };
  const use = (id, model) => { if (model) chosen[id] = model; else delete chosen[id]; localStorage.setItem("models:for", JSON.stringify(chosen)); return redo(); };
  const items = [
    { id: "mode", type: "segmented", label: "Appearance", value: mode() ?? "", options: [{ id: "", label: "Like the system" }, { id: "light", label: "Light" }, { id: "dark", label: "Dark" }], set: (v) => { setMode(v); drawSettings(); } },
    start !== null && { id: "start", type: "toggle", label: "Start when I sign in", value: start, set: async (on) => { await invoke("set_autostart", { on }).catch((e) => toast(String(e))); drawSettings(); } },
    alerts !== null && { id: "battery", type: "toggle", label: "Tell me when a battery is low", note: "At 20%, for mice and Bluetooth devices, while Desktopus runs in the tray.", value: alerts, set: async (on) => { await invoke("set_battery_alerts", { on }).catch((e) => toast(String(e))); drawSettings(); } },
    { id: "device", type: "file", label: "Open a file", note: "A device somebody shared, a device file, a VIA key layout or a 3D model.", accept: ".json", action: "Open a file", run: async (f) => { await openFile(f); drawSettings(); } },
    ...Object.values(models).map((m) => ({ id: `model-${m.id}`, type: "select", label: m.id, value: Object.keys(chosen).find((id) => chosen[id] === m.id) ?? desk.shown.find((d) => named()[nameKey(d)] === m.id)?.id ?? "", options: [{ id: "", label: "Not used" }, ...desk.shown.filter((d) => d.kind === m.kind).map((d) => ({ id: d.id, label: d.name }))],
      set: async (id) => { for (const [k, v] of Object.entries(chosen)) if (v === m.id) delete chosen[k]; unname(m.id); await use(id, id && m.id); },
      items: [{ id: "drop", type: "actions", actions: [{ label: "Remove this model", run: async () => { for (const [k, v] of Object.entries(chosen)) if (v === m.id) delete chosen[k]; localStorage.setItem("models:for", JSON.stringify(chosen)); unname(m.id); await invoke("model_remove", { id: m.id }); await loadModels(); await redo(); } }] }] })),
  ];
  draw($("settings").querySelector(".items"), items);
}
$("settings").append(el("header", {}, el("h2", {}, "Settings"), round("close", "Close", () => $("settings").close())), el("div", { class: "items" }));
$("settings").onclick = (e) => { if (e.target === $("settings")) $("settings").close(); };

$("tools").append(round("refresh", "Look for devices again", refresh), round("gear", "Settings", () => { drawSettings(); $("settings").showModal(); }), themeButton());
onTheme((dark) => {
  invoke("window_theme", { theme: mode() }).catch(() => {});
  wear(document.body, appTheme(dark));
  for (const n of nodes.values()) wear(n, deviceTheme(desk.color(n.device), dark));
  if ($("add").open) for (const n of picks.children) wear(n, deviceTheme(desk.color(n.device), dark));
  if (open) { wear($("screen"), deviceTheme(desk.color(open.device), dark)); drawScreen(); }
});

await loadModels().catch((e) => console.warn("Models:", e));
let last = Date.now();
await refresh();
addEventListener("focus", () => { if (!open && Date.now() - last > 10000) { last = Date.now(); refresh(); } });
// The tray panel changed this device: read it again.
addEventListener("storage", (e) => {
  if (e.key !== "tray:changed" || !open || e.newValue?.split("\n")[0] !== open.device.id) return;
  open.page.close();
  clearItems();
  enter(open);
  drawScreen();
});
const jump = async (id) => { const d = desk.shown.find((x) => x.id === id); if (d && d.id !== open?.device.id) await show(d); };
await listen("open-device", ({ payload }) => jump(payload));
invoke("take_open_device").then((id) => id && jump(id), () => {});
