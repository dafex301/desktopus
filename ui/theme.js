// Every colour on screen comes from the device on it. Follows the owner's design
// (deviceTheme), plus one step before it: which colour a device's card gets.
export const BODY_COLORS = { White: "#F3F3F0", Graphite: "#50565F", Blue: "#6E94DB", Teal: "#57AEB8", Green: "#5FA88A", Yellow: "#F0BE4A", Coral: "#EE8062", Pink: "#E99AB5", Lilac: "#A48BDB" };
/** The colour of a plain model, and of the card when the product itself has none. */
export const KIND_COLORS = { keyboard: "Blue", mouse: "Coral", headset: "Green", mic: "Lilac", webcam: "Yellow", controller: "Pink", speaker: "Teal", interface: "Blue", monitor: "Green", pad: "Yellow", tablet: "Lilac", other: "Blue" };

const toRgb = (h) => [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16));
const toHex = (c) => "#" + c.map((v) => Math.round(Math.max(0, Math.min(255, v))).toString(16).padStart(2, "0")).join("");
/** t = 0 gives a, t = 1 gives b. */
export const mix = (a, b, t) => { const [x, y] = [toRgb(a), toRgb(b)]; return toHex(x.map((v, i) => v + (y[i] - v) * t)); };
function toHsl(h) {
  const [r, g, b] = toRgb(h).map((v) => v / 255);
  const max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min, l = (max + min) / 2;
  const hue = !d ? 0 : max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return [hue * 60, d ? d / (1 - Math.abs(2 * l - 1)) : 0, l];
}
const fromHsl = (h, s, l) => toHex([0, 8, 4].map((n) => { const k = (n + h / 30) % 12; return 255 * (l - s * Math.min(l, 1 - l) * Math.max(-1, Math.min(k - 3, 9 - k, 1))); }));
const luminance = (h) => {
  const [r, g, b] = toRgb(h).map((v) => { const x = v / 255; return x <= 0.03928 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4; });
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
export const contrast = (a, b) => { const [x, y] = [luminance(a), luminance(b)]; return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05); };
const spread = (h) => { const c = toRgb(h); return Math.max(...c) - Math.min(...c); };

/** The eight colours for one device: tint, panel, surface, accent, onAccent, text, textMuted, line. */
export function deviceTheme(color, dark) {
  const grey = spread(color) < 20;
  const pale = luminance(color) > 0.6;
  const tint = grey ? (dark ? (pale ? "#2A2E35" : "#30353D") : pale ? "#D9DCE2" : "#CBD0D7") : dark ? mix(color, "#0F1115", 0.72) : mix(color, "#FFFFFF", 0.66);
  const panel = dark ? (grey ? "#1A1C20" : mix(color, "#121418", 0.9)) : "#FFFFFF";
  const surface = dark ? (grey ? "#2B2F35" : mix(color, "#24282E", 0.86)) : grey ? "#ECEEF1" : mix(color, "#F2F3F5", 0.86);
  const onAccent = dark ? "#14161A" : "#FFFFFF";
  let accent = grey ? (dark ? "#F1F2F4" : "#23272D") : color;
  if (!grey) {
    // The same hue, lighter or darker until it can be read both ways.
    const [h, s, l0] = toHsl(color);
    let l = l0;
    const target = dark ? 5.5 : 4.7;
    for (let n = 0; n < 40 && Math.min(contrast(accent, panel), contrast(accent, onAccent)) < target; n++) accent = fromHsl(h, Math.max(s, 0.6), (l += dark ? 0.015 : -0.015));
  }
  return { tint, panel, surface, accent, onAccent, text: dark ? "#F4F5F7" : "#1D2126", textMuted: dark ? "#C3C8D0" : "#454C55", line: dark ? mix(surface, "#FFFFFF", 0.14) : mix(surface, "#1D2126", 0.12) };
}
export const appTheme = (dark) => ({ ...deviceTheme("#50565F", dark), background: dark ? "#101215" : "#ECEEF0" });

/** Puts a theme on an element as CSS variables. */
export function wear(node, theme) {
  for (const [k, v] of Object.entries(theme)) node.style.setProperty(`--${k.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`, v);
}

/** A colour people would name: neither grey nor almost black or white. */
const colourful = (h) => { const [, s, l] = toHsl(h); return spread(h) >= 60 && s >= 0.35 && l > 0.15 && l < 0.92; };

/**
 * The colour a product brings to its card: its body when that has a colour, else the
 * strongest colour on it. White and black products have none, and give null.
 * `look` is { body, accents } as hex colours.
 */
export function ownColor({ body, accents = [] }) {
  if (body && spread(body) >= 20 && (colourful(body) || spread(body) >= 40)) return body;
  return accents.filter(colourful).sort((a, b) => spread(b) - spread(a))[0] ?? null;
}

/**
 * Card colours for the whole grid. `devices` holds { id, kind, look }. A product without
 * a colour gets the one of its kind, or the next free one, and keeps it: `saved` is a
 * plain object of id -> colour name that this function fills.
 */
export function cardColors(devices, saved = {}) {
  const out = new Map();
  for (const d of devices) { const own = ownColor(d.look); if (own) out.set(d.id, own); }
  const plain = devices.filter((d) => !out.has(d.id));
  const used = new Set(plain.map((d) => saved[d.id]).filter(Boolean));
  const order = ["Blue", "Coral", "Green", "Lilac", "Yellow", "Pink", "Teal"];
  for (const d of plain) {
    if (!BODY_COLORS[saved[d.id]]) {
      const usual = KIND_COLORS[d.kind] ?? "Blue";
      saved[d.id] = !used.has(usual) ? usual : order.find((n) => !used.has(n)) ?? usual;
      used.add(saved[d.id]);
    }
    out.set(d.id, BODY_COLORS[saved[d.id]]);
  }
  return out;
}
