// Working out the shape of a product takes most of a second of processor time, so the result
// is kept in the web view's own storage. It is only a copy: without it, everything is made again.
const files = new Map();
const text = (url) => files.get(url) ?? (files.set(url, fetch(url).then((r) => r.text())), files.get(url));
let turn = Promise.resolve();
let tape = null; // { at, list, fresh } while a model is being built

/** For shape.js: the mesh made at this point of an earlier build, or null. */
export function replay(mark) {
  const kept = tape?.list[tape.at];
  if (!kept || kept.mark !== mark) { if (tape) { tape.list.length = tape.at; tape.fresh = true; } return null; }
  tape.at++;
  return kept;
}
export function record(mesh) {
  if (tape) { tape.list.push(mesh); tape.at++; }
}

const done = (r) => new Promise((yes, no) => { r.onsuccess = () => yes(r.result); r.onerror = () => no(r.error); });
let opened;
function store(mode) {
  opened ??= (() => { const r = indexedDB.open("shapes", 1); r.onupgradeneeded = () => r.result.createObjectStore("shapes"); return done(r); })();
  return opened.then((db) => db.transaction("shapes", mode).objectStore("shapes"));
}
const MOST = 12;

/** Runs `make`, one model at a time, with the shapes of its last run when the code and `about` are the same. */
export function cached(sources, about, make) {
  const work = async () => {
    let key = null;
    let list = [];
    try {
      const bytes = new TextEncoder().encode([...(await Promise.all(sources.map(text))), about].join("\0"));
      const hash = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes));
      key = [...hash].map((b) => b.toString(16).padStart(2, "0")).join("");
      list = (await done((await store("readonly")).get(key)))?.list ?? [];
    } catch { /* No storage here: build it. */ }
    tape = { at: 0, list, fresh: false };
    let model;
    const mine = tape;
    try { model = await make(); } finally { tape = null; }
    if (key && mine.fresh) {
      store("readwrite").then(async (s) => {
        s.put({ at: Date.now(), list: mine.list }, key);
        const keys = await done(s.getAllKeys());
        if (keys.length > MOST) s.clear();
      }).catch(() => {});
    }
    return model;
  };
  const next = turn.then(work);
  turn = next.catch(() => {});
  return next;
}
