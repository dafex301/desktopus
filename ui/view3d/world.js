// The one place where all 3D models stand: one WebGL context, the light, the floor and the camera.
// viewer.js decides what to show and when. Nothing here draws by itself.
import {
  BackSide, Box3, BoxGeometry, CanvasTexture, Color, DirectionalLight, Group, Mesh, MeshBasicMaterial, PCFShadowMap, PMREMGenerator, PerspectiveCamera,
  PlaneGeometry, Raycaster, Scene, ShadowMaterial, Vector2, Vector3, WebGLRenderer,
} from "../vendor/three.js";
import { cached } from "./cache.js";
import { build } from "./generic.js";
import { pause } from "./parts.js";
import { reach, WIDE } from "./frame.js";

const FOV = 24;
const SLOPE = Math.tan((FOV * Math.PI) / 360);
const DRAFTS = 5; // models that stay built
const EXACT = {
  mouse: { size: [Infinity, 2.24], home: [-0.72, 0.95], normals: { Top: [0, 1, 0], Side: [-1, 0.5, 0], Underside: [0, -1, 0] } },
  controller: { size: [3.1, Infinity], home: [0.38, 0.8], tilt: 0.3 - Math.PI / 2, normals: { Front: [0, 1, 0.3], Top: [0, 0.7, -0.7], Back: [0, -1, 0] } },
  keyboard: { size: [3.95, 2.2], home: [-0.5, 0.82], normals: {} },
};
/** Other names for the same part. */
const ALIAS = { mouse: { wheel_up: "wheel", wheel_down: "wheel" }, controller: { stick_left: "8", stick_right: "9", trigger_left: "6", trigger_right: "7" } };

/** Soft boxes in a grey room, for reflections and even light. */
function studio(renderer) {
  const room = new Scene();
  const box = (w, h, d, x, y, z, level, more) => {
    const m = new Mesh(new BoxGeometry(w, h, d), new MeshBasicMaterial({ color: new Color(...level), ...more }));
    m.position.set(x, y, z);
    room.add(m);
  };
  box(20, 12, 20, 0, 3, 0, [0.36, 0.365, 0.38], { side: BackSide });
  box(9, 0.1, 6, 0, 8.6, 0, [3, 3, 3]);
  box(0.1, 6, 7, -9, 4, 3, [2, 2, 2]);
  box(5, 6, 0.1, 8, 3, -7, [1.3, 1.3, 1.3]);
  box(5, 3, 0.1, 3, 4, 9.5, [1, 1, 1]);
  const maker = new PMREMGenerator(renderer);
  const target = maker.fromScene(room, 0.03);
  maker.dispose();
  for (const m of room.children) { m.geometry.dispose(); m.material.dispose(); }
  return target;
}

/** The soft dark spot under a model. */
function patch() {
  const c = document.createElement("canvas");
  c.width = c.height = 256;
  const g = c.getContext("2d");
  const s = g.createRadialGradient(128, 128, 0, 128, 128, 128);
  for (const [t, a] of [[0, 0.36], [0.45, 0.19], [1, 0]]) s.addColorStop(t, `rgb(0 0 0 / ${a})`);
  g.fillStyle = s;
  g.fillRect(0, 0, 256, 256);
  const m = new Mesh(new PlaneGeometry(1, 1).rotateX(-Math.PI / 2), new MeshBasicMaterial({ map: new CanvasTexture(c), transparent: true, depthWrite: false }));
  m.position.y = 0.002;
  return m;
}

const readable = (color) => (color.r * 0.2126 + color.g * 0.7152 + color.b * 0.0722 > 0.3 ? "#14161A" : "#FFFFFF");

/** Dark products stay dark in this bright room. The colours of model files were chosen as they look, not as they are. */
function deepen(color) {
  const l = color.r * 0.2126 + color.g * 0.7152 + color.b * 0.0722;
  color.multiplyScalar(0.42 + 0.58 * Math.min(1, l / 0.45));
}

/** Puts a freshly built model on the floor and works out what the camera needs to know. */
function settle(made, look) {
  const exact = look.exact && EXACT[look.kind];
  const turn = new Group(); // rolls the model over to show its underside
  const stand = new Group();
  turn.add(stand);
  stand.add(made.root);
  const parts = new Map(made.parts instanceof Map ? [...made.parts].map(([id, p]) => [String(id), { nodes: [p.node], normal: exact.normals[p.side] ?? [0, 1, 0] }]) : Object.entries(made.parts));
  if (exact) {
    if (exact.tilt) made.root.rotation.x = exact.tilt;
    const s = new Box3().setFromObject(made.root).getSize(new Vector3());
    stand.scale.setScalar(Math.min(exact.size[0] / s.x, exact.size[1] / s.z));
    const box = new Box3().setFromObject(stand);
    stand.position.set(-(box.min.x + box.max.x) / 2, -box.min.y, -(box.min.z + box.max.z) / 2);
  }
  turn.updateMatrixWorld(true);
  const box = new Box3().setFromObject(turn);
  const size = box.getSize(new Vector3());
  const middle = box.getCenter(new Vector3());
  const home = made.home ?? exact.home;
  let { fit, center } = made;
  if (!fit) {
    // What the camera sees of each piece from the usual side.
    center = [middle.x, middle.y * 0.7, middle.z];
    const [a, p] = home;
    const right = new Vector3(Math.cos(a), 0, -Math.sin(a));
    const up = new Vector3(-Math.cos(p) * Math.sin(a), Math.sin(p), -Math.cos(p) * Math.cos(a));
    const from = new Vector3(...center);
    const v = new Vector3();
    let [x, y] = [0, 0];
    stand.traverse((o) => {
      if (!o.isMesh || o.userData.sticker) return;
      o.geometry.boundingBox ?? o.geometry.computeBoundingBox();
      const b = o.geometry.boundingBox;
      if (b.isEmpty()) return;
      for (let i = 0; i < 8; i++) {
        v.set(i & 1 ? b.max.x : b.min.x, i & 2 ? b.max.y : b.min.y, i & 4 ? b.max.z : b.min.z).applyMatrix4(o.matrixWorld).sub(from);
        x = Math.max(x, Math.abs(v.dot(right)));
        y = Math.max(y, Math.abs(v.dot(up)));
      }
    });
    fit = [Math.max(x * 0.95, size.x / 2, size.z / 2), Math.max(y * (exact ? 0.92 : 1.02), size.z / 2.4)];
  }
  const solids = [];
  stand.traverse((o) => {
    if (!o.isMesh) return;
    if (o.userData.sticker) return void (o.raycast = () => {});
    o.castShadow = o.receiveShadow = !o.userData.flat;
    if (o.material.transparent) o.castShadow = false;
    o.userData.base = o.material;
    solids.push(o);
  });
  if (exact) for (const m of new Set(solids.map((o) => o.material))) if (m.color && !m.map) deepen(m.color);
  for (const [id, p] of parts) for (const n of p.nodes) n.traverse((o) => { o.userData.part ??= id; });
  return { ...made, look, turn, stand, parts, alias: ALIAS[look.kind] ?? {}, solids, box, size, middle, home, fit, center, tints: new Map(), marked: new Map(), moves: made.pose, pose: { ...made.rest }, aim: { ...made.rest }, up: new Map(), stale: true, over: 0 };
}

async function make(look) {
  await pause();
  const about = { keys: look.keys, labels: look.labels, sticks: look.sticks, buttons: look.buttons, words: look.words };
  // The print on keys and the words on a screen are painted once, so their font has to be there.
  if (look.kind === "keyboard" || look.words) await document.fonts?.load("600 40px Onest").catch(() => {});
  if (!look.exact) return settle(await build(look.kind, about), look);
  // Quick to make, so not worth keeping.
  if (!EXACT[look.kind]) return settle((await import("./desk.js")).build({ model: look.model, finish: look.choice, words: look.words }), look);
  const file = { controller: "pad" }[look.kind] ?? look.kind;
  const module = await import(`./${file}.js`);
  const sources = [`./${file}.js`, "./shape.js"].map((f) => new URL(f, import.meta.url).href);
  const { finishes, ...shape } = look.model;
  return settle(await cached(sources, JSON.stringify({ shape, ...about }), () => module.build({ model: look.model, finish: look.choice, ...about })), look);
}

export function create() {
  const renderer = new WebGLRenderer({ antialias: true, alpha: true, powerPreference: "low-power" });
  renderer.setClearColor(0, 0);
  renderer.shadowMap.enabled = true;
  renderer.shadowMap.type = PCFShadowMap;
  renderer.shadowMap.autoUpdate = false;
  const canvas = renderer.domElement;
  canvas.setAttribute("aria-hidden", "true");
  const scene = new Scene();
  const env = studio(renderer);
  scene.environment = env.texture;
  const sun = new DirectionalLight(new Color(1, 0.98, 0.95), 0.62 * Math.PI);
  sun.position.set(-3.2, 6.5, 2.6);
  sun.castShadow = true;
  sun.shadow.mapSize.set(2048, 2048);
  sun.shadow.radius = 7;
  sun.shadow.bias = -0.0006;
  sun.shadow.normalBias = 0.025;
  Object.assign(sun.shadow.camera, { left: -3, bottom: -3, right: 3, top: 3, near: 1, far: 14 });
  const floor = new Mesh(new PlaneGeometry(30, 30).rotateX(-Math.PI / 2), new ShadowMaterial({ opacity: 0.2, color: 0 }));
  floor.receiveShadow = true;
  const spot = patch();
  scene.add(sun, floor, spot);
  const camera = new PerspectiveCamera(FOV, 1, 0.1, 60);
  const models = new Map(); // look.key -> promise of a model, the last used at the end
  let shown = null;
  let frames = 0;
  let gone = false;

  function free(model) {
    if (shown === model) { scene.remove(model.turn); shown = null; }
    const seen = new Set();
    const drop = (m) => { for (const v of Object.values(m)) if (v?.isTexture) v.dispose(); m.dispose(); };
    model.stand.traverse((o) => { if (o.isMesh) { o.geometry.dispose(); seen.add(o.material); if (o.userData.base) seen.add(o.userData.base); } });
    for (const set of model.tints.values()) for (const m of Object.values(set)) seen.add(m);
    for (const m of seen) drop(m);
  }

  function show(model) {
    if (shown === model) return;
    if (shown) scene.remove(shown.turn);
    scene.add(model.turn);
    shown = model;
    renderer.shadowMap.needsUpdate = true;
  }

  // Marks: a lit, picked or changed part wears another version of its material.
  function tinted(model, base, kind, accent) {
    let set = model.tints.get(base);
    if (!set) model.tints.set(base, (set = {}));
    if (!set[kind]) {
      const [mixed, shine] = { held: [0.8, 0.35], picked: [1, 0], changed: [0.55, 0] }[kind];
      const m = (set[kind] = base.clone());
      // Letters printed on a part stay readable: it gets the colour from the glow.
      if (m.map) m.emissive?.copy(accent).multiplyScalar(0.25 + shine);
      else {
        m.color.lerp(accent, mixed);
        if (m.emissive && shine) { m.emissive.copy(accent).multiplyScalar(shine); m.emissiveIntensity = 1; }
        if (kind === "picked") Object.assign(m, { metalness: 0, roughness: 0.4 });
      }
    }
    return set[kind];
  }
  function forget(model) {
    for (const o of model.solids) o.material = o.userData.base;
    for (const set of model.tints.values()) for (const m of Object.values(set)) m.dispose();
    model.tints.clear();
    model.marked.clear();
  }

  const world = {
    canvas,
    get frames() { return frames; },
    /** The model for a look, built and ready to draw. `used()` gives the models that must stay. */
    get(look, used) {
      const found = models.get(look.key);
      models.delete(look.key);
      const model = found ?? make(look).then(async (m) => {
        if (gone) throw new Error("closed");
        await pause();
        m.paint?.(look.body);
        world.dress(m, {});
        // Compiled aside, so that nothing stands still.
        scene.add(m.turn);
        const ready = renderer.compileAsync(m.turn, camera, scene);
        if (shown !== m) scene.remove(m.turn);
        await ready;
        return m;
      });
      models.set(look.key, model);
      model.catch(() => models.delete(look.key));
      if (models.size > DRAFTS) (async () => {
        for (const [key, waiting] of [...models].slice(0, -1)) {
          if (models.size <= DRAFTS) return;
          const m = await waiting.catch(() => null);
          if (gone || !m || used().includes(m) || models.get(key) !== waiting) continue;
          models.delete(key);
          free(m);
        }
      })();
      return model;
    },

    /** Puts a scene on a model: names, light, marks, and what is pressed. */
    dress(model, s) {
      const id = (p) => (model.parts.has(p) ? p : model.alias[p] ?? p);
      if (model.show) model.show(s);
      else if (model.look.kind === "keyboard") model.setLight({ color: s.light, strength: (s.level ?? 70) / 100 });
      else model.setLight(model.look.kind === "mouse" ? s.light || undefined : s.light || "Off");
      model.setNames?.(s.names ?? model.usual);
      if (model.accent !== s.accent) { forget(model); model.accent = s.accent; }
      const accent = new Color(s.accent ?? "#3E6FD0");
      const held = new Set([...(s.held ?? [])].map(id));
      const changed = new Set([...(s.changed ?? [])].map(id));
      const picked = id(s.picked ?? "");
      for (const [name, part] of model.parts) {
        const kind = held.has(name) ? "held" : name === picked ? "picked" : changed.has(name) ? "changed" : null;
        if ((model.marked.get(name) ?? null) !== kind) {
          model.marked.set(name, kind);
          for (const n of part.nodes) n.traverse((o) => {
            const base = o.userData.base;
            if (base) o.material = kind && base.color ? tinted(model, base, kind, accent) : base;
          });
          model.ink?.(name, kind === "picked" || kind === "held" ? readable(accent) : null);
        }
        if (model.raise) {
          const to = held.has(name) ? -0.4 : name === picked ? 1 : 0;
          const lift = model.up.get(name);
          if (lift) lift.to = to;
          else if (to) model.up.set(name, { now: 0, to });
        }
      }
      if (model.rest) model.aim = { ...model.rest, ...moves(held, s.values) };
      model.stale = true;
    },

    /** Moves keys, sticks and triggers on by `dt` milliseconds. True while something still moves. */
    move(model, dt) {
      let busy = false;
      const go = (now, to, speed) => {
        const next = dt === Infinity || Math.abs(to - now) < 0.004 ? to : now + (to - now) * (1 - Math.exp(-dt / speed));
        if (next !== to) busy = true;
        if (next !== now) model.stale = true;
        return next;
      };
      for (const [name, lift] of model.up) {
        const next = go(lift.now, lift.to, 45);
        if (next !== lift.now) model.raise(name, next);
        lift.now = next;
        if (!next && !lift.to) model.up.delete(name);
      }
      for (const k of Object.keys(model.pose)) model.pose[k] = go(model.pose[k], model.aim[k] ?? 0, 28);
      model.moves?.(model.pose);
      return busy;
    },

    /** Draws one picture of `w` by `h` pixels, with the model framed in `rect`. */
    draw(model, { w, h, rect, azimuth, polar, over = 0, zoom = 1, pan = [0, 0], shift = 0, exactly = false }) {
      show(model);
      const { turn, box, middle, size, fit } = model;
      if (model.over !== over || model.shift !== shift) {
        Object.assign(model, { over, shift, stale: true });
        // It rolls around its long side and keeps touching the floor.
        const a = over * Math.PI;
        const half = size.y / 2;
        turn.rotation.z = a;
        const lift = Math.abs(Math.cos(a)) * half + Math.abs(Math.sin(a)) * size.x * 0.5;
        turn.position.set(middle.x - Math.cos(a) * middle.x + Math.sin(a) * middle.y + shift, lift + box.min.y - (Math.sin(a) * middle.x + Math.cos(a) * middle.y), 0);
      }
      spot.scale.set(size.x * 1.45, 1, size.z * 1.45);
      spot.position.set(middle.x + shift, 0.002, middle.z);
      if (model.stale) renderer.shadowMap.needsUpdate = true;
      model.stale = false;

      // The camera keeps its distance and only zooms, so a model looks the same in every size.
      const usual = WIDE.has(model.look.kind) ? 2.3 : 1.12;
      const away = reach(fit, usual) / SLOPE;
      const [cx, cy, cz] = model.center;
      const y = cy + (model.middle.y - cy) * over;
      camera.position.set(cx + away * Math.sin(polar) * Math.sin(azimuth), y + away * Math.cos(polar), cz + away * Math.sin(polar) * Math.cos(azimuth));
      camera.lookAt(cx, y, cz);
      camera.aspect = rect.w / rect.h;
      camera.zoom = (zoom * reach(fit, usual)) / reach(fit, camera.aspect);
      camera.near = Math.max(0.1, away - 5);
      camera.far = away + 14;
      camera.setViewOffset(rect.w, rect.h, -rect.x - pan[0], -rect.y - pan[1], w, h);
      camera.updateMatrixWorld();
      const [pw, ph] = [Math.round(w), Math.round(h)];
      if (exactly ? canvas.width !== pw || canvas.height !== ph : canvas.width < pw || canvas.height < ph) renderer.setSize(exactly ? pw : Math.max(pw, canvas.width), exactly ? ph : Math.max(ph, canvas.height), false);
      renderer.setViewport(0, 0, pw, ph);
      renderer.render(scene, camera);
      frames++;
    },
    /** Copies the last picture to the top left corner of a canvas. */
    copy(to, w, h) { to.drawImage(canvas, 0, canvas.height - h, w, h, 0, 0, w, h); },

    /** Where parts are after the last draw, from 0 to 1, and whether they look this way. */
    points(model, names) {
      const n = new Vector3();
      return names.map((name) => {
        const a = world.anchor(model, name);
        if (!a) return null;
        const p = model.turn.localToWorld(a.at.clone());
        n.copy(a.normal).applyQuaternion(model.turn.quaternion);
        const front = camera.position.clone().sub(p).normalize().dot(n) > -0.05;
        p.project(camera);
        return { x: (p.x + 1) / 2, y: (1 - p.y) / 2, front };
      });
    },
    /** A place on the surface of a part and the way it looks, for the model standing at rest. */
    anchor(model, name) {
      const part = model.parts.get(name) ?? model.parts.get(model.alias[name]);
      if (!part) return null;
      if (part.anchor) return part.anchor;
      const normal = new Vector3(...part.normal).normalize();
      if (part.at) return (part.anchor = { at: new Vector3(...part.at), normal });
      const [solids, box, one] = [[], new Box3(), new Box3()];
      for (const node of part.nodes) node.traverse((o) => { if (o.userData.base) solids.push(o); });
      model.turn.updateMatrixWorld(true);
      const back = model.turn.matrixWorld.clone().invert();
      for (const o of solids) { o.geometry.boundingBox ?? o.geometry.computeBoundingBox(); box.union(one.copy(o.geometry.boundingBox).applyMatrix4(o.matrixWorld).applyMatrix4(back)); }
      const at = box.getCenter(new Vector3());
      const from = model.turn.localToWorld(at.clone().addScaledVector(normal, 4));
      const ray = new Raycaster(from, normal.clone().applyQuaternion(model.turn.quaternion).negate());
      const hit = ray.intersectObjects(solids, false)[0];
      return (part.anchor = { at: hit ? model.turn.worldToLocal(hit.point) : at, normal });
    },
    /** What is under a point, from 0 to 1: a part, "" for the rest of the model, or null beside it. */
    pick(model, x, y, part = true) {
      const ray = new Raycaster();
      ray.setFromCamera(new Vector2(x * 2 - 1, 1 - y * 2), camera);
      const inside = ray.ray.clone().applyMatrix4(model.turn.matrixWorld.clone().invert());
      if (!inside.intersectsBox(model.box)) return null;
      if (!part) return "";
      const hit = ray.intersectObjects(model.solids, false).find((h) => h.object.visible);
      return hit ? hit.object.userData.part ?? "" : null;
    },
    lost: () => renderer.getContext().isContextLost(),
    dispose() {
      gone = true;
      for (const m of models.values()) m.then(free, () => {});
      models.clear();
      env.dispose();
      sun.shadow.dispose?.();
      floor.geometry.dispose(); floor.material.dispose();
      spot.geometry.dispose(); spot.material.map.dispose(); spot.material.dispose();
      renderer.dispose();
      renderer.forceContextLoss();
    },
  };
  return world;
}

/**
 * How far everything is moved. `values` holds stick_left and stick_right as [x, y] from -1 to 1, right and
 * down being more, and trigger_left and trigger_right from 0 to 1.
 */
function moves(held, values) {
  const { stick_left: l = [0, 0], stick_right: r = [0, 0], trigger_left, trigger_right } = values ?? {};
  const v = { lx: l[0], ly: l[1], rx: r[0], ry: r[1] };
  for (const id of held) v[`p${id}`] = 1;
  if (trigger_left !== undefined) v.p6 = trigger_left;
  if (trigger_right !== undefined) v.p7 = trigger_right;
  return v;
}
