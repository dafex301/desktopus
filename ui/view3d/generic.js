// The plain model of every kind of device, for those nobody has modelled yet. After the owner's design.
// One unit is about half the width of the thing. x right, y up, z to you, the floor is y = 0.
import {
  BoxGeometry, BufferAttribute, BufferGeometry, CapsuleGeometry, CatmullRomCurve3, Color, ConeGeometry, CylinderGeometry, ExtrudeGeometry, Group, LatheGeometry, Mesh,
  MeshBasicMaterial, MeshPhysicalMaterial, PlaneGeometry, RepeatWrapping, Shape, SphereGeometry, TorusGeometry, TubeGeometry, Vector2,
} from "../vendor/three.js";
import { MARKS } from "../brands.js";
import { FITS } from "./frame.js";
import { BOARD, idOf, legends, usual } from "./legend.js";
import { FONT, painted, pause } from "./parts.js";
import { creased, vec } from "./shape.js";

const { PI, abs, atan2, cos, exp, max, min, pow, sign, sin, sqrt } = Math;
const mat = (color, roughness, metalness = 0, more = {}) => new MeshPhysicalMaterial({ color, roughness, metalness, ...more });
const skin = () => mat("#ffffff", 0.42, 0, { clearcoat: 0.25, clearcoatRoughness: 0.4 });
const dark = () => mat("#24272C", 0.55);
const lamp = (color = "#ffffff") => new MeshBasicMaterial({ color });
const crease = (g) => creased(g, 0.7, 1e4);
const [ACCENT, SUN] = ["#FF7A4D", "#FFC44D"];
const [ON, OFF] = ["#8FF0C4", "#4A4F56"];

function rrect(w, d, r0) {
  const [x, y, r] = [w / 2, d / 2, max(0.002, min(r0, w / 2, d / 2))];
  const p = [];
  for (const [a, b, turn] of [[x - r, r - y, -PI / 2], [x - r, y - r, 0], [r - x, y - r, PI / 2], [r - x, r - y, PI]]) for (let i = 0; i <= 12; i++) {
    const q = new Vector2(a + cos(turn + (i / 24) * PI) * r, b + sin(turn + (i / 24) * PI) * r);
    if (!p.length || q.distanceTo(p.at(-1)) > 1e-4) p.push(q);
  }
  if (p[0].distanceTo(p.at(-1)) < 1e-4) p.pop();
  return new Shape(p);
}
function extrude(shape, h, b, bevelSegments = 5) {
  return new ExtrudeGeometry(shape, { depth: max(0.001, h - 2 * b), bevelThickness: b, bevelSize: b, bevelSegments, curveSegments: 14 }).rotateX(-PI / 2).translate(0, b, 0);
}
/** A flat box with round corners `r` and round edges `b`. */
const slab = (w, d, h, r, b) => crease(extrude(rrect(w - 2 * b, d - 2 * b, r - b), h, b));
/** Texture runs along the outline of a turned shape, not by its points. */
function lathe(list, sides = 64) {
  const p = list.map(([x, y]) => new Vector2(x, y));
  const g = new LatheGeometry(p, sides);
  const run = [0];
  for (let i = 1; i < p.length; i++) run.push(run[i - 1] + p[i].distanceTo(p[i - 1]));
  for (let i = 0; i < g.attributes.uv.count; i++) g.attributes.uv.setY(i, run[i % p.length] / run.at(-1));
  return g;
}
/** A disc with round edges. */
function disc(r, h, b, sides) {
  const p = [[0.0001, 0], [r - b, 0]];
  for (let i = 1; i <= 8; i++) p.push([r - b + sin((i / 16) * PI) * b, b - cos((i / 16) * PI) * b]);
  for (let i = 0; i <= 8; i++) p.push([r - b + cos((i / 16) * PI) * b, h - b + sin((i / 16) * PI) * b]);
  return lathe([...p, [0.0001, h]], sides);
}
function add(parent, geometry, material, x = 0, y = 0, z = 0) {
  const m = new Mesh(geometry, material);
  m.position.set(x, y, z);
  parent.add(m);
  return m;
}
const tube = (parent, points, r, material, steps = 60) => add(parent, new TubeGeometry(new CatmullRomCurve3(points), steps, r, 12, false), material);
const group = (parent, x = 0, y = 0, z = 0) => { const g = new Group(); g.position.set(x, y, z); parent.add(g); return g; };
function dots(back, front, r, x, y) {
  const t = painted(64, 64, (g) => {
    g.fillStyle = back;
    g.fillRect(0, 0, 64, 64);
    g.fillStyle = front;
    for (const p of [16, 48]) { g.beginPath(); g.arc(p, p, r, 0, 7); g.fill(); }
  });
  t.wrapS = t.wrapT = RepeatWrapping;
  t.repeat.set(x, y);
  return t;
}
/** `at` is a place on the surface, `normal` the way it looks. `nodes` are what lights up and moves. */
const part = (at, normal, ...nodes) => ({ at, normal, nodes });

function cap(w, d = 1) {
  const h = 0.52;
  const g = extrude(rrect(w - 0.24, d - 0.24, 0.08), h, 0.08, 4);
  const p = g.attributes.position;
  for (let i = 0; i < p.count; i++) {
    const f = p.getY(i) / h;
    p.setX(i, p.getX(i) * (1 - (0.17 / w) * f));
    p.setZ(i, p.getZ(i) * (1 - (0.17 / d) * f) - 0.02 * f);
  }
  return crease(g);
}

async function keyboard({ keys = BOARD }) {
  const own = keys !== BOARD;
  const [W, D] = [max(...keys.map((k) => k.x + k.w)), max(...keys.map((k) => k.y + k.h))];
  const root = new Group();
  const k = group(root, 0, 0.1);
  k.scale.setScalar(min(0.25, 3.95 / (W + 0.8)));
  k.rotation.x = 0.075;
  const [body, key, mod, pop, light] = [skin(), mat("#F8F8F5", 0.5), mat("#ffffff", 0.5), mat(ACCENT, 0.5), lamp()];
  add(k, slab(W + 0.8, D + 0.8, 1.15, 0.55, 0.2), body);
  const deck = new PlaneGeometry(W + 0.1, D + 0.1).rotateX(-PI / 2);
  const glow = add(k, deck, light, 0, 1.16);
  const rainbow = add(k, deck, new MeshBasicMaterial({ map: painted(256, 4, (g) => {
    const s = g.createLinearGradient(0, 0, 256, 0);
    ["#FF5D5D", "#FFC14D", "#7BE07B", "#4DD2FF", "#7D7BFF", "#FF6FD0"].forEach((c, i) => s.addColorStop(i / 5, c));
    g.fillStyle = s;
    g.fillRect(0, 0, 256, 4);
  }) }), 0, 1.165);
  glow.userData.flat = rainbow.userData.flat = true;
  for (const x of [-1, 1]) add(k, disc(0.35, 0.5, 0.08), dark(), x * (W / 2 - 0.5), -0.42, -D / 2 + 0.2);
  add(k, slab(1, 0.12, 0.34, 0.06, 0.03), dark(), -W * 0.3, 0.4, -D / 2 - 0.38);

  await pause();
  const names = usual(keys);
  const last = max(...keys.map((q) => q.y));
  const shapes = new Map();
  const parts = {};
  const spots = [];
  const dot = 136; // pixels for one key
  for (const q of keys) {
    const id = idOf(q);
    const name = names.get(id) ?? "";
    const kind = name === "Esc" || name === "Enter" ? pop : name === "↑" || (q.w < 4 && (q.w > 1.1 || q.y === last)) ? mod : key;
    const size = `${q.w} ${q.h}`;
    if (!shapes.has(size)) shapes.set(size, cap(q.w, q.h));
    const [x, z] = [q.x + q.w / 2 - W / 2, q.y + q.h / 2 - D / 2];
    const m = add(k, shapes.get(size), kind, x, 1, z);
    parts[id] = part(null, [0, 1, 0], m);
    const [a, b] = [q.w / 2 - 0.13, q.h / 2 - 0.13];
    spots.push({ id, nx: 1, nz: 1, ink: "#3A4048", points: [[x - a, 1.527, z - b], [x + a, 1.527, z - b], [x - a, 1.527, z + b], [x + a, 1.527, z + b]],
      box: [(x - a + W / 2) * dot, (z - b + D / 2) * dot, a * 2 * dot, b * 2 * dot] });
  }
  await pause();
  const text = legends(spots, [Math.ceil(W * dot), Math.ceil(D * dot)], (x, z) => [(x + W / 2) * dot, (z + D / 2) * dot], (g, name, w, h) => {
    g.textAlign = "center";
    g.textBaseline = "middle";
    let size = name.length > 1 ? 27 : 40;
    do g.font = `600 ${size}px Onest, Arial, sans-serif`; while (g.measureText(name).width > w - 6 && (size -= 2) > 14);
    g.fillText(name, w / 2, h * 0.47, w - 4);
  }, (geometry, map) => new Mesh(geometry, new MeshBasicMaterial({ map, transparent: true, depthWrite: false })));
  text.mesh.userData.sticker = true;
  k.add(text.mesh);
  return {
    root, parts, usual: names, home: [-0.5, 0.82], ...(own ? {} : { fit: [2, 1.12], center: [0, 0.15, 0] }),
    paint(color) {
      body.color.set(color);
      const l = body.color.r * 0.3 + body.color.g * 0.6 + body.color.b * 0.1;
      mod.color.set(l > 0.6 ? "#C9CDD3" : l < 0.08 ? "#6A7079" : color);
    },
    show({ light: hue = "#FFE2A8", level = 70 }) {
      rainbow.visible = hue === "rainbow";
      rainbow.material.color.setScalar(0.1 + (0.9 * level) / 100);
      light.color.set("#1B1E22").lerp(new Color(/^#/.test(hue ?? "") ? hue : "#1B1E22"), level / 100);
    },
    setNames: text.names,
    ink: text.ink,
    raise(id, up) { parts[id].nodes[0].position.y = 1 + up * 0.22; text.raise(id, up * 0.22); },
  };
}

/** Cuts a mesh along `side(x, z)` = 0 into the piece where it is below 0 and the rest, with a clean edge. */
function cut(g, side) {
  const [p, n] = [g.attributes.position.array, g.attributes.normal.array];
  const far = Float32Array.from({ length: p.length / 3 }, (_, i) => side(p[i * 3], p[i * 3 + 2]));
  const index = g.index?.array ?? Array.from(far.keys());
  const out = [[[], []], [[], []]];
  // A corner is a point, or a place between two points.
  const put = ([to, at], [a, b, t]) => { for (let c = 0; c < 3; c++) { to.push(p[a * 3 + c] + (p[b * 3 + c] - p[a * 3 + c]) * t); at.push(n[a * 3 + c] + (n[b * 3 + c] - n[a * 3 + c]) * t); } };
  for (let i = 0; i < index.length; i += 3) {
    const three = [index[i], index[i + 1], index[i + 2]];
    for (const way of [1, -1]) {
      const kept = [];
      three.forEach((a, c) => {
        const b = three[(c + 1) % 3];
        if (far[a] * way <= 0) kept.push([a, a, 0]);
        if (far[a] * far[b] < 0) kept.push([a, b, far[a] / (far[a] - far[b])]);
      });
      for (let c = 2; c < kept.length; c++) for (const q of [kept[0], kept[c - 1], kept[c]]) put(out[way > 0 ? 0 : 1], q);
    }
  }
  return out.map((lists) => {
    const made = new BufferGeometry();
    ["position", "normal"].forEach((name, i) => made.setAttribute(name, new BufferAttribute(new Float32Array(lists[i]), 3)));
    return made;
  });
}

async function mouse() {
  const root = new Group();
  const [body, black, seam, gold, light] = [skin(), dark(), mat("#24272C", 0.8), mat(SUN, 0.4), lamp()];
  const [L, ex, ey, ez] = [1.12, 0.84, 0.74, 0.88];
  const wide = (z) => 0.62 * (1 - 0.1 * exp(-(((z + 0.02) / 0.4) ** 2)) + 0.05 * z);
  const high = (z) => 0.6 * (0.88 + 0.17 * sin((z + 0.15) * 1.5));
  const shape = new SphereGeometry(1, 128, 96);
  const p = shape.attributes.position;
  for (let i = 0; i < p.count; i++) {
    const [x, y, z] = [p.getX(i), p.getY(i), p.getZ(i)];
    const q = sign(z) * pow(abs(z), ez);
    p.setXYZ(i, sign(x) * pow(abs(x), ex) * wide(q), 0.09 + (y >= 0 ? pow(y, ey) * high(q) : y * 0.09), q * L);
  }
  shape.computeVertexNormals();
  // The first and the last column of points are at the same place, so they get the same shading.
  const n = shape.attributes.normal;
  for (let i = 0; i <= 96; i++) {
    const [a, b] = [i * 129, i * 129 + 128];
    const v = vec(n.getX(a) + n.getX(b), n.getY(a) + n.getY(b), n.getZ(a) + n.getZ(b)).normalize();
    n.setXYZ(a, v.x, v.y, v.z);
    n.setXYZ(b, v.x, v.y, v.z);
  }
  await pause();
  const back = (x) => 0.16 * (x / 0.93 / wide(0)) ** 2;
  const [front, palm] = cut(shape, (x, z) => z - back(x));
  const [leftShape, rightShape] = cut(front, (x) => x);
  add(root, palm, body);
  const [left, right] = [add(root, leftShape, body), add(root, rightShape, body)];
  await pause();
  const top = (x, z) => {
    const q = z / L;
    const [a, b] = [pow(min(1, abs(x) / wide(q)), 1 / ex), pow(abs(q), 1 / ez)];
    return 0.09 + pow(sqrt(max(0, 1 - a * a - b * b)), ey) * high(q);
  };
  const side = (y, z) => {
    const q = z / L;
    const [a, b] = [pow(min(1, (y - 0.09) / high(q)), 1 / ey), pow(abs(q), 1 / ez)];
    return pow(sqrt(max(0, 1 - a * a - b * b)), ex) * wide(q);
  };
  tube(root, Array.from({ length: 41 }, (_, i) => { const z = -1.09 + (i / 40) * 1.09; return vec(0, top(0, z), z); }), 0.009, seam, 120);
  tube(root, Array.from({ length: 51 }, (_, i) => { const x = (i / 25 - 1) * 0.93 * wide(0); return vec(x, top(x, back(x)), back(x)); }), 0.009, seam, 140);
  /** A flat oval that follows the back of the mouse. */
  const patch = (w, l, at, up, material) => {
    const g = new PlaneGeometry(2, 2, 16, 48).rotateX(-PI / 2);
    const a = g.attributes.position;
    for (let i = 0; i < a.count; i++) {
      const v = a.getZ(i) * l;
      const e = max(0, abs(v) - (l - w));
      const [x, z] = [a.getX(i) * sqrt(max(0, w * w - e * e)), at + v];
      a.setXYZ(i, x, top(x, z) + up, z);
    }
    g.computeVertexNormals();
    const m = add(root, g, material);
    m.userData.flat = true;
    return m;
  };
  await pause();
  const at = -0.6;
  const axle = top(0, at);
  patch(0.105, 0.25, at, 0.006, seam);
  const wheel = group(root, 0, axle - 0.115, at);
  add(wheel, disc(0.17, 0.12, 0.03, 48).translate(0, -0.06, 0).rotateZ(PI / 2), black);
  const rib = new BoxGeometry(0.09, 0.012, 0.016);
  for (let i = 0; i < 28; i++) { const a = (i / 28) * PI * 2; add(wheel, rib, seam, 0, cos(a) * 0.17, sin(a) * 0.17).rotation.x = a; }
  for (const x of [-0.045, 0.045]) add(wheel, new TorusGeometry(0.171, 0.008, 8, 48).rotateY(PI / 2), gold, x);
  const led = patch(0.028, 0.085, -0.18, 0.012, light);
  const [forth, rear] = [-0.16, 0.2].map((z) => { const m = add(root, new SphereGeometry(1, 32, 24), black, -side(0.42, z) + 0.012, 0.42, z); m.scale.set(0.035, 0.05, 0.155); m.rotation.z = -0.35; return m; });
  add(root, slab(0.2, 0.03, 0.08, 0.02, 0.008), black, 0, 0.13, -1.1);
  // The underside: gliding feet and the sensor.
  for (const z of [-0.78, 0.8]) add(root, slab(0.5, 0.16, 0.02, 0.08, 0.008), mat("#E4E5E2", 0.5), 0, -0.005, z);
  add(root, disc(0.1, 0.02, 0.008, 40), black, 0, -0.004, 0);
  const on = (x, z, ...nodes) => part([x, top(x, z) + 0.02, z], [x, 1, 0], ...nodes);
  const thumb = (z, node) => part([-side(0.42, z) - 0.03, 0.42, z], [-1, 0.5, 0], node);
  return {
    root, home: [-0.72, 0.95], fit: [1.18, 0.98], center: [0, 0.28, 0],
    parts: { left: on(-0.26, -0.62, left), right: on(0.26, -0.62, right), wheel: part([0, axle + 0.09, at], [0, 1, -0.2], wheel), side_front: thumb(-0.16, forth), side_back: thumb(0.2, rear), top: on(0, -0.18, led), palm: on(0, 0.55) },
    paint: (color) => body.color.set(color),
    show: ({ light: hue }) => light.color.set(hue || "#FFE2A8"),
    rest: { pleft: 0, pright: 0, pwheel: 0, pside_front: 0, pside_back: 0 },
    pose(v) {
      left.position.y = -0.018 * v.pleft;
      right.position.y = -0.018 * v.pright;
      wheel.position.y = axle - 0.115 - 0.02 * v.pwheel;
      forth.position.x = -side(0.42, -0.16) + 0.012 + 0.015 * v.pside_front;
      rear.position.x = -side(0.42, 0.2) + 0.012 + 0.015 * v.pside_back;
    },
  };
}

/** Where A, B, X and Y are for each way to letter them: 0 top, 1 right, 2 bottom, 3 left. */
const FACE = { nintendo: [1, 2, 0, 3], xbox: [2, 1, 3, 0], playstation: [2, 1, 3, 0] };

function controller({ labels, sticks: places, buttons = 18 }) {
  const root = new Group();
  const k = group(root, 0, 0.36);
  k.rotation.x = 0.3;
  const [body, black, rubber, white] = [skin(), dark(), mat("#34383E", 0.85), mat("#F6F6F3", 0.4)];
  // The outline is a drawing of 220 by 148 points.
  const at = (x, y) => [(x - 110) / 62, (y - 74) / 62];
  const line = new Shape();
  const curve = (...c) => line.bezierCurveTo(...c.flatMap((v, i) => (i % 2 ? [] : [at(v, 0)[0], -at(0, c[i + 1])[1]])));
  line.moveTo(at(58, 0)[0], -at(0, 14)[1]);
  curve(74, 8, 88, 16, 110, 16); curve(132, 16, 146, 8, 162, 14); curve(188, 22, 206, 78, 208, 116); curve(209, 140, 190, 146, 176, 130); curve(164, 116, 156, 104, 140, 104);
  line.lineTo(at(80, 0)[0], -at(0, 104)[1]);
  curve(64, 104, 56, 116, 44, 130); curve(30, 146, 11, 140, 12, 116); curve(14, 78, 32, 22, 58, 14);
  add(k, crease(new ExtrudeGeometry(line, { depth: 0.12, bevelThickness: 0.2, bevelSize: 0.1, bevelSegments: 10, curveSegments: 40 }).rotateX(-PI / 2).translate(0, 0.2, 0)), body);
  const top = 0.52;
  const parts = {};
  const lying = (x, y, z) => vec(x, y, z).applyEuler(k.rotation).add(k.position).toArray();
  const on = (id, x, z, ...nodes) => { parts[id] = part(lying(x, top + 0.1, z), [0, 1, 0.3], ...nodes); };
  const shoulders = [];
  for (const d of [-1, 1]) {
    const grip = add(k, new SphereGeometry(1, 48, 32), body, d * 1.3, 0.17, 0.55);
    grip.scale.set(0.3, 0.27, 0.62);
    grip.rotation.y = d * 0.22;
    const bumper = add(k, slab(0.66, 0.3, 0.2, 0.12, 0.06), black, d * 0.82, 0.28, -0.98);
    const pull = group(k, d * 0.86, 0.13, -0.9); // the axle of the trigger
    add(pull, slab(0.46, 0.34, 0.26, 0.14, 0.09), black, 0, -0.13, -0.1);
    bumper.rotation.y = pull.rotation.y = -d * 0.14;
    parts[d < 0 ? 4 : 5] = part(lying(d * 0.82, 0.5, -1.05), [0, 0.7, -0.7], bumper);
    parts[d < 0 ? 6 : 7] = part(lying(d * 0.86, 0.12, -1.18), [0, 0.1, -1], pull);
    shoulders.push(bumper, pull);
    if (buttons > 18) {
      const paddle = add(k, slab(0.2, 0.5, 0.12, 0.1, 0.05), black, d * 0.72, 0.14, 0.12);
      paddle.rotation.y = -d * 0.35;
      parts[d < 0 ? 19 : 18] = part(null, [0, -1, 0], paddle);
    }
    if (buttons > 20) {
      const extra = add(k, slab(0.2, 0.24, 0.2, 0.08, 0.05), black, d * 0.36, 0.26, -0.93);
      parts[d < 0 ? 20 : 21] = part(null, [0, 0.7, -0.7], extra);
    }
  }
  const symmetric = places ? places === "symmetric" : labels === "playstation";
  const sticks = [symmetric ? at(84, 82) : at(62, 46), at(136, symmetric ? 82 : 78)].map(([x, z], i) => {
    add(k, new TorusGeometry(0.27, 0.03, 16, 64).rotateX(PI / 2), black, x, top, z);
    add(k, disc(0.25, 0.03, 0.01), rubber, x, top - 0.01, z);
    const stick = group(k, x, top, z);
    add(stick, new CylinderGeometry(0.09, 0.13, 0.2, 32), rubber, 0, 0.1);
    add(stick, lathe([[0.0001, -0.02], [0.1, -0.02], [0.19, 0], [0.2, 0.03], [0.195, 0.06], [0.175, 0.075], [0.15, 0.06], [0.1, 0.035], [0.0001, 0.03]], 48), black, 0, 0.2);
    on(8 + i, x, z, stick);
    return stick;
  });
  // The cross, one arm for each direction.
  const [cx, cz] = symmetric ? at(62, 46) : at(85, 80);
  const cross = group(k, cx, top, cz);
  const [a, b] = [0.075, 0.21];
  const plus = new Shape([[-a, b], [-a, a], [-b, a], [-b, -a], [-a, -a], [-a, -b], [a, -b], [a, -a], [b, -a], [b, a], [a, a], [a, b]].map(([x, y]) => new Vector2(x, y)));
  const [upRight, downLeft] = cut(crease(extrude(plus, 0.1, 0.02, 3)), (x, z) => z - x);
  const [up, right] = cut(upRight, (x, z) => x + z);
  const [left, down] = cut(downLeft, (x, z) => x + z);
  [[up, 0, -1], [down, 0, 1], [left, -1, 0], [right, 1, 0]].forEach(([g, x, z], i) => on(14 + i, cx + x * 0.15, cz + z * 0.15, add(cross, g, black)));
  const colors = ["#F2B632", "#EC6A5A", "#49B48B", "#5B8DE8"];
  const spots = [[160, 33], [173, 46], [160, 59], [147, 46]];
  const face = (FACE[labels] ?? FACE.xbox).map((place, i) => {
    const [x, z] = at(...spots[place]);
    const m = add(k, disc(0.095, 0.1, 0.03, 40), mat(colors[place], 0.25, 0, { clearcoat: 1 }), x, top - 0.01, z);
    on(i, x, z, m);
    return m;
  });
  on(13, 0, -0.58, add(k, disc(0.09, 0.04, 0.015, 40), white, 0, top - 0.005, -0.58));
  [-0.22, 0.22].forEach((x, i) => on(10 + i, x, -0.42, add(k, slab(0.13, 0.055, 0.04, 0.027, 0.01), black, x, top - 0.005, -0.42)));
  const light = lamp();
  const bar = add(k, slab(0.3, 0.03, 0.02, 0.015, 0.006), light, 0, top - 0.004, -0.25);
  bar.userData.flat = true;
  on(12, 0, -0.25, bar);
  parts.grip_left = part(lying(-1.32, 0.45, 0.6), [0, 1, 0.3]);
  parts.grip_right = part(lying(1.32, 0.45, 0.6), [0, 1, 0.3]);
  const rest = Object.fromEntries(["lx", "ly", "rx", "ry", ...Object.keys(parts).map((id) => `p${id}`)].map((n) => [n, 0]));
  return {
    root, parts, rest, home: [0.38, 0.8], fit: [1.95, 1.5], center: [0, 0.42, 0.05],
    paint: (color) => body.color.set(color),
    show: ({ on: lit = true }) => light.color.set(lit ? ON : OFF),
    pose(v) {
      sticks.forEach((s, i) => { s.rotation.set((i ? v.ry : v.ly) * 0.35, 0, (i ? -v.rx : -v.lx) * 0.35); s.position.y = top - 0.03 * v[`p${8 + i}`]; });
      face.forEach((m, i) => { m.position.y = top - 0.01 - 0.035 * v[`p${i}`]; });
      cross.rotation.set((v.p15 - v.p14) * 0.12, 0, (v.p16 - v.p17) * 0.12);
      shoulders.forEach((s, i) => { if (i % 2) s.rotation.x = -0.3 * v[`p${i < 2 ? 6 : 7}`]; else s.position.y = 0.28 - 0.03 * v[`p${i < 2 ? 4 : 5}`]; });
    },
  };
}

function headset() {
  const root = new Group();
  const k = group(root, 0, 0.88);
  const [body, black, pad, metal, light] = [skin(), dark(), mat("#2C3035", 0.95), mat("#C9CDD2", 0.3, 0.9), lamp()];
  const band = add(k, new TorusGeometry(1.02, 0.07, 24, 96, PI), body, 0, 0.1);
  band.scale.set(1, 1.12, 2.3);
  const inner = add(k, new TorusGeometry(0.93, 0.075, 24, 72, PI * 0.66), pad, 0, 0.1);
  inner.rotation.order = "ZXY";
  inner.rotation.z = PI * 0.17;
  inner.scale.set(1, 1.1, 2);
  for (const f of [0.17, 0.83]) add(k, new SphereGeometry(0.075, 24, 16), pad, cos(PI * f) * 0.93, 0.1 + sin(PI * f) * 0.93 * 1.1).scale.z = 2;
  const cups = [-1, 1].map((d) => {
    const c = group(k, d, -0.3);
    c.rotation.z = d * 0.07;
    add(c, slab(0.07, 0.2, 0.62, 0.03, 0.015), metal, d * 0.06, 0.1);
    const e = group(c);
    e.rotation.z = (-d * PI) / 2;
    e.scale.set(1.16, 1, 1);
    add(e, disc(0.47, 0.32, 0.13, 72), body, 0, -0.08);
    add(e, disc(0.33, 0.035, 0.015), black, 0, 0.225);
    add(e, new TorusGeometry(0.33, 0.016, 12, 64).rotateX(PI / 2), metal, 0, 0.25);
    add(e, disc(0.44, 0.09, 0.03), black, 0, -0.15);
    add(e, new TorusGeometry(0.31, 0.135, 24, 64).rotateX(PI / 2), pad, 0, -0.2);
    if (d > 0) add(e, disc(0.05, 0.02, 0.008, 24), light, 0, 0.25).userData.flat = true;
    return c;
  });
  tube(k, [vec(-1.14, -0.5, 0.3), vec(-1.13, -0.68, 0.55), vec(-0.95, -0.76, 0.86), vec(-0.6, -0.74, 1.02)], 0.03, black);
  const boom = add(k, new CapsuleGeometry(0.075, 0.17, 10, 24), pad, -0.52, -0.735, 1.05);
  boom.rotation.set(0, -0.3, PI / 2);
  return {
    root, home: [0.55, 1.28], fit: [1.5, 1.32], center: [0, 1.05, 0.05],
    parts: { left: part([-1.36, 0.6, 0.1], [-1, 0, 0.4], cups[0]), right: part([1.36, 0.6, 0], [1, 0, 0.3], cups[1]), band: part([0.45, 2.1, 0], [0.2, 1, 0.3], band), boom: part([-0.52, 0.16, 1.14], [0, 0.2, 1], boom) },
    paint: (color) => body.color.set(color),
    show: ({ on = true }) => light.color.set(on ? ON : "#565C64"),
  };
}

function mic() {
  const root = new Group();
  const [body, black, metal, light, accent] = [skin(), dark(), mat("#D3D6DA", 0.28, 0.95), lamp(), mat(ACCENT, 0.35)];
  add(root, disc(0.62, 0.11, 0.045, 80), body);
  add(root, new CylinderGeometry(0.045, 0.045, 0.42, 24), metal, 0, 0.3);
  add(root, new TorusGeometry(0.5, 0.036, 16, 64, PI), metal, 0, 1).rotation.z = PI;
  for (const d of [-1, 1]) add(root, disc(0.085, 0.13, 0.03, 32).rotateZ((-d * PI) / 2), black, d * 0.36, 1);
  const k = group(root, 0, 1);
  k.rotation.x = -0.12;
  const low = [[0.0001, -0.42]];
  for (let i = 0; i <= 10; i++) low.push([0.24 + sin((i / 20) * PI) * 0.12, -0.3 - cos((i / 20) * PI) * 0.12]);
  const can = add(k, lathe([...low, [0.36, 0.2], [0.0001, 0.2]], 72), body);
  add(k, disc(0.372, 0.06, 0.015, 72), accent, 0, 0.19);
  const up = [[0.35, 0.25], [0.35, 0.7]];
  for (let i = 1; i <= 16; i++) up.push([max(0.0001, cos((i / 32) * PI) * 0.35), 0.7 + sin((i / 32) * PI) * 0.33]);
  const grille = add(k, lathe(up, 72), mat("#ffffff", 0.35, 0.75, { map: dots("#C4C8CD", "#33383E", 10, 40, 16) }));
  const knob = add(k, disc(0.1, 0.07, 0.02, 40).rotateX(PI / 2), black, 0, -0.1, 0.34);
  add(knob, new BoxGeometry(0.014, 0.06, 0.01), mat("#ffffff", 0.5), 0, 0.05, 0.075);
  const led = add(k, disc(0.035, 0.02, 0.006, 24).rotateX(PI / 2), light, 0, 0.07, 0.352);
  led.userData.flat = true;
  return {
    root, home: [-0.5, 1.2], fit: [0.95, 1.14], center: [0, 1, 0],
    parts: { knob: part([0, 0.83, 0.44], [0, 0.2, 1], knob), led: part([0, 1.12, 0.37], [0, 0.2, 1], led), grille: part([0.12, 1.72, 0.32], [0.2, 0.3, 1], grille), body: part([0.2, 0.72, 0.3], [0.4, 0, 1], can) },
    paint: (color) => body.color.set(color),
    show({ on = true, level = 50 }) { light.color.set(on ? "#5BE0A0" : "#FF4B3E"); knob.rotation.z = 2.3 - level * 0.046; },
  };
}

function webcam() {
  const root = new Group();
  const [body, black, metal, light, glass] = [skin(), dark(), mat("#C9CDD2", 0.3, 0.9), lamp(), mat("#0B1420", 0.05, 0.1, { clearcoat: 1, clearcoatRoughness: 0.02 })];
  add(root, slab(1.1, 0.8, 0.09, 0.22, 0.035), body);
  add(root, new CylinderGeometry(0.06, 0.06, 0.4, 24), metal, 0, 0.28);
  add(root, new SphereGeometry(0.1, 32, 24), black, 0, 0.48);
  const k = group(root, 0, 0.88);
  k.rotation.x = -0.06;
  add(k, new CapsuleGeometry(0.4, 1.05, 24, 64).rotateZ(PI / 2), body).scale.z = 0.82;
  add(k, slab(1.5, 0.52, 0.1, 0.26, 0.04).rotateX(PI / 2), black, 0, 0, 0.255);
  const lens = group(k, 0, 0, 0.32);
  add(lens, disc(0.235, 0.12, 0.03).rotateX(PI / 2), black);
  add(lens, new TorusGeometry(0.2, 0.014, 12, 64), metal, 0, 0, 0.122);
  add(lens, new TorusGeometry(0.13, 0.01, 12, 64), mat("#59616B", 0.4, 0.6), 0, 0, 0.128);
  add(lens, new SphereGeometry(0.185, 48, 32), glass, 0, 0, 0.1).scale.z = 0.38;
  const led = add(k, disc(0.028, 0.02, 0.006, 24).rotateX(PI / 2), light, 0.52, 0, 0.345);
  led.userData.flat = true;
  const mics = group(k);
  for (const x of [-0.42, -0.48, -0.54]) add(mics, disc(0.012, 0.015, 0.004, 12).rotateX(PI / 2), metal, x, 0, 0.347);
  const cover = add(k, slab(0.56, 0.5, 0.045, 0.2, 0.018).rotateX(PI / 2), body, 0, 0, 0.53);
  add(cover, slab(0.05, 0.2, 0.03, 0.02, 0.01).rotateX(PI / 2), metal, 0, 0, 0.042);
  return {
    root, home: [0.5, 1.2], fit: [1.22, 0.86], center: [0, 0.66, 0.05],
    parts: { lens: part([0, 0.92, 0.55], [0, 0.1, 1], lens), led: part([0.52, 0.89, 0.37], [0, 0.1, 1], led), mics: part([-0.48, 0.9, 0.37], [0, 0.1, 1], mics) },
    paint: (color) => body.color.set(color),
    show({ on = true, level = 0, covered = false }) {
      light.color.set(on ? "#5BE0A0" : "#565C64");
      cover.visible = covered;
      lens.position.z = 0.3 + level * 0.0013;
      cover.position.z = 0.53 + level * 0.0013;
    },
  };
}

function speaker() {
  const root = new Group();
  const [cloth, black, light] = [mat("#ffffff", 0.95, 0, { map: dots("#FFFFFF", "#A4A4A4", 9, 72, 40) }), mat("#1D2024", 0.15, 0, { clearcoat: 1 }), lamp()];
  add(root, disc(0.66, 0.1, 0.04, 80), black);
  const body = add(root, disc(0.7, 1.32, 0.2, 96), cloth, 0, 0.07);
  add(root, disc(0.5, 0.03, 0.012, 72), black, 0, 1.38);
  const ring = add(root, new TorusGeometry(0.47, 0.02, 12, 80).rotateX(PI / 2), light, 0, 1.408);
  ring.userData.flat = true;
  return {
    root, home: [0.4, 1.02], fit: [0.98, 1], center: [0, 0.7, 0],
    parts: { ring: part([0.33, 1.42, 0.33], [0, 1, 0.4], ring), body: part([0.2, 0.75, 0.7], [0.3, 0.1, 1], body) },
    paint: (color) => cloth.color.set(color),
    show: ({ on = true, level = 50, light: hue }) => light.color.set("#3A3F45").lerp(new Color(hue || "#9BE8FF"), on ? level / 100 : 0),
  };
}

function pad() {
  const root = new Group();
  const k = group(root, 0, 0.12);
  k.rotation.x = 0.12;
  const [body, key, accent, black, metal, light] = [skin(), mat("#F8F8F5", 0.5), mat(ACCENT, 0.5), dark(), mat("#D3D6DA", 0.28, 0.95), lamp()];
  add(k, slab(1.95, 2.05, 0.34, 0.26, 0.08), body);
  const g = cap(1).scale(0.54, 0.54, 0.54);
  const parts = {};
  for (let i = 0; i < 6; i++) {
    const [x, row] = [-0.57 + (i % 3) * 0.57, Math.floor(i / 3)];
    parts[`k${i + 1}`] = part([x, 0.68 - row * 0.07, row * 0.57], [0, 1, 0.2], add(k, g, i === 5 ? accent : key, x, 0.31, 0.02 + row * 0.57));
  }
  add(k, disc(0.27, 0.05, 0.02), black, 0.52, 0.33, -0.62);
  const knob = add(k, disc(0.22, 0.26, 0.03), metal, 0.52, 0.36, -0.62);
  add(knob, new BoxGeometry(0.02, 0.012, 0.1), black, 0, 0.262, -0.13);
  const screen = add(k, slab(0.92, 0.42, 0.05, 0.08, 0.015), black, -0.36, 0.315, -0.62);
  for (let i = 0; i < 3; i++) add(k, slab(0.16, 0.05, 0.01, 0.025, 0.003), light, -0.62 + i * 0.26, 0.363, -0.62).userData.flat = true;
  return {
    root, home: [-0.55, 0.85], fit: [1.3, 1.12], center: [0, 0.25, 0],
    parts: { ...parts, knob: part([0.52, 0.8, -0.55], [0, 1, 0.2], knob), screen: part([-0.36, 0.56, -0.62], [0, 1, 0.2], screen) },
    paint: (color) => body.color.set(color),
    show({ on = true, level = 50 }) { knob.rotation.y = 2.2 - level * 0.044; light.color.set(on ? ON : OFF); },
    raise(id, up) { if (/^k\d/.test(id)) parts[id].nodes[0].position.y = 0.31 + up * 0.09; },
  };
}

function tablet() {
  const root = new Group();
  const [body, sheet, key, white, accent, black] = [skin(), mat("#2A2E34", 0.8), mat("#454B53", 0.6), mat("#F6F6F3", 0.4), mat(ACCENT, 0.4), dark()];
  add(root, slab(3.3, 2.05, 0.12, 0.2, 0.05), body);
  const area = add(root, slab(2.55, 1.72, 0.02, 0.1, 0.006), sheet, 0.24, 0.112);
  const parts = {};
  for (let i = 0; i < 4; i++) parts[`k${i + 1}`] = part([-1.37, 0.17, -0.6 + i * 0.4], [0, 1, 0.3], add(root, slab(0.2, 0.3, 0.05, 0.08, 0.018), key, -1.37, 0.1, -0.6 + i * 0.4));
  const light = lamp();
  add(root, slab(0.12, 0.025, 0.012, 0.012, 0.003), light, 0.24, 0.13, -0.93).userData.flat = true;
  const pen = group(root, 0.45, 0.2, 0.1);
  pen.rotation.y = 0.6;
  add(pen, disc(0.065, 1.35, 0.03, 32).rotateZ(PI / 2), white, 0.7);
  add(pen, new ConeGeometry(0.063, 0.2, 32).rotateZ(PI / 2), white, -0.75);
  add(pen, new CylinderGeometry(0.067, 0.067, 0.07, 32).rotateZ(PI / 2), accent, 0.5);
  add(pen, slab(0.3, 0.05, 0.03, 0.02, 0.01), black, -0.3, 0.055);
  return {
    root, home: [0.45, 0.8], fit: [1.95, 1.42], center: [0, 0.1, 0],
    parts: { ...parts, pen: part([0.15, 0.3, 0.3], [0, 1, 0.3], pen), area: part([0.9, 0.14, -0.5], [0, 1, 0.3], area) },
    paint: (color) => body.color.set(color),
    show: ({ on = true }) => light.color.set(on ? ON : OFF),
  };
}

/** Soft hills under a soft sun: something calm to look at, in the light of the screen. */
const scenery = () => painted(1024, 576, (g, w, h) => {
  const wash = (x0, y0, x1, y1, ...stops) => { const s = g.createLinearGradient(x0, y0, x1, y1); stops.forEach((c, i) => s.addColorStop(i / (stops.length - 1), c)); return s; };
  g.fillStyle = wash(0, 0, 0, h, "#8FC7F2", "#CFE3F7", "#FFE9CF");
  g.fillRect(0, 0, w, h);
  const sun = g.createRadialGradient(w * 0.7, h * 0.36, 0, w * 0.7, h * 0.36, 230);
  [["#FFF6DC", 0], ["#FFE1A0", 0.3], ["rgb(255 214 150 / .45)", 0.36], ["rgb(255 220 170 / 0)", 1]].forEach(([c, t]) => sun.addColorStop(t, c));
  g.fillStyle = sun;
  g.fillRect(0, 0, w, h);
  [[0.6, 60, 1.1, 0.4, "#B9A7E6", "#D7C3EC"], [0.72, 52, 1.5, 2.2, "#F2A48E", "#F7C6A8"], [0.86, 40, 1.2, 4.1, "#5FA88A", "#8CCBA6"]].forEach(([y, tall, waves, shift, a, b]) => {
    g.fillStyle = wash(0, h * (y - 0.12), 0, h, b, a);
    g.beginPath();
    g.moveTo(0, h);
    for (let x = 0; x <= w; x += 8) g.lineTo(x, h * y - sin((x / w) * PI * 2 * waves + shift) * tall);
    g.lineTo(w, h);
    g.fill();
  });
});

/** The brand in the middle of a dark screen, as a monitor shows it when it starts. */
const greeting = (words, shape) => painted(1024, Math.round(1024 / shape), (g, w, h) => {
  g.fillStyle = "#0B0D12";
  g.fillRect(0, 0, w, h);
  for (const [x, y, r, c] of [[0.12, 1.05, 0.75, "62 111 208"], [0.95, -0.1, 0.7, "150 92 214"]]) {
    const s = g.createRadialGradient(w * x, h * y, 0, w * x, h * y, w * r);
    s.addColorStop(0, `rgb(${c} / .85)`);
    s.addColorStop(1, `rgb(${c} / 0)`);
    g.fillStyle = s;
    g.fillRect(0, 0, w, h);
  }
  g.fillStyle = "#FFFFFF";
  const mark = Object.hasOwn(MARKS, words) && MARKS[words];
  if (mark) {
    const k = (w * 0.5) / mark.size[0];
    g.translate((w - mark.size[0] * k) / 2, (h - mark.size[1] * k) / 2);
    for (const [d, x, y] of mark.paths) {
      g.save();
      g.scale(k, k);
      g.transform(mark.scale[0], 0, 0, mark.scale[1], x, y);
      g.fill(new Path2D(d));
      g.restore();
    }
    return;
  }
  const face = (px) => `600 ${px}px Onest, ${FONT}`;
  g.font = face(200);
  g.font = face(Math.min(250, (200 * w * 0.74) / g.measureText(words).width));
  g.textAlign = "center";
  g.textBaseline = "alphabetic";
  const { actualBoundingBoxAscent: up, actualBoundingBoxDescent: down } = g.measureText(words);
  g.fillText(words, w / 2, h / 2 + (up - down) / 2);
});

/** A lit picture `w` by `h`, looking at you: `words`, or a view when there are none. */
export function screen(w, h, r, words) {
  const g = extrude(rrect(w, h, r), 0.001, 0, 1).rotateX(PI / 2);
  const { uv, position: p } = g.attributes;
  for (let i = 0; i < p.count; i++) uv.setXY(i, p.getX(i) / w + 0.5, p.getY(i) / h + 0.5);
  const m = new Mesh(g, new MeshBasicMaterial({ map: words ? greeting(words, w / h) : scenery() }));
  m.userData.flat = true;
  return m;
}

function monitor({ words } = {}) {
  const root = new Group();
  const [body, black, light] = [skin(), mat("#1E2125", 0.35, 0, { clearcoat: 0.6, clearcoatRoughness: 0.2 }), lamp()];
  const stand = group(root);
  add(stand, slab(1.25, 0.86, 0.09, 0.26, 0.035), body);
  add(stand, slab(0.3, 0.16, 0.95, 0.07, 0.03), body, 0, 0.06, -0.16);
  add(stand, disc(0.17, 0.14, 0.04, 40).rotateX(PI / 2), dark(), 0, 1.16, -0.2);
  const k = group(root, 0, 1.2, 0);
  k.rotation.x = -0.05;
  const [w, h] = [2.7, 1.62];
  add(k, slab(w, h, 0.16, 0.17, 0.06).rotateX(PI / 2), body, 0, 0, -0.08);
  add(k, slab(1.5, 0.9, 0.1, 0.3, 0.05).rotateX(PI / 2), body, 0, 0, -0.15);
  add(k, slab(w - 0.13, h - 0.13, 0.03, 0.11, 0.01).rotateX(PI / 2), black, 0, 0, 0.068);
  const glass = screen(w - 0.24, h - 0.24, 0.06, words);
  glass.position.z = 0.1;
  k.add(glass);
  const led = add(k, slab(0.12, 0.02, 0.012, 0.01, 0.003).rotateX(PI / 2), light, 0, -h / 2 + 0.03, 0.082);
  led.userData.flat = true;
  return {
    root, home: [0.42, 1.28], fit: [1.5, 1.2], center: [0, 1.02, 0],
    parts: { screen: part([0, 1.25, 0.12], [0, 0.05, 1], glass), light: part([0, 0.42, 0.14], [0, 0, 1], led), stand: part([0.3, 0.12, 0.35], [0, 1, 0.3], stand) },
    paint: (color) => body.color.set(color),
    show({ on = true, level = 70, screen }) {
      glass.material.color.set(screen || "#ffffff").multiplyScalar(on ? 0.18 + level * 0.0082 : 0.012);
      light.color.set(on ? ON : "#FF9E6B");
    },
  };
}

/** Anything else: a friendly USB stick with a loop, lying on the desk. */
function other() {
  const root = new Group();
  const k = group(root, 0, 0.02);
  const [body, black, metal, accent, light] = [skin(), dark(), mat("#D3D6DA", 0.28, 0.95), mat(ACCENT, 0.45), lamp()];
  const stick = add(k, slab(1.55, 0.86, 0.42, 0.34, 0.15), body, 0.1);
  add(k, slab(0.2, 0.62, 0.3, 0.06, 0.04), black, -0.68, 0.06);
  const plug = group(k, -0.98, 0.1);
  add(plug, slab(0.56, 0.5, 0.2, 0.03, 0.015), metal);
  for (const z of [-0.12, 0.12]) add(plug, slab(0.1, 0.1, 0.01, 0.01, 0.003), black, -0.08, 0.195, z).userData.flat = true;
  add(k, disc(0.225, 0.03, 0.012), black, 0.02, 0.405);
  const button = add(k, disc(0.18, 0.06, 0.025, 48), accent, 0.02, 0.41);
  const led = add(k, slab(0.05, 0.2, 0.012, 0.025, 0.004), light, 0.46, 0.415);
  led.userData.flat = true;
  tube(k, [vec(0.8, 0.2, -0.05), vec(1.02, 0.2, -0.24), vec(1.3, 0.12, -0.26), vec(1.46, 0.08, 0), vec(1.3, 0.12, 0.26), vec(1.02, 0.2, 0.24), vec(0.8, 0.2, 0.05)], 0.045, accent, 80);
  return {
    root, home: [-0.55, 0.92], fit: [1.5, 0.95], center: [0.08, 0.2, 0],
    parts: { button: part([0.02, 0.49, 0], [0, 1, 0], button), light: part([0.46, 0.44, 0], [0, 1, 0], led), plug: part([-1.05, 0.32, 0], [-0.4, 1, 0], plug), body: part([0.3, 0.4, 0.3], [0, 1, 0.4], stick) },
    paint: (color) => body.color.set(color),
    show: ({ on = true }) => light.color.set(on ? ON : OFF),
  };
}

/** The front is full of sockets and knobs, so it is made like the real ones. */
async function audio() {
  const [{ build }, { BODIES }] = await Promise.all([import("./desk.js"), import("./model.js")]);
  return { ...build({ model: BODIES.interface }, true), fit: FITS.interface, center: [0, 0.38, 0] };
}

const KINDS = { keyboard, mouse, controller, headset, mic, webcam, speaker, interface: audio, pad, tablet, monitor, other };
export const build = (kind, about) => (KINDS[kind] ?? other)(about);
export { add, crease, disc, dots, group, lamp, mat, OFF, ON, part, rrect, slab };
