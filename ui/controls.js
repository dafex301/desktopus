// The settings panel is drawn from data: a list of items, each { id, type, ... }.
// Drawing again updates the controls that are already there, so a slider being
// dragged and the keyboard focus survive. docs/interface.md lists every type.
import { el } from "./dom.js";

const TYPES = new Map();
/**
 * Adds a type. make(item, tools) returns { node, update(item) }. Handlers must use
 * tools.item(), which is always the newest version of the item. tools.list(node)
 * gives a function that draws nested items into `node`.
 */
export const add = (type, make) => TYPES.set(type, make);

/** Draws `items` into `node`. Call again with new items to bring it up to date. */
export function draw(node, items, extra = {}) {
  const old = (node.controls ??= new Map());
  const next = new Map();
  let at = 0;
  for (const item of items.flat().filter(Boolean)) {
    if (next.has(item.id)) throw new Error(`Two items are called ${item.id}`);
    let c = old.get(item.id);
    if (c?.type !== item.type) {
      const make = TYPES.get(item.type);
      if (!make) throw new Error(`Unknown control ${item.type}`);
      c = { type: item.type, item };
      const made = make(item, { item: () => c.item, list: (n) => (inner) => draw(n, inner, extra), pick: (id) => extra.pick?.(id) });
      Object.assign(c, made);
      c.node.dataset.item = item.id;
    }
    c.item = item;
    next.set(item.id, c);
    // Moving a node drops its focus, so only move what is out of place.
    if (node.children[at] !== c.node) node.insertBefore(c.node, node.children[at] ?? null);
    at++;
    c.update(item);
    c.node.classList.toggle("off", !!item.disabled);
    const n = extra.numbers?.get(item.id);
    const badge = c.node.querySelector(":scope > .row-head .number, :scope > .number");
    if (badge) {
      badge.hidden = !n;
      badge.textContent = n ?? "";
      badge.setAttribute("aria-pressed", String(extra.picked === item.id));
      badge.setAttribute("aria-label", `Show ${item.label} on the device`);
    }
    c.node.classList.toggle("picked", !!n && extra.picked === item.id);
  }
  for (const [id, c] of old) if (next.get(id) !== c) { c.close?.(); c.node.remove(); }
  node.controls = next;
}

const put = (node, props) => { for (const [k, v] of Object.entries(props)) if (node[k] !== v) node[k] = v; };
/** Label on the left, value or control on the right, small print under it. */
export function row(tools, right) {
  const label = el("span", { class: "label" });
  const number = el("button", { class: "number", hidden: true, onclick: () => tools.pick(tools.item().id) });
  const note = el("p", { class: "note", role: "status" });
  const head = el("div", { class: "row-head" }, number, label, right);
  const node = el("div", { class: "item" }, head, note);
  return { node, head, note, update: (i) => { put(label, { textContent: i.label ?? "" }); put(note, { textContent: i.note ?? "", hidden: !i.note }); head.hidden = !i.label && !right; } };
}
/** The part of a slider before the thumb is filled. */
export function fill(input) {
  const [min, max] = [Number(input.min), Number(input.max)];
  input.style.setProperty("--fill", `${max > min ? ((input.value - min) / (max - min)) * 100 : 0}%`);
}
const shown = (i, v) => (i.show ? i.show(v) : `${i.signed && v > 0 ? "+" : ""}${v}${i.unit ? (i.unit === "%" || i.unit === "°" ? i.unit : ` ${i.unit}`) : ""}`);

// { value, min, max, step, unit | show(v), set(v) while moving, commit(v) when let go }
add("slider", (_, tools) => {
  const value = el("output", {});
  const base = row(tools, value);
  let held = false;
  const input = el("input", { type: "range",
    oninput: () => { const v = Number(input.value); held = true; say(v); tools.item().set?.(v); },
    onchange: () => { held = false; tools.item().commit?.(Number(input.value)); } });
  const say = (v) => { value.textContent = shown(tools.item(), v); input.setAttribute("aria-valuetext", value.textContent); fill(input); };
  base.head.after(input);
  return { node: base.node, update: (i) => {
    base.update(i);
    put(input, { min: String(i.min), max: String(i.max), step: String(i.step ?? 1), disabled: !!i.disabled, ariaLabel: i.label });
    if (!held) { input.value = i.value; say(i.value); }
  } };
});

function options(box, i, pick) {
  const same = box.children.length === i.options.length && [...box.children].every((b, n) => b.option === i.options[n].id);
  if (!same) box.replaceChildren(...i.options.map((o) => Object.assign(el("button", { class: "option", onclick: () => pick(o.id) }), { option: o.id })));
  i.options.forEach((o, n) => {
    const b = box.children[n];
    put(b, { textContent: o.label, disabled: !!(i.disabled || o.disabled), title: o.note ?? "" });
    b.setAttribute("aria-pressed", String(o.id === i.value));
  });
}
// { value, options: [{ id, label, note?, disabled? }], set(id) }
add("segmented", (_, tools) => {
  const base = row(tools);
  const box = el("div", { class: "options", role: "group" });
  base.head.after(box);
  return { node: base.node, update: (i) => { base.update(i); box.ariaLabel = i.label ?? ""; options(box, i, (id) => tools.item().set(id)); } };
});

/** Fills a select, and only touches it when the choices changed. */
export function choices(select, i) {
  const sign = JSON.stringify(i.options.map((o) => [o.id, o.label, o.group]));
  if (select.sign !== sign) {
    select.sign = sign;
    select.replaceChildren(...[...Map.groupBy(i.options, (o) => o.group ?? "")].flatMap(([group, list]) => {
      const all = list.map((o) => new Option(o.label, String(o.id)));
      return group ? [el("optgroup", { label: group }, all)] : all;
    }));
  }
  put(select, { value: String(i.value), disabled: !!i.disabled });
  select.pick = () => i.options.find((o) => String(o.id) === select.value)?.id;
}
// { value, options: [{ id, label, group? }], set(id) }: a menu on the right of its row
const menu = (_, tools) => {
  const select = el("select", { onchange: () => tools.item().set(select.pick()) });
  const base = row(tools, select);
  const more = el("div", { class: "items", hidden: true });
  const inner = tools.list(more);
  base.note.before(more);
  return { node: base.node, update: (i) => {
    base.update(i);
    choices(select, i);
    select.ariaLabel = i.label;
    more.hidden = !i.items?.length;
    inner(i.items ?? []);
  } };
};
add("select", menu);
// The same with a number that belongs to a part of the model. `items` go under it.
add("mapping", (i, tools) => { const c = menu(i, tools); c.node.classList.add("mapping"); return c; });

// { value, set(on) }
add("toggle", (_, tools) => {
  const input = el("input", { type: "checkbox", class: "switch", role: "switch", onchange: () => tools.item().set(input.checked) });
  const base = row(tools, input);
  return { node: base.node, update: (i) => { base.update(i); put(input, { checked: !!i.value, disabled: !!i.disabled, ariaLabel: i.label }); } };
});

export const LIGHTS = ["#ff3b30", "#ff9500", "#ffd60a", "#34c759", "#32d5e6", "#2f6bff", "#a55bff", "#ff4fa3", "#ffffff"];
// { value, palette?, set(hex) }: dots, and a last one for any colour
add("lightColor", (_, tools) => {
  const base = row(tools);
  const own = el("input", { type: "color", class: "dot-any", ariaLabel: "Another color", title: "Another color", onchange: () => tools.item().set(own.value) });
  const box = el("div", { class: "dots", role: "group" });
  base.head.after(box);
  return { node: base.node, update: (i) => {
    base.update(i);
    const palette = i.palette ?? LIGHTS;
    if (box.children.length !== palette.length + 1) box.replaceChildren(...palette.map((c) => el("button", { class: "dot", ariaLabel: c, title: c, onclick: () => tools.item().set(c) })), el("label", { class: "any" }, own));
    palette.forEach((c, n) => { const b = box.children[n]; b.style.setProperty("--dot", c); b.disabled = !!i.disabled; b.setAttribute("aria-pressed", String(c.toLowerCase() === i.value?.toLowerCase())); });
    const other = i.value && !palette.some((c) => c.toLowerCase() === i.value.toLowerCase());
    put(own, { value: i.value ?? "#ffffff", disabled: !!i.disabled });
    own.parentNode.classList.toggle("on", !!other);
    own.parentNode.style.setProperty("--dot", other ? i.value : "transparent");
  } };
});

// { value, options: [{ id, label, note?, swatch: css background }], set(id) }: ready-made looks as small cards
add("looks", (_, tools) => {
  const base = row(tools);
  const box = el("div", { class: "looks", role: "group" });
  base.head.after(box);
  return { node: base.node, update: (i) => {
    base.update(i);
    box.ariaLabel = i.label ?? "";
    const sign = JSON.stringify(i.options);
    if (box.sign !== sign) {
      box.sign = sign;
      box.replaceChildren(...i.options.map((o) => {
        const swatch = el("i");
        swatch.style.background = o.swatch ?? "var(--line)";
        return Object.assign(el("button", { class: "look", onclick: () => tools.item().set(o.id) }, swatch, el("b", {}, o.label), o.note && el("span", {}, o.note)), { option: o.id });
      }));
    }
    for (const b of box.children) { b.disabled = !!i.disabled; b.setAttribute("aria-pressed", String(b.option === i.value)); }
  } };
});

// { actions: [{ id?, label, run(), primary?, disabled? }] }
add("actions", (_, tools) => {
  const base = row(tools);
  const box = el("div", { class: "options" });
  base.head.after(box);
  return { node: base.node, update: (i) => {
    base.update(i);
    const all = i.actions.filter(Boolean);
    while (box.children.length > all.length) box.lastChild.remove();
    all.forEach((a, n) => {
      const b = box.children[n] ?? box.appendChild(el("button", { onclick: () => tools.item().actions.filter(Boolean)[n].run() }));
      put(b, { textContent: a.label, disabled: !!(i.disabled || a.disabled), className: a.primary ? "option primary" : "option" });
      if (a.pressed !== undefined) b.setAttribute("aria-pressed", String(a.pressed));
      else b.removeAttribute("aria-pressed");
    });
  } };
});

// { value, placeholder?, kind?: "text" | "password" | "number", action: { label, run(text) } }
add("entry", (_, tools) => {
  const input = el("input", { type: "text", onkeydown: (e) => { if (e.key === "Enter") go(); } });
  const button = el("button", { class: "option", onclick: () => go() });
  const go = () => { const text = input.value.trim(); if (!text) return input.focus(); if (input.type === "password") input.value = ""; tools.item().action.run(text); };
  const base = row(tools);
  base.head.after(el("div", { class: "entry" }, input, button));
  let given;
  return { node: base.node, update: (i) => {
    base.update(i);
    put(input, { type: i.kind ?? "text", placeholder: i.placeholder ?? "", maxLength: i.most ?? 60, disabled: !!i.disabled, ariaLabel: i.label || i.placeholder });
    if (i.value !== given) { given = i.value; input.value = i.value ?? ""; }
    put(button, { textContent: i.action?.label ?? "", disabled: !!i.disabled, hidden: !i.action });
  } };
});

// { accept, action: "Open a .cube file", run(file) }
add("file", (_, tools) => {
  const input = el("input", { type: "file", class: "hidden-file", onchange: () => { const f = input.files[0]; input.value = ""; if (f) tools.item().run(f); } });
  const name = el("span");
  const base = row(tools);
  base.head.after(el("label", { class: "option file" }, input, name));
  return { node: base.node, update: (i) => { base.update(i); put(input, { accept: i.accept ?? "", disabled: !!i.disabled }); name.textContent = i.action; } };
});

// { value: "text on the right" }
add("text", (_, tools) => { const value = el("b"); const base = row(tools, value); return { node: base.node, update: (i) => { base.update(i); value.textContent = i.value ?? ""; } }; });
// { text, tone?: "warn" }: a sentence between settings. Use few.
add("note", () => { const node = el("p", { class: "note alone" }); return { node, update: (i) => { node.textContent = i.text; node.classList.toggle("warn", i.tone === "warn"); } }; });
// { label, items }: seldom used settings, closed until asked for. `items` may be a function, called only while it is open.
add("fold", (i, tools) => {
  const box = el("div", { class: "items" });
  const inner = tools.list(box);
  const fillIn = () => { const { items } = tools.item(); if (node.open) inner(typeof items === "function" ? items() : items); };
  const name = el("summary");
  const node = el("details", { class: "fold", open: !!i.open, ontoggle: () => fillIn() }, name, box);
  return { node, update: (now) => { name.textContent = now.label; if (now === tools.item()) fillIn(); } };
});
// { node }: something a page draws and updates itself, such as the camera picture
add("node", (i) => { const node = el("div", { class: "item" }, i.node); return { node, update: (now) => { if (node.firstChild !== now.node) node.replaceChildren(now.node); } }; });
