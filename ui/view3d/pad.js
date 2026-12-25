// Controllers, built from a model of model.js. Millimetres, x right, y up, z to you.
import { Group } from "../vendor/three.js";
import { box2, clamp, curve, ease, hit, loop, mesh, mirrored, mix, pillow, sheet, smax, smin, split, sticker, turned, vec } from "./shape.js";
import { details, gloss, glow, grain, halo, hue, icon, letters, matter, metal, pause, plastic, print, put, thread, tint } from "./parts.js";

/** The numbers these buttons have in every list of buttons. */
const SMALL = { select: 10, start: 11, extra: 12, home: 13 };

const FACE = {
  nintendo: { at: ["right", "down", "up", "left"], text: ["A", "B", "X", "Y"], ink: ["#f4f4f4", "#f4f4f4", "#f4f4f4", "#f4f4f4"] },
  xbox: { at: ["down", "right", "left", "up"], text: ["A", "B", "X", "Y"], ink: ["#7ad15b", "#ff5a4f", "#4fa8ff", "#ffd13b"] },
  playstation: { at: ["down", "right", "left", "up"], text: ["cross", "ring", "box", "peak"], ink: ["#8db8ff", "#ff7d78", "#f19bd3", "#66dcb4"] },
};
const STEP = { up: [0, 1], down: [0, -1], left: [-1, 0], right: [1, 0] };
const ICONS = {
  none: () => {},
  minus: (g) => { g.moveTo(26, 50); g.lineTo(74, 50); },
  plus: (g) => { g.moveTo(26, 50); g.lineTo(74, 50); g.moveTo(50, 26); g.lineTo(50, 74); },
  square: (g) => g.rect(32, 32, 36, 36),
  star: (g) => { for (let i = 0; i <= 10; i++) { const a = (i / 10) * Math.PI * 2 - Math.PI / 2; const r = i % 2 ? 13 : 29; g.lineTo(50 + Math.cos(a) * r, 52 + Math.sin(a) * r); } },
  // Eight small studs, a plain pattern in place of the maker's sign.
  grid: (g) => { for (const x of [34, 50, 66]) for (const y of [34, 50, 66]) { g.moveTo(x, y); g.lineTo(x, y); } },
  home: (g) => { g.moveTo(26, 52); g.lineTo(50, 28); g.lineTo(74, 52); g.moveTo(34, 50); g.lineTo(34, 72); g.lineTo(66, 72); g.lineTo(66, 50); },
  view: (g) => { g.rect(28, 32, 30, 26); g.moveTo(64, 44); g.lineTo(72, 44); g.lineTo(72, 70); g.lineTo(42, 70); g.lineTo(42, 64); },
  menu: (g) => { for (const y of [34, 50, 66]) { g.moveTo(28, y); g.lineTo(72, y); } },
  up: (g) => { g.moveTo(50, 28); g.lineTo(50, 60); g.moveTo(36, 40); g.lineTo(50, 27); g.lineTo(64, 40); g.moveTo(30, 72); g.lineTo(70, 72); },
  bar: (g) => { g.moveTo(26, 50); g.lineTo(74, 50); },
  tall: (g) => { g.moveTo(50, 28); g.lineTo(50, 72); },
  cross: (g) => { g.moveTo(28, 28); g.lineTo(72, 72); g.moveTo(72, 28); g.lineTo(28, 72); },
  ring: (g) => g.arc(50, 50, 25, 0, 7),
  box: (g) => g.rect(27, 27, 46, 46),
  peak: (g) => { g.moveTo(50, 24); g.lineTo(77, 70); g.lineTo(23, 70); g.closePath(); },
};

export async function build({ model: S, labels = "nintendo", finish, buttons = 18, light }) {
  const paint = S.finishes[finish];
  const paddles = buttons > 18 && S.paddles; // parts the device has no buttons for stay away
  const extras = buttons > 20 && S.extra_bumpers;
  const { grips } = S;
  const [flat, deepest] = [-S.thickness, -S.size.depth];
  const { width, height: tall } = S.size;
  const round = [...Object.entries(SMALL).filter(([name]) => S[name]).map(([name, id]) => ({ id, ...S[name] })), ...S.others];
  const line = loop([...S.outline, ...S.outline.slice(1).reverse().map(([x, y]) => [-x, y])], 5);
  const bulge = (x, y) => ease(grips.from, grips.to, Math.abs(x)) * (1 - ease(-18, 46, y));
  const base = await pillow({
    line,
    top: (x, y) => -0.0009 * x * x - 0.0052 * Math.max(0, -8 - y) ** 2 * ease(20, 45, Math.abs(x)),
    bottom: (x, y) => mix(flat, deepest, bulge(x, y)) + 0.004 * Math.max(0, -30 - y) ** 2,
    middle: (x, y) => mix(-15, -25, bulge(x, y) * 0.8 + 0.2 * ease(40, 70, Math.abs(x))),
    roundTop: (x) => mix(9.5, 20, ease(24, 62, Math.abs(x))),
    roundBottom: (x, y) => mix(6, 19, Math.max(ease(30, 58, Math.abs(x)) * (1 - ease(10, 46, y)), 0.25 * ease(20, 50, Math.abs(x)))),
    fullTop: 2.5, fullBottom: 2.3,
  });
  await pause();

  // Regions of the parts along the top edge, seen from above as (|x|, z).
  const area = ({ at: [x, z], width: w, height: h }) => ({ x, z: -z, w: w / 2, h: h / 2 });
  const B = area(S.bumpers);
  const E = extras && area(extras);
  const T = area(S.triggers);
  if (E) {
    // The triggers make room for the extra bumpers.
    const [from, to] = [Math.max(T.x - T.w, E.x + E.w + 0.7), T.x + T.w];
    Object.assign(T, { x: (from + to) / 2, w: (to - from) / 2 });
  }
  const bumper = (x, z) => {
    const d = box2(x - B.x, z - B.z, B.w, B.h, 3);
    return E ? smax(d, -box2(x - E.x + 3, z - E.z + 2.1, E.w + 3.7, E.h + 3.3, 1.2), 0.8) : d;
  };
  const extra = (x, z) => box2(x - E.x, z - E.z, E.w, E.h, 1.9);
  const trigger = (x, z) => box2(x - T.x, z - T.z, T.w, T.h, E ? 3.6 : 4);
  const paddle = (x, y) => {
    // A round pad that narrows towards the middle.
    const { from: [ax, ay], to: [bx, by], radius } = paddles;
    const t = clamp(((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / ((bx - ax) ** 2 + (by - ay) ** 2));
    return Math.hypot(x - ax - (bx - ax) * t, y - ay - (by - ay) * t) - mix(...radius, t * t * (3 - 2 * t));
  };
  const cross = (x, y, grow = 0) => smin(box2(x, y, 4.6 + grow, S.dpad.arm + grow, 1.1), box2(x, y, S.dpad.arm + grow, 4.6 + grow, 1.1), 0.5);
  const top = 2.1; // height of the rims around the sticks
  const face = FACE[labels].at.map((way) => [S.face.at[0] + STEP[way][0] * S.face.step, S.face.at[1] + STEP[way][1] * S.face.step]);
  const holes = [...face.map(([x, y]) => [x, y, 5.5, 2.4]), ...round.map(({ at: [x, y], radius, ring }) => [x, y, radius + (ring ? 0.9 : 0.25), 1.1])];
  const [[lx, ly], [rx, ry]] = S.sticks;
  const plain = (x, y, z) => {
    let d = base(x, y, z);
    if (z < -14 || d > 9) return d;
    const l = Math.hypot(x - lx, y - ly);
    const r = Math.min(l, Math.hypot(x - rx, y - ry));
    const side = (r - 12.7 - (top - z) * 1.25) / 1.6;
    if (r > 46 || side > d + 6) return d;
    d = smin(d, smax(smax(z - top, side, 1.6), 4 - base.edge(x, y), 9), 6);
    return d;
  };
  const { at: crossAt, arm, dish } = S.dpad;
  const touch = S.touchpad;
  const wide1 = S.stick_lights ? 11.5 : 10.4;
  const body = (x, y, z) => {
    const skin = plain(x, y, z);
    if (skin > 3 || skin < -9) return skin;
    let d = skin;
    if (z > -13) {
      const r = Math.min(Math.hypot(x - lx, y - ly), Math.hypot(x - rx, y - ry));
      if (r < 16) return smax(d, -Math.min(Math.max(r - wide1, top - 1.1 - z), Math.max(r - 9.7, -11 - z)), 0.5);
      if (skin < -5) return d;
      for (let i = 0; i < holes.length; i++) {
        const h = holes[i];
        const far = Math.hypot(x - h[0], y - h[1]) - h[2];
        if (far < 2) d = smax(d, -Math.max(far, -skin - h[3]), 0.4);
      }
      const cx = x - crossAt[0];
      const cy = y - crossAt[1];
      if (Math.abs(cx) < 18 && Math.abs(cy) < 18) {
        if (dish) d = smax(d, -Math.max((Math.hypot(cx, cy) - dish) * 0.35, -skin - 0.75), 1.2);
        d = smax(d, -Math.max(cross(cx, cy, 0.4), -skin - 4), 0.9);
      }
      if (S.profile_button) d = smax(d, -Math.max(box2(x - S.profile_button[0], y - S.profile_button[1], 3.9, 2.3, 2.3), -skin - 0.9), 0.3);
      if (touch) d = smax(d, -Math.max(Math.abs(box2(x - touch.at[0], y - touch.at[1], touch.width / 2, touch.height / 2, 3)) - 0.25, -skin - 0.8), 0.3);
    }
    if (skin < -5) return d;
    const a = Math.abs(x);
    if (y > S.outline[0][1] - 20) {
      d = smax(d, -Math.max(bumper(a, z) - 0.5, -skin - 3), 1);
      d = smax(d, -Math.max(trigger(a, z) - 0.6, -skin - 3.6), 1);
      if (extras) d = smax(d, -Math.max(extra(a, z) - 0.5, -skin - 3), 1);
      if (a < 7) d = smax(d, -Math.max(box2(x, z + 17.3, 4.7, 1.55, 1.5), -skin - 4), 0.3);
    }
    if (paddles && z < -18) d = smax(d, -Math.max(paddle(a, y) - 0.45, -skin - 1.3), 1);
    return d;
  };

  const noise = grain();
  const shell = matter(paint.body, 0.56, { bumpMap: noise, bumpScale: 0.45 });
  const keys = matter(paint.key, 0.5, { bumpMap: noise, bumpScale: 0.35 });
  const deep = plastic("#060606", 0.8);
  const seam = matter(paint.seam, 0.9);
  const root = new Group();
  const parts = new Map();
  const part = (id, side, ...list) => {
    const node = new Group();
    node.add(...list);
    root.add(node);
    parts.set(id, { node, side });
    return node;
  };
  const wide = Math.max(...line.map((p) => p[0])) + 3;
  const high = Math.max(...line.map((p) => p[1])) + 3;
  const low = Math.min(...line.map((p) => p[1])) - 3;
  root.add(put(await mesh(body, [-wide, low, deepest - 3, wide, high, top + 3], 0.66), shell));
  await pause();

  const into = vec(0, 0, -1);
  const height = (x, y) => hit(plain, vec(x, y, 14), into).z;
  const edgeTop = S.outline[0][1];
  /** The room to mesh a shoulder part in. */
  const room = (p, y0, y1) => [p.x - p.w - 2.5, edgeTop + y0, p.z - p.h - 3, p.x + p.w + 2.5, edgeTop + y1, p.z + p.h + 3.5];
  const both = (id, geometry, material, side, tools) => {
    // Left first in every pair of button numbers, the right one is its mirror.
    const [l, r] = [part(id[0], side, put(mirrored(geometry), material)), part(id[1], side, put(geometry, material))];
    tools?.(l, -1, id[0]);
    tools?.(r, 1, id[1]);
    return [l, r];
  };
  const down = vec(0, -1, 0);
  const carve = (text) => letters(text, paint.mark, { size: 0.74, weight: 500, w: 160, h: 96 });
  const stamp = (solid, text, x, z, w) => (node, sign) => {
    const words = text[sign < 0 ? 0 : 1];
    node.add(print(sticker(solid, vec(sign * x, 75, z), vec(1, 0, 0), vec(0, 0, -1), down, w, w * 0.6), carve(words)));
  };

  // Shoulder parts follow the body, a little proud of it.
  const solidBumper = (x, y, z) => smax(smax(plain(x, y, z) - 2.2, bumper(Math.abs(x), z), 2.2), -2.5 - plain(x, y, z), 1);
  both([4, 5], await mesh(solidBumper, room(B, -20, 7.6), 0.6), keys, "Top", stamp(solidBumper, S.shoulder_text.bumpers, B.x + 6, B.z + 0.7, 9));
  await pause();
  const lip = curve([[-43, 0.6], [-38, -0.9], [-31, -1.4], [-24, 0], [-20, 1.5]]);
  const solidTrigger = (x, y, z) => {
    const a = Math.abs(x);
    const e = base.edge(a, y);
    return smax(smax(-e - lip(z - T.z - 32) - 0.8, trigger(a, z), 2.4), e - 4.2 + (z - T.z - 10) * 0.06, 1.4);
  };
  const pulls = both([6, 7], await mesh(solidTrigger, room(T, -22, 9.6), 0.6), keys, "Top", stamp(solidTrigger, S.shoulder_text.triggers, T.x + (E ? 0 : 2.5), T.z + 0.5, 9.5));
  for (const node of pulls) {
    // Triggers swing around an axle near the front.
    for (const m of node.children) m.position.set(0, -41, 21);
    node.position.set(0, 41, -21);
  }
  if (extras) {
    const solidExtra = (x, y, z) => smax(smax(plain(x, y, z) - 1.9, extra(Math.abs(x), z), 1.8), -2.5 - plain(x, y, z), 1);
    both([20, 21], await mesh(solidExtra, room(E, -16, 7.6), 0.5), keys, "Top", stamp(solidExtra, S.shoulder_text.extra_bumpers, E.x, E.z, 5.4));
  }
  if (paddles) {
    const solidPaddle = (x, y, z) => {
      const a = Math.abs(x);
      return smax(smax(plain(x, y, z) - 1.5 - 0.09 * clamp(a - 30, 0, 24), paddle(a, y), 1.8), -2 - plain(x, y, z), 0.8);
    };
    const { from: [ax, ay], to: [bx, by], radius: [r1, r2] } = paddles;
    const reach = [Math.min(ax - r1, bx - r2) - 3, Math.min(ay - r1, by - r2) - 4, deepest - 7, Math.max(ax + r1, bx + r2) + 4, Math.max(ay + r1, by + r2) + 4, -24];
    both([19, 18], await mesh(solidPaddle, reach, 0.65), keys, "Back");
  }
  await pause();

  // Sticks, with the light ring in the rim.
  const caps = S.sticks.map(([x, y], n) => {
    root.add(put(turned([[9.9, top - 0.6], [9.6, top - 1.6], [9.5, -8], [6, -9.5], [0.01, -9.5]], 40), deep, x, y));
    const tilt = part(8 + n, "Front",
      put(turned([[8.6, -7], [8.2, -3.2], [6.6, -0.6], [4.6, 0.6], [4.3, 1.2], [0.01, 1.2]], 40), gloss("#1c1c1c")),
      put(turned([[4.5, 0.5], [4.5, 6.6]], 36), matter(paint.neck, 0.4)),
      put(turned([[4.4, 6.1], [8.2, 6.3], [8.75, 7], [8.9, 7.8], [8.7, 8.8], [8.1, 9.6], [7.3, 9.9], [6.7, 9.75], [6.2, 9.4], [3.5, 9.15], [0.01, 9.05]], 72), matter(paint.stick, 0.6)));
    tilt.children[2].material.bumpMap = noise;
    tilt.children[2].material.bumpScale = 0.5;
    tilt.position.set(x, y, -5);
    for (const m of tilt.children) m.position.z = 5;
    return tilt;
  });

  // The cross is one piece that rocks. Each arm can be picked by itself.
  const solidCross = (x, y, z) => {
    const r = Math.hypot(x, y);
    const roof = 2.35 + 0.0075 * r * r - 0.9 * (1 - ease(1.6, 3.6, r));
    return smax(smax(cross(x, y), z - roof, 0.9), -5 - z, 0.3);
  };
  const pieces = split(await mesh(solidCross, [-15, -15, -6, 15, 15, 6], 0.42), (x, y) => (Math.max(Math.abs(x), Math.abs(y)) < 4.4 ? "hub" : Math.abs(x) > Math.abs(y) ? (x > 0 ? 17 : 16) : y > 0 ? 14 : 15));
  const rock = new Group();
  rock.position.set(...crossAt, height(...crossAt) - (dish ? 0.4 : 0));
  root.add(rock);
  const black = matter(paint.dpad, 0.36);
  rock.add(put(pieces.hub, black));
  const arrow = icon("#3b3b3b", (g) => { g.moveTo(50, 24); g.lineTo(76, 70); g.lineTo(24, 70); g.closePath(); }, 5);
  for (const [id, turn] of [[14, 0], [15, Math.PI], [16, Math.PI / 2], [17, -Math.PI / 2]]) {
    const node = new Group();
    const [ux, uy] = [Math.cos(turn), Math.sin(turn)];
    const at = arm * 0.68;
    node.add(put(pieces[id], black), print(sticker(solidCross, vec(-uy * at, ux * at, 9), vec(ux, uy, 0), vec(-uy, ux, 0), into, 5.6, 5.6), arrow));
    rock.add(node);
    parts.set(id, { node, side: "Front" });
  }
  await pause();

  // Face buttons: glossy domes with the letter under the gloss.
  const dome = [[5.15, -3], [5.15, 1.5], [4.95, 2.05], [4.4, 2.4], [3.2, 2.75], [1.6, 2.95], [0.01, 3]];
  FACE[labels].text.forEach((text, i) => {
    const [x, y] = face[i];
    const map = letters(ICONS[text] ? "" : text, FACE[labels].ink[i], { size: 0.68, weight: 600, w: 256, h: 256 });
    const g = map.image.getContext("2d");
    g.globalCompositeOperation = "destination-over";
    g.fillStyle = paint.face;
    g.fillRect(0, 0, 256, 256);
    if (ICONS[text]) {
      g.globalCompositeOperation = "source-over";
      g.setTransform(1.7, 0, 0, 1.7, 43, 43);
      g.strokeStyle = FACE[labels].ink[i];
      g.lineWidth = 7;
      g.beginPath();
      ICONS[text](g);
      g.stroke();
    }
    const node = part(i, "Front", put(turned(dome, 48), gloss("#ffffff", { map })));
    node.position.set(x, y, height(x, y) - 0.4);
  });

  // The small buttons in the middle.
  const button = (r) => turned([[r, -1.5], [r, 0.35], [r - 0.3, 0.68], [r - 0.8, 0.8], [0.01, 0.9]], 40);
  const small = (x, y, r, sign) => {
    const m = put(button(r), keys);
    const s = print(turned([[r * 0.92, 0], [0.01, 0]], 24), icon(paint.mark, ICONS[sign], sign === "grid" ? 11 : 6));
    s.position.z = 0.95;
    const g = new Group();
    g.add(m, s);
    g.position.set(x, y, height(x, y));
    return g;
  };
  for (const { id, at: [x, y], radius: r, icon: sign, ring } of round) {
    const g = small(x, y, r, sign);
    root.add(g);
    if (id) parts.set(id, { node: g, side: "Front" });
    if (ring) root.add(put(turned([[r + 0.85, 0.05], [r + 0.8, 0.3], [r + 0.15, 0.35], [r + 0.1, -1]], 40), matter(paint.ring, 0.4), x, y, height(x, y)));
  }
  const lamp = matter(paint.ring, 0.4);
  for (const [x, y] of S.leds) root.add(put(turned([[0.85, 0.06], [0.01, 0.08]], 16), lamp, x, y, height(x, y)));
  if (S.profile_button) {
    const pill = (x, y, z) => smax(box2(x, y, 3.65, 2.05, 2.05), Math.abs(z) - 1.1, 0.7);
    root.add(put(await mesh(pill, [-5, -3.5, -2, 5, 3.5, 2], 0.35), keys, ...S.profile_button, height(...S.profile_button) - 0.4));
  }

  // Along the top edge: the cable socket.
  const socket = (x, y, z) => Math.max(Math.abs(box2(x, z, 4.4, 1.35, 1.3)) - 0.22, Math.abs(y) - 1.5);
  root.add(put(await mesh(socket, [-6, -2, -3, 6, 2, 3], 0.28), metal("#b9bdc4", 0.3), 0, edgeTop - 1.9, -17.3));
  root.add(put(sheet([-4.4, 0, 1.4, 4.4, 0, 1.4, 4.4, 0, -1.4, -4.4, 0, -1.4], [0, 0, 1, 0, 1, 1, 0, 1], [0, 1, 2, 0, 2, 3]), deep, 0, edgeTop - 2.9, -17.3));
  const y = vec(0, 1, 0);
  details(S.details, {
    front: { solid: plain, from: (a, b) => vec(a, b, 40), into, up: y },
    back: { solid: base, from: (a, b) => vec(-a, b, -120), into: vec(0, 0, 1), up: y },
    top: { solid: base, from: (a, b) => vec(a, 120, -b), into: down, up: into },
  }, paint, root);

  // The seam between the front and the back shell.
  const run = [];
  for (let i = 0; i < line.length; i += 1) {
    const [x, y] = line[i];
    if (y > 36) continue;
    const l = Math.hypot(x, y - 10);
    const z = -22 + 0.12 * y;
    // Start outside and walk in, square to the outline.
    const [a, b] = [line[(i + 1) % line.length], line[(i + line.length - 1) % line.length]];
    const n = vec(b[1] - a[1], a[0] - b[0], 0).normalize();
    if (l < 1) continue;
    const from = vec(x, y, z).addScaledVector(n, 8);
    const p = hit(plain, from, n.clone().negate(), 30);
    if (p) run.push(p);
  }
  if (run.length > 4) root.add(put(thread(run, 0.17), seam));

  // Light rings: the colours of the chosen mode.
  const rings = [];
  if (S.stick_lights) for (const [x, y] of S.sticks) {
    const ring = put(turned([[11.35, top - 0.5], [11.2, top - 0.15], [10.6, top - 0.05], [9.95, top - 0.3], [9.8, top - 1.2]], 96), glow({ vertexColors: true, transparent: false, depthWrite: true }), x, y);
    ring.userData.sticker = true;
    const spread = 96;
    const points = [];
    const uv = [];
    const faces = [];
    for (let j = 0; j <= 7; j++) for (let i = 0; i <= spread; i++) {
      const a = (i / spread) * Math.PI * 2;
      const r = 11.4 + (j / 7) ** 1.3 * 9;
      const p = hit(plain, vec(x + Math.cos(a) * r, y + Math.sin(a) * r, 8), into) ?? vec(x, y, 0);
      points.push(p.x, p.y, p.z + 0.12);
      uv.push(j / 7, 0);
      if (j && i < spread) { const o = j * (spread + 1) + i; faces.push(o - spread - 1, o + 1, o - spread, o - spread - 1, o, o + 1); }
    }
    const shine = put(sheet(points, uv, faces), halo({ vertexColors: true }));
    shine.userData.sticker = true;
    root.add(ring, shine);
    rings.push({ ring, shine, x, y });
  }
  const resting = hue(0, 0, 0);
  resting.set(paint.ring.color ?? paint.ring).multiplyScalar(0.8);
  const setLight = (mode = "Off") => {
    const at = (a) => {
      if (/rainbow|custom/i.test(mode)) return [hue(a / Math.PI / 2, 1, 0.55), 1];
      if (/fire/i.test(mode)) return [hue(0.075 + 0.035 * Math.sin(a * 3 + 1), 1, 0.56), 1];
      if (/trac/i.test(mode)) return [hue(0.55, 1, 0.55), 0.35 + 0.65 * (0.5 + 0.5 * Math.cos(a - 0.9))];
      return [resting, 0];
    };
    const lit = !/off/i.test(mode);
    for (const { ring, shine, x, y } of rings) {
      tint(ring.geometry, (px, py) => { const [c, s] = at(Math.atan2(py, px)); return [lit ? c.clone().multiplyScalar(0.45 + s * 0.75) : c, 1]; });
      const v = shine.geometry.attributes.uv;
      tint(shine.geometry, (px, py, pz, i) => { const [c, s] = at(Math.atan2(py - y, px - x)); return [c, lit ? s * 0.62 * (1 - v.getX(i)) ** 2.2 : 0]; });
      shine.visible = lit;
    }
  };
  setLight(light);

  const rest = Object.fromEntries([...parts.keys()].map((id) => [`p${id}`, 0]));
  for (const k of ["lx", "ly", "rx", "ry"]) rest[k] = 0;
  const homeZ = new Map([...parts].map(([id, p]) => [id, p.node.position.z]));
  return {
    root, parts, rest, setLight,
    pose(v) {
      for (const id of [0, 1, 2, 3]) parts.get(id).node.position.z = homeZ.get(id) - 1.5 * v[`p${id}`];
      for (const { id } of round) if (id) parts.get(id).node.position.z = homeZ.get(id) - 0.6 * v[`p${id}`];
      caps.forEach((c, i) => {
        const [x, y] = i ? [v.rx, v.ry] : [v.lx, v.ly];
        c.rotation.set(y * 0.3, x * 0.3, 0);
        c.position.z = -5 - 1.1 * v[`p${8 + i}`];
      });
      rock.rotation.set((v.p15 - v.p14) * 0.09, (v.p17 - v.p16) * 0.09, 0);
      for (const id of [4, 5]) parts.get(id).node.position.y = -1.1 * v[`p${id}`];
      for (const id of [6, 7]) parts.get(id).node.rotation.x = -0.24 * v[`p${id}`];
      if (extras) for (const id of [20, 21]) parts.get(id).node.position.y = -1 * v[`p${id}`];
      if (paddles) for (const id of [18, 19]) parts.get(id).node.position.z = 1.1 * v[`p${id}`];
    },
  };
}
