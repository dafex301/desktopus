// Controls that only the monitor, sound, camera and microphone pages need.
import { el, svg } from "../dom.js";
import { add, fill, row } from "../controls.js";
import * as math from "../sound-math.js";

export const isPass = (b) => b.kind.endsWith("pass");
export const KINDS = { peak: "Peak", low_shelf: "Low shelf", high_shelf: "High shelf", low_pass: "Low pass", high_pass: "High pass" };
export const LOW = 20, HIGH = 20000;
export const signed = (v) => `${v > 0 ? "+" : ""}${Math.round(v * 10) / 10 || 0}`;
export const hertz = (f) => (f >= 1000 ? `${Math.round(f / 10) / 100} kHz` : `${Math.round(f)} Hz`);
export const limit = (v, low, high) => Math.min(high, Math.max(low, v));
const put = (node, props) => { for (const [k, v] of Object.entries(props)) if (node[k] !== v) node[k] = v; };

// { preset, band, disabled, pick(i), edit(i, { freq, gain }), remove(i) }
// The curve with a round point for each band: gains above, frequencies below.
add("eq", (_, tools) => {
  const height = 262, top = 44, bottom = 34, side = 20;
  let width = 400, range = 12, held = null, points = [];
  const x = (f) => side + (Math.log(limit(f, LOW, HIGH) / LOW) / Math.log(HIGH / LOW)) * (width - 2 * side);
  const y = (db) => top + ((range - limit(db, -range, range)) / (2 * range)) * (height - top - bottom);
  const grid = svg("g"), bars = svg("g"), dots = svg("g");
  const zero = svg("path", { class: "zero" }), area = svg("path", { class: "area" }), line = svg("path", { class: "curve" });
  const node = svg("svg", { class: "eq", height, role: "group", "aria-label": "Equalizer curve" }, grid, bars, zero, area, line, dots);

  const drawGrid = () => {
    node.setAttribute("viewBox", `0 0 ${width} ${height}`);
    grid.replaceChildren(...[32, 64, 125, 250, 500, 1000, 2000, 4000, 8000, 16000].map((f) =>
      Object.assign(svg("text", { x: x(f), y: height - 12, "text-anchor": "middle" }), { textContent: f >= 1000 ? `${f / 1000}k` : f })));
  };
  const make = (i) => {
    const value = svg("text", { class: "value", "text-anchor": "middle", y: 26 });
    const bar = svg("path", { class: "bar" });
    const point = svg("g", { class: "point", tabindex: 0, role: "slider", "data-band": i }, svg("circle", { class: "reach", r: 22 }), svg("circle", { r: 9 }));
    point.onfocus = () => { if (tools.item().band !== i) tools.item().pick(i); };
    return { value, bar, point };
  };
  function update({ preset, band, disabled }) {
    const { bands } = preset;
    const freqs = math.spread(LOW, HIGH, 200);
    const db = math.curve(preset, freqs);
    // The scale stands still under a point that is being dragged.
    if (held === null) range = Math.max(12, Math.ceil(Math.max(...db.map(Math.abs), ...bands.map((b) => Math.abs(b.gain))) / 6) * 6);
    const path = db.map((v, i) => `${i ? "L" : "M"}${x(freqs[i]).toFixed(1)} ${y(v).toFixed(1)}`).join("");
    line.setAttribute("d", path);
    area.setAttribute("d", `${path}V${height - bottom + 6}H${side}Z`);
    zero.setAttribute("d", `M0 ${y(0)}H${width}`);
    if (points.length !== bands.length) {
      const focus = points.some((p) => p.point === document.activeElement);
      points = bands.map((_, i) => make(i));
      bars.replaceChildren(...points.map((p) => p.bar));
      dots.replaceChildren(...points.flatMap((p) => [p.value, p.point]));
      if (focus) points[band]?.point.focus();
    }
    const at = math.curve(preset, bands.map((b) => limit(b.freq, LOW, HIGH)));
    const taken = [];
    for (const i of [band, ...bands.keys()]) {
      const b = bands[i];
      if (!b || (i === band && taken.length)) continue;
      const { value, bar, point } = points[i];
      const [px, py] = [x(b.freq), y(at[i])];
      const room = limit(px, 24, width - 24);
      const gain = isPass(b) ? "cut" : signed(b.gain);
      bar.setAttribute("d", `M${px} ${top}V${height - bottom}`);
      point.setAttribute("transform", `translate(${px} ${py})`);
      value.setAttribute("x", room);
      value.textContent = taken.some((t) => Math.abs(t - room) < 40) ? "" : gain;
      if (value.textContent) taken.push(room);
      for (const n of [value, bar, point]) { n.classList.toggle("on", i === band); n.classList.toggle("off", !b.on); }
      point.setAttribute("aria-label", `Band ${i + 1}, ${KINDS[b.kind]}`);
      point.setAttribute("aria-valuemin", -range);
      point.setAttribute("aria-valuemax", range);
      point.setAttribute("aria-valuenow", isPass(b) ? 0 : b.gain);
      point.setAttribute("aria-valuetext", `${hertz(b.freq)}${isPass(b) ? "" : `, ${gain} dB`}`);
      point.setAttribute("aria-disabled", String(!!disabled));
    }
  }
  const spot = (e) => { const r = node.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; };
  node.onpointerdown = (e) => {
    if (e.button || tools.item().disabled) return;
    const [px, py] = spot(e);
    const { bands } = tools.item().preset;
    // The nearest point within reach, since neighbours can lie over each other.
    const near = points.map((p, i) => { const m = p.point.transform.baseVal[0].matrix; return [Math.hypot(m.e - px, m.f - py), i]; }).filter(([d]) => d < 24).sort((a, b) => a[0] - b[0])[0];
    if (!near || !bands[near[1]]) return;
    held = near[1];
    node.setPointerCapture(e.pointerId);
    points[held].point.focus();
    e.preventDefault();
  };
  node.onpointermove = (e) => {
    if (held === null) return;
    const { preset, edit } = tools.item();
    const [px, py] = spot(e);
    const freq = Math.round(limit(LOW * (HIGH / LOW) ** ((px - side) / (width - 2 * side)), LOW, HIGH));
    const target = limit(range - ((py - top) / (height - top - bottom)) * 2 * range, -range, range);
    const moved = { ...preset, bands: preset.bands.with(held, { ...preset.bands[held], freq }) };
    edit(held, { freq, gain: isPass(preset.bands[held]) ? 0 : math.gainFor(moved, held, target, range) });
  };
  node.onpointerup = node.onpointercancel = () => { if (held !== null) { held = null; update(tools.item()); } };
  node.onkeydown = (e) => {
    const { preset, disabled, edit, remove } = tools.item();
    const i = Number(e.target.dataset?.band ?? NaN);
    const b = preset.bands[i];
    if (!b || disabled) return;
    const fine = e.shiftKey ? 0.2 : 1;
    const step = 2 ** (fine / 12);
    const gain = (by) => ({ freq: b.freq, gain: isPass(b) ? 0 : Math.round(limit(b.gain + by, -30, 30) * 10) / 10 });
    const freq = (f) => ({ freq: Math.round(limit(f, LOW, HIGH)), gain: b.gain });
    const next = { ArrowUp: () => gain(0.5 * fine), ArrowDown: () => gain(-0.5 * fine), ArrowRight: () => freq(Math.max(b.freq + 1, b.freq * step)), ArrowLeft: () => freq(Math.min(b.freq - 1, b.freq / step)) }[e.key];
    if (e.key === "Delete") remove(i);
    else if (next) edit(i, next());
    else return;
    e.preventDefault();
  };
  const watcher = new ResizeObserver(([{ contentRect }]) => {
    const now = Math.round(contentRect.width);
    if (now < 100 || now === width) return;
    width = now;
    drawGrid();
    update(tools.item());
  });
  watcher.observe(node);
  drawGrid();
  return { node, update, close: () => watcher.disconnect() };
});

// { value, options: [{ id, label, note, preset }], set(id) }: presets as cards with their curve
add("curves", (_, tools) => {
  const base = row(tools);
  const box = el("div", { class: "looks curves", role: "group" });
  base.head.after(box);
  const freqs = math.spread(25, 18000, 40);
  const picture = (preset) => {
    const d = math.curve(preset, freqs).map((v, i) => `${i ? "L" : "M"}${(i * 100) / 39} ${(20 - limit(v, -9, 9) * 1.9).toFixed(1)}`).join("");
    return svg("svg", { viewBox: "0 0 100 40", preserveAspectRatio: "none", "aria-hidden": "true" }, svg("path", { class: "area", d: `${d}V40H0Z` }), svg("path", { class: "curve", d }));
  };
  return { node: base.node, update: (i) => {
    base.update(i);
    box.ariaLabel = i.label;
    const sign = JSON.stringify(i.options);
    if (box.sign !== sign) {
      box.sign = sign;
      box.replaceChildren(...i.options.map((o) => Object.assign(el("button", { class: "look", title: o.note, onclick: () => tools.item().set(o.id) }, picture(o.preset), el("b", {}, o.label)), { option: o.id })));
    }
    for (const b of box.children) { b.disabled = !!i.disabled; b.setAttribute("aria-pressed", String(b.option === i.value)); }
  } };
});

// { fields: [{ id, label, value, min, max, step, disabled, set(v) }] }: exact numbers, side by side
add("fields", (_, tools) => {
  const node = el("div", { class: "item fields" });
  const make = (id) => {
    const field = () => tools.item().fields.find((f) => f.id === id);
    const input = el("input", { type: "number",
      oninput: () => { if (input.value !== "" && !input.validity.badInput) field().set(limit(Number(input.value), field().min, field().max)); },
      onblur: () => fresh(field()) });
    const label = el("span");
    const fresh = (f) => { input.value = Math.round(f.value * 100) / 100; };
    return Object.assign(el("label", {}, label, input), { fresh(f) {
      put(label, { textContent: f.label });
      put(input, { min: String(f.min), max: String(f.max), step: String(f.step), disabled: !!f.disabled });
      // One that is being typed in keeps its text.
      if (input !== document.activeElement) fresh(f);
    } });
  };
  return { node, update: (i) => {
    if (node.children.length !== i.fields.length) node.replaceChildren(...i.fields.map((f) => make(f.id)));
    i.fields.forEach((f, n) => node.children[n].fresh(f));
  } };
});

// { value, items, set(on) }: a switch whose settings show under it while it is on
add("effect", (_, tools) => {
  const input = el("input", { type: "checkbox", class: "switch", role: "switch", onchange: () => tools.item().set(input.checked) });
  const base = row(tools, input);
  const box = el("div", { class: "items inset" });
  const inner = tools.list(box);
  base.node.append(box);
  return { node: base.node, update: (i) => {
    base.update(i);
    put(input, { checked: !!i.value, disabled: !!i.disabled, ariaLabel: i.label });
    box.hidden = !i.items?.length;
    inner(i.items ?? []);
  } };
});

// { peak: async () => 0 to 1 or null, live }: moves on its own while it is on screen
const BARS = 28;
add("meter", (_, tools) => {
  const value = el("output", {});
  const base = row(tools, value);
  const bars = Array.from({ length: BARS }, () => el("i"));
  const meter = el("div", { class: "meter", role: "meter", ariaValueMin: "0", ariaValueMax: "100" }, bars);
  base.head.after(meter);
  let running = false;
  const show = (peak) => {
    // 60 dB below full is as good as silent.
    const db = 20 * Math.log10(peak || 1e-9);
    const share = limit(100 + (db * 100) / 60, 0, 100);
    bars.forEach((b, i) => b.classList.toggle("on", share > ((i + 0.5) * 100) / BARS));
    value.textContent = share > 95 ? "Too loud" : share > 0 ? `${Math.round(db)} dB` : "Silent";
    meter.ariaValueNow = String(Math.round(share));
  };
  const run = async () => {
    running = true;
    await null; // the page puts the node in its place first
    while (node.isConnected) {
      const peak = await tools.item().peak().catch(() => null);
      if (peak !== null) show(peak);
      await new Promise((r) => setTimeout(r, tools.item().live ? 40 : 120));
    }
    running = false;
  };
  const { node } = base;
  show(0);
  return { node, update: (i) => { base.update(i); meter.ariaLabel = i.label; if (!running) run(); } };
});

// { port, disabled, action: { label, run(port, password) } }: the password never leaves this form twice
add("login", (_, tools) => {
  const port = el("input", { type: "number", min: 1, max: 65535 });
  const password = el("input", { type: "password", autocomplete: "off" });
  const button = el("button", { type: "submit", class: "option primary" });
  const node = el("form", { class: "item login", onsubmit: (e) => {
    e.preventDefault();
    const text = password.value;
    password.value = "";
    tools.item().action.run(Number(port.value), text);
  } }, el("div", { class: "fields" }, el("label", {}, el("span", {}, "Password"), password), el("label", {}, el("span", {}, "Port"), port)), button);
  return { node, update: (i) => { port.value ||= i.port; put(button, { textContent: i.action.label, disabled: !!i.disabled }); } };
});

// { title, text, round, rounds }: one calm step of something that takes a few
add("step", () => {
  const [title, text, dots] = [el("b", { role: "status" }), el("p"), el("div", { class: "rounds", ariaHidden: "true" })];
  const node = el("div", { class: "item step" }, dots, title, text);
  return { node, update: (i) => {
    put(title, { textContent: i.title });
    put(text, { textContent: i.text ?? "", hidden: !i.text });
    dots.hidden = !i.rounds;
    if (dots.children.length !== (i.rounds ?? 0)) dots.replaceChildren(...Array.from({ length: i.rounds }, () => el("i")));
    [...dots.children].forEach((d, n) => d.classList.toggle("on", n < i.round));
  } };
});

// { title, until, action: { label, run } }: a question with a clock
add("countdown", (_, tools) => {
  const title = el("b", { role: "alert" });
  const left = el("p");
  const button = el("button", { class: "option primary", onclick: () => tools.item().action.run() });
  const node = el("div", { class: "item step" }, title, left, button);
  const track = el("input", { type: "range", min: 0, max: 15, step: 0.05, disabled: true, ariaHidden: "true", tabIndex: -1 });
  left.after(track);
  const tick = () => {
    const s = (tools.item().until - Date.now()) / 1000;
    const whole = Math.ceil(s);
    put(left, { textContent: s > 0 ? `Switching back in ${whole} ${whole === 1 ? "second" : "seconds"}.` : "Switching back…" });
    track.value = Math.max(0, s);
    fill(track);
    if (s > 0 && node.isConnected) setTimeout(tick, 100);
  };
  // It takes the place of the button the user just pressed.
  setTimeout(() => { tick(); button.focus(); });
  return { node, update: (i) => { put(title, { textContent: i.title }); put(button, { textContent: i.action.label }); } };
});
