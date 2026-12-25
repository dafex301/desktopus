// What the pages for mice, keyboards and controllers share, and the controls they add.
import { add, fill, row } from "../controls.js";
import { el, svg } from "../dom.js";

/** A tab that works out its items only when it is open: some devices have hundreds of settings. */
export function tab(id, label, items, reset, camera) {
  let made, again;
  return { id, label, camera, get items() { return (made ??= items().flat().filter(Boolean)); }, get reset() { return (again ??= reset?.() ?? null) ?? undefined; } };
}

/** Few short choices side by side, more as a menu. */
export const choose = (item) => ({ ...item, type: item.options.length <= 5 && item.options.reduce((n, o) => n + o.label.length + 3, 0) < 44 ? "segmented" : "select" });

/** Settings with odd steps, such as 30 seconds, 1, 2, 5 and 10 minutes, as a slider over the list. */
export function steps({ value, list, show, set, ...item }) {
  const all = [...new Set([...list, value])].sort((a, b) => a - b);
  return { ...item, type: "slider", value: all.indexOf(value), min: 0, max: all.length - 1, show: (i) => show(all[i]), set: (i) => set(all[i]) };
}

/** Which modifiers are held together with a key. `on(bit)` and `flip(bit)` say and change it. */
export const hold = (list, on, flip, disabled) => list.map(([label, bit]) => ({ label, pressed: !!on(bit), disabled, run: () => flip(bit) }));

export const LIGHT_COLORS = ["#ff3b30", "#ff9500", "#ffd60a", "#34c759", "#32d5e6", "#2f6bff", "#ffffff"];

const press = (b, on) => b.setAttribute("aria-pressed", String(on));
const same = (box, list) => { while (box.children.length > list.length) box.lastChild.remove(); };

// { value: the chosen stage, stages: [{ index, dpi, color, on, active }], min, max, pick(index), set(dpi) }
// The stages of a mouse, and one slider with a number for the chosen one.
add("dpiStages", (_, tools) => {
  const base = row(tools);
  const box = el("div", { class: "stages", role: "group" });
  const name = el("span", { class: "label" });
  const number = el("input", { type: "number", class: "exact", onchange: () => tools.item().set(number.value), onkeydown: (e) => { if (e.key === "Enter") number.blur(); } });
  const slider = el("input", { type: "range", oninput: () => { held = true; number.value = slider.value; fill(slider); tools.item().set(slider.value); }, onchange: () => { held = false; } });
  let held = false;
  base.head.after(box, el("div", { class: "row-head" }, name, number, el("span", { class: "unit" }, "DPI")), slider);
  return { node: base.node, update: (i) => {
    base.update(i);
    box.ariaLabel = i.label;
    box.style.setProperty("--columns", i.stages.length > 6 ? Math.ceil(i.stages.length / 2) : i.stages.length);
    box.classList.toggle("many", i.stages.length > 5);
    same(box, i.stages);
    i.stages.forEach((s, n) => {
      const b = box.children[n] ?? box.appendChild(el("button", { onclick: () => tools.item().pick(tools.item().stages[n].index) }, el("i"), el("span")));
      b.firstChild.style.background = s.on ? s.color : "";
      b.firstChild.hidden = !s.color;
      b.lastChild.textContent = s.dpi;
      b.className = s.on ? "stage" : "stage skipped";
      b.ariaLabel = `Stage ${s.index + 1}, ${s.dpi} DPI${s.on ? "" : ", off"}`;
      press(b, s.index === i.value);
    });
    const now = i.stages.find((s) => s.index === i.value) ?? i.stages[0];
    // A mouse can hold more than its slider reaches. That is shown and left alone.
    const fixed = !!i.disabled || !now.on || now.dpi > i.max;
    name.textContent = i.stages.length > 1 ? `Stage ${now.index + 1}` : "Speed";
    for (const input of [slider, number]) Object.assign(input, { min: String(i.min), max: String(Math.max(i.max, now.dpi)), step: "50", disabled: fixed, ariaLabel: `${name.textContent} DPI` });
    if (!held) slider.value = now.dpi;
    if (document.activeElement !== number || number.value !== String(now.dpi)) number.value = now.dpi;
    fill(slider);
  } };
});

const point = (x, y) => `${(x * 380).toFixed(1)} ${(160 - y * 150).toFixed(1)}`;
/** The line through `points` (0 to 1 both ways), fitted between the dead zones. */
export function curvePath(from, to, points = [[0, 0], [1, 1]]) {
  // Monotone cubic, so it never swings past a point.
  const slope = points.slice(1).map(([x, y], i) => (y - points[i][1]) / (x - points[i][0]));
  const lean = points.map((_, i) => (i === 0 ? slope[0] : i === points.length - 1 ? slope.at(-1) : slope[i - 1] * slope[i] <= 0 ? 0 : (2 * slope[i - 1] * slope[i]) / (slope[i - 1] + slope[i])));
  const at = (x) => from + (to - from) * x;
  let d = `M${point(0, 0)}L${point(from, 0)}`;
  points.slice(1).forEach(([x, y], i) => {
    const [px, py] = points[i];
    const third = (x - px) / 3;
    d += `C${point(at(px + third), py + lean[i] * third)} ${point(at(x - third), y - lean[i + 1] * third)} ${point(at(x), y)}`;
  });
  return `${d}L${point(1, 1)}`;
}
// { from, to: 0 to 1, points? }: how far a stick moves in the game for how far it is pushed
add("curve", () => {
  const zone = () => svg("rect", { y: 10, height: 150, fill: "var(--line)" });
  const [inner, outer] = [zone(), zone()];
  const area = svg("path", { fill: "var(--accent)", opacity: ".16" });
  const line = svg("path", { fill: "none", stroke: "var(--accent)", "stroke-width": 4, "stroke-linecap": "round", "stroke-linejoin": "round" });
  const node = el("div", { class: "item inset" }, svg("svg", { role: "img", "aria-label": "Response curve", viewBox: "0 0 380 170" },
    svg("path", { d: "M0 160H380M0 110H380M0 60H380M0 10H380", stroke: "var(--line)", "stroke-width": 1.5 }), inner, outer, area, line));
  return { node, update: (i) => {
    const d = curvePath(i.from, i.to, i.points);
    inner.setAttribute("x", 0);
    inner.setAttribute("width", i.from * 380);
    outer.setAttribute("x", i.to * 380);
    outer.setAttribute("width", (1 - i.to) * 380);
    line.setAttribute("d", d);
    area.setAttribute("d", `${d}L380 160L0 160Z`);
  } };
});

/** Jobs whose name or group holds every word that was typed, best match first. */
export function search(jobs, text) {
  const words = text.toLowerCase().split(/\s+/).filter(Boolean);
  if (!words.length) return jobs;
  const whole = words.join(" ");
  const rank = (j) => { const n = j.label.toLowerCase(); return n === whole ? 0 : n.startsWith(whole) ? 1 : 2; };
  return jobs.filter((j) => { const n = `${j.label} ${j.group ?? ""}`.toLowerCase(); return words.every((w) => n.includes(w)); }).sort((a, b) => rank(a) - rank(b));
}

// { value: key id or null, name: what the large key says, keys: [{ id, label, group? }], pick(id), label, job: { id, label },
//   jobs: [{ id, label, group? }], set(id), hold?: [{ label, pressed, run }], changed: [{ id, label, job }], hint }
// One key at a time: which one, and what it does out of hundreds of jobs.
add("keymap", (_, tools) => {
  const cap = el("span", { class: "cap", ariaHidden: "true" });
  const label = el("span", { class: "label" });
  const which = el("select", { ariaLabel: "Key", onchange: () => tools.item().pick(which.value) });
  const job = el("button", { class: "option job", ariaHasPopup: "true", onclick: () => show(!open) });
  const find = el("input", { type: "search", placeholder: "Search", ariaLabel: "Search what a key can do", oninput: () => fillJobs(), onkeydown: (e) => { if (e.key === "Enter") list.querySelector("button")?.click(); } });
  const list = el("div", { class: "jobs" });
  const menu = el("div", { class: "find", hidden: true, onkeydown: (e) => { if (e.key === "Escape") { e.preventDefault(); e.stopPropagation(); show(false); } } }, find, list);
  const holds = el("div", { class: "options" });
  const holdRow = el("div", { role: "group", ariaLabel: "Hold together with it" }, el("span", { class: "label" }, "Hold together with it"), holds);
  const hint = el("p", { class: "note" });
  const changed = el("div", { class: "changed", role: "group", ariaLabel: "Changed keys" });
  const node = el("div", { class: "item inset keymap" }, which, el("div", { class: "key" }, cap, el("div", {}, label, job)), menu, holdRow, hint, changed);
  let open = false;
  let shown = null; // the jobs in the list, and for what

  function show(on) {
    open = on;
    menu.hidden = !on;
    job.ariaExpanded = String(on);
    if (!on) return void (node.contains(document.activeElement) && job.focus());
    find.value = "";
    fillJobs();
    find.focus({ preventScroll: true });
    const now = list.querySelector("[aria-pressed=true]");
    if (now) list.scrollTop = now.offsetTop - list.offsetTop - 80;
  }
  function fillJobs() {
    const i = tools.item();
    const found = search(i.jobs, find.value);
    const sign = `${i.value} ${i.job?.id} ${find.value}`;
    if (shown === sign) return;
    shown = sign;
    list.replaceChildren(...[...Map.groupBy(found, (j) => j.group ?? "")].map(([group, all]) => el("div", {}, group && el("span", { class: "note" }, group),
      el("div", { class: "options" }, all.map((j) => el("button", { class: "option", "aria-pressed": String(j.id === i.job?.id), onclick: () => { tools.item().set(j.id); show(false); } }, j.label))))));
    if (!found.length) list.append(el("p", { class: "note" }, "Nothing with that name."));
  }
  return { node, update: (i) => {
    const sign = i.keys.map((k) => k.label).join("\n");
    if (which.sign !== sign) {
      which.sign = sign;
      which.replaceChildren(new Option("Choose a key", ""), ...[...Map.groupBy(i.keys, (k) => k.group ?? "")].flatMap(([group, keys]) => {
        const all = keys.map((k) => new Option(k.label, k.id));
        return group ? [el("optgroup", { label: group }, all)] : all;
      }));
      which.firstChild.disabled = true;
    }
    which.value = i.value ?? "";
    const none = i.value === null;
    node.classList.toggle("none", none);
    cap.textContent = none ? "" : i.name;
    cap.classList.toggle("long", (i.name ?? "").length > 3);
    label.textContent = none ? "No key chosen" : i.label;
    job.hidden = none;
    job.textContent = i.job?.label ?? "";
    job.disabled = !!i.disabled;
    if ((none || i.disabled) && open) show(false);
    else if (open) fillJobs();
    holdRow.hidden = none || !i.hold;
    same(holds, i.hold ?? []);
    (i.hold ?? []).forEach((h, n) => {
      const b = holds.children[n] ?? holds.appendChild(el("button", { class: "option", onclick: () => tools.item().hold[n].run() }));
      b.textContent = h.label;
      b.disabled = !!(i.disabled || h.disabled);
      press(b, h.pressed);
    });
    hint.textContent = i.hint ?? "";
    hint.hidden = !i.hint;
    changed.hidden = !i.changed.length;
    same(changed, i.changed);
    i.changed.forEach((c, n) => {
      const b = changed.children[n] ?? changed.appendChild(el("button", { class: "option", onclick: () => tools.item().pick(tools.item().changed[n].id) }, el("b"), el("span")));
      b.firstChild.textContent = c.label;
      b.lastChild.textContent = c.job;
    });
  } };
});

// { value, action: { label, run } }: a fact with one thing to do about it
add("check", (_, tools) => {
  const value = el("b");
  const button = el("button", { class: "option", onclick: () => tools.item().action.run() });
  const base = row(tools, el("span", { class: "check" }, value, button));
  return { node: base.node, update: (i) => { base.update(i); value.textContent = i.value; button.textContent = i.action.label; button.disabled = !!i.action.disabled; } };
});

/** What a controller sends right now. Drawn by itself, up to 60 times a second, without the rest of the panel. */
export function live() {
  const stick = () => { const dot = svg("circle", { r: 9, fill: "var(--accent)" }); return { dot, node: svg("svg", { viewBox: "0 0 80 80", "aria-hidden": "true" }, svg("circle", { cx: 40, cy: 40, r: 38, fill: "var(--panel)" }), dot) }; };
  const [left, right] = [stick(), stick()];
  const text = el("span", { class: "label" });
  const chips = el("div", { class: "chips" });
  const node = el("div", { class: "inset live" }, el("div", { class: "sent" }, text, chips), left.node, right.node);
  const update = (input) => {
    node.classList.toggle("waiting", !input);
    text.textContent = input ? "Your computer receives" : "Press a button on the controller";
    for (const [s, at] of [[left, input?.left], [right, input?.right]]) {
      s.dot.setAttribute("cx", 40 + (at?.[0] ?? 0) * 0.26);
      s.dot.setAttribute("cy", 40 + (at?.[1] ?? 0) * 0.26);
    }
    const names = input?.held.length ? input.held : input ? ["Nothing"] : [];
    if (chips.sign !== names.join()) { chips.sign = names.join(); chips.replaceChildren(...names.map((n) => el("b", { class: input.held.length ? "chip on" : "chip" }, n))); }
  };
  update(null);
  return { node, update };
}
