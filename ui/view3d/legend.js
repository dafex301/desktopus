// The print on keycaps, for exact and plain keyboards: one mesh and one picture for the whole board.
import { painted } from "./parts.js";
import { sheet } from "./shape.js";

const rows = (...list) => list.map((r) => r.split(" "));
const [NUMBERS, TOP, HOME, LOWER, BOTTOM] = rows("` 1 2 3 4 5 6 7 8 9 0 - = Back", "Tab Q W E R T Y U I O P [ ] \\", "Caps A S D F G H J K L ; ' Enter", "Shift Z X C V B N M , . / Shift ↑", "Ctrl Win Alt");
const WIDTHS = [[1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2], [1.5, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1.5], [1.75, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 2.25], [2.25, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1.75, 1], [1.25, 1.25, 1.25, 6.25, 1, 1, 1, 1, 1]];

/** The board of the design, for keyboards that do not say where their keys are. */
export const BOARD = WIDTHS.flatMap((row, y) => { let x = 0; return row.map((w, col) => ({ row: y, col, x: (x += w) - w, y, w, h: 1 })); });
export const idOf = (k) => `${k.row}.${k.col}`;

/** The usual names of the keys, by their place. Keys nobody can be sure of stay blank. */
export function usual(keys) {
  const out = new Map();
  const lines = [];
  for (const k of [...keys].sort((a, b) => a.y - b.y || a.x - b.x)) {
    if (lines.length && Math.abs(lines.at(-1)[0].y - k.y) < 0.3) lines.at(-1).push(k);
    else lines.push([k]);
  }
  const last = lines.length - 1;
  if (last < 3 || lines[last - 1].length < 10) return out;
  const name = (line, names) => line?.forEach((k, i) => names[i] && out.set(idOf(k), names[i]));
  name(lines[last - 4], lines[last - 5] ? NUMBERS : ["Esc", ...NUMBERS.slice(1)]);
  name(lines[last - 5], ["Esc", ...Array.from({ length: 12 }, (_, i) => `F${i + 1}`)]);
  name(lines[last - 3], TOP);
  name(lines[last - 2], HOME);
  name(lines[last - 1], LOWER);
  const bottom = lines[last];
  const bar = bottom.reduce((a, b) => (b.w > a.w ? b : a));
  name(bottom.slice(0, bottom.indexOf(bar)), BOTTOM);
  name(bottom.slice(bottom.indexOf(bar) + 1), ["Alt", "Fn"]);
  // The arrows stand around the key below the one that points up, or left of it on a very small board.
  const up = [...out].find(([, n]) => n === "↑")?.[0];
  const above = keys.find((k) => idOf(k) === up);
  const down = above ? bottom.findIndex((k) => Math.abs(k.x - above.x) < 0.3) : -1;
  const from = down - (down === bottom.length - 1 ? 2 : 1);
  if (down > 0) name(bottom.slice(from, from + 3), ["←", "↓", "→"]);
  else if (up) out.delete(up);
  return out;
}

/**
 * `spots`: { id, points, nx, nz, box: [x, y, w, h] in pixels, ink } for each key, points in the space of
 * the board; `at(x, z)` says where a point lies in a picture of `w` by `h` pixels. `draw(g, name, w, h)` prints one name.
 */
export function legends(spots, [w, h], at, draw, material) {
  const [points, uv, faces] = [[], [], []];
  const places = new Map();
  for (const s of spots) {
    const start = points.length / 3;
    places.set(s.id, { ...s, start, count: s.points.length, up: 0, name: "" });
    s.points.forEach(([x, y, z], o) => {
      points.push(x, y, z);
      const [u, v] = at(x, z);
      uv.push(u / w, 1 - v / h);
      const [i, j] = [o % (s.nx + 1), Math.floor(o / (s.nx + 1))];
      if (i < s.nx && j < s.nz) { const p = start + o; faces.push(p, p + s.nx + 1, p + 1, p + 1, p + s.nx + 1, p + s.nx + 2); }
    });
  }
  const picture = painted(w, h, () => {});
  picture.anisotropy = 16;
  const mesh = material(sheet(points, uv, faces), picture);
  const g = picture.image.getContext("2d");
  const paint = (s) => {
    const [x, y, wide, high] = s.box;
    g.clearRect(x - 1, y - 1, wide + 2, high + 2);
    g.save();
    g.translate(x, y);
    g.fillStyle = s.over ?? s.ink;
    if (s.name) draw(g, s.name, wide, high);
    g.restore();
    picture.needsUpdate = true;
  };
  return {
    mesh,
    /** Prints these names, and nothing on the keys that are not in the map. */
    names(next) { for (const s of places.values()) { const n = next.get(s.id) ?? ""; if (n !== s.name) { s.name = n; paint(s); } } },
    /** Another colour for one print, or null for its own. */
    ink(id, color) { const s = places.get(id); if (s && (s.over ?? null) !== color) { s.over = color; paint(s); } },
    raise(id, up) {
      const s = places.get(id);
      const p = mesh.geometry.attributes.position;
      for (let i = s.start; i < s.start + s.count; i++) p.setY(i, p.getY(i) + up - s.up);
      s.up = up;
      p.needsUpdate = true;
    },
  };
}
