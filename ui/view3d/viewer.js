// The 3D view of the whole app: pictures on cards, the turn under the pointer, and the big view of
// one device. three.js and the models are loaded when they are first needed, and leave again after a while.
// docs/interface.md says how the page uses it.
import { BODY_COLORS, KIND_COLORS } from "../theme.js";
import { nameKey } from "../share.js";
import { cardFrame, FITS, PICTURE, scaleIn, WIDE } from "./frame.js";

const calm = matchMedia("(prefers-reduced-motion: reduce)");
const here = (path) => new URL(path, import.meta.url).href;
const saved = (key) => { try { return JSON.parse(localStorage.getItem(key)) ?? {}; } catch { return {}; } };
const TAU = Math.PI * 2;

// ---- which model a device gets ----

const hash = (text) => { let h = 5381; for (let i = 0; i < text.length; i++) h = (h * 33 + text.charCodeAt(i)) % 4294967291; return h.toString(36); };
const files = new Map(); // model files of the app, by id
const file = (id) => files.get(id) ?? (files.set(id, fetch(here(`../models/${id}.json`)).then((r) => { if (!r.ok) throw new Error(`${id}.json is missing`); return r.json(); })), files.get(id));
const broken = new Set();

/** One model file, the user's own before that of the app. */
export async function modelFile(id) {
  const own = saved("models:user");
  return Object.hasOwn(own, id) ? own[id] : file(id);
}
/** The model file that comes with the app, or null. */
export const shippedModel = (id) => file(id).catch(() => { files.delete(id); return null; });

/** The real model of a device: the one the user chose, the one that came in a shared file, else the one its device file names. */
async function exactModel(device) {
  const read = modelFile;
  for (const id of [saved("models:for")[device.id], saved("models:name")[nameKey(device)], device.model3d]) {
    if (!id) continue;
    try { return await (await import("./model.js")).load(id, read, device.kind); } catch (e) {
      if (!broken.has(`${id} ${e.message}`)) console.warn(`3D model ${id}, using another one:`, e.message);
      broken.add(`${id} ${e.message}`);
    }
  }
  return null;
}
const hex = (paint) => (typeof paint === "string" ? paint : paint.color);
/** What people see first on a product, and its other colours. */
const SHOWS = { mouse: ["body", "side", "wheel", "rim", "accent"], controller: ["body", "key", "stick", "dpad", "face", "accent"], keyboard: ["cap", "frame", "modifier", "accent", "ink"], webcam: ["body"], mic: ["body"], monitor: ["body"], interface: ["body"] };

export async function resolve(device) {
  const kind = FITS[device.kind] ? device.kind : "other";
  const model = await exactModel(device);
  const { keys, labels, sticks, buttons } = device.model ?? {};
  const pad = kind === "controller";
  const about = { keys: kind === "keyboard" && keys?.length ? keys.map((k) => ({ ...k, h: k.h ?? 1 })) : undefined, ...(pad && { labels, sticks, buttons }), ...(kind === "monitor" && device.words && { words: device.words }) };
  const choices = model ? Object.entries(model.finishes).map(([name, f]) => ({ id: name, name, color: hex(f[SHOWS[kind][0]]) }))
    : Object.entries(BODY_COLORS).map(([name, color]) => ({ id: name, name, color }));
  const usual = model ? choices[0].id : KIND_COLORS[kind];
  const wanted = saved("model-colors")[device.id];
  const choice = choices.some((c) => c.id === wanted) ? wanted : usual;
  const body = choices.find((c) => c.id === choice).color;
  const accents = model ? SHOWS[kind].slice(1).map((n) => hex(model.finishes[choice][n])) : [];
  const special = about.keys || about.words || (pad && ((sticks ? sticks === "symmetric" : labels === "playstation") || buttons > 20));
  const look = {
    key: [model ? model.id : `generic-${kind}`, choice, hash(JSON.stringify([model, about.keys, labels, sticks, buttons, about.words]))].join(":"),
    kind, exact: !!model, body, accents, choice, choices, model, ...about,
    /** The shipped picture shows this very look. */
    shipped: !model && choice === usual && !special,
    still: null,
    choose(id) {
      const all = saved("model-colors");
      all[device.id] = id;
      localStorage.setItem("model-colors", JSON.stringify(all));
    },
  };
  look.still = look.shipped ? still(kind) : (await kept(look)) ?? (model ? null : still(kind));
  return look;
}
const still = (kind) => here(`../assets/stills/${kind}.webp`);

// ---- pictures, kept in the web view's own storage ----

const done = (r) => new Promise((yes, no) => { r.onsuccess = () => yes(r.result); r.onerror = () => no(r.error); });
let opened;
function store(mode) {
  opened ??= (() => { const r = indexedDB.open("pictures", 1); r.onupgradeneeded = () => r.result.createObjectStore("pictures"); return done(r); })();
  return opened.then((db) => db.transaction("pictures", mode).objectStore("pictures"));
}
const MOST = 60;
/** Changes with the code, so that pictures of an older version are made again. */
let code = null;
const version = () => (code ??= Promise.all(["world", "generic", "legend", "shape", "parts", "mouse", "pad", "keyboard", "desk"].map((f) => fetch(here(`./${f}.js`)).then((r) => r.text()))).then((all) => hash(all.join(""))));

const urls = new Map(); // look.key -> { url, fit } of its picture
/** The address of a picture made before, or null. */
async function kept(look) {
  if (!urls.has(look.key)) {
    const found = await version().then(async (v) => done((await store("readonly")).get(`${look.key} ${v}`))).catch(() => null);
    if (found && !urls.has(look.key)) urls.set(look.key, { url: URL.createObjectURL(found.blob), fit: found.fit });
  }
  return urls.get(look.key)?.url ?? null;
}
async function keep(look, canvas, fit) {
  const blob = await new Promise((r) => canvas.toBlob(r, "image/webp", 0.92));
  if (!blob) return;
  if (!urls.has(look.key)) urls.set(look.key, { url: URL.createObjectURL(blob), fit });
  look.still = urls.get(look.key).url;
  const v = await version();
  const s = await store("readwrite");
  const names = await done(s.getAllKeys());
  if (names.length >= MOST) s.clear();
  s.put({ blob, fit }, `${look.key} ${v}`);
}
async function load(url) {
  const image = new Image();
  image.src = url;
  await image.decode();
  return image;
}
/** A picture of a look, from the app or made before: { image, fit }, or null. */
async function pictureOf(look) {
  try {
    if (look.shipped) return { image: await load(still(look.kind)), fit: FITS[look.kind] };
    if (await kept(look)) { const { url, fit } = urls.get(look.key); return { image: await load(url), fit }; }
  } catch (e) { console.warn("Picture:", e); }
  return null;
}
/** Makes one, with the model in the middle and room for its shadow. */
async function render(look) {
  const model = await live(look);
  const w = (WIDE.has(look.kind) ? PICTURE.wide : PICTURE.narrow) * 2;
  const h = PICTURE.h * 2;
  world.dress(model, look.exact ? {} : { accent: model.accent });
  world.move(model, Infinity);
  const rect = cardFrame(w / 2, h / 2, PICTURE.foot);
  world.draw(model, { w, h, rect: { x: 0, y: rect.y * 2, w, h: rect.h * 2 }, azimuth: model.home[0], polar: model.home[1] });
  const image = Object.assign(document.createElement("canvas"), { width: w, height: h });
  world.copy(image.getContext("2d"), w, h);
  // The big view shares the canvas: it gets its own picture back before anyone sees this one.
  if (stage?.model === model) { world.dress(model, stage.scene); world.move(model, Infinity); }
  if (stage?.model) paintStage();
  return { image, fit: model.fit };
}
/** Puts a picture on a canvas of `w` by `h` pixels, the model in `rect`. */
function place(g, { image, fit }, rect) {
  const [iw, ih] = [image.naturalWidth || image.width, image.naturalHeight || image.height];
  const k = ih / PICTURE.h;
  const own = cardFrame(iw, ih, PICTURE.foot * k);
  const from = scaleIn({ ...own, y: 6 * k, h: ih - 78 * k }, fit);
  const to = scaleIn(rect, fit);
  const s = to.unit / from.unit;
  g.drawImage(image, to.x - from.x * s, to.y - from.y * s, iw * s, ih * s);
}

// ---- the world, while it is needed ----

let world = null;
let coming = null;
let bed = 0;
let stage = null; // the big view
const hovers = new Map(); // canvas -> the card under the pointer
let painting = 0;
let frame = 0;

const used = () => [stage?.model, stage?.next, ...[...hovers.values()].map((h) => h.model)].filter(Boolean);
/** The model of a look, ready to draw. A broken one becomes the generic model of its kind. */
async function live(look) {
  clearTimeout(bed);
  if (!viewer.available) throw new Error("no 3D here");
  coming ??= import("./world.js").then((m) => {
    try { world = m.create(); } catch (e) { viewer.available = false; throw e; }
    const mine = world;
    mine.canvas.addEventListener("webglcontextlost", (e) => { e.preventDefault(); if (world === mine) lost(); });
    listen(mine.canvas);
    return mine;
  });
  const mine = coming;
  try {
    const w = await mine;
    try { return await w.get(look, used); } catch (e) {
      if (world !== w || !look.exact) throw e;
      console.warn("3D model, using a generic one:", e);
      return await w.get({ ...look, exact: false, model: null, key: `${look.key} generic`, body: BODY_COLORS[KIND_COLORS[look.kind]] }, used);
    }
  } catch (e) {
    if (coming === mine && !world) coming = null;
    throw e;
  } finally { rest(); }
}
function drop() {
  clearTimeout(bed);
  const old = world;
  world = coming = null;
  old?.dispose();
}
/** With nothing on screen the graphics card gets its memory back, after a moment. */
function rest(wait = 30000) {
  clearTimeout(bed);
  bed = setTimeout(() => { if (!stage && !hovers.size && !painting && world) drop(); }, wait);
}
document.addEventListener("visibilitychange", () => { if (document.hidden) rest(3000); });
function lost() {
  viewer.available = false;
  hovers.clear();
  if (stage) finish(stage);
  drop();
  viewer.onLost();
}

// ---- drawing: only while something moves ----

const kick = () => { frame ||= requestAnimationFrame(tick); };
let last = 0;
function tick(now) {
  frame = 0;
  // Fast screens ask for up to 240 pictures a second. Half of that looks the same and costs half.
  if (now - last < 11) return kick();
  // A long gap counts as one frame, or things would jump after a pause.
  const dt = now - last > 200 ? 16 : Math.min(50, now - last);
  last = now;
  let busy = false;
  if (stage) busy = moveStage(dt);
  else for (const [canvas, h] of hovers) if (turnCard(canvas, h, dt)) busy = true;
  if (busy) kick();
}
const towards = (now, to, dt, speed, small = 0.001) => (calm.matches || Math.abs(to - now) < small ? to : now + (to - now) * (1 - Math.exp(-dt / speed)));
const density = () => Math.min(2, Math.max(1.5, devicePixelRatio || 1));

// ---- cards ----

const latest = new WeakMap(); // canvas -> the look it was last asked for
let queue = Promise.resolve();
function fitCanvas(canvas) {
  const [w, h, q] = [canvas.clientWidth, canvas.clientHeight, density()];
  const [pw, ph] = [Math.round(w * q), Math.round(h * q)];
  if (canvas.width !== pw) canvas.width = pw;
  if (canvas.height !== ph) canvas.height = ph;
  return { w: pw, h: ph, rect: scaled(cardFrame(w, h), q) };
}
const scaled = (r, q) => ({ x: r.x * q, y: r.y * q, w: r.w * q, h: r.h * q });

export const cards = {
  /** False when there is nothing to draw it with. */
  async paint(canvas, look) {
    latest.set(canvas, look);
    painting++;
    try {
      let picture = await pictureOf(look);
      if (!picture) {
        if (!viewer.available) return false;
        // One after the other, with room for the page in between.
        const mine = queue.then(async () => {
          if (latest.get(canvas) !== look) return null;
          const ready = await pictureOf(look); // the same look may be on another card
          if (ready) return ready;
          const made = await render(look);
          await keep(look, made.image, made.fit).catch((e) => console.warn("Picture:", e));
          return made;
        });
        queue = mine.catch(() => {}).then(() => new Promise((r) => setTimeout(r)));
        picture = await mine;
      }
      if (latest.get(canvas) !== look) return true;
      if (!picture || !canvas.clientWidth) return false;
      if (hovers.get(canvas)?.model) return true;
      const { w, h, rect } = fitCanvas(canvas);
      const g = canvas.getContext("2d");
      g.clearRect(0, 0, w, h);
      g.imageSmoothingQuality = "high";
      place(g, picture, rect);
      return true;
    } catch (e) {
      if (viewer.available) throw e;
      return false;
    } finally { painting--; rest(); }
  },
  /** `x` and `y` from -1 to 1 say where the pointer is on the card. */
  hover(canvas, look, x, y) {
    if (!viewer.available || stage || calm.matches) return;
    let h = hovers.get(canvas);
    if (!h || h.look.key !== look.key) {
      h = { look, x: 0, y: 0, tx: 0, ty: 0, model: null };
      hovers.set(canvas, h);
      live(look).then((m) => { if (hovers.get(canvas) === h) { h.model = m; world.dress(m, {}); world.move(m, Infinity); kick(); } }, () => { if (hovers.get(canvas) === h) hovers.delete(canvas); });
    }
    h.tx = -x * 0.75;
    h.ty = -y * 0.25;
    if (h.model) kick();
  },
  leave(canvas) {
    const h = hovers.get(canvas);
    if (!h) return;
    h.tx = h.ty = 0;
    if (h.model) kick();
    else { hovers.delete(canvas); rest(); }
  },
};
function turnCard(canvas, h, dt) {
  if (!h.model) return false;
  h.x = towards(h.x, h.tx, dt, 80);
  h.y = towards(h.y, h.ty, dt, 80);
  if (!canvas.isConnected || !canvas.clientWidth) { hovers.delete(canvas); rest(); return false; }
  const { w, h: high, rect } = fitCanvas(canvas);
  world.draw(h.model, { w, h: high, rect, azimuth: h.model.home[0] + h.x, polar: h.model.home[1] + h.y });
  const g = canvas.getContext("2d");
  g.clearRect(0, 0, w, high);
  world.copy(g, w, high);
  if (h.x !== h.tx || h.y !== h.ty) return true;
  if (!h.tx && !h.ty) { hovers.delete(canvas); rest(); }
  return false;
}

// ---- the big view ----

const near = (angle, now) => angle + Math.round((now - angle) / TAU) * TAU;
const VIEWS = { Front: [0, 1.35], Side: [-Math.PI / 2, 1.3], Back: [Math.PI, 1.2], Top: [0, 0.04], Under: [0, 0.5, 1] };

/** Turns the camera: `aim` is { view }, { part } or { azimuth, polar, over }. `over` 1 shows the underside. */
function aimAt(s, aim) {
  s.aim = aim;
  const m = s.model;
  if (!m) return;
  let to = null;
  if (aim.view) {
    to = VIEWS[aim.view] ?? m.home;
    // The front of a mouse is where its cable would be, away from you.
    if (s.look.kind === "mouse" && /Front|Back/.test(aim.view)) to = [to[0] + Math.PI, to[1]];
  }
  else if (aim.part) {
    const a = world.anchor(m, aim.part);
    if (!a) return;
    const { x, y, z } = a.normal;
    if (y < -0.5) to = [m.home[0] * 0.5, 0.62, 1];
    else if (Math.abs(x) > 0.5 || z < -0.5) to = [Math.atan2(x, z) * 0.85, 1.05];
    else to = [m.home[0] * 0.5, Math.min(m.home[1], y > 0.8 ? 0.62 : 1.2)];
  } else to = [aim.azimuth, aim.polar, aim.over];
  Object.assign(s.to, { azimuth: near(to[0], s.at.azimuth), polar: to[1], over: to[2] ?? 0, zoom: 1, px: 0, py: 0 });
  kick();
}
/** Ends a view: whoever waits for it goes on. */
function finish(s) {
  for (const go of s.waiting.splice(0)) go();
  if (stage !== s) return;
  stage = null;
  s.sizes.disconnect();
  s.stand?.remove();
  world?.canvas.remove();
  s.host.style.clipPath = "";
  s.host.style.cursor = "";
  for (const { node } of s.marks) node.style.opacity = node.style.pointerEvents = "";
  rest();
}

function moveStage(dt) {
  const s = stage;
  if (!s.model && !s.stand) return false;
  let busy = false;
  if (s.k !== s.goal) {
    s.k = calm.matches || !s.from ? s.goal : Math.max(0, Math.min(1, s.k + (Math.sign(s.goal - s.k) * dt) / 560));
    s.fresh = busy = true;
  }
  if (s.model) {
    for (const [name, speed] of [["azimuth", 110], ["polar", 110], ["over", 130], ["zoom", 70], ["px", 70], ["py", 70]]) {
      const next = towards(s.at[name], s.to[name], dt, speed);
      if (next === s.at[name]) continue;
      s.at[name] = next;
      s.fresh = true;
      if (next !== s.to[name]) busy = true;
    }
    if (s.dirty && !s.next) { s.dirty = false; world.dress(s.model, s.scene); s.fresh = true; }
    if (world.move(s.model, calm.matches ? Infinity : dt)) busy = true;
    if (s.model.stale) s.fresh = true;
    if (s.shake > 0) { s.shake = Math.max(0, s.shake - dt); s.fresh = busy = true; }
  }
  if (s.fresh) paintStage();
  if (s.k === 0 && s.goal === 0) { finish(s); return false; }
  if (s.k === 1 && s.model && !s.next) for (const go of s.waiting.splice(0)) go();
  return busy;
}
/** Draws the big view as it is now. */
function paintStage() {
  const s = stage;
  s.fresh = false;
  const [w, h] = [s.host.clientWidth, s.host.clientHeight];
  if (!w || !h) return;
  const e = s.k < 0.5 ? 4 * s.k ** 3 : 1 - (2 - 2 * s.k) ** 3 / 2;
  const to = s.area(w, h);
  const f = s.from;
  const inner = f && cardFrame(f.w, f.h);
  const start = f ? { x: f.x, y: f.y + inner.y, w: f.w, h: inner.h } : to;
  const rect = Object.fromEntries(Object.entries(start).map(([n, v]) => [n, v + (to[n] - v) * e]));
  const z = 1 - e;
  s.host.style.clipPath = z && f ? `inset(${f.y * z}px ${(w - f.x - f.w) * z}px ${(h - f.y - f.h) * z}px ${f.x * z}px round ${28 * z}px)` : "";
  if (!s.model) {
    // The picture of the card stands in until the model is ready.
    const { canvas, fit, k } = s.stand;
    const from = scaleIn({ x: 0, y: 6, w: canvas.width / k, h: canvas.height / k - 78 }, fit);
    const goal = scaleIn(rect, fit);
    const size = goal.unit / from.unit;
    canvas.style.transform = `translate(${goal.x - from.x * size}px, ${goal.y - from.y * size}px) scale(${size})`;
    return;
  }
  // Very large windows get a little fewer pixels.
  const q = Math.max(1, Math.min(density(), Math.sqrt(6e6 / (w * h))));
  const { azimuth, polar, over, zoom, px, py } = s.at;
  const shift = Math.sin(s.shake / 9) * 0.035 * (s.shake / 420);
  world.draw(s.model, { w: w * q, h: h * q, rect: scaled(rect, q), azimuth, polar, over, zoom, pan: [px * q, py * q], shift, exactly: true });
  if (world.canvas.parentNode !== s.host) s.host.prepend(world.canvas);
  if (s.stand) { s.stand.canvas.remove(); s.stand = null; }
  // A few marks may shine through from the far side. Many would bury the model.
  const many = s.marks.length > 8;
  world.points(s.model, s.marks.map((m) => m.part)).forEach((p, i) => {
    const { style } = s.marks[i].node;
    if (p) Object.assign(style, { left: `${(p.x * w).toFixed(1)}px`, top: `${(p.y * h).toFixed(1)}px`, opacity: p.front ? "1" : many ? "0" : "0.35", pointerEvents: many && !p.front ? "none" : "" });
    style.visibility = p ? "" : "hidden";
  });
}

/** Everything that is asked for while nothing is open, or 3D is not there, does nothing. */
export const viewer = {
  available: typeof WebGL2RenderingContext !== "undefined",
  /** Pictures drawn so far, to check that a view at rest costs nothing. */
  get frames() { return world?.frames ?? 0; },
  onTurn() {}, onPart() {}, onLost() {},

  async open({ host, look, from, area }) {
    if (!viewer.available) return;
    const before = stage;
    if (before) { before.goal = before.k = 0; finish(before); }
    // The turn of the card under the pointer goes on in the big view.
    const turned = [...hovers.values()].find((h) => h.look.key === look.key && h.model);
    hovers.clear();
    const s = stage = {
      host, look, area, from: calm.matches ? null : from, k: from && !calm.matches ? 0 : 1, goal: 1, model: null, next: null, stand: null, scene: {}, dirty: true, marks: [], waiting: [], shake: 0, fresh: true,
      aim: { view: "Angle" }, at: { azimuth: 0, polar: 1, over: 0, zoom: 1, px: 0, py: 0 }, to: { azimuth: 0, polar: 1, over: 0, zoom: 1, px: 0, py: 0 }, turn: 0,
      sizes: new ResizeObserver(() => { s.fresh = true; kick(); }),
    };
    s.sizes.observe(host);
    // Until there is something to show, the card stays in sight.
    if (s.from) host.style.clipPath = "inset(0 0 100% 0)";
    const model = live(look);
    const opened = new Promise((go) => s.waiting.push(go));
    const arrive = (m) => {
      if (stage !== s || s.model || s.look !== look) return;
      s.model = m;
      [s.at.azimuth, s.at.polar] = [m.home[0] + (turned?.x ?? 0), m.home[1] + (turned?.y ?? 0)];
      aimAt(s, s.aim);
      kick();
    };
    if (turned) arrive(turned.model);
    else pictureOf(look).then((p) => { if (p && stage === s && !s.model) { standIn(s, p); kick(); } });
    try { arrive(await model); } catch (e) {
      if (stage !== s || s.look !== look) return opened;
      finish(s);
      throw e;
    }
    kick();
    return opened;
  },
  /** Shows another device, coming from the right (1) or the left (-1), or the same one in another colour (0). */
  async swap(look, way = 0) {
    const s = stage;
    if (!s || !viewer.available) return;
    const turn = ++s.turn;
    s.look = look;
    s.next = true;
    s.dirty = true;
    const old = s.model;
    try {
      const m = await live(look);
      if (stage !== s || s.turn !== turn) return;
      s.model = m;
      s.next = null;
      if (old !== m || way) {
        if (way || !old) {
          Object.assign(s.at, { azimuth: m.home[0] - (calm.matches ? 0 : way * 0.7), polar: m.home[1], over: 0, zoom: 1, px: 0, py: 0 });
          aimAt(s, { view: "Angle" });
        }
      }
      world.dress(m, s.scene);
      world.move(m, Infinity);
      s.dirty = false;
      s.fresh = true;
      kick();
    } catch (e) {
      if (stage !== s || s.turn !== turn) return;
      s.next = null;
      throw e;
    }
  },
  /** Back into the card at `to`. */
  close(to) {
    const s = stage;
    if (!s) return Promise.resolve();
    if (!to || calm.matches || (!s.model && !s.stand)) { finish(s); return Promise.resolve(); }
    const closed = new Promise((go) => s.waiting.push(go));
    s.from = to;
    s.goal = 0;
    s.turn++;
    s.next = null;
    s.at.azimuth = Math.atan2(Math.sin(s.at.azimuth), Math.cos(s.at.azimuth));
    s.scene = {};
    s.dirty = true;
    aimAt(s, { view: "Angle" });
    kick();
    return closed;
  },

  set(scene) { if (stage) { stage.scene = scene ?? {}; stage.dirty = true; kick(); } },
  look(view) { if (stage && stage.goal) aimAt(stage, { view }); },
  face(part) { if (stage && stage.goal) aimAt(stage, { part: String(part) }); },
  pose({ azimuth, polar, over }) { if (stage && stage.goal) aimAt(stage, { azimuth, polar, over }); },
  shake() { if (stage && !calm.matches) { stage.shake = 420; kick(); } },
  marks(list) {
    if (!stage) return;
    stage.marks = list;
    stage.fresh = true;
    for (const { node } of list) node.style.translate = "-50% -50%";
    kick();
  },
  parts() { return stage?.model && !stage.next ? [...new Set([...stage.model.parts.keys(), ...Object.entries(stage.model.alias).filter(([, id]) => stage.model.parts.has(id)).map(([name]) => name)])] : []; },
};

function standIn(s, { image, fit }) {
  const canvas = document.createElement("canvas");
  [canvas.width, canvas.height] = [image.naturalWidth || image.width, image.naturalHeight || image.height];
  canvas.getContext("2d").drawImage(image, 0, 0);
  const k = canvas.height / PICTURE.h;
  Object.assign(canvas.style, { inset: "0 auto auto 0", width: `${canvas.width / k}px`, height: `${PICTURE.h}px`, transformOrigin: "0 0", position: "absolute" });
  s.stand = { canvas, fit, k, remove: () => canvas.remove() };
  s.host.prepend(canvas);
}

/** Drag to turn, click to pick, wheel over the model to come closer. */
function listen(canvas) {
  let grab = null;
  let looking = 0;
  const place = (e) => { const r = canvas.getBoundingClientRect(); return [(e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height, r]; };
  const ready = () => stage?.model && !stage.next && stage.goal;
  canvas.onpointerdown = (e) => {
    if (e.button || !ready()) return;
    canvas.setPointerCapture(e.pointerId);
    grab = { x: e.clientX, y: e.clientY, azimuth: stage.to.azimuth, polar: stage.to.polar, far: false, w: canvas.clientWidth };
  };
  canvas.onpointermove = (e) => {
    if (!ready()) return;
    if (!grab) {
      const now = performance.now();
      if (e.pointerType === "touch" || now - looking < 60) return;
      looking = now;
      const on = world.pick(stage.model, ...place(e));
      canvas.style.cursor = on === null ? "" : on ? "pointer" : "grab";
      canvas.title = (stage.look.kind !== "keyboard" && on && stage.scene.names?.get(on)) || "";
      return;
    }
    if (!grab.far && Math.hypot(e.clientX - grab.x, e.clientY - grab.y) <= 5) return;
    if (!grab.far) { grab.far = true; canvas.style.cursor = "grabbing"; viewer.onTurn(); }
    stage.to.azimuth = grab.azimuth - ((e.clientX - grab.x) * 7) / grab.w;
    stage.to.polar = Math.max(0.04, Math.min(1.5, grab.polar - ((e.clientY - grab.y) * 7) / grab.w));
    kick();
  };
  canvas.onpointerup = (e) => {
    const was = grab;
    grab = null;
    canvas.style.cursor = "";
    if (!was || was.far || !ready()) return;
    const part = world.pick(stage.model, ...place(e));
    if (part) viewer.onPart(stage.marks.find((m) => stage.model.alias[m.part] === part)?.part ?? part);
  };
  canvas.onpointercancel = () => { grab = null; };
  canvas.addEventListener("wheel", (e) => {
    if (!ready()) return;
    const [x, y, r] = place(e);
    if (world.pick(stage.model, x, y, false) === null) return;
    e.preventDefault();
    const { to } = stage;
    const zoom = Math.max(0.8, Math.min(4, to.zoom * Math.exp(-e.deltaY * 0.0015)));
    // The point under the pointer stays where it is.
    const a = stage.area(r.width, r.height);
    const by = zoom / to.zoom;
    const [cx, cy] = [x * r.width - a.x - a.w / 2, y * r.height - a.y - a.h / 2];
    to.px = zoom <= 1 ? 0 : cx - (cx - to.px) * by;
    to.py = zoom <= 1 ? 0 : cy - (cy - to.py) * by;
    to.zoom = zoom;
    kick();
  }, { passive: false });
}
