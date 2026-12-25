// Names as people know them.
/** "Desktop Microphone (NT-USB Mini)" is better known by the part in brackets. */
export function names(name) {
  const m = /^(.+?) \((?:\d+- ?)?(.+)\)$/.exec(name);
  if (!m) return { title: name, detail: "" };
  // Sound over a screen cable: here the first part is the screen, the second only the graphics card.
  if (/nvidia|amd high def|display audio|graphics/i.test(m[2])) return { title: m[1].replace(/^\d+ ?- /, ""), detail: "Monitor speakers" };
  return { title: m[2], detail: m[1] };
}

/** Programs also add cameras, microphones and outputs. They stay off the grid until asked for. */
export const made = (name) => /steam streaming|virtual|voicemeeter|vb-audio/i.test(name);

export const isHeadset = (name) => /head(phone|set)|ear(phone|bud|set)|\bbuds\b|airpods/i.test(name);
/** A sound card: a box for microphones, instruments and speakers. */
const isInterface = (name) => /audio interface|focusrite|scarlett|clarett|audient|presonus|audiobox|u-?phoria|\bumc ?\d|\bmotu\b|steinberg|\bur\d\d|minifuse|audiofuse|komplete audio|fireface|babyface|universal audio|\bvolt \d|\bssl ?2|goxlr|m-track|tascam|rubix|\bevo ?(4|8|16)\b|sound ?blaster/i.test(name);
export const outputKind = (name) => (isHeadset(name) ? "headset" : isInterface(name) ? "interface" : "speaker");

/** Focusrite's driver gives all its products one name. Their USB ids tell them apart. */
const FOCUSRITE = {
  "1235:8210": "Scarlett 2i2 3rd Gen", "1235:8211": "Scarlett Solo 3rd Gen", "1235:8212": "Scarlett 4i4 3rd Gen", "1235:8213": "Scarlett 8i6 3rd Gen", "1235:8214": "Scarlett 18i8 3rd Gen",
  "1235:8215": "Scarlett 18i20 3rd Gen", "1235:8218": "Scarlett Solo 4th Gen", "1235:8219": "Scarlett 2i2 4th Gen", "1235:821a": "Scarlett 4i4 4th Gen",
};
/** The product behind such a name, when it can only be one. */
export function better(name, usb = []) {
  const found = /^focusrite usb audio$/i.test(name) ? usb.map((id) => FOCUSRITE[id]).filter(Boolean) : [];
  return found.length === 1 ? found[0] : name;
}

/** Products with their own model in ui/models that have no file in core/devices. */
const MODELS = [
  [/obsbot meet 2/i, "webcam", "obsbot-meet-2"],
  [/nt-usb mini/i, "mic", "rode-nt-usb-mini"],
  [/^(aoc )?24g4$/i, "monitor", "aoc-24g4"],
  [/^(aoc )?u27g4xm$/i, "monitor", "aoc-u27g4xm"],
  [/scarlett solo 3rd gen/i, "interface", "focusrite-scarlett-solo-3"],
];
export const modelOf = (kind, name) => MODELS.find(([is, k]) => k === kind && is.test(name))?.[2] ?? null;
export { MODELS };

export const say = (e) => e?.message ?? String(e);
