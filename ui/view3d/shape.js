// Turns formulas into smooth meshes. A solid is a function (x, y, z) that gives
// the distance to its surface in millimetres, negative inside. That makes soft
// joints, even gaps and parts that follow the body easy.
import { BufferAttribute, BufferGeometry, ExtrudeGeometry, Shape, Vector3 } from "../vendor/three.js";
import { record, replay } from "./cache.js";

let since = 0;
/** For long loops: lets the page breathe as soon as this work has held it up for a moment. */
export function breath() {
  if (performance.now() - since < 14) return null;
  return new Promise((r) => setTimeout(() => { since = performance.now(); r(); }));
}

export const clamp = (v, a = 0, b = 1) => Math.min(b, Math.max(a, v));
export const mix = (a, b, t) => a + (b - a) * t;
export const ease = (a, b, v) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };
/** Union and intersection with a joint rounded over k millimetres. */
export const smin = (a, b, k) => { const h = Math.max(k - Math.abs(a - b), 0) / k; return Math.min(a, b) - h * h * k * 0.25; };
export const smax = (a, b, k) => -smin(-a, -b, k);
/** Distance to a flat rounded box around the origin. */
export function box2(x, y, w, h, r = 0) {
  const [a, b] = [Math.abs(x) - w + r, Math.abs(y) - h + r];
  return Math.hypot(Math.max(a, 0), Math.max(b, 0)) + Math.min(Math.max(a, b), 0) - r;
}

/** A soft curve through points [[x, y], ...], for profiles: x must go up. */
export function curve(points) {
  const n = points.length;
  const slope = points.map((_, i) => {
    const [a, b] = [points[Math.max(0, i - 1)], points[Math.min(n - 1, i + 1)]];
    return (b[1] - a[1]) / (b[0] - a[0]);
  });
  return (x) => {
    if (x <= points[0][0]) return points[0][1];
    if (x >= points[n - 1][0]) return points[n - 1][1];
    let i = 0;
    while (x > points[i + 1][0]) i++;
    const [[x0, y0], [x1, y1]] = [points[i], points[i + 1]];
    const w = x1 - x0;
    const t = (x - x0) / w;
    const [t2, t3] = [t * t, t * t * t];
    return (2 * t3 - 3 * t2 + 1) * y0 + (t3 - 2 * t2 + t) * w * slope[i] + (3 * t2 - 2 * t3) * y1 + (t3 - t2) * w * slope[i + 1];
  };
}

/** A closed soft line through the points, as many short pieces. */
export function loop(points, pieces = 10) {
  const out = [];
  const at = (i) => points[(i + points.length) % points.length];
  points.forEach((_, i) => {
    const [a, b, c, d] = [at(i - 1), at(i), at(i + 1), at(i + 2)];
    for (let k = 0; k < pieces; k++) {
      const t = k / pieces;
      out.push([0, 1].map((j) => 0.5 * (2 * b[j] + (c[j] - a[j]) * t + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * t * t + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * t ** 3)));
    }
  });
  return out;
}

/** How far a point is inside a closed line; negative outside. */
export function inside(line) {
  return (x, y) => {
    let best = Infinity;
    let odd = false;
    for (let i = 0, j = line.length - 1; i < line.length; j = i++) {
      const [ax, ay] = line[j];
      const [bx, by] = line[i];
      const [dx, dy] = [bx - ax, by - ay];
      const t = clamp(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy));
      best = Math.min(best, (x - ax - dx * t) ** 2 + (y - ay - dy * t) ** 2);
      if (ay > y !== by > y && x < (dx * (y - ay)) / dy + ax) odd = !odd;
    }
    return Math.sqrt(best) * (odd ? 1 : -1);
  };
}

/**
 * A pillow: a flat outline puffed up to `top` and down to `bottom`, widest at
 * `middle`. `roundTop` and `roundBottom` say how far from the edge the rounding
 * starts, `fullTop` and `fullBottom` how square it is (2 is an ellipse).
 * All but the last two are functions of (x, y).
 */
export async function pillow({ line, top, bottom, middle, roundTop, roundBottom, fullTop, fullBottom, soft = 2 }) {
  const step = 1;
  const pad = 14;
  const xs = line.map((p) => p[0]);
  const ys = line.map((p) => p[1]);
  const [x0, y0] = [Math.min(...xs) - pad, Math.min(...ys) - pad];
  const nx = Math.ceil((Math.max(...xs) + pad - x0) / step) + 1;
  const ny = Math.ceil((Math.max(...ys) + pad - y0) / step) + 1;
  const F = 6;
  const mark = `pillow ${nx} ${ny}`;
  let grid = replay(mark)?.grid;
  if (!grid) {
    const far = inside(line);
    let edge = new Float32Array(nx * ny);
    for (let j = 0; j < ny; j++) {
      for (let i = 0; i < nx; i++) edge[j * nx + i] = far(x0 + i * step, y0 + j * step);
      await breath();
    }
    // Blur the distance a little, or the middle of each grip shows a crease.
    for (let pass = 0; pass < soft * 2; pass++) {
      const next = edge.slice();
      for (let j = 1; j < ny - 1; j++) for (let i = 1; i < nx - 1; i++) {
        const o = j * nx + i;
        next[o] = edge[o] * 0.4 + (edge[o - 1] + edge[o + 1] + edge[o - nx] + edge[o + nx]) * 0.15;
      }
      edge = next;
    }
    grid = new Float32Array(nx * ny * F);
    for (let j = 0; j < ny; j++) {
      for (let i = 0; i < nx; i++) {
        const [x, y] = [x0 + i * step, y0 + j * step];
        grid.set([edge[j * nx + i], top(x, y), bottom(x, y), middle(x, y), roundTop(x, y), roundBottom(x, y)], (j * nx + i) * F);
      }
      await breath();
    }
    record({ mark, grid });
  }
  // This runs millions of times: no new arrays, and the last column is remembered.
  const v = new Float64Array(F);
  let [atX, atY] = [NaN, NaN];
  const sample = (x, y) => {
    if (x === atX && y === atY) return;
    atX = x;
    atY = y;
    const u = Math.min(nx - 2.001, Math.max(1, (x - x0) / step));
    const w = Math.min(ny - 2.001, Math.max(1, (y - y0) / step));
    const i = Math.floor(u + 0.5);
    const j = Math.floor(w + 0.5);
    const p = u - i;
    const q = w - j;
    let e = 0, t = 0, b = 0, m = 0, rt = 0, rb = 0;
    for (let r = -1; r < 2; r++) {
      const br = 0.5 + r * q;
      const kr = r ? 0.5 * br * br : 0.75 - q * q;
      for (let c = -1; c < 2; c++) {
        const bc = 0.5 + c * p;
        const k = kr * (c ? 0.5 * bc * bc : 0.75 - p * p);
        const o = ((j + r) * nx + i + c) * F;
        e += k * grid[o]; t += k * grid[o + 1]; b += k * grid[o + 2];
        m += k * grid[o + 3]; rt += k * grid[o + 4]; rb += k * grid[o + 5];
      }
    }
    v[0] = e; v[1] = t; v[2] = b; v[3] = m; v[4] = rt; v[5] = rb;
  };
  const solid = (x, y, z) => {
    sample(x, y);
    const m = v[3];
    const up = z >= m;
    const H = Math.max(0.5, up ? v[1] - m : m - v[2]);
    const R = up ? v[4] : v[5];
    const p = up ? fullTop : fullBottom;
    const a = Math.abs(z - m) / H;
    const c = Math.max(0, 1 - v[0] / R);
    const a1 = a ** (p - 1);
    const c1 = c ** (p - 1);
    const sum = a1 * a + c1 * c;
    if (sum < 0.02) return -10;
    const s = sum ** (1 / p);
    const across = a1 / H;
    const along = c1 / R;
    return Math.max(-10, (s - 1) / (Math.sqrt(across * across + along * along) * s / sum));
  };
  solid.edge = (x, y) => { sample(x, y); return v[0]; };
  return solid;
}

/** Meshes a solid within `box` [x0, y0, z0, x1, y1, z1] ("surface nets"). */
export async function mesh(solid, box, cell) {
  const mark = `${box} ${cell}`;
  const kept = replay(mark);
  if (kept) return geometry(kept);
  const n = [0, 1, 2].map((a) => Math.ceil((box[a + 3] - box[a]) / cell) + 2);
  const [nx, ny, nz] = n;
  const at = (a, i) => box[a] + (i - 0.5) * cell;
  const grid = new Float32Array(nx * ny * nz);
  // Only blocks near the surface are worked out in full.
  const B = 4;
  const reach = B * cell * 1.3;
  for (let k = 0; k < nz; k += B) for (let j = 0; j < ny; j += B, await breath()) for (let i = 0; i < nx; i += B) {
    const mid = solid(at(0, i + (B - 1) / 2), at(1, j + (B - 1) / 2), at(2, k + (B - 1) / 2));
    const near = Math.abs(mid) < reach;
    for (let b = j; b < Math.min(j + B, ny); b++) for (let a = i; a < Math.min(i + B, nx); a++) for (let c = k; c < Math.min(k + B, nz); c++) {
      grid[(c * ny + b) * nx + a] = near ? solid(at(0, a), at(1, b), at(2, c)) : mid;
    }
  }
  const index = new Int32Array(nx * ny * nz).fill(-1);
  const points = [];
  const faces = [];
  const step = [1, nx, nx * ny];
  for (let k = 0; k < nz - 1; k++) for (let j = 0; j < ny - 1; j++, await breath()) for (let i = 0; i < nx - 1; i++) {
    const o = (k * ny + j) * nx + i;
    let mask = 0;
    for (let c = 0; c < 8; c++) if (grid[o + (c & 1) + (c >> 1 & 1) * nx + (c >> 2) * nx * ny] < 0) mask |= 1 << c;
    if (mask === 0 || mask === 255) continue;
    let [x, y, z, count] = [0, 0, 0, 0];
    for (let a = 0; a < 3; a++) for (let c = 0; c < 8; c++) {
      if (c >> a & 1) continue;
      const d = c | 1 << a;
      if ((mask >> c & 1) === (mask >> d & 1)) continue;
      const p = grid[o + (c & 1) + (c >> 1 & 1) * nx + (c >> 2) * nx * ny];
      const q = grid[o + (d & 1) + (d >> 1 & 1) * nx + (d >> 2) * nx * ny];
      const t = p / (p - q);
      x += (c & 1) + (a === 0 ? t : 0);
      y += (c >> 1 & 1) + (a === 1 ? t : 0);
      z += (c >> 2) + (a === 2 ? t : 0);
      count++;
    }
    index[o] = points.length / 3;
    points.push(at(0, i + x / count), at(1, j + y / count), at(2, k + z / count));
    const start = [i, j, k];
    for (let a = 0; a < 3; a++) {
      const [b, c] = [(a + 1) % 3, (a + 2) % 3];
      if (!start[b] || !start[c]) continue;
      const here = mask & 1;
      if (here === (mask >> (1 << a) & 1)) continue;
      const quad = [index[o], index[o - step[b]], index[o - step[b] - step[c]], index[o - step[c]]];
      if (here) faces.push(quad[0], quad[1], quad[2], quad[0], quad[2], quad[3]);
      else faces.push(quad[0], quad[2], quad[1], quad[0], quad[3], quad[2]);
    }
  }
  const made = await finish(solid, points, faces, cell);
  record({ mark, ...made });
  return geometry(made);
}

/** The direction away from the surface goes to `out`. Returns the distance. */
function slope(solid, x, y, z, h, out) {
  const a = solid(x + h, y - h, z - h);
  const b = solid(x - h, y - h, z + h);
  const c = solid(x - h, y + h, z - h);
  const d = solid(x + h, y + h, z + h);
  out[0] = a - b - c + d;
  out[1] = c + d - a - b;
  out[2] = b + d - a - c;
  const l = Math.hypot(out[0], out[1], out[2]) || 1;
  out[0] /= l; out[1] /= l; out[2] /= l;
  return (a + b + c + d) / 4;
}

/** Pulls the points onto the exact surface and takes the shading from the formula. */
async function finish(solid, points, faces, cell) {
  const position = new Float32Array(points);
  const normal = new Float32Array(points.length);
  const uv = new Float32Array((points.length / 3) * 2);
  const g = [0, 0, 0];
  for (let i = 0; i < position.length; i += 3) {
    if (i % 3000 === 0) await breath();
    let [x, y, z] = [position[i], position[i + 1], position[i + 2]];
    const d = clamp(slope(solid, x, y, z, cell * 0.25, g), -cell * 0.5, cell * 0.5);
    x -= g[0] * d; y -= g[1] * d; z -= g[2] * d;
    position.set([x, y, z], i);
    slope(solid, x, y, z, cell * 0.4, g);
    normal.set(g, i);
    // Good enough for a fine grain: look along the strongest direction.
    const [ax, ay, az] = g.map(Math.abs);
    uv.set(az >= ax && az >= ay ? [x, y] : ay >= ax ? [x, z] : [y, z], (i / 3) * 2);
  }
  return { position, normal, uv, index: position.length / 3 > 65535 ? new Uint32Array(faces) : new Uint16Array(faces) };
}

function geometry({ position, normal, uv, index }) {
  const out = new BufferGeometry();
  out.setAttribute("position", new BufferAttribute(position, 3));
  out.setAttribute("normal", new BufferAttribute(normal, 3));
  out.setAttribute("uv", new BufferAttribute(uv, 2));
  out.setIndex(new BufferAttribute(index, 1));
  return out;
}

/** The same mesh on the other side of x = 0. */
export function mirrored(geometry) {
  const out = geometry.clone();
  for (const name of ["position", "normal"]) {
    const a = out.attributes[name];
    for (let i = 0; i < a.count; i++) a.setX(i, -a.getX(i));
  }
  const f = out.index.array;
  for (let i = 0; i < f.length; i += 3) [f[i + 1], f[i + 2]] = [f[i + 2], f[i + 1]];
  return out;
}

/** Splits a mesh: `group(x, y, z)` names the piece for the middle of each face. */
export function split(geometry, group) {
  const p = geometry.attributes.position;
  const f = geometry.index.array;
  const lists = {};
  for (let i = 0; i < f.length; i += 3) {
    const mid = [0, 1, 2].map((a) => (p.getComponent(f[i], a) + p.getComponent(f[i + 1], a) + p.getComponent(f[i + 2], a)) / 3);
    (lists[group(...mid)] ??= []).push(f[i], f[i + 1], f[i + 2]);
  }
  return Object.fromEntries(Object.entries(lists).map(([name, list]) => {
    // Every piece gets its own points, so nothing is shared when it is freed.
    const map = new Map();
    const index = list.map((v) => { if (!map.has(v)) map.set(v, map.size); return map.get(v); });
    const out = new BufferGeometry();
    for (const [key, a] of Object.entries(geometry.attributes)) {
      const data = new Float32Array(map.size * a.itemSize);
      for (const [from, to] of map) for (let c = 0; c < a.itemSize; c++) data[to * a.itemSize + c] = a.getComponent(from, c);
      out.setAttribute(key, new BufferAttribute(data, a.itemSize));
    }
    out.setIndex(index);
    return [name, out];
  }));
}

/** Walks from a point along a direction until it meets the solid. */
export function hit(solid, from, along, limit = 90) {
  const p = from.clone();
  for (let gone = 0; gone < limit;) {
    const d = solid(p.x, p.y, p.z);
    if (d < 0.004) return p;
    const s = Math.max(0.01, Math.min(d * 0.7, 3));
    p.addScaledVector(along, s);
    gone += s;
  }
  return null;
}

/** A sticker that follows the solid: `u` and `v` are its right and up, `along` points into it. */
export function sticker(solid, middle, u, v, along, w, h, lift = 0.06, parts = 14) {
  const points = [];
  const uv = [];
  const faces = [];
  for (let j = 0; j <= parts; j++) for (let i = 0; i <= parts; i++) {
    const [a, b] = [i / parts, j / parts];
    const from = middle.clone().addScaledVector(u, (a - 0.5) * w).addScaledVector(v, (b - 0.5) * h);
    const p = hit(solid, from, along, 40) ?? from.addScaledVector(along, 20);
    p.addScaledVector(along, -lift);
    points.push(p.x, p.y, p.z);
    uv.push(a, b);
    if (i < parts && j < parts) {
      const o = j * (parts + 1) + i;
      faces.push(o, o + 1, o + parts + 2, o, o + parts + 2, o + parts + 1);
    }
  }
  return sheet(points, uv, faces);
}

export function sheet(points, uv, faces) {
  const out = new BufferGeometry();
  out.setAttribute("position", new BufferAttribute(new Float32Array(points), 3));
  out.setAttribute("uv", new BufferAttribute(new Float32Array(uv), 2));
  out.setIndex(faces);
  out.computeVertexNormals();
  return out;
}

/** A turned part around the z axis: rings [[radius, z], ...] from the outside in. Texture runs flat across. */
export function turned(rings, sides = 48) {
  const points = [];
  const uv = [];
  const faces = [];
  const wide = Math.max(...rings.map((r) => r[0]));
  rings.forEach(([r, z], j) => {
    for (let i = 0; i <= sides; i++) {
      const a = (i / sides) * Math.PI * 2;
      points.push(Math.cos(a) * r, Math.sin(a) * r, z);
      uv.push(0.5 + (Math.cos(a) * r) / wide / 2, 0.5 + (Math.sin(a) * r) / wide / 2);
      if (j && i < sides) {
        const o = j * (sides + 1) + i;
        faces.push(o - sides - 1, o - sides, o + 1, o - sides - 1, o + 1, o);
      }
    }
  });
  return sheet(points, uv, faces);
}

export const vec = (x, y, z) => new Vector3(x, y, z);

/** Even shading over small angles, sharp edges over large ones. Points closer than 1 / `fine` count as one. */
export function creased(geometry, limit = 0.72, fine = 200) {
  const out = geometry.index ? geometry.toNonIndexed() : geometry;
  const p = out.attributes.position.array;
  const count = p.length / 3;
  const face = new Float32Array(count); // a normal for each three points, as long as the face is large
  const length = new Float32Array(count / 3);
  const next = new Int32Array(count); // a chain of all corners at the same place
  const first = new Map();
  const place = new Int32Array(count);
  for (let i = 0, f = 0; i < count; i += 3, f++) {
    const o = i * 3;
    const [ax, ay, az] = [p[o + 3] - p[o], p[o + 4] - p[o + 1], p[o + 5] - p[o + 2]];
    const [bx, by, bz] = [p[o + 6] - p[o], p[o + 7] - p[o + 1], p[o + 8] - p[o + 2]];
    const [x, y, z] = [ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx];
    face[i] = x; face[i + 1] = y; face[i + 2] = z;
    length[f] = Math.hypot(x, y, z);
    for (let k = 0; k < 3; k++) {
      const q = (i + k) * 3;
      const key = (Math.round(p[q] * fine) * 131071 + Math.round(p[q + 1] * fine)) * 131071 + Math.round(p[q + 2] * fine);
      place[i + k] = first.get(key) ?? -1;
      if (place[i + k] < 0) { first.set(key, i + k); place[i + k] = i + k; next[i + k] = -1; } else { next[i + k] = next[place[i + k]]; next[place[i + k]] = i + k; }
    }
  }
  const normal = new Float32Array(count * 3);
  const cos = Math.cos(limit);
  for (let i = 0; i < count; i++) {
    const me = Math.floor(i / 3);
    let [x, y, z] = [0, 0, 0];
    for (let j = place[i]; j >= 0; j = next[j]) {
      const f = Math.floor(j / 3);
      const o = f * 3;
      if (face[o] * face[me * 3] + face[o + 1] * face[me * 3 + 1] + face[o + 2] * face[me * 3 + 2] <= cos * length[f] * length[me]) continue;
      x += face[o]; y += face[o + 1]; z += face[o + 2];
    }
    const l = Math.hypot(x, y, z) || 1;
    normal[i * 3] = x / l; normal[i * 3 + 1] = y / l; normal[i * 3 + 2] = z / l;
  }
  out.setAttribute("normal", new BufferAttribute(normal, 3));
  return out;
}

/** A flat rounded piece that lies on z = 0 and reaches 2 mm below it, so no gap shows on a curved body. */
export function tile(w, h, corner, height) {
  const r = Math.max(0.05, Math.min(corner, w / 2, h / 2));
  const [a, b] = [w / 2 - r, h / 2 - r];
  const line = new Shape();
  [[a, b], [-a, b], [-a, -b], [a, -b]].forEach(([x, y], i) => line.absarc(x, y, r, (i * Math.PI) / 2, ((i + 1) * Math.PI) / 2));
  const bevel = Math.min(0.4, r, height * 0.6);
  const g = new ExtrudeGeometry(line, { depth: height + 2 - bevel * 2, bevelThickness: bevel, bevelSize: bevel, bevelOffset: -bevel, bevelSegments: 3, curveSegments: 12 });
  return creased(g.translate(0, 0, bevel - 2));
}
