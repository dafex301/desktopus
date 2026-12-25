// Keyboards, drawn from the key layout of the device and a model from model.js.
// Millimetres, x right, y up, z to you.
import { ExtrudeGeometry, Group, Path, Shape } from "../vendor/three.js";
import { box2, clamp, creased, ease, mesh, mix, sheet, vec } from "./shape.js";
import { legends, usual } from "./legend.js";
import { FONT, details, grain, halo, matter, painted, pause, plastic, print, put } from "./parts.js";

const U = 19.05;
/** A keycap: a rounded base that narrows to a hollowed top. */
function cap(w, d, [h, slope], { taper, hollow }, bar) {
  const [bw, bd] = [w * U / 2 - 0.45, d * U / 2 - 0.45];
  const [tw, td] = [bw - taper[0], bd - taper[1]];
  const shift = -0.75; // the top sits a little to the back
  const dip = bar ? -0.7 : hollow;
  const top = (x, z) => {
    const e = bar ? (z - shift) / td : x / tw;
    return h - slope * (z - shift) - dip * (1 - Math.min(1, e * e));
  };
  const ringAt = (hw, hd, r, oz) => {
    const out = [];
    const corner = (cx, cz, a0) => { for (let i = 0; i <= 5; i++) { const a = a0 + (i / 5) * Math.PI / 2; out.push([cx + Math.cos(a) * r, cz + Math.sin(a) * r + oz]); } };
    const between = (n, a, b) => { for (let i = 1; i < n; i++) out.push([mix(a[0], b[0], i / n), mix(a[1], b[1], i / n) + oz]); };
    corner(hw - r, hd - r, 0); between(8, [hw - r, hd], [-hw + r, hd]);
    corner(-hw + r, hd - r, Math.PI / 2); between(3, [-hw, hd - r], [-hw, -hd + r]);
    corner(-hw + r, -hd + r, Math.PI); between(8, [-hw + r, -hd], [hw - r, -hd]);
    corner(hw - r, -hd + r, Math.PI * 1.5); between(3, [hw, -hd + r], [hw, hd - r]);
    return out;
  };
  const points = [];
  const uv = [];
  const rings = [
    ...[0, 0.35, 0.7, 0.9].map((t) => ringAt(mix(bw, tw + 0.55, t ** 0.92), mix(bd, td + 0.55, t ** 0.92), mix(0.8, 2.1, t), shift * t).map(([x, z]) => [x, mix(0, top(clamp(x, -tw, tw), clamp(z, shift - td, shift + td)) - 0.75, t / 0.9), z])),
    ...[[0.38, -0.32], [0.12, -0.08], [-0.25, 0]].map(([g, y]) => ringAt(tw + g, td + g, 2, shift).map(([x, z]) => [x, top(clamp(x, -tw, tw), clamp(z, shift - td, shift + td)) + y, z])),
    ...[0.8, 0.55, 0.28, 0.002].map((k) => ringAt(tw - 0.25, td - 0.25, 2, 0).map(([x, z]) => [x * k, top(x * k, z * k + shift), z * k + shift])),
  ];
  const n = rings[0].length;
  const faces = [];
  rings.forEach((ring, j) => ring.forEach(([x, y, z], i) => {
    points.push(x, y, z);
    uv.push(0.5, clamp(y / h));
    if (j) { const [a, b] = [(j - 1) * n + i, (j - 1) * n + ((i + 1) % n)]; faces.push(a, a + n, b + n, a, b + n, b); }
  }));
  return { geometry: sheet(points, uv, faces), top, tw, td, shift };
}

/** Outlines of the gaps the caps stand in. */
function openings(keys) {
  const step = 0.05;
  const grow = 0.025;
  const [w, h] = [Math.max(...keys.map((k) => k.x + k.w)), Math.max(...keys.map((k) => k.y + k.h))];
  const [nx, ny] = [Math.round(w / step) + 4, Math.round(h / step) + 4];
  const full = new Uint8Array(nx * ny);
  const at = (i, j) => i >= 0 && j >= 0 && i < nx && j < ny && full[j * nx + i];
  for (const k of keys) for (let j = Math.round(k.y / step); j < Math.round((k.y + k.h) / step); j++) for (let i = Math.round(k.x / step); i < Math.round((k.x + k.w) / step); i++) full[(j + 1) * nx + i + 1] = 1;
  const next = new Map();
  const add = (a, b, c, d) => { const key = `${a},${b}`; next.set(key, [...(next.get(key) ?? []), [c, d]]); };
  for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
    if (!at(i, j)) continue;
    if (!at(i, j - 1)) add(i, j, i + 1, j);
    if (!at(i + 1, j)) add(i + 1, j, i + 1, j + 1);
    if (!at(i, j + 1)) add(i + 1, j + 1, i, j + 1);
    if (!at(i - 1, j)) add(i, j + 1, i, j);
  }
  const loops = [];
  while (next.size) {
    const [key] = next.keys();
    let p = key.split(",").map(Number);
    const line = [];
    for (;;) {
      const k = p.join();
      const list = next.get(k);
      if (!list) break;
      line.push(p);
      p = list.pop();
      if (!list.length) next.delete(k);
    }
    // Keep the corners only, moved out a little.
    const n = line.length;
    const corners = line.filter((q, i) => { const [a, b] = [line[(i + n - 1) % n], line[(i + 1) % n]]; return !((a[0] === q[0] && b[0] === q[0]) || (a[1] === q[1] && b[1] === q[1])); });
    loops.push(corners.map((q, i) => {
      const [a, b] = [corners[(i + corners.length - 1) % corners.length], corners[(i + 1) % corners.length]];
      const [d1, d2] = [[Math.sign(q[0] - a[0]), Math.sign(q[1] - a[1])], [Math.sign(b[0] - q[0]), Math.sign(b[1] - q[1])]];
      return [(q[0] - 1) * step + (d1[1] + d2[1]) * grow, (q[1] - 1) * step - (d1[0] + d2[0]) * grow];
    }));
  }
  return loops;
}

const SHIFTED = { "`": "~", 1: "!", 2: "@", 3: "#", 4: "$", 5: "%", 6: "^", 7: "&", 8: "*", 9: "(", 0: ")", "-": "_", "=": "+", "[": "{", "]": "}", "\\": "|", ";": ":", "'": "\"", ",": "<", ".": ">", "/": "?" };
const WORDS = { Left: "←", Right: "→", Up: "↑", Down: "↓", Caps: "Caps Lock", LShift: "Shift", RShift: "Shift", RCtrl: "Ctrl", RAlt: "Alt", RWin: "Win", Space: "" };

/** What to print on a cap for the name of its job. */
function legend(g, name, w, h, scale) {
  const px = (mm) => mm * scale;
  g.textAlign = "left";
  g.textBaseline = "alphabetic";
  if (SHIFTED[name]) {
    g.font = `600 ${px(4.4)}px ${FONT}`;
    g.fillText(SHIFTED[name], px(1.7), px(5));
    g.fillText(name, px(1.7), px(10.6));
    return;
  }
  const text = WORDS[name] ?? name;
  if (text.length === 1 && !/[←→↑↓]/.test(text)) {
    g.font = `600 ${px(5.9)}px ${FONT}`;
    g.fillText(text, px(1.6), px(6.2));
    return;
  }
  if (/^[←→↑↓]$/.test(text)) {
    g.font = `600 ${px(7)}px ${FONT}`;
    g.textAlign = "center";
    g.fillText(text, w / 2, h / 2 + px(2));
    return;
  }
  const room = w - px(1.8);
  let size = 3.9;
  const measure = (t) => { g.font = `600 ${px(size)}px ${FONT}`; return g.measureText(t).width; };
  let lines = [text];
  if (measure(text) > room && text.includes(" ")) {
    lines = text.split(" ").reduce((out, word) => {
      const last = out[out.length - 1];
      if (last !== undefined && measure(`${last} ${word}`) <= room) out[out.length - 1] = `${last} ${word}`;
      else out.push(word);
      return out;
    }, []).slice(0, 3);
  }
  while (size > 1.7 && Math.max(...lines.map(measure)) > room) size -= 0.15;
  measure("");
  const first = h / 2 - ((lines.length - 1) * px(size) * 1.12) / 2 + px(size) * 0.36;
  lines.forEach((t, i) => g.fillText(t, px(1.1), first + i * px(size) * 1.12, room));
}

export async function build({ model: S, keys, finish }) {
  const paint = S.finishes[finish];
  const wide = Math.max(...keys.map((k) => k.x + k.w));
  const deep = Math.max(...keys.map((k) => k.y + k.h));
  const [W, D] = [wide * U, deep * U];
  const X = (u) => u * U - W / 2;
  const Z = (u) => u * U - D / 2;
  const tilt = (S.case.tilt * Math.PI) / 180;
  const root = new Group();
  const board = new Group();
  board.rotation.x = tilt;
  root.add(board);
  const noise = grain(6);

  // Case: one block of aluminium with openings, deeper at the back.
  const { sides: mx, back, front, rim, thickness: thick } = S.case;
  const shape = new Shape();
  const rounded = (path, points, r) => {
    const n = points.length;
    points.forEach((q, i) => {
      const [a, b] = [points[(i + n - 1) % n], points[(i + 1) % n]];
      const to = (o) => { const l = Math.hypot(o[0] - q[0], o[1] - q[1]); const k = Math.min(r, l / 2) / l; return [q[0] + (o[0] - q[0]) * k, q[1] + (o[1] - q[1]) * k]; };
      const [s, e] = [to(a), to(b)];
      if (i) path.lineTo(...s); else path.moveTo(...s);
      path.quadraticCurveTo(...q, ...e);
    });
    path.closePath();
  };
  // The shape lies in x and -z, so that it extrudes along y.
  rounded(shape, [[-W / 2 - mx, D / 2 + back], [W / 2 + mx, D / 2 + back], [W / 2 + mx, -D / 2 - front], [-W / 2 - mx, -D / 2 - front]], S.case.corner);
  for (const line of openings(keys)) {
    const hole = new Path();
    rounded(hole, line.map(([x, y]) => [X(x), -Z(y)]), 1.3);
    shape.holes.push(hole);
  }
  const bevel = 0.9;
  const block = new ExtrudeGeometry(shape, { depth: thick - bevel * 2, bevelThickness: bevel, bevelSize: bevel, bevelOffset: -bevel, bevelSegments: 4, curveSegments: 9 });
  const p = block.attributes.position;
  for (let i = 0; i < p.count; i++) {
    const [x, y, z] = [p.getX(i), p.getY(i), p.getZ(i)];
    const up = z + bevel - thick; // 0 on top, -thick below
    const low = ease(-thick * 0.3, -thick * 0.7, up);
    p.setXYZ(i, x, rim + up - low * (y + D / 2 + front) * Math.tan(tilt), -y);
  }
  const t = block.attributes.uv;
  for (let i = 0; i < p.count; i++) t.setXY(i, p.getX(i) + p.getY(i), p.getZ(i));
  const frame = matter(paint.frame, 0.45, { bumpMap: noise, bumpScale: 0.18 });
  board.add(put(creased(block), frame));
  await pause();

  // The plate below the caps, with a light under every key.
  const plate = put(sheet([-W / 2 - 2, 0, D / 2 + 2, W / 2 + 2, 0, D / 2 + 2, W / 2 + 2, 0, -D / 2 - 2, -W / 2 - 2, 0, -D / 2 - 2], [0, 0, 1, 0, 1, 1, 0, 1], [0, 1, 2, 0, 2, 3]), plastic("#121212", 0.7), 0, -0.6, 0);
  board.add(plate);
  const glowing = painted(1024, 512, (g, w, h) => {
    g.fillStyle = "#000";
    g.fillRect(0, 0, w, h);
    g.globalCompositeOperation = "lighter";
    const [sx, sy] = [w / (W + 4), h / (D + 4)];
    for (const k of keys) {
      g.save();
      g.translate((X(k.x + k.w / 2) + W / 2 + 2) * sx, (Z(k.y + k.h / 2) + D / 2 + 2) * sy);
      g.scale(sx * U * Math.max(0.75, k.w * 0.62), sy * U * 0.75);
      const s = g.createRadialGradient(0, 0, 0, 0, 0, 1);
      s.addColorStop(0, "#ddd");
      s.addColorStop(0.55, "#777");
      s.addColorStop(1, "#000");
      g.fillStyle = s;
      g.fillRect(-1, -1, 2, 2);
      g.restore();
    }
  });
  const shine = put(plate.geometry.clone(), halo({ map: glowing }), 0, -0.3, 0);
  shine.userData.sticker = true;
  shine.visible = false;
  board.add(shine);

  // Caps. The same size in the same row shares one shape.
  const rise = painted(4, 64, (g, w, h) => {
    const s = g.createLinearGradient(0, h, 0, 0);
    s.addColorStop(0, "#fff");
    s.addColorStop(0.45, "#5a5a5a");
    s.addColorStop(0.85, "#0a0a0a");
    s.addColorStop(1, "#000");
    g.fillStyle = s;
    g.fillRect(0, 0, w, h);
  });
  const skin = (color) => matter(color, 0.6, { emissiveMap: rise, emissive: "#000000" });
  const skins = { cap: skin(paint.cap), mod: skin(paint.modifier), pop: skin(paint.accent) };
  const lines = [...new Set(keys.map((k) => k.y))].sort((a, b) => a - b);
  const rowOf = (k) => { const i = lines.indexOf(k.y); return lines.length >= 6 ? Math.min(i, 5) : 6 - lines.length + i; };
  const longest = keys.reduce((a, b) => (b.w > a.w ? b : a));
  const accents = new Set(paint.accents ?? S.accents);
  const modifiers = S.modifiers && new Set(S.modifiers);
  const kindOf = (k) => {
    const id = `${k.row}.${k.col}`;
    if (accents.has(id)) return "pop";
    return (modifiers ? modifiers.has(id) : k === longest || k.w > 1.2) ? "mod" : "cap";
  };
  const shapes = new Map();
  const parts = new Map();
  const spots = []; // where each legend is painted
  const scale = 9; // pixels for a millimetre
  const [cw, ch] = [Math.ceil(W * scale), Math.ceil(D * scale)];
  for (const k of keys) {
    const bar = k.w > 4;
    const id = [k.w, k.h, rowOf(k), bar].join();
    if (!shapes.has(id)) shapes.set(id, cap(k.w, k.h, S.caps.rows[rowOf(k)], S.caps, bar));
    const c = shapes.get(id);
    const [x, z] = [X(k.x + k.w / 2), Z(k.y + k.h / 2)];
    const kind = kindOf(k);
    const m = put(c.geometry, skins[kind], x, 0.9, z);
    const node = new Group();
    node.add(m);
    board.add(node);
    parts.set(`${k.row}.${k.col}`, { node, side: null });
    // The print follows the hollow of the cap.
    const [nx, nz] = [10, 4];
    const points = [];
    for (let j = 0; j <= nz; j++) for (let i = 0; i <= nx; i++) {
      const [a, b] = [(i / nx - 0.5) * 2 * (c.tw - 0.2), (j / nz - 0.5) * 2 * (c.td - 0.2) + c.shift];
      points.push([x + a, 0.9 + c.top(a, b) + 0.05, z + b]);
    }
    spots.push({ id: `${k.row}.${k.col}`, points, nx, nz, box: [(x - c.tw + W / 2) * scale, (z - c.td + c.shift + D / 2) * scale, c.tw * 2 * scale, c.td * 2 * scale], ink: { cap: paint.ink, mod: paint.ink_modifier, pop: paint.ink_accent }[kind] });
  }
  await pause();
  const text = legends(spots, [cw, ch], (x, z) => [(x + W / 2) * scale, (z + D / 2) * scale], (g, name, w, h) => legend(g, name, w, h, scale), print);
  text.mesh.receiveShadow = true;
  board.add(text.mesh);

  // Below: an inlay and four rubber feet. Behind: the cable socket.
  const drop = (y) => rim - thick - (D / 2 + front - y) * Math.tan(tilt); // floor height at depth y
  const floor = new Group();
  floor.position.y = drop(0);
  floor.rotation.x = -tilt;
  board.add(floor);
  const slab = (w, d, r, h, material, x, z) => {
    const flat = new Shape();
    rounded(flat, [[-w, d], [w, d], [w, -d], [-w, -d]], r);
    const g = new ExtrudeGeometry(flat, { depth: h, bevelThickness: 0.3, bevelSize: 0.3, bevelOffset: -0.3, bevelSegments: 2, curveSegments: 8 });
    const m = put(creased(g), material, x, 0, z);
    m.rotation.x = Math.PI / 2;
    floor.add(m);
  };
  const middle = (back - front) / -2;
  slab(W / 2 + mx - 1.2, (D + back + front) / 2 - 1.4, Math.max(0.5, S.case.corner - 1), 0.01, frame, 0, middle);
  slab(W / 2 - 12, 17, 3, 0.35, matter(paint.inlay), 0, -18);
  const rubber = plastic("#1a1a1a", 0.85);
  for (const x of [-W / 2 + 14, W / 2 - 14]) for (const z of [-D / 2 + 2, D / 2 - 1]) slab(15, 1.8, 1.7, 1, rubber, x, z);
  const socket = (a, b, c) => Math.max(box2(a, b, 5, 1.8, 1.7), Math.abs(c) - 0.6);
  if (S.cable !== null) board.add(put(await mesh(socket, [-6, -3, -1.5, 6, 3, 1.5], 0.4), plastic("#0b0b0b", 0.6), S.cable - W / 2 - mx, rim - thick + 0.4, -D / 2 - back));
  // Knobs, displays and other extras, measured from the middle of the case.
  const top = (x, y) => y - rim;
  details(S.details, { top: { solid: top, from: (x, y) => vec(x, 40, middle - y), into: vec(0, -1, 0), up: vec(0, 0, -1) } }, paint, board);

  let rainbow = null;
  /** `color` is a hex colour or "rainbow". */
  const setLight = ({ color, strength } = {}) => {
    const on = !!color && strength > 0;
    const all = color === "rainbow";
    if (on && all) rainbow ??= painted(1024, 512, (g, w, h) => {
      g.drawImage(glowing.image, 0, 0);
      const s = g.createLinearGradient(0, 0, w, 0);
      for (let i = 0; i <= 6; i++) s.addColorStop(i / 6, `hsl(${i * 55} 100% 60%)`);
      g.globalCompositeOperation = "multiply";
      g.fillStyle = s;
      g.fillRect(0, 0, w, h);
    });
    shine.visible = on;
    if (on) { shine.material.map = all ? rainbow : glowing; shine.material.color.set(all ? "#ffffff" : color).multiplyScalar(0.35 + strength * 1.1); }
    for (const m of Object.values(skins)) {
      m.emissive.set(on && !all ? color : "#000000");
      m.emissiveIntensity = on ? 0.25 + strength * 1.15 : 0;
    }
  };
  setLight();
  return {
    root, parts, setLight,
    setNames: (names) => text.names(names),
    usual: usual(keys),
    /** The print on a key gets the colour that can be read on `color`, or its own again. */
    ink: (id, color) => text.ink(id, color),
    /** Lifts a key, print and all. 1 is a picked key, less than 0 a pressed one. */
    raise(id, up) { parts.get(id).node.position.y = up * 3.6; text.raise(id, up * 3.6); },
  };
}
