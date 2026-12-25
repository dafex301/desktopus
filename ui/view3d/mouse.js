// Mice, built from a model of model.js. Built lying flat: x right, y to the
// front, z up, in millimetres.
import { Group } from "../vendor/three.js";
import { box2, curve, ease, loop, mesh, mix, pillow, sheet, smax, vec } from "./shape.js";
import { details, grain, matter, pause, plastic, put } from "./parts.js";

export async function build({ model: S, finish, light }) {
  const paint = S.finishes[finish];
  const { length: long, height: tall, width: broad } = S.size;
  const half = long / 2;
  const at = (y) => half - y; // distance from the front
  const thumbSide = S.left_outline ?? S.outline;
  const line = loop([[0, half], ...S.outline.map(([s, w]) => [w, half - s]), [0, -half], ...thumbSide.slice().reverse().map(([s, w]) => [-w, half - s])], 5);
  const [leftEnd, rightEnd] = [thumbSide, S.outline].map((l) => Math.max(...l.map((p) => p[1])) + 2.6);
  const [high, widest] = [curve(S.profile), curve(S.waist)];
  const base = await pillow({
    line,
    top: (x, y) => high(at(y)) + 0.6 - (S.lean * x) / broad,
    bottom: () => 0,
    middle: (x, y) => widest(at(y)),
    roundTop: (x, y) => mix(6, 25, ease(-4, 34, at(y))) * S.roundness,
    roundBottom: (x, y) => mix(13, 5.5, ease(0, 26, at(y))) + 3 * ease(long - 26, long, at(y)),
    fullTop: 2.25, fullBottom: 2.1, soft: 1.5,
  });
  await pause();

  // The seam around the main buttons: across the back, then down along the sides.
  const side = curve(S.buttons.sides);
  const keys = (x, y, z) => smax(at(y) - S.buttons.length + S.buttons.bend * (x / 30) ** 2, (side(at(y)) - z) * 0.9, 5);
  const wheel = { s: S.wheel.at, r: S.wheel.radius, z: S.wheel.height, half: S.wheel.width / 2 };
  const strip = S.spine / 2;
  const slot = (x, y) => box2(x, at(y) - wheel.s, wheel.half + 1.15, wheel.r - 1.2, 2.2);
  const spine = (x, y) => (strip ? Math.max(Math.abs(x) - strip, at(y) - wheel.s) : 99);
  const onTop = S.dpi?.on === "top" && S.dpi;
  const dpiTop = (x, y) => box2(x - onTop.across, at(y) - onTop.at, onTop.width / 2, onTop.length / 2, Math.min(onTop.width, onTop.length) / 2 - 0.5);
  const ids = ["side_front", "side_back"].filter((id) => S[id]);
  const thumb = (id) => {
    const { at: s, height: z0, length, width, tilt } = S[id];
    const [w, h, lean] = [length / 2, width / 2, (-tilt * Math.PI) / 180];
    const [c, n] = [Math.cos(lean), Math.sin(lean)];
    // Two buttons meet with straight ends and round off outside.
    const front = ids.length < 2 ? 0 : id === "side_front" ? 1 : -1;
    return (y, z) => {
      const [a, b] = [at(y) - s, z - z0];
      const [p, q] = [a * c - b * n * 1, a * n + b * c];
      return smax(box2(p, q, w, h, Math.min(w, h) - 0.05), front * p - w + 0.35, 0.8);
    };
  };
  const thumbs = Object.fromEntries(ids.map((id) => [id, thumb(id)]));
  const [thumbA, thumbB = thumbA] = Object.values(thumbs);
  const [lampW, lampL] = S.light ? [S.light.width / 2, S.light.length / 2] : [];
  const lampAt = (x, y) => box2(x, y, lampW, lampL, Math.min(lampW, lampL) - 0.05);
  const FLOOR = 2.6;
  const body = (x, y, z) => {
    const skin = base(x, y, z);
    if (skin > 2 || skin < -9) return skin;
    let d = smax(skin, FLOOR - z, 0.3);
    const inSlot = slot(x, y);
    if (inSlot < 2 && z > 12) d = smax(d, -inSlot, 0.5);
    if (skin > -3) {
      // The buttons lie in a shallow bed; the strip between them belongs to the body.
      const bed = Math.max(keys(x, y, z) - 0.24, 0.24 - spine(x, y));
      d = smax(d, -Math.max(bed, -skin - 1.5), 0.35);
      if (x < 0 && thumbA) d = smax(d, -Math.max(Math.min(thumbA(y, z), thumbB(y, z)) - 0.35, -skin - 1.6), 0.45);
    }
    if (S.light && z > 5 && Math.abs(x) < lampW + 1) d = smax(d, -Math.max(lampAt(x, at(y) - S.light.at), -skin - 0.35), 0.15);
    return d;
  };
  const noise = grain(7);
  const shell = matter(paint.body, 0.52, { bumpMap: noise, bumpScale: 0.25 });
  const dark = matter(paint.base, 0.6);
  const black = plastic("#090909", 0.7);
  const root = new Group();
  const flat = new Group(); // turned so that z points up
  flat.rotation.x = -Math.PI / 2;
  const floor = -(tall + 0.8) / 2;
  flat.position.y = floor;
  root.add(flat);
  const parts = new Map();
  const part = (id, where, ...list) => {
    const node = new Group();
    node.add(...list);
    flat.add(node);
    parts.set(id, { node, side: where });
    return node;
  };
  flat.add(put(await mesh(body, [-leftEnd, -half - 2, FLOOR - 1, rightEnd, half + 2, tall + 3.8 + Math.abs(S.lean) / 2], 0.55), shell));
  await pause();
  const under = (x, y, z) => smax(base(x, y, z) + 0.35, z - FLOOR + 0.2, 0.3);
  flat.add(put(await mesh(under, [-leftEnd, -half - 2, -1, rightEnd, half + 2, FLOOR + 0.5], 0.7), dark));

  const button = (sign) => (x, y, z) => {
    const skin = base(x, y, z);
    if (skin > 2 || skin < -4) return Math.max(skin, -skin - 3);
    let region = Math.max(keys(x, y, z), 0.2 - sign * x, 0.3 - spine(x, y));
    region = Math.max(region, -slot(x, y));
    if (onTop) region = Math.max(region, 0.35 - dpiTop(x, y));
    return Math.max(smax(skin, region, 0.45), -skin - 1.3);
  };
  for (const [id, sign] of [["left", -1], ["right", 1]]) {
    const node = part(id, "Top", put(await mesh(button(sign), [sign < 0 ? -leftEnd : -0.5, half - S.buttons.length - 14.3, 8, sign < 0 ? 0.5 : rightEnd, half + 2, tall + 2.8 + Math.abs(S.lean) / 2], 0.5), shell));
    // It bends at the back, like the real plate.
    node.position.set(0, half - 50, 34);
    node.children[0].position.set(0, 50 - half, -34);
    await pause();
  }
  const shine = matter(paint.side, 0.4);
  for (const id of ids) {
    const solid = (x, y, z) => {
      const skin = base(x, y, z);
      return Math.max(smax(skin - 1.35, thumbs[id](y, z), 1.3), -skin - 1.4);
    };
    const { at: s, height: z, length, width, tilt } = S[id];
    const [l, h] = [length / 2 + 3.4, width / 2 + (length / 2) * Math.abs(Math.sin((tilt * Math.PI) / 180)) + 3];
    part(id, "Side", put(await mesh(solid, [-leftEnd - 2, half - s - l, z - h, -leftEnd / 2, half - s + l, z + h], 0.42), shine));
  }
  await pause();

  // The wheel: rubber teeth between two bright rims. Front, middle and back pick up, click and down.
  const spin = new Group();
  spin.position.set(0, half - wheel.s, wheel.z);
  flat.add(spin);
  const rubber = matter(paint.wheel, 0.75);
  const rim = matter(paint.rim, 0.28);
  const ring = (from, to, profile, teeth = 0) => {
    const steps = Math.max(8, Math.round((to - from) * 56));
    const points = [];
    const uv = [];
    const faces = [];
    const n = profile.length;
    for (let i = 0; i <= steps; i++) {
      const a = from + ((to - from) * i) / steps;
      const dent = teeth ? 0.42 * Math.max(0, Math.cos(a * teeth)) ** 2 : 0;
      profile.forEach(([x, r, soft = 1], j) => {
        const q = r - dent * soft;
        points.push(x, Math.sin(a) * q, Math.cos(a) * q);
        uv.push(x, a * 10);
        if (i && j) { const o = i * n + j; faces.push(o, o - 1, o - n - 1, o, o - n - 1, o - n); }
      });
    }
    return sheet(points, uv, faces);
  };
  const { r, half: hw } = wheel;
  const tread = [[-hw + 0.9, r - 1.6, 0], [-hw + 0.9, r - 0.4], [-hw + 1.4, r], [hw - 1.4, r], [hw - 0.9, r - 0.4], [hw - 0.9, r - 1.6, 0]];
  const arcs = { wheel_up: [0.36, Math.PI], wheel: [-0.36, 0.36], wheel_down: [-Math.PI, -0.36] };
  for (const [id, [a, b]] of Object.entries(arcs)) {
    const node = new Group();
    node.add(put(ring(a, b, tread, 44), rubber));
    spin.add(node);
    parts.set(id, { node, side: "Top" });
  }
  for (const s of [-1, 1]) {
    const edge = [[s * (hw - 0.9), r - 2.4], [s * (hw - 0.75), r - 0.5], [s * (hw - 0.4), r - 0.25], [s * hw, r - 0.7], [s * hw, r - 2.2], [s * (hw - 0.5), r - 2.9], [s * (hw - 0.6), 2]];
    spin.add(put(ring(-Math.PI, Math.PI, s > 0 ? edge : edge.slice().reverse()), rim));
  }
  spin.traverse((o) => { if (o.isMesh) o.userData.wheel = true; });

  // Light and DPI button.
  const lamp = plastic("#3c3c3c", 0.4);
  if (S.light) {
    const s = S.light.at;
    const led = (x, y, z) => smax(lampAt(x, y), Math.abs(z) - 0.5, 0.2);
    const m = put(await mesh(led, [-lampW - 1.35, -lampL - 1.05, -1, lampW + 1.35, lampL + 1.05, 1], 0.2), lamp, 0, half - s, high(s) + 0.05);
    m.rotation.x = Math.atan((high(s + 1) - high(s - 1)) / -2);
    m.castShadow = false;
    flat.add(m);
  }
  if (onTop) {
    const solid = (x, y, z) => { const skin = base(x, y, z); return Math.max(smax(skin - 0.7, dpiTop(x, y), 0.8), -skin - 2); };
    part("top", "Top", put(await mesh(solid, [onTop.across - onTop.width / 2 - 2, half - onTop.at - onTop.length / 2 - 2, 8, onTop.across + onTop.width / 2 + 2, half - onTop.at + onTop.length / 2 + 2, tall + 3.8], 0.35), dark));
  }

  // Underneath: gliding feet, sensor, DPI button, power switch, receiver bay.
  const slab = async (region, box, height, material, cell = 0.6) => {
    const solid = (x, y, z) => smax(region(x, y), Math.abs(z) - height, 0.3);
    const m = put(await mesh(solid, [box[0], box[1], -height - 0.5, box[2], box[3], height + 0.5], cell), material);
    flat.add(m);
    return m;
  };
  const feet = matter(paint.feet, 0.35);
  const { front_foot, back_foot, sensor, receiver } = S.underside;
  const edge = base.edge;
  await slab((x, y) => smax(6.5 - edge(x, y), at(y) - front_foot + 3 * (x / 24) ** 2, 3), [-leftEnd, half - front_foot - 3, rightEnd, half], 0.55, feet, 0.7);
  await slab((x, y) => smax(smax(Math.abs(edge(x, y) - 11) - 4.2, back_foot - at(y), 3), -half - y, 1), [-leftEnd, -half, rightEnd, half - back_foot + 2], 0.55, feet, 0.7);
  const eye = half - sensor;
  await slab((x, y) => Math.abs(box2(x, y - eye, 5.6, 8, 5.4)) - 1.1, [-9, eye - 11, 9, eye + 11], 0.55, feet, 0.45);
  await slab((x, y) => box2(x, y - eye, 4.6, 7, 4.5), [-6, eye - 9, 6, eye + 9], 0.12, black);
  const bay = half - receiver;
  if (receiver !== null) await slab((x, y) => Math.abs(box2(x, y - bay, 9.5, 7.5, 1.5)) - 0.18, [-11, bay - 9, 11, bay + 9], 0.1, black, 0.35);
  const knob = async (x, eye, w, d, h, material) => {
    await slab((a, b) => box2(a - x, b - eye, w + 0.9, d + 0.9, w + 0.8), [x - w - 2, eye - d - 2, x + w + 2, eye + d + 2], 0.14, black, 0.45);
    const solid = (a, b, c) => smax(box2(a, b, w, d, w - 0.1), Math.abs(c) - h, 0.5);
    return put(await mesh(solid, [-w - 1, -d - 1, -h - 1, w + 1, d + 1, h + 1], 0.35), material, x, eye, 0);
  };
  if (S.underside.switch) flat.add(await knob(-15.5, eye, 1.9, 2.4, 0.8, plastic("#5b6068", 0.5)));
  if (S.dpi?.on === "underside") part("top", "Underside", await knob(S.dpi.across, half - S.dpi.at, S.dpi.width / 2, S.dpi.length / 2, 0.9, plastic("#3b3e44", 0.45)));

  const [x, y, z] = [vec(1, 0, 0), vec(0, 1, 0), vec(0, 0, 1)];
  details(S.details, {
    top: { solid: base, from: (a, b) => vec(a, b, 100), into: vec(0, 0, -1), up: y },
    underside: { solid: base, from: (a, b) => vec(a, -b, -30), into: z, up: vec(0, -1, 0) }, // the back end is up
    left: { solid: base, from: (a, b) => vec(-80, -a, b), into: x, up: z },
    right: { solid: base, from: (a, b) => vec(80, a, b), into: vec(-1, 0, 0), up: z },
  }, paint, flat);

  const setLight = (color) => {
    lamp.color.set(color ?? "#3c3c3c");
    lamp.emissive.set(color ?? "#000000");
    lamp.emissiveIntensity = 1.4;
  };
  setLight(light);

  return {
    root, parts, rest: { pleft: 0, pright: 0, pside_front: 0, pside_back: 0 }, setLight,
    pose(v) {
      for (const id of ["left", "right"]) parts.get(id).node.rotation.x = -0.018 * v[`p${id}`];
      for (const id of ids) parts.get(id).node.position.x = 0.8 * v[`p${id}`];
    },
  };
}
