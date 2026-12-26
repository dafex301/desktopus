// The real shape of cameras, microphones, monitors and audio interfaces, from the data in ui/models.
// Everything is written in millimetres and scaled at the end. x right, y up, z to you, the floor is y = 0.
import { ExtrudeGeometry, Group, PlaneGeometry, Path, Shape, SphereGeometry, TorusGeometry } from "../vendor/three.js";
import { add, crease, disc, dots, group, lamp, mat, OFF, ON, part, rrect, screen, slab } from "./generic.js";
import { FONT, matter, painted, print } from "./parts.js";

const { PI, cos, sin } = Math;
const FRONT = PI / 2; // turns a flat thing so that its top looks at you
/** A flat box and a disc that look at you: width, height, how far they come out, corner, edge. */
const plate = (w, h, d, r, b) => slab(w, h, d, r, b).rotateX(FRONT);
const round = (r, d, b, sides) => disc(r, d, b, sides).rotateX(FRONT);
const flat = (mesh) => { mesh.userData.flat = true; return mesh; };
const glass = () => mat("#0B1018", 0.06, 0.1, { clearcoat: 1, clearcoatRoughness: 0.02 });
/** A frame: a rounded rectangle with a hole of the same kind. */
function frame(w, h, d, r, wide) {
  const s = rrect(w, h, r);
  s.holes.push(new Path(rrect(w - wide * 2, h - wide * 2, r - wide).getPoints()));
  return crease(new ExtrudeGeometry(s, { depth: d, bevelEnabled: false, curveSegments: 14 }));
}

/** A box with one lens in front, on a clip. */
function webcam(root, m, p) {
  const { width: w, height: h, depth: d } = m.size;
  const [clip, black, light] = [matter(p.clip), mat("#0C0D0F", 0.5), lamp()];
  const up = m.clip ? m.clip.height : 0;
  if (m.clip) {
    const { width: cw, height: ch } = m.clip;
    // Folded, as it stands on a desk: two leaves around a hinge.
    add(root, slab(cw, d * 1.25, ch * 0.36, 3, 0.8), clip, 0, 0, -d * 0.1);
    add(root, slab(cw * 0.94, d * 0.95, ch * 0.34, 3, 0.8), clip, 0, ch * 0.42, 0);
    add(root, disc(ch * 0.36, cw * 0.62, 0.6, 32).rotateZ(PI / 2), clip, cw * 0.31, ch * 0.42, d * 0.46);
    add(root, slab(cw * 0.5, d * 0.6, ch * 0.26, 2, 0.3), clip, 0, ch * 0.75, 0);
  }
  const k = group(root, 0, up + h / 2);
  add(k, plate(w, h, d, m.corner, 0.9), matter(p.body), 0, 0, -d / 2);
  const face = d / 2;
  const { radius: r, length: l, at } = m.lens;
  const lens = group(k, at[0], at[1], face);
  add(lens, round(r, l, 0.7, 96), matter(p.lens));
  add(lens, round(r * 0.9, 0.3, 0.1, 96), black, 0, 0, l - 0.05);
  flat(add(lens, new TorusGeometry(r * 0.905, r * 0.018, 12, 96), matter(p.ring), 0, 0, l + 0.2));
  // The funnel and its steps, down to the small glass in the middle.
  const cone = matter("#33363B", 0.42);
  add(lens, round(r * 0.66, 0.3, 0.1, 80), cone, 0, 0, l + 0.1);
  for (const f of [0.46, 0.41, 0.36]) flat(add(lens, new TorusGeometry(r * f, r * 0.012, 8, 64), black, 0, 0, l + 0.42));
  add(lens, round(r * 0.31, 0.5, 0.15, 64), black, 0, 0, l + 0.2);
  flat(add(lens, new TorusGeometry(r * 0.24, r * 0.02, 12, 64), matter("#4A4F57", 0.3), 0, 0, l + 0.7));
  add(lens, new SphereGeometry(r * 0.2, 40, 24), glass(), 0, 0, l + 0.55).scale.z = 0.4;
  const [lx, ly] = m.light.at;
  add(k, plate(m.light.width + 0.7, m.light.height + 0.7, 0.2, 9, 0.08), black, lx, ly, face - 0.05);
  const led = flat(add(k, plate(m.light.width - 0.3, m.light.height - 0.3, 0.2, 9, 0.05), light, lx, ly, face + 0.03));
  const mics = group(k);
  for (const [x, y] of m.mics) add(mics, round(0.55, 0.12, 0.04, 20), black, x, y, face - 0.04);
  const cover = add(k, round(r * 0.96, 1.6, 0.4, 72), clip, at[0], at[1], face + l + 0.7);
  return {
    home: [0.5, 1.2],
    parts: { lens: part(null, [0, 0.1, 1], lens), led: part(null, [0, 0.1, 1], led), mics: part([m.mics[0]?.[0] ?? 0, up + h / 2 + (m.mics[0]?.[1] ?? 0), face], [0, 0.1, 1], mics) },
    show({ on = true, covered = false }) { light.color.set(on ? "#5BE0A0" : "#3A3E44"); cover.visible = covered; },
  };
}

/** An upright body with a grille, held by a bow on a round foot. */
function mic(root, m, p) {
  const { width: w, depth: d, height: h } = m.size;
  const { radius, thickness } = m.foot;
  const [body, stand, knobs, light] = [matter(p.body), matter(p.stand), matter(p.knob, 0.4), lamp()];
  add(root, disc(radius, thickness, thickness * 0.42, 96), stand);
  const low = m.standing - h;
  const bow = m.bow;
  add(root, disc(6.5, low - thickness - 4, 1, 40), stand, 0, thickness - 1);
  add(root, round(5, 8, 0.8, 32), knobs, 0, (thickness + low) / 2 - 1, 3);
  // The bow: a flat U around the lower half.
  const outer = w / 2 + 5.5;
  const top = low + bow.height;
  const [y0, r] = [low - 6, 17];
  const u = new Shape();
  u.moveTo(-outer, top);
  u.lineTo(-outer, y0 + r);
  u.absarc(-outer + r, y0 + r, r, PI, PI * 1.5, false);
  u.lineTo(outer - r, y0);
  u.absarc(outer - r, y0 + r, r, PI * 1.5, PI * 2, false);
  u.lineTo(outer, top);
  u.lineTo(outer - 3, top);
  u.lineTo(outer - 3, y0 + r);
  u.absarc(outer - r, y0 + r, r - 3, 0, -PI / 2, true);
  u.lineTo(-outer + r, y0 + 3);
  u.absarc(-outer + r, y0 + r, r - 3, -PI / 2, -PI, true);
  u.lineTo(-outer + 3, top);
  add(root, crease(new ExtrudeGeometry(u, { depth: bow.width, bevelThickness: 0.4, bevelSize: 0.4, bevelSegments: 3, curveSegments: 20 })), stand, 0, 0, -bow.width / 2);
  const k = group(root, 0, top);
  for (const s of [-1, 1]) {
    add(root, disc(bow.width * 0.72, 3.6, 0.7, 48).rotateZ((-s * PI) / 2), stand, s * (outer - 3.4), top);
    for (let i = 0; i < 3; i++) flat(add(root, disc(0.8, 0.2, 0.05, 16).rotateZ((-s * PI) / 2), matter(p.mark), s * (outer + 0.1), top + sin((i / 3) * PI * 2 + 0.5) * 3.2, cos((i / 3) * PI * 2 + 0.5) * 3.2));
  }
  k.rotation.x = -0.06;
  const y = -bow.height; // the lower end of the body, seen from the bow
  const can = group(k);
  add(can, slab(w, d, h, m.corner, 2.4), body, 0, y);
  const mesh = mat("#ffffff", 0.45, 0.6, { map: dots(p.grille.color ?? p.grille, "#070708", 9, 1 / 2.3, 1 / 2.3) });
  const [g0, g1] = [y + h - m.grille, y + h - 4];
  const grille = add(k, slab(w + 0.7, d + 0.7, g1 - g0, m.corner, 0.3), mesh, 0, g0);
  // Smooth cheeks beside the grille.
  for (const s of [-1, 1]) add(can, slab(5, d - m.corner * 1.35, g1 - g0 + 1, 2, 0.4), body, s * (w / 2 - 1.9), g0 - 0.5);
  const front = d / 2;
  const knob = add(k, round(m.knob.radius, 6, 1, 64), knobs, 0, y + m.knob.height, front - 0.6);
  flat(add(knob, plate(0.9, m.knob.radius * 0.6, 0.2, 0.4, 0.05), matter(p.mark), 0, m.knob.radius * 0.6, 6));
  for (let i = 0; i < 11; i++) {
    const a = ((i - 5) / 5) * 2.3;
    flat(add(k, round(0.35, 0.15, 0.05, 10), matter(p.mark), sin(a) * (m.knob.radius + 2.4), y + m.knob.height + cos(a) * (m.knob.radius + 2.4), front - 0.03));
  }
  const led = group(k);
  for (const x of [-3.2, 3.2]) flat(add(led, round(1, 0.25, 0.05, 20), light, x, g0 - 4.5, front));
  return {
    home: [-0.5, 1.22],
    parts: { knob: part(null, [0, 0.2, 1], knob), led: part([3.2, top + g0 - 4.5, front + 1], [0, 0.2, 1], led), grille: part(null, [0.2, 0.3, 1], grille), body: part([w * 0.3, top + g0 - 14, front], [0.4, 0, 1], can) },
    show({ on = true, level = 50 }) { light.color.set(on ? "#5BE0A0" : "#FF4B3E"); knob.rotation.z = 2.3 - level * 0.046; },
  };
}

function monitor(root, m, p, words) {
  const { width: w, height: h, depth: d } = m.size;
  const { sides, top, bottom } = m.bezel;
  const [body, back, stand, foot, accent, light] = [matter(p.body), matter(p.back), matter(p.stand), matter(p.foot), matter(p.accent), lamp()];
  const middle = m.standing - h / 2;
  const s = m.stand;
  const post = group(root, 0, 0, -d - s.depth / 2 + 6);
  add(post, slab(s.width, s.depth, middle + 60, s.depth * 0.32, 2), stand, 0, 4);
  add(post, slab(s.width + 26, s.depth + 20, 12, 12, 2.5), stand);
  if (s.accent) for (const x of [-1, 1]) add(post, slab(2.4, s.depth * 0.5, s.accent, 1, 0.5), accent, x * (s.width / 2 + 0.4), 18);
  if (s.window) {
    // The opening for cables, seen from the front and from one side.
    const { at: [x, y], width: ww, height: wh } = s.window;
    add(post, plate(ww, wh, 1.2, 2, 0.3), accent, x, y, s.depth / 2 - 0.4);
    add(post, slab(1.6, s.depth * 0.32, wh, 0.6, 0.3), accent, -s.width / 2 - 0.2, y - wh / 2);
  }
  if (s.shape === "legs") {
    for (const x of [-1, 1]) {
      const leg = group(post, x * s.width * 0.3, 0, s.depth * 0.2);
      leg.rotation.y = x * s.spread * (PI / 180);
      add(leg, slab(s.thick, s.length, 9, 4, 2), foot, 0, 0, s.length / 2);
    }
    add(post, slab(s.width * 0.8, 52, 9, 5, 2), foot, 0, 0, -s.depth / 2 - 14);
  } else add(post, slab(s.spread, s.length, 8, 8, 2), foot, 0, 0, s.length * 0.22);
  const k = group(root, 0, middle);
  k.rotation.x = -0.04;
  add(k, plate(w, h, 12, m.corner, 1.6), body, 0, 0, -12);
  // The back comes out in two steps, towards the stand.
  add(k, plate(w * 0.86, h * 0.8, d * 0.4, 26, 5), back, 0, -h * 0.02, -12 - d * 0.36);
  add(k, plate(w * 0.5, h * 0.58, d * 0.5, 34, 6), back, 0, -h * 0.02, -d);
  if (p.accent) add(k, new TorusGeometry(h * 0.25, 1.6, 10, 80), accent, 0, 0, -d);
  const [sw, sh] = [w - sides * 2, h - top - bottom];
  const lift = (bottom - top) / 2;
  add(k, plate(sw + 1.6, sh + 1.6, 0.5, 1, 0.1), mat("#08090A", 0.3), 0, lift, -0.3);
  const picture = screen(sw, sh, 0.5, words);
  picture.position.set(0, lift, 0.4);
  k.add(picture);
  const led = flat(add(k, plate(7, 1.6, 0.4, 0.8, 0.1), light, w / 2 - 26, -h / 2 + bottom * 0.42, 0));
  for (let i = 0; i < m.buttons; i++) add(k, slab(9, 5, 2, 1.5, 0.4), stand, w / 2 - 40 - i * 15, -h / 2 - 1.2, -7);
  return {
    home: [0.42, 1.28],
    parts: { screen: part([w * 0.02, middle + h * 0.08, 2], [0, 0.05, 1], picture), light: part(null, [0, 0, 1], led), stand: part([0, 12, -d], [0, 1, 0.3], post) },
    show({ on = true, level = 70, screen: hue }) {
      picture.material.color.set(hue || "#ffffff").multiplyScalar(on ? 0.18 + level * 0.0082 : 0.012);
      light.color.set(on ? ON : "#FF9E6B");
    },
  };
}

/** The print on the front of an audio interface: words, and the scale around each knob. */
const legend = (w, h, controls, ink) => painted(Math.round(w * 9), Math.round(h * 9), (g, pw, ph) => {
  g.fillStyle = g.strokeStyle = ink;
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.font = `600 19px ${FONT}`;
  for (const c of controls) {
    const [x, y] = [pw / 2 + c.at[0] * 9, ph / 2 - c.at[1] * 9];
    if (c.type === "line") g.fillRect(x - 1, 34, 2, ph - 68);
    if (c.label) g.fillText(c.label.toUpperCase(), x, y - (c.radius + (c.type === "knob" ? 3.6 : 2.4)) * 9);
    if (c.type === "knob") for (const a of [-2.35, 2.35]) {
      const [q, r] = [(c.radius + 1.6) * 9, (c.radius + 3) * 9];
      g.lineWidth = 3;
      g.beginPath();
      g.moveTo(x + sin(a) * q, y - cos(a) * q);
      g.lineTo(x + sin(a) * r, y - cos(a) * r);
      g.stroke();
    }
  }
});

/** A metal box with sockets and knobs in front. */
function audio(root, m, p) {
  const { width: w, height: h, depth: d } = m.size;
  const [body, front, knobs, cap, hole] = [matter(p.body), matter(p.front), matter(p.knob), matter(p.cap), mat("#050506", 0.7)];
  const feet = 2.4;
  for (const x of [-1, 1]) for (const z of [-1, 1]) add(root, disc(6, feet + 1, 0.6, 32), hole, x * w * 0.36, 0, z * d * 0.33);
  const k = group(root, 0, feet + h / 2);
  const deep = 2; // how far the front lies behind the edge
  const box = group(k);
  add(box, plate(w, h, d - deep, m.corner, 0.4), body, 0, 0, -d / 2);
  add(box, frame(w, h, deep + 0.4, m.corner, m.rim), body, 0, 0, d / 2 - deep - 0.4);
  add(k, plate(w - m.rim * 2, h - m.rim * 2, 0.6, m.corner - m.rim, 0.1), front, 0, 0, d / 2 - deep);
  add(k, plate(w - m.rim * 2, h - m.rim * 2, 0.6, m.corner - m.rim, 0.1), front, 0, 0, -d / 2 - 0.5);
  const face = d / 2 - deep + 0.6;
  const text = print(new PlaneGeometry(w, h), legend(w, h, m.controls, p.mark));
  text.position.z = face + 0.06;
  k.add(text);
  const [parts, rings, turning] = [{}, [], []];
  const seen = {};
  for (const { type, at: [x, y], radius: r, name } of m.controls) {
    if (type === "line") continue;
    const c = group(k, x, y, face);
    const id = name ?? (seen[type] = (seen[type] ?? 0) + 1, `${type}_${seen[type]}`);
    let node = c;
    if (type === "xlr") {
      add(c, round(r, 1.3, 0.5, 72), knobs);
      add(c, round(r * 0.84, 0.2, 0.05, 72), hole, 0, 0, 1.25);
      flat(add(c, new TorusGeometry(r * 0.62, 0.35, 10, 64), knobs, 0, 0, 1.45));
      for (const a of [PI / 2 + PI, PI * 0.12, PI * 0.88]) add(c, round(r * 0.13, 0.5, 0.1, 20), knobs, cos(a) * r * 0.36, sin(a) * r * 0.36, 1.3);
      add(c, plate(r * 0.5, r * 0.22, 0.6, 0.5, 0.15), knobs, 0, r * 0.72, 1.3);
    } else if (type === "jack") {
      add(c, round(r, 0.9, 0.35, 48), knobs);
      add(c, round(r * 0.68, 0.2, 0.05, 48), hole, 0, 0, 0.85);
    } else if (type === "button") add(c, round(r, 1.7, 0.5, 40), knobs);
    else if (type === "light") { const l = lamp(); rings.push(l); flat(add(c, round(r, 0.3, 0.08, 20), l)); } else {
      const big = name === "knob";
      if (!big) { const l = lamp(); rings.push(l); flat(add(c, new TorusGeometry(r + 0.75, 0.55, 12, 72), l, 0, 0, 0.1)); }
      node = group(c);
      const long = big ? 14 : 12;
      add(node, round(r, long, 0.7, 72), knobs);
      if (big) add(node, round(r * 0.9, 0.3, 0.1, 72), cap, 0, 0, long - 0.1);
      flat(add(node, plate(0.8, r * 0.55, 0.15, 0.3, 0.04), matter(big ? "#141518" : p.mark), 0, r * 0.55, long + (big ? 0.2 : 0)));
      node.rotation.z = -0.9;
      turning.push([big, node]);
    }
    parts[id] = part(null, [0, 0.1, 1], node);
  }
  parts.body = part([w * 0.2, feet + h, 0], [0, 1, 0.3], box);
  return {
    home: [0.42, 1.12], parts, body,
    show({ on = true, level = 50, light }) {
      for (const l of rings) l.color.set(on ? light || "#45E07A" : OFF);
      for (const [big, n] of turning) if (big) n.rotation.z = 2.35 - level * 0.047;
    },
  };
}

const KINDS = { webcam: [webcam, 0.038], mic: [mic, 0.0142], monitor: [monitor, 0.0052], interface: [audio, 0.0175] };
/** `plain` is the model of the whole kind, which comes in every colour. */
export function build({ model, finish, words }, plain = false) {
  const [make, scale] = KINDS[model.kind];
  const root = new Group();
  root.scale.setScalar(scale);
  const made = make(root, model, model.finishes[finish] ?? Object.values(model.finishes)[0], words);
  for (const p of Object.values(made.parts)) p.at &&= p.at.map((v) => v * scale);
  const stand = new Group();
  stand.add(root);
  return { ...made, root: stand, ...(plain && { paint: (color) => made.body.color.set(color) }) };
}
