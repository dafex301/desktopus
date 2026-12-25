// The preview page. It looks at the model file every second and draws it again
// after a change. See docs/adding-a-3d-model.md.
import { BODIES, load, misfits } from "/ui/view3d/model.js";
import { viewer } from "/ui/view3d/viewer.js";

const $ = (id) => document.getElementById(id);
const get = async (url) => {
  const r = await fetch(url, { cache: "no-store" });
  if (!r.ok) throw new Error(`${url} does not exist`);
  try { return await r.json(); } catch (e) { throw new Error(`${url} is not valid JSON: ${e.message}`); }
};
const wanted = new URLSearchParams(location.search);
const P = Math.PI;
// Where the camera is: around, down from straight above, and 1 for a model that is rolled over.
const ENDS = { Front: [0, 1.5], Back: [P, 1.5] };
const REST = { Left: [-P / 2, 1.5], Right: [P / 2, 1.5], Top: [0, 0.01], Underside: [P, 0.01, 1] };
// The front of a mouse is away from you, and a controller lies on its back.
const DESK = { ...ENDS, Left: REST.Left, Right: REST.Right, Top: REST.Top };
const SIDES = {
  webcam: DESK, mic: DESK, monitor: DESK, interface: DESK,
  mouse: { Front: ENDS.Back, Back: ENDS.Front, ...REST },
  keyboard: { ...ENDS, ...REST },
  controller: { Front: REST.Top, Back: [0, 0.01, 1], Left: REST.Left, Right: REST.Right, Top: ENDS.Back },
};

const { models, devices } = await get("/list");
const files = new Map(await Promise.all(devices.map(async (id) => [id, await get(`/core/devices/${id}.json`)])));
$("model").append(...models.map((m) => new Option(m)), ...Object.keys(BODIES).map((m) => new Option(`plain: ${m}`, m)));
if (wanted.has("model")) $("model").value = wanted.get("model");
if (!$("model").value) $("model").selectedIndex = 0;

let shown = ""; // what the picture was made from
let kind = null;
let side = "Angle";
let busy = false;

const look = (name) => {
  side = name;
  const [azimuth, polar, over] = SIDES[kind]?.[name] ?? [];
  if (polar === undefined) viewer.look("Angle"); else viewer.pose({ azimuth, polar, over });
  for (const b of $("sides").children) b.ariaPressed = String(b.textContent === name);
};
/** Parts say their name, keys the "row.col" that a model file uses. */
function tell() {
  const light = !$("light").checked ? null : { mouse: "#00c8ff", controller: "Rainbow", keyboard: "#00c8ff" }[kind];
  viewer.set({ light, on: $("light").checked, level: 80, names: new Map(viewer.parts().map((k) => [k, kind === "controller" && Number.isInteger(+k) ? `Button ${k}` : k])) });
}

const fill = (select, names) => {
  const old = select.value;
  if ([...select.options].map((o) => o.value).join() === names.join()) return;
  select.replaceChildren(...names.map((n) => new Option(n)));
  if (names.includes(old)) select.value = old;
};

async function update() {
  if (busy || document.hidden) return;
  busy = true;
  try {
    const id = $("model").value;
    const model = await load(id, (name) => get(`/ui/models/${name}.json`));
    const fits = [...files].filter(([, d]) => d.kind === model.kind && (model.kind !== "keyboard" || d.keyboard)).sort(([, a], [, b]) => (b.model3d === id) - (a.model3d === id)).map(([name]) => name);
    if (model.kind !== kind || !shown.startsWith(`${id} `)) $("device").replaceChildren();
    fill($("device"), fits);
    fill($("finish"), Object.keys(model.finishes));
    $("count").hidden = model.kind !== "controller";
    $("layout").hidden = !["keyboard", "controller"].includes(model.kind);
    const [device, finish, buttons] = [files.get($("device").value), $("finish").value, Number($("buttons").value)];
    const now = [id, finish, $("device").value, buttons, JSON.stringify(model)].join(" ");
    if (now === shown) return;
    shown = now;
    kind = model.kind;
    if (!SIDES[kind][side]) side = "Angle";
    $("sides").replaceChildren(...["Angle", ...Object.keys(SIDES[kind])].map((name) => Object.assign(document.createElement("button"), { textContent: name, onclick: () => look(name) })));
    const keys = device?.keyboard?.keys.map((k) => ({ h: 1, ...k }));
    const { labels, sticks } = device?.controller ?? {};
    const picture = { key: now, kind, exact: true, model, choice: finish, keys: kind === "keyboard" ? keys : undefined, labels, sticks, buttons };
    await viewer.open({ host: $("stage"), look: picture, from: null, area: (w, h) => ({ x: w * 0.08, y: h * 0.1, w: w * 0.84, h: h * 0.8 }) });
    tell();
    look(side);
    const wide = (from, size) => (Math.max(...keys.map((k) => k[from] + k[size])) - Math.min(...keys.map((k) => k[from]))) * 19.05;
    const size = kind === "keyboard" ? `Case: ${(wide("x", "w") + model.case.sides * 2).toFixed(0)} mm wide, ${(wide("y", "h") + model.case.back + model.case.front).toFixed(0)} mm deep` : Object.entries(model.size).map(([k, v]) => `${k} ${v} mm`).join(", ");
    $("facts").textContent = `${size}. Compare this with the maker's numbers.`;
    $("problems").textContent = misfits(model).join("\n");
  } catch (e) {
    $("problems").textContent = e.message.replaceAll("; ", "\n");
  } finally { busy = false; }
}
for (const id of ["model", "finish", "device", "buttons"]) $(id).onchange = update;
$("light").onchange = tell;
$("own").onchange = () => {
  const [photo] = $("own").files;
  if (!photo) return;
  const old = $("photo").querySelector("img");
  if (old) URL.revokeObjectURL(old.src);
  $("photo").replaceChildren(Object.assign(new Image(), { src: URL.createObjectURL(photo), alt: "Your photo" }));
};
await update();
setInterval(update, 1000);
