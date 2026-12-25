// The small panel over the tray icon: the devices, and at most two settings of one of them.
import { el } from "./dom.js";
import { draw } from "./controls.js";
import { appTheme, deviceTheme, wear } from "./theme.js";
import { cards } from "./view3d/viewer.js";
import { sources } from "./devices.js";

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);
const flags = new URLSearchParams(location.search);
const clear = flags.has("clear");
document.body.className = clear ? "clear" : "solid";
document.body.classList.toggle("top", flags.has("top"));

let devices = remembered();
let current = null; // id of the selected device
let page = null;
let touched = false; // whether the user changed something on this page
let visit = 0; // drops answers for a device the user has already left
let open = true;

/** What was there last time, so the panel has its tiles at once. */
function remembered() {
  try { return JSON.parse(localStorage.getItem("trayDevices")) ?? []; } catch { return []; }
}

let toastTimer;
function toast(text) {
  $("toast").textContent = text;
  $("toast").classList.add("on");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => $("toast").classList.remove("on"), 5000);
}

const all = sources({ invoke, listen, toast, el, refresh });
const words = (e) => String(e?.message ?? e);

// ---- Light and dark ----

const system = matchMedia("(prefers-color-scheme: dark)");
const dark = () => { const t = localStorage.getItem("theme"); return t ? t === "dark" : system.matches; };
function dress() {
  const night = dark();
  document.documentElement.style.colorScheme = night ? "dark" : "light";
  const color = devices.find((d) => d.id === current)?.color;
  const base = appTheme(night);
  // Accents come from the device, the background stays neutral.
  wear($("panel"), color ? { ...deviceTheme(color, night), panel: base.panel } : base);
  if (!clear) document.body.style.background = base.panel;
  for (const t of $("tiles").children) {
    const d = devices.find((x) => x.id === t.device);
    if (d) wear(t, d.color ? deviceTheme(d.color, night) : base);
  }
}
system.addEventListener("change", dress);
addEventListener("storage", (e) => { if (e.key === "theme") dress(); });

// ---- Tiles ----

/** A tile has room for about twelve letters. */
const short = (text) => { const t = text.split(",")[0].replace(/ receiver$/, ""); return t.length > 12 ? "" : t; };
const power = (d) => (!d.connected ? "Not connected" : d.battery ? `${d.battery.percent}%` : short(d.connection ?? ""));
function tile(d) {
  const old = [...$("tiles").children].find((t) => t.device === d.id);
  const t = old ?? Object.assign(el("button", { class: "tile", onclick: () => select(d.id) }, el("canvas"), el("span")), { device: d.id });
  t.className = `tile${d.connected ? "" : " away"}${d.connected && d.battery?.percent < 40 ? " low" : ""}`;
  t.lastChild.textContent = power(d);
  t.ariaLabel = `${d.name}, ${d.connected && d.battery ? `battery ${d.battery.percent}%` : power(d)}`;
  t.setAttribute("aria-pressed", String(d.id === current));
  return t;
}
function drawTiles() {
  const next = devices.map(tile);
  if (next.length !== $("tiles").children.length || next.some((t, i) => t !== $("tiles").children[i])) $("tiles").replaceChildren(...next);
  $("tiles").classList.toggle("many", devices.length > 6);
  $("tiles").hidden = !devices.length;
}
async function pictures(list) {
  for (const d of list) {
    const canvas = [...$("tiles").children].find((t) => t.device === d.id)?.firstChild;
    const [w, h] = [canvas?.clientWidth, canvas?.clientHeight].map((v) => Math.round(v * devicePixelRatio));
    if (canvas && (canvas.width !== w || canvas.height !== h)) Object.assign(canvas, { width: w, height: h });
    // A device without a picture still has its name for screen readers and its colour.
    if (canvas) await Promise.resolve(all).then((a) => a.look(d)).then((look) => look && cards.paint(canvas, look)).catch((e) => console.warn(d.name, e));
  }
}

// ---- The selected device ----

function about(d) {
  const power = d.battery && `${d.battery.percent}%${d.battery.charging ? ", charging" : ""}`;
  return d.connected ? [d.connection, power].filter(Boolean).join(", ") : "Not connected";
}
function redraw() {
  const d = devices.find((x) => x.id === current);
  $("device").hidden = !d;
  $("all").textContent = d ? "Open all settings" : "Open Desktopus";
  if (!d) return;
  $("name").textContent = d.name;
  $("about").textContent = about(d);
  // What is on screen after a second opening belongs to a page that is closed by now.
  $("settings").inert = !page;
  if (!page) return;
  // Without the reason, a setting that cannot be used yet would be a riddle.
  const why = page.notice?.()?.text;
  draw($("settings"), [why && { id: "notice", type: "note", text: why }, ...page.quick().slice(0, 2)]);
}
function leave() {
  visit++;
  // An open main window reads the device again, once the change is made.
  const id = touched && current;
  Promise.resolve(page?.close?.()).then(() => { if (id) localStorage.setItem("tray:changed", `${id}\n${Date.now()}`); }, () => {});
  touched = false;
  page = null;
}
async function select(id) {
  const same = id === current;
  leave();
  current = id;
  localStorage.setItem("lastDevice", id);
  drawTiles();
  [...$("tiles").children].find((t) => t.device === id)?.scrollIntoView({ block: "nearest" });
  dress();
  // Settings of the same device stay until the new answer is there, so nothing jumps.
  if (!same) draw($("settings"), []);
  redraw();
  const device = devices.find((d) => d.id === id);
  if (device?.source === undefined) return;
  const mine = visit;
  try {
    const opened = await (await all).open(device, { quick: true, redraw: () => { if (mine === visit) redraw(); } });
    if (mine !== visit) return opened.close?.();
    page = opened;
    redraw();
  } catch (e) {
    if (mine !== visit) return;
    $("settings").inert = false;
    draw($("settings"), [{ id: "problem", type: "note", text: words(e) }]);
  }
}

// ---- The list ----

let asked = 0;
async function refresh() {
  const mine = ++asked;
  try {
    const sorted = await all;
    const found = await sorted.list();
    if (mine !== asked || !open) return;
    devices = found.map((d) => ({ ...d, color: sorted.color(d) }));
    // Functions and the source are found again next time.
    localStorage.setItem("trayDevices", JSON.stringify(devices.map(({ source, ...d }) => d)));
    $("empty").textContent = "No devices found";
  } catch (e) {
    if (mine !== asked) return;
    $("empty").textContent = words(e);
  }
  $("empty").hidden = devices.length > 0;
  const last = localStorage.getItem("lastDevice");
  drawTiles();
  if (!devices.length) { leave(); current = null; dress(); return redraw(); }
  pictures(devices);
  const wanted = [current, last].find((id) => devices.some((d) => d.id === id)) ?? devices[0].id;
  if (page && wanted === current) { dress(); redraw(); } else await select(wanted);
}

// ---- The window ----

const hide = () => invoke("hide_tray");
addEventListener("keydown", (e) => { if (e.key === "Escape") hide(); });
// The empty part of the window around the panel belongs to what is behind it.
document.documentElement.addEventListener("pointerdown", (e) => { if (!$("panel").contains(e.target)) hide(); });
addEventListener("contextmenu", (e) => e.preventDefault());
for (const type of ["change", "click"]) $("settings").addEventListener(type, () => { touched = true; });
$("all").onclick = () => invoke("open_device", { id: current ?? "" });

const ready = () => invoke("tray_ready", { height: $("panel").offsetHeight });
await Promise.all([
  listen("tray-hide", () => { open = false; asked++; leave(); $("toast").classList.remove("on"); }),
  listen("tray-show", ({ payload: top }) => { open = true; document.body.classList.toggle("top", top); refresh(); }),
]);
current = devices.find((d) => d.id === localStorage.getItem("lastDevice"))?.id ?? devices[0]?.id ?? null;
$("empty").textContent = "Looking for your devices…";
$("empty").hidden = devices.length > 0;
drawTiles();
dress();
redraw();
pictures(devices);
await document.fonts.ready;
ready();
if (!clear) new ResizeObserver(ready).observe($("panel"));
refresh();
