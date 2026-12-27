// A device turns while the pointer is on its card, as in the app. The thirteen views load at the first touch of the pointer.
const calm = matchMedia("(prefers-reduced-motion: reduce)");
for (const pic of document.querySelectorAll(".pic")) {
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
  box.addEventListener("pointermove", (e) => {
    if (e.pointerType !== "mouse" || calm.matches) return;
    if (!over) {
      const image = new Image();
      over = document.createElement("i");
      image.onload = () => { over.style.backgroundImage = `url(${pic.dataset.turn})`; pic.append(over); pic.classList.add("ready"); };
      image.src = pic.dataset.turn;
    }
    if (!pic.classList.contains("ready")) return;
    pic.classList.add("turning");
    const r = box.getBoundingClientRect();
    go(Math.max(0, Math.min(1, (e.clientX - r.left) / r.width)) * last);
  });
  box.addEventListener("pointerleave", () => { if (over) go(mid); });
}

const search = document.getElementById("search");
if (search) {
  const rows = [...document.querySelectorAll("table.all tbody tr")].map((row) => [row, row.textContent.toLowerCase()]);
  const q = document.getElementById("q"), found = document.getElementById("found"), none = document.getElementById("none");
  const look = () => {
    const words = q.value.toLowerCase().split(/\s+/).filter(Boolean);
    let n = 0;
    for (const [row, text] of rows) { row.hidden = !words.every((w) => text.includes(w)); if (!row.hidden) n++; }
    found.textContent = words.length ? `${n} found` : "";
    none.hidden = n > 0;
    document.querySelector("table.all").hidden = !n;
  };
  q.value = new URLSearchParams(location.search).get("q") ?? "";
  q.addEventListener("input", look);
  search.addEventListener("submit", (e) => e.preventDefault());
  look();
  if (q.value) search.scrollIntoView();
}
