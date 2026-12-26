// Run with: node --test tests/share.test.mjs
import assert from "node:assert/strict";
import fs from "node:fs";
import { test } from "node:test";
import { chain, nameKey, pack, unpack } from "../ui/share.js";

const json = (path) => JSON.parse(fs.readFileSync(new URL(`../${path}`, import.meta.url)));
const read = async (id) => json(`ui/models/${id}.json`);

test("a shared device comes back as it was", async () => {
  const definition = json("core/devices/vortexseries-ignix-f7.json");
  const models = await chain(definition.model3d, read, "mouse");
  assert.equal(models[0].id, definition.model3d);
  const text = pack({ name: "Ignix F7", kind: "mouse", id: "hid:1d57:fa60:secret", settings: 1 }, definition, models);
  assert.deepEqual(unpack(text), { name: "Ignix F7", kind: "mouse", definition, models });
  assert.ok(!text.includes("secret"));
});

test("every model of the app can be shared", async () => {
  for (const f of fs.readdirSync(new URL("../ui/models", import.meta.url)).filter((f) => f.endsWith(".json"))) {
    const m = json(`ui/models/${f}`);
    const models = await chain(m.id, read, m.kind);
    assert.deepEqual(unpack(pack({ name: "x", kind: m.kind }, null, models)).models[0], m, f);
  }
});

test("other files are told apart, and bad ones refused", () => {
  assert.ok(unpack(JSON.stringify(json("core/devices/wobkey-rainy-75.json"))).definition);
  assert.ok(unpack('{"name":"K","matrix":{},"layouts":{}}').definition);
  assert.equal(unpack('{"id":"a","kind":"mouse"}').models.length, 1);
  assert.throws(() => pack({ name: "x", kind: "mouse" }, null, []), /report/);
  for (const bad of ["", "{", "[]", "null", "3", '{"desktopus":2}', '{"desktopus":1,"name":"x","kind":"mouse"}', '{"desktopus":1,"models":[{}],"kind":"mouse"}', "x".repeat(2e6)]) assert.throws(() => unpack(bad), Error, bad.slice(0, 40));
  assert.equal(nameKey({ kind: "mic", name: "NT-USB Mini" }), "mic:nt-usb mini");
});

test("a device on the grid knows its device file, so that it can be shared", () => {
  const hid = fs.readFileSync(new URL("../ui/pages/hid.js", import.meta.url), "utf8");
  assert.match(hid, /connected: true, quiet: [^,]+, definition: d\.definition/);
});
