// A device turns while the pointer is on its card, as in the app. The thirteen views load at the first touch of the pointer.
const calm = matchMedia("(prefers-reduced-motion: reduce)");
function wire(root) {
  for (const pic of root.querySelectorAll(".pic")) {
    const box = pic.closest(".card, .stage"), last = 12, mid = last / 2;
    let over, at = mid, to = mid, busy = false;
    const step = () => {
      at += (to - at) * 0.22;
      if (Math.abs(to - at) < 0.05) at = to;
      if (over) over.style.backgroundPositionX = `${(Math.round(at) / last) * 100}%`;
      // At rest the sharper still picture is back.
      if (at === mid && to === mid) pic.classList.remove("turning");
      busy = at !== to;
      if (busy) requestAnimationFrame(step);
    };
    const go = (n) => { to = n; if (!busy) { busy = true; requestAnimationFrame(step); } };
    const load = () => {
      if (over) return;
      const image = new Image();
      over = document.createElement("i");
      image.onload = () => { over.style.backgroundImage = `url(${pic.dataset.turn})`; pic.append(over); pic.classList.add("ready"); };
      image.src = pic.dataset.turn;
    };
    // Where it is now, and to start from where another picture of the same device was.
    pic.turned = () => at;
    pic.from = (n) => { load(); if (n === mid || !pic.classList.contains("ready")) return; at = n; over.style.backgroundPositionX = `${(n / last) * 100}%`; pic.classList.add("turning"); go(mid); };
    pic.load = load;
    box.addEventListener("pointermove", (e) => {
      if (e.pointerType !== "mouse" || calm.matches) return;
      load();
      if (!pic.classList.contains("ready")) return;
      pic.classList.add("turning");
      const r = box.getBoundingClientRect();
      go(Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * last);
    });
    box.addEventListener("pointerleave", () => { if (over) go(mid); });
  }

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
const cardOf = (page, path) => [...page.querySelectorAll("a.card")].find((a) => a.pathname === path);
const seen = (el) => { const r = el?.getBoundingClientRect(); return r && r.width && r.bottom > 0 && r.top < innerHeight ? r : undefined; };

/** The big page `over` grows out of the card, or shrinks into it. */
async function morph(over, card, open) {
  const r = seen(card), all = [], pic = over.querySelector(".stage .pic");
  const play = (el, frames, more) => { if (el) all.push(el.animate(frames, { duration: LONG, easing: EASE, fill: "both", ...more, ...(open ? {} : { direction: "reverse" }) })); };
  if (r) {
    const small = card.querySelector(".pic"), a = small.getBoundingClientRect(), b = pic.getBoundingClientRect(), k = a.width / b.width;
    // The words fade before the page shrinks, and come once it is open.
    const wait = open ? 0 : 160, round = getComputedStyle(card).borderRadius;
    play(over, { clipPath: [`inset(${r.top}px ${over.clientWidth - r.right}px ${over.clientHeight - r.bottom}px ${r.left}px round ${round})`, "inset(0px 0px 0px 0px round 0px)"] }, { delay: wait });
    play(pic, { transform: [`translate(${a.left + a.width / 2 - b.left - b.width / 2}px, ${a.top + a.height / 2 - b.top - b.height / 2}px) scale(${k})`, "none"] }, { delay: wait });
    // The name on the card.
    const name = card.querySelector("b"), n = name.getBoundingClientRect(), label = name.cloneNode(true);
    Object.assign(label.style, { left: `${n.left}px`, top: `${n.top + over.scrollTop}px`, width: `${n.width}px`, fontSize: getComputedStyle(name).fontSize });
    over.append(label);
    play(label, { opacity: [1, 0] }, { duration: 160, delay: open ? 0 : LONG });
    if (open) pic.from(small.turned()); else small.from(pic.turned());
    all.done = () => label.remove();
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
  const old = now, card = cardOf(open ? old.page : next.page, (open ? next : old).path);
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
  const at = open ? next.page.querySelector("h1") : card;
  if (at) { if (open) at.tabIndex = -1; at.focus({ preventScroll: true }); }
}
const turn = (work) => {
  document.querySelector(".over")?.getAnimations({ subtree: true }).forEach((a) => a.finish());
  waiting++;
  const go = () => { waiting--; return work(); };
  running = running.then(go, go);
};

const ours = (e) => { const a = e.target.closest?.("a.card"); return a?.origin === location.origin && !calm.matches ? a : undefined; };
for (const on of ["pointerover", "pointerdown", "focusin"]) document.addEventListener(on, (e) => {
  const a = ours(e);
  if (a) get(a.pathname).then((p) => p.page.querySelector(".stage .pic")?.load(), () => {});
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
