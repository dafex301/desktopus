// Run with: node --test tests/devices.test.mjs
import assert from "node:assert/strict";
import fs from "node:fs";
import { better, modelOf, MODELS, outputKind } from "../ui/pages/names.js";
import { test } from "node:test";
import { BODY_COLORS, cardColors, contrast, deviceTheme } from "../ui/theme.js";
import { gather } from "../ui/gather.js";

test("text can be read on every body colour, light and dark", () => {
  for (const color of [...Object.values(BODY_COLORS), "#ff7a4d", "#3e6bd1"]) for (const dark of [false, true]) {
    const t = deviceTheme(color, dark);
    for (const [a, b] of [[t.text, t.tint], [t.textMuted, t.tint], [t.text, t.panel], [t.text, t.surface], [t.textMuted, t.panel], [t.accent, t.panel], [t.onAccent, t.accent]]) assert.ok(contrast(a, b) >= 4.5, `${a} on ${b}, from ${color}`);
  }
});

test("a card takes the product's own colour, else that of its kind", () => {
  const saved = {};
  const list = [
    { id: "white keyboard", kind: "keyboard", look: { body: "#ecebe8", accents: ["#1d1d1d", "#c9ccd1"] } },
    { id: "black pad", kind: "controller", look: { body: "#484848", accents: ["#3e4a66"] } },
    { id: "coral mouse", kind: "mouse", look: { body: "#EE8062" } },
    { id: "black mouse, orange wheel", kind: "mouse", look: { body: "#222222", accents: ["#ff7a4d"] } },
    { id: "one screen", kind: "monitor", look: { body: "#333333" } }, { id: "two screens", kind: "monitor", look: { body: "#333333" } },
  ];
  const colors = cardColors(list, saved);
  assert.equal(colors.get("white keyboard"), BODY_COLORS.Blue);
  assert.equal(colors.get("black pad"), BODY_COLORS.Pink);
  assert.equal(colors.get("coral mouse"), "#EE8062");
  assert.equal(colors.get("black mouse, orange wheel"), "#ff7a4d");
  assert.notEqual(colors.get("one screen"), colors.get("two screens"));
  // Another order must not change anything the user has already seen.
  assert.deepEqual(new Map([...cardColors(list.toReversed(), saved)].toSorted()), new Map([...colors].toSorted()));
});

test("products are known by their names", async () => {
  assert.equal(better("Focusrite USB Audio", ["046d:0001", "1235:8211"]), "Scarlett Solo 3rd Gen");
  // Two of them: no way to tell which one this is.
  assert.equal(better("Focusrite USB Audio", ["1235:8210", "1235:8211"]), "Focusrite USB Audio");
  assert.deepEqual(["Speakers (Focusrite USB Audio)", "Speakers (Realtek(R) Audio)", "Headphones (Buds)"].map(outputKind), ["interface", "speaker", "headset"]);
  assert.equal(modelOf("webcam", "OBSBOT Meet 2"), "obsbot-meet-2");
  assert.equal(modelOf("mic", "OBSBOT Meet 2 Audio"), null);
  for (const [, kind, id] of MODELS) assert.equal(JSON.parse(fs.readFileSync(new URL(`../ui/models/${id}.json`, import.meta.url))).kind, kind);
});

test("one product gets one card", () => {
  const mic = (name) => ({ id: name, kind: "mic", name, quiet: false });
  const cam = { id: "c", kind: "webcam", name: "OBSBOT Meet 2" };
  const box = { id: "s", kind: "interface", name: "Scarlett Solo 3rd Gen", also: "Focusrite USB Audio" };
  const quiet = (list) => gather([[], [], [box], [cam, ...list]], {}).filter((d) => d.quiet).map((d) => d.name).sort();
  assert.deepEqual(quiet([mic("OBSBOT Meet 2 Audio"), mic("RØDE NT-USB Mini"), mic("Focusrite USB Audio")]), ["Focusrite USB Audio", "OBSBOT Meet 2 Audio"]);
  // Without another microphone it is the one people look for.
  assert.deepEqual(quiet([mic("OBSBOT Meet 2 Audio")]), []);
});
