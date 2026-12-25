// Checks every 3D model. Run with: node --test tests/models.test.mjs
// docs/adding-a-3d-model.md explains the fields.
import assert from "node:assert/strict";
import fs from "node:fs";
import { test } from "node:test";
import { BODIES, check, load, misfits } from "../ui/view3d/model.js";

const at = (folder) => new URL(`../${folder}/`, import.meta.url);
const json = (folder) => fs.readdirSync(at(folder)).filter((f) => f.endsWith(".json")).map((f) => f.slice(0, -5));
const raw = (id) => fs.readFileSync(new URL(`${id}.json`, at("ui/models")), "utf8");
const read = (id) => {
  let text;
  try { text = raw(id); } catch { throw new Error(`ui/models/${id}.json does not exist`); }
  try { return JSON.parse(text); } catch (e) { throw new Error(`ui/models/${id}.json is not valid JSON: ${e.message}`); }
};
const devices = json("core/devices").map((id) => JSON.parse(fs.readFileSync(new URL(`${id}.json`, at("core/devices")), "utf8")));
const fine = (id, problems) => assert.ok(!problems.length, `ui/models/${id}.json:\n  ${problems.join("\n  ")}`);

test("only model files are in ui/models", () => {
  for (const f of fs.readdirSync(at("ui/models"))) assert.match(f, /^[a-z0-9-]+\.json$/, `${f} does not belong in ui/models. Never add photos or code there`);
});

for (const id of json("ui/models")) test(`model ${id}`, async () => {
  assert.ok(raw(id).length < 32000, `ui/models/${id}.json is larger than 32 kB`);
  fine(id, check(read(id), id));
  const model = await load(id, read);
  fine(id, misfits(model));
  const lists = [["modifiers", model.modifiers], ["accents", model.accents], ...Object.entries(model.finishes).map(([n, f]) => [`finishes.${n}.accents`, f.accents])];
  for (const d of devices.filter((d) => d.model3d === id)) for (const [name, list] of lists) {
    const known = new Set(d.keyboard?.keys.map((k) => `${k.row}.${k.col}`));
    fine(id, (list ?? []).filter((k) => !known.has(k)).map((k) => `${name}: core/devices/${d.id}.json has no key ${k}`));
  }
});

test("device files name models that exist and fit", async () => {
  for (const d of devices) if (d.model3d) await assert.doesNotReject(load(d.model3d, read, d.kind), `core/devices/${d.id}.json: model3d "${d.model3d}" cannot be used, see the reason below`);
});

test("the plain bodies follow the same rules", async () => {
  for (const [id, body] of Object.entries(BODIES)) {
    assert.deepEqual(check({ ...body, id: `x-${id}` }), []);
    assert.deepEqual(misfits(await load(id)), []);
  }
});

test("a file with only an id and a kind is the plain body", async () => {
  const model = await load("mine", () => ({ id: "mine", kind: "mouse" }), "mouse");
  assert.deepEqual({ ...model, id: "mouse" }, await load("mouse"));
});

test("a model changes only what it names, and a new size stretches the rest", async () => {
  const files = {
    one: { id: "one", kind: "mouse", size: { length: 61 * 1.5 }, side_back: null, finishes: { Red: { body: "#ff0000" } } },
    two: { id: "two", kind: "mouse", extends: "one", wheel: { width: 6 }, finishes: { Red: { base: "#110000" } } },
  };
  const m = await load("two", (id) => files[id]);
  assert.equal(m.wheel.at, 18);
  assert.equal(m.wheel.width, 6);
  assert.equal(m.size.width, 66);
  assert.equal(m.side_back, null);
  assert.deepEqual(misfits(m), []);
  assert.deepEqual(Object.keys(m.finishes), ["Red"]);
  assert.deepEqual([m.finishes.Red.body, m.finishes.Red.base, m.finishes.Red.feet], ["#ff0000", "#110000", BODIES.mouse.finishes.Black.feet]);
  assert.equal(BODIES.mouse.wheel.at, 24);
});

test("bad files are refused with a reason", async () => {
  const mouse = { id: "a", kind: "mouse" };
  const bad = [
    [null, /JSON object/], [[], /JSON object/], [{ id: "a", kind: "toString" }, /kind must be/], [{ ...mouse, id: "../a" }, /^id must/], [{ ...mouse, id: "mouse" }, /plain body/],
    [{ ...mouse, wheels: 4 }, /wheels is not a known field/], [JSON.parse('{"id":"a","kind":"mouse","__proto__":{}}'), /__proto__ is not/],
    [{ ...mouse, size: { length: 900 } }, /size.length is 900, but must be between/], [{ ...mouse, lean: "3" }, /lean must be a number/],
    [{ ...mouse, outline: [[1, 2], [1, 2], [3, 4], [5, 6], [7, 8]] }, /further from the front/], [{ ...mouse, wheel: null }, /wheel must be an object/],
    [{ ...mouse, author: "https://example.com" }, /without links/], [{ ...mouse, notes: "<script>" }, /without links/],
    [{ ...mouse, finishes: {} }, /1 to 12/], [{ ...mouse, finishes: { A: { body: "url(x)" } } }, /finishes.A.body must be a colour/], [{ ...mouse, finishes: { A: { body: { roughness: 1 } } } }, /must be a colour/],
    [{ ...mouse, details: [{ on: "top" }] }, /needs "at"/], [{ ...mouse, details: [{ on: "top", at: [0, 0], size: [1, 1], height: 1, paint: "constructor" }] }, /or one of: body/],
    [{ id: "a", kind: "keyboard", accents: ["Esc"] }, /row.col/],
  ];
  for (const [file, why] of bad) assert.match(check(file).join("\n"), why);
  const loop = (id) => ({ ...mouse, id, extends: id });
  await assert.rejects(load("a", loop), /itself/);
  await assert.rejects(load("a", () => ({ ...mouse, extends: "keyboard" })), /keyboard is a keyboard, not a mouse/);
  await assert.rejects(load("a", () => mouse, "controller"), /a is a mouse, not a controller/);
  await assert.rejects(load("../../x", () => mouse), /not the id/);
});
