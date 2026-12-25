// Materials and small things all three products use.
import {
  AdditiveBlending, BufferAttribute, CanvasTexture, Color, Mesh, MeshBasicMaterial, MeshPhysicalMaterial, MeshStandardMaterial, RepeatWrapping,
  SRGBColorSpace, Vector3,
} from "../vendor/three.js";
import { hit, sheet, tile } from "./shape.js";

/** Lets the page breathe between two heavy steps. */
export const pause = () => new Promise((r) => setTimeout(r));

export function painted(w, h, paint, color = true) {
  const c = document.createElement("canvas");
  [c.width, c.height] = [w, h];
  paint(c.getContext("2d"), w, h);
  const t = new CanvasTexture(c);
  if (color) t.colorSpace = SRGBColorSpace;
  t.anisotropy = 8;
  return t;
}

/** The fine grain of moulded plastic or blasted aluminium. */
export function grain(size = 9) {
  let seed = 7;
  const next = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const t = painted(128, 128, (g, w, h) => {
    const d = g.createImageData(w, h);
    for (let i = 0; i < d.data.length; i += 4) { d.data[i] = d.data[i + 1] = d.data[i + 2] = 90 + next() * 120; d.data[i + 3] = 255; }
    g.putImageData(d, 0, 0);
  }, false);
  t.wrapS = t.wrapT = RepeatWrapping;
  t.repeat.set(1 / size, 1 / size);
  return t;
}

export const plastic = (color, roughness = 0.55, more = {}) => new MeshStandardMaterial({ color, roughness, ...more });
export const metal = (color, roughness = 0.35, more = {}) => new MeshStandardMaterial({ color, roughness, metalness: 1, ...more });
export const gloss = (color, more = {}) => new MeshPhysicalMaterial({ color, roughness: 0.35, clearcoat: 1, clearcoatRoughness: 0.06, ...more });
/** The material for a colour of a finish: "#1c1c1c" or { color, roughness, metalness, gloss }. */
export function matter(paint, roughness = 0.55, more = {}) {
  const { color, gloss: coat, ...own } = typeof paint === "string" ? { color: paint } : paint;
  return coat ? gloss(color, { ...own, ...more }) : plastic(color, own.roughness ?? roughness, { metalness: own.metalness ?? 0, ...more });
}
export const glow = (more = {}) => new MeshBasicMaterial({ toneMapped: false, transparent: true, depthWrite: false, ...more });
export const halo = (more = {}) => glow({ blending: AdditiveBlending, ...more });

export function put(geometry, material, x = 0, y = 0, z = 0) {
  const m = new Mesh(geometry, material);
  m.position.set(x, y, z);
  return m;
}
/** A flat print: it casts nothing and cannot be picked. */
export function print(geometry, map, more = {}) {
  const m = new Mesh(geometry, new MeshStandardMaterial({ map, transparent: true, roughness: 0.6, polygonOffset: true, polygonOffsetFactor: -2, polygonOffsetUnits: -2, ...more }));
  m.userData.sticker = true;
  return m;
}

export const FONT = '"Segoe UI", "Helvetica Neue", Arial, sans-serif';
export function letters(text, color, { size = 0.62, weight = 600, w = 128, h = 128 } = {}) {
  return painted(w, h, (g) => {
    g.fillStyle = color;
    g.textAlign = "center";
    g.textBaseline = "middle";
    g.font = `${weight} ${h * size}px ${FONT}`;
    g.fillText(text, w / 2, h * 0.54, w * 0.96);
  });
}
/** A drawing in strokes, on a 0 to 100 square. */
export const icon = (color, draw, width = 7) => painted(128, 128, (g) => {
  g.scale(1.28, 1.28);
  g.strokeStyle = g.fillStyle = color;
  g.lineWidth = width;
  g.lineJoin = g.lineCap = "round";
  g.beginPath();
  draw(g);
  g.stroke();
});

/** A thin thread along points, for the seams between two shells. */
export function thread(points, radius, closed = false, sides = 5) {
  const out = [];
  const uv = [];
  const faces = [];
  const n = points.length;
  points.forEach((p, i) => {
    const a = points[closed ? (i + n - 1) % n : Math.max(0, i - 1)];
    const b = points[closed ? (i + 1) % n : Math.min(n - 1, i + 1)];
    const t = new Vector3().subVectors(b, a).normalize();
    const u = new Vector3(0, 0, 1).cross(t);
    if (u.lengthSq() < 0.01) u.set(1, 0, 0);
    u.normalize();
    const v = new Vector3().crossVectors(t, u);
    for (let s = 0; s < sides; s++) {
      const r = (s / sides) * Math.PI * 2;
      const q = p.clone().addScaledVector(u, Math.cos(r) * radius).addScaledVector(v, Math.sin(r) * radius);
      out.push(q.x, q.y, q.z);
      uv.push(0, 0);
      const [j, k] = [(i + 1) % n, (s + 1) % sides];
      if (closed || i < n - 1) faces.push(i * sides + s, i * sides + k, j * sides + k, i * sides + s, j * sides + k, j * sides + s);
    }
  });
  return sheet(out, uv, faces);
}

/** Gives every point its own colour. */
export function tint(geometry, color) {
  const p = geometry.attributes.position;
  const out = new Float32Array(p.count * 4);
  for (let i = 0; i < p.count; i++) {
    const [c, a] = color(p.getX(i), p.getY(i), p.getZ(i), i);
    out.set([c.r, c.g, c.b, a], i * 4);
  }
  geometry.setAttribute("color", new BufferAttribute(out, 4));
  return geometry;
}
export const hue = (h, s = 1, l = 0.5) => new Color().setHSL(((h % 1) + 1) % 1, s, l, SRGBColorSpace);

/**
 * The small extra pieces of a model file. `sides` says for each side which
 * solid they lie on, where to look for it, from which direction, and what is up.
 */
export function details(list, sides, paints, root) {
  for (const { on, at, size, corner = 0, height, paint } of list) {
    const { solid, from, into, up } = sides[on];
    const start = from(...at);
    const p = hit(solid, start, into, 200);
    if (!p) continue; // beside the body
    const m = put(tile(...size, corner, height), matter(paints[paint] ?? paint));
    const e = 0.4;
    const slope = (x, y, z) => solid(p.x + x, p.y + y, p.z + z) - solid(p.x - x, p.y - y, p.z - z);
    m.position.copy(p);
    m.up.copy(up);
    m.lookAt(new Vector3(slope(e, 0, 0), slope(0, e, 0), slope(0, 0, e)).normalize().add(p));
    root.add(m);
  }
}
