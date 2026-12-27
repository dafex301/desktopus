// The real 3D models on the website: the same ones, drawn by the same code as the first interface of the app (ui/view3d).
// One world draws for every picture that moves, and nothing is drawn while nothing moves.
import { create } from "./view3d/world.js";

const calm = matchMedia("(prefers-reduced-motion: reduce)");
const EDGE = 0.2; // Room around the picture, so that nothing is cut while it turns.
const views = new WeakMap(), moving = new Set(), looks = new Map();
let world = create(), frame = 0, last = 0;
world.canvas.addEventListener("webglcontextlost", () => {
  world = null;
  for (const c of document.querySelectorAll(".pic canvas")) { c.parentNode.classList.remove("live"); c.remove(); }
});

const used = () => [...moving].map((v) => v.model).filter(Boolean);
const lookOf = (name) => looks.get(name) ?? (looks.set(name, fetch(new URL(`./looks/${name}.json`, import.meta.url)).then((r) => r.json())), looks.get(name));
const modelOf = async (name) => { const look = await lookOf(name); if (!world) throw new Error("no 3D here"); const m = await world.get(look, used); world.move(m, Infinity); return m; };
const kick = () => { frame ||= requestAnimationFrame(tick); };

function view(pic) {
  if (!views.has(pic)) views.set(pic, { pic, canvas: Object.assign(document.createElement("canvas"), { ariaHidden: "true" }), x: 0, y: 0, tx: 0, ty: 0, model: null, stays: !!pic.closest(".stage") });
  return views.get(pic);
}
function draw(v) {
  const { canvas, pic, model } = v, q = Math.min(2, Math.max(1.5, devicePixelRatio || 1)), W = pic.clientWidth * q, H = pic.clientHeight * q;
  if (!W || !world) return;
  const w = Math.round(W * (1 + 2 * EDGE)), h = Math.round(H * (1 + 2 * EDGE)), [azimuth, polar] = model.home;
  if (canvas.width !== w || canvas.height !== h) Object.assign(canvas, { width: w, height: h });
  // The frame of the still picture: native/scene/examples/pictures.rs.
  world.draw(model, { w, h, rect: { x: W * EDGE, y: H * EDGE, w: W, h: H * (496 / 520) }, azimuth: azimuth + v.x, polar: Math.max(0.04, Math.min(1.5, polar + v.y)) });
  const g = canvas.getContext("2d");
  g.clearRect(0, 0, w, h);
  world.copy(g, w, h);
  if (!canvas.parentNode) pic.append(canvas);
  pic.classList.add("live");
}
function tick(at) {
  frame = 0;
  if (at - last < 11) return kick();
  const ms = Math.min(50, at - last);
  last = at;
  for (const v of moving) {
    if (!v.model) continue;
    for (const [is, to] of [["x", "tx"], ["y", "ty"]]) v[is] = calm.matches || Math.abs(v[to] - v[is]) < 0.001 ? v[to] : v[is] + (v[to] - v[is]) * (1 - Math.exp(-ms / 90));
    draw(v);
    // At rest it keeps its last picture, and a card gives its model back.
    if (v.x === v.tx && v.y === v.ty) { moving.delete(v); if (!v.stays && !v.x && !v.y) v.model = null; }
  }
  if ([...moving].some((v) => v.model)) kick();
}
async function go(v) {
  if (!world) return;
  moving.add(v);
  if (!v.model) {
    v.coming ??= modelOf(v.pic.dataset.look).finally(() => { v.coming = null; });
    try { v.model = await v.coming; } catch (e) { moving.delete(v); console.warn("3D model:", e); return; }
    moving.add(v);
  }
  kick();
}

/** Turns the device in a picture by so much from its usual side. */
export function aim(pic, x, y) { const v = view(pic); [v.tx, v.ty] = [x, y]; return go(v); }
export const angle = (pic) => { const v = view(pic); return [v.tx, v.ty]; };
/** The big picture goes on where the small one is. True when it can do so at once. */
export function follow(pic, from) {
  const a = view(from), v = view(pic);
  if (!a.model || !world) return false;
  // Around once more is the same side.
  Object.assign(v, { model: a.model, x: a.x, y: a.y, tx: 0, ty: 0 });
  draw(v);
  go(v);
  return true;
}
/** Back to the usual side, the short way round. */
export function home(pic) { const v = view(pic); v.x = Math.atan2(Math.sin(v.x), Math.cos(v.x)); [v.tx, v.ty] = [0, 0]; if (v.model) go(v); }
/** A short look around, to show that it can turn. */
export async function greet(pic) {
  if (calm.matches) return;
  const v = view(pic);
  await aim(pic, 0, 0);
  for (const [x, ms] of [[0.55, 480], [-0.4, 620], [0, 0]]) {
    if (v.busy) return;
    aim(pic, x, 0);
    await new Promise((r) => setTimeout(r, ms));
  }
}
/** Somebody turns it: no more greeting. */
export const taken = (pic) => { view(pic).busy = true; };
/** Works out a shape before it is needed. */
export const prepare = (name) => modelOf(name).then(() => {}, () => {});
