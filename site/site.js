// Without 3D the still pictures stay, and everything else works as well.
const calm = matchMedia("(prefers-reduced-motion: reduce)"), hovers = matchMedia("(hover: hover)");
const address = document.currentScript.dataset.live;
let live = null, loading;
const load3d = () => (loading ??= import(address).then((m) => (live = m), (e) => { console.warn("3D:", e); return null; }));
const idle = (f) => (window.requestIdleCallback ? requestIdleCallback(f, { timeout: 1500 }) : setTimeout(f, 300));

function wire(root) {
  // A device turns with the pointer on its card, as in the app.
  for (const card of root.querySelectorAll("a.card")) {
    const pic = card.querySelector(".pic");
    if (!pic) continue;
    card.addEventListener("pointermove", (e) => {
      if (e.pointerType !== "mouse" || calm.matches || card.closest(".over")) return;
      const r = card.getBoundingClientRect(), x = ((e.clientX - r.left) / r.width) * 2 - 1, y = ((e.clientY - r.top) / r.height) * 2 - 1;
      card.over = true;
      load3d().then((l) => { if (l && card.over) { l.taken(pic); l.aim(pic, -x * 0.75, -y * 0.25); } });
    });
    card.addEventListener("pointerleave", () => { card.over = false; live?.home(pic); });
  }
  // On its own page it can be dragged all the way round.
  const stage = root.querySelector(".stage"), pic = stage?.querySelector(".pic");
  if (stage) {
    let grab;
    stage.addEventListener("pointerdown", (e) => {
      if (e.button || !live) return;
      live.taken(pic);
      const [x, y] = live.angle(pic);
      grab = { x: e.clientX, y: e.clientY, from: [x, y] };
      stage.setPointerCapture(e.pointerId);
      stage.classList.add("held");
    });
    stage.addEventListener("pointermove", (e) => {
      if (grab) live.aim(pic, grab.from[0] - ((e.clientX - grab.x) * 7) / stage.clientWidth, Math.max(-0.9, Math.min(0.6, grab.from[1] - ((e.clientY - grab.y) * 5) / stage.clientWidth)));
    });
    const drop = () => { grab = null; stage.classList.remove("held"); };
    stage.addEventListener("pointerup", drop);
    stage.addEventListener("pointercancel", drop);
  }

  for (const b of root.querySelectorAll("[data-copy]")) b.addEventListener("click", async () => {
    const text = root.querySelector(`#${b.dataset.copy}`), said = b.parentElement.querySelector("[role=status]");
    try { await navigator.clipboard.writeText(text.textContent); said.textContent = "Copied. Paste it to your AI assistant."; }
    // Not allowed to: then it is one key away.
    catch { getSelection().selectAllChildren(text); said.textContent = "Selected. Copy it with Ctrl+C, or Cmd+C on a Mac."; }
  });

  const search = root.querySelector("#search");
  if (search) {
    const rows = [...root.querySelectorAll("table.all tbody tr")].map((row) => [row, row.textContent.toLowerCase()]);
    const q = root.querySelector("#q"), found = root.querySelector("#found"), none = root.querySelector("#none");
    const look = () => {
      const words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
      let n = 0;
      for (const [row, text] of rows) { row.hidden = !words.every((w) => text.includes(w)); if (!row.hidden) n++; }
      found.textContent = words.length ? `${n} found` : "";
      none.hidden = n > 0;
      root.querySelector("table.all").hidden = !n;
    };
    q.value = new URLSearchParams(location.search).get("q") ?? "";
    q.addEventListener("input", look);
    search.addEventListener("submit", (e) => e.preventDefault());
    look();
    if (q.value) search.scrollIntoView();
  }
}
wire(document);

/** Brings the page on screen to life, once it stands still. */
async function wake() {
  if (navigator.connection?.saveData) return;
  const page = document.querySelector(".page"), stage = page.querySelector(".stage .pic"), cards = [...page.querySelectorAll("a.card .pic")];
  if (!stage && !cards.length) return;
  const l = await load3d();
  if (!l || !page.isConnected) return;
  if (stage) { if (!stage.classList.contains("live")) l.greet(stage); return; }
  l.greet(cards.find((p) => { const r = p.getBoundingClientRect(); return r.top >= 0 && r.bottom < innerHeight; }) ?? cards[0]);
  // The shapes that take a moment, so that they are there when the pointer comes.
  if (hovers.matches) for (const p of cards.slice(0, 3)) await l.prepare(p.dataset.look);
}
addEventListener("load", () => idle(wake));
// Without a pointer, the card in the middle looks around when the page stops moving.
let still, seenLast;
addEventListener("scroll", () => {
  if (hovers.matches) return;
  clearTimeout(still);
  still = setTimeout(() => {
    const far = (p) => { const r = p.getBoundingClientRect(); return Math.abs(r.top + r.height / 2 - innerHeight / 2); };
    const pic = [...document.querySelectorAll("a.card .pic")].sort((a, b) => far(a) - far(b))[0];
    if (!live || !pic || pic === seenLast || far(pic) > innerHeight / 3 || document.querySelector(".over")) return;
    seenLast = pic;
    live.greet(pic);
  }, 220);
}, { passive: true });

// A card opens as in the app: its colour grows over the whole window, its device moves to its new place, then the words come.
// Going back is the same the other way round. The links stay links, for everyone without this script or with calm motion.
const pages = new Map(), EASE = "cubic-bezier(.65, 0, .35, 1)", LONG = 560;
let now = { path: location.pathname, page: document.querySelector(".page"), title: document.title, y: 0 }, running = Promise.resolve(), waiting = 0;
pages.set(now.path, Promise.resolve(now));

function get(path) {
  if (!pages.has(path)) {
    const p = fetch(path).then((r) => { if (!r.ok) throw r; return r.text(); }).then((text) => {
      const doc = new DOMParser().parseFromString(text, "text/html"), page = document.adoptNode(doc.querySelector(".page"));
      wire(page);
      return { path, page, title: doc.title, y: 0 };
    });
    p.catch(() => pages.delete(path));
    pages.set(path, p);
  }
  return pages.get(path);
}
// A card, a line of the list or the name of a brand: each opens its page out of itself.
const DOORS = "a.card, .all a, .brands a";
const doorOf = (page, path) => [...page.querySelectorAll(DOORS)].find((a) => a.pathname === path && !a.closest("[hidden]"));
const seen = (el) => { const r = el?.getBoundingClientRect(); return r && r.width && r.bottom > 0 && r.top < innerHeight ? r : undefined; };

/** The big page `over` grows out of the card, or shrinks into it. */
async function morph(over, door, open) {
  const card = door?.closest("tr") ?? door, r = seen(card), all = [], pic = over.querySelector(".stage .pic");
  const play = (el, frames, more) => { if (el) all.push(el.animate(frames, { duration: LONG, easing: EASE, fill: "both", ...more, ...(open ? {} : { direction: "reverse" }) })); };
  if (r) {
    // The words fade before the page shrinks, and come once it is open.
    const wait = open ? 0 : 160, small = card.querySelector(".pic"), name = card.querySelector("b"), round = small ? getComputedStyle(card).borderRadius : "14px";
    play(over, { clipPath: [`inset(${r.top}px ${over.clientWidth - r.right}px ${over.clientHeight - r.bottom}px ${r.left}px round ${round})`, "inset(0px 0px 0px 0px round 0px)"] }, { delay: wait });
    if (small) {
      const a = small.getBoundingClientRect(), b = pic.getBoundingClientRect();
      play(pic, { transform: [`translate(${a.left + a.width / 2 - b.left - b.width / 2}px, ${a.top + a.height / 2 - b.top - b.height / 2}px) scale(${a.width / b.width})`, "none"] }, { delay: wait });
      // The turn of the card goes on in the big picture.
      if (open) live?.follow(pic, small); else live?.home(pic);
      const n = name.getBoundingClientRect(), label = name.cloneNode(true);
      Object.assign(label.style, { left: `${n.left}px`, top: `${n.top + over.scrollTop}px`, width: `${n.width}px`, fontSize: getComputedStyle(name).fontSize });
      over.append(label);
      play(label, { opacity: [1, 0] }, { duration: 160, delay: open ? 0 : LONG });
      all.done = () => label.remove();
    } else {
      play(pic, { opacity: [0, 1], transform: ["scale(.8)", "none"] }, open ? { duration: 420, delay: 200 } : { duration: 240 });
      // The colour itself comes out of the line, which has none.
      play(over, { opacity: [0, 1] }, { duration: 140, delay: open ? 0 : LONG + 20 });
    }
  } else play(over, { opacity: [0, 1] }, { duration: 240 });
  const soon = open ? { delay: r ? LONG - 120 : 0, duration: 350, easing: "cubic-bezier(.2, .7, .3, 1)" } : { duration: 200 };
  if (r) {
    play(over.querySelector(".facts"), { opacity: [0, 1], transform: ["translateX(40px)", "none"] }, soon);
    for (const el of over.querySelectorAll(".crumbs, main > section, footer")) play(el, { opacity: [0, 1] }, soon);
    if (!open) over.animate({ backgroundColor: [getComputedStyle(document.body).backgroundColor, getComputedStyle(over).backgroundColor] }, { duration: 200 });
  }
  // Somebody already wants to be elsewhere.
  if (waiting) all.forEach((a) => a.finish());
  await Promise.all(all.map((a) => a.finished));
  all.done?.();
  return () => all.forEach((a) => a.cancel());
}

const jump = (y) => scrollTo({ top: y, behavior: "instant" });
async function show(next, open) {
  if (next === now) return;
  const old = now, card = doorOf(open ? old.page : next.page, (open ? next : old).path);
  if (open) {
    next.page.classList.add("over");
    document.body.append(next.page);
    next.page.scrollTop = 0;
    const end = await morph(next.page, card, true);
    old.page.remove();
    next.page.classList.remove("over");
    jump(0);
    end();
  } else {
    const y = scrollY;
    old.page.classList.add("over");
    old.page.before(next.page);
    old.page.scrollTop = y;
    jump(next.y);
    const end = await morph(old.page, card, false);
    old.page.remove();
    old.page.classList.remove("over");
    end();
  }
  now = next;
  document.title = next.title;
  idle(wake);
  const at = open ? next.page.querySelector("h1") : card;
  if (at) { if (open) at.tabIndex = -1; at.focus({ preventScroll: true }); }
}
const turn = (work) => {
  document.querySelector(".over")?.getAnimations({ subtree: true }).forEach((a) => a.finish());
  waiting++;
  const go = () => { waiting--; return work(); };
  running = running.then(go, go);
};

const ours = (e) => { const a = e.target.closest?.(DOORS); return a?.origin === location.origin && a.pathname !== location.pathname && !calm.matches ? a : undefined; };
for (const on of ["pointerover", "pointerdown", "focusin"]) document.addEventListener(on, (e) => {
  const a = ours(e);
  if (a) get(a.pathname).catch(() => {});
});
document.addEventListener("click", (e) => {
  if (e.defaultPrevented || e.button || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey) return;
  // The way back to where this page came from.
  const up = e.target.closest?.(".crumbs a, .logo");
  if (up && history.state?.from === up.pathname && !calm.matches) { e.preventDefault(); history.back(); return; }
  const a = ours(e);
  if (!a) return;
  e.preventDefault();
  turn(async () => {
    const to = a.pathname;
    if (!a.isConnected) return;
    let next;
    try { next = await get(to); } catch { location.href = to; return; }
    now.y = scrollY;
    history.scrollRestoration = "manual";
    history.pushState({ from: now.path, n: (history.state?.n ?? 0) + 1 }, "", to);
    n = history.state.n;
    await show(next, true);
  });
});
let n = history.state?.n ?? 0;
addEventListener("popstate", () => turn(async () => {
  const to = location.pathname, m = history.state?.n ?? 0, open = m > n;
  n = m;
  if (to === now.path) return;
  if (open) now.y = scrollY;
  let next;
  try { next = await get(to); } catch { location.reload(); return; }
  if (calm.matches) { now.page.replaceWith(next.page); now = next; document.title = next.title; jump(open ? 0 : next.y); return; }
  await show(next, open);
}));
addEventListener("keydown", (e) => { if (e.key === "Escape" && history.state?.from && !document.querySelector(".over")) history.back(); });
