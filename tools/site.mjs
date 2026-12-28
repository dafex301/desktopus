// Makes the website and docs/tested-devices.md from the same data, so that they always say the same.
//   node tools/site.mjs           the website, in dist/site
//   node tools/site.mjs --docs    docs/tested-devices.md
//   node tools/site.mjs --serve   the website on http://localhost:4173/desktopus/
import fs from "node:fs";
import crypto from "node:crypto";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { load } from "../ui/view3d/model.js";

const root = fileURLToPath(new URL("../", import.meta.url));
const read = (f) => fs.readFileSync(path.join(root, f), "utf8").replaceAll("\r\n", "\n");
const HOST = "https://dafex301.github.io", P = "/desktopus/", REPO = "https://github.com/dafex301/desktopus";
const GET = `${REPO}/releases/latest/download/`;

const LEVELS = {
  works: { word: "Works", long: "Changing its settings was tested on a real one" },
  reads: { word: "Reading works", long: "Reading was tested on a real one, changing was not" },
  seen: { word: "Recognised", long: "It shows up, its settings were not tested" },
  live: { word: "Live view", long: "Shows buttons and sticks, has no settings to change" },
  built: { word: "Not tested", long: "Built from public research, waits for someone who owns one" },
  perihub: { word: "Tested by PeriHub", long: "Its driver was tested on a real one by the PeriHub project, not yet in Desktopus" },
  experimental: { word: "Not tested", long: "Built from documentation. Desktopus asks before the first change" },
  "by memory": { word: "Not tested", long: "What works depends on the memory in the mouse" },
  "read only": { word: "Reads only", long: "Desktopus does not change anything on it" },
  closed: { word: "Not opened", long: "Known, but Desktopus does not open it" },
};

export function data() {
  const tested = JSON.parse(read("site/tested.json")).devices;
  const files = fs.readdirSync(path.join(root, "core/devices")).map((f) => JSON.parse(read(`core/devices/${f}`)));
  for (const d of files) {
    // Both places must say the same about a test.
    const t = tested.find((t) => t.id === d.id);
    const level = d.support.write_tested ? "works" : d.support.read_tested ? "reads" : undefined;
    if (t?.level !== level) throw new Error(`${d.id}: core/devices says ${level ?? "untested"}, site/tested.json says ${t?.level ?? "nothing"}`);
    if (d.support.untried?.length && !t.waits.length) throw new Error(`${d.id}: site/tested.json leaves out what nobody has tried`);
  }
  const ids = (d) => [...new Set(d.match.map((m) => `${m.vid}:${m.pid}`))];
  const own = tested.map((t) => ({ ...t, ids: ids(files.find((d) => d.id === t.id) ?? { match: [] }) }));
  const waiting = files.filter((d) => !tested.some((t) => t.id === d.id)).map((d) => {
    const live = d.family === "detect-only";
    const pad = /xbox/i.test(d.name) ? { color: "#5FA88A" } : { color: "#6E94DB" };
    return {
      id: d.id, maker: d.vendor, name: d.name, kind: d.kind, level: live ? "live" : "built", ...pad, picture: "controller", plain: true, ids: ids(d),
      connection: [...new Set(d.match.map((m) => m.connection).filter(Boolean))].join(", "),
      about: live ? "Desktopus shows what you press and how the sticks move, live. This controller keeps no settings that Desktopus can change."
        : "Support is built from what other open source projects found out. Nobody has tried it with Desktopus yet, so it asks before the first change.",
      works: [], waits: live ? ["The live view on a real one"] : ["Reading its settings", "Changing its settings"], know: d.notes ? [d.notes] : [],
    };
  });
  const table = read("docs/devices.md").split("# From PeriHub")[1].split("| Device | Kind |")[1].trim().split("\n").slice(2);
  const many = table.map((l) => {
    const [, name, kind, usb, windows, linux, changes] = l.split("|").map((c) => c.trim());
    return { name, kind, ids: usb.replaceAll("`", "").split(", "), level: windows === "supported" ? "perihub" : windows, linux: linux === "supported" ? "perihub" : linux, changes: changes === "yes", brand: name.startsWith("Cooler Master") ? "Cooler Master" : name.split(" ")[0] };
  });
  if (many.length < 400 || many.some((m) => !LEVELS[m.level] || !LEVELS[m.linux])) throw new Error("docs/devices.md has another form now");
  const brands = [...Map.groupBy(many, (m) => m.brand)].filter(([, l]) => l.length >= 3).map(([name, list]) => ({ name, list, slug: name.toLowerCase().replaceAll(" ", "-") })).sort((a, b) => b.list.length - a.list.length);
  return { own, waiting, many, brands };
}

const full = (d) => (d.maker ? `${d.maker} ${d.name}` : d.name);

export function docs({ own, waiting, many } = data()) {
  const row = (d) => `| [${full(d)}](${HOST}${P}devices/${d.id}/) | ${d.kind} | ${LEVELS[d.level].word} | ${d.works.join("<br>") || "-"} | ${d.waits.join("<br>")} | ${d.connection}, ${d.system} |\n`;
  return `# Tested devices

Devices that a person has used with Desktopus on a real desk. "Works" means that changing its settings was tested, "Reading works"
that only reading was. Nothing gets into this list because it should work.

| Device | Kind | State | Seen working | Not tried yet | Tested with |
|---|---|---|---|---|---|
${own.map(row).join("")}
## Tested by PeriHub

These drivers come from [PeriHub](https://github.com/hex-dump/perihub), whose people tested them on real devices. Nobody has tried them in Desktopus yet.

${many.filter((m) => m.level === "perihub").map((m) => `- ${m.name}${m.changes ? "" : " (nothing can be changed)"}\n`).join("")}
## Waiting for a tester

Do you own one of these? Try it and [tell us](${REPO}/issues/new/choose), also when it does not work.

${waiting.map((d) => `- ${full(d)}: ${d.level === "live" ? "live view of buttons and sticks" : "settings are built, but untested"}\n`).join("")}
All ${own.length + waiting.length + many.length} known devices with their USB ids are in [devices.md](devices.md), what each kind can do in [features.md](features.md).

Made from \`site/tested.json\`, like the website. Change it there, then run \`node tools/site.mjs --docs\`.
`;
}

// The colours of a card, as in native/kit/src/theme.rs.
const mix = (a, b, t) => "#" + [1, 3, 5].map((i) => { const [x, y] = [a, b].map((c) => parseInt(c.slice(i, i + 2), 16)); return Math.round(x + (y - x) * t).toString(16).padStart(2, "0"); }).join("");
const tint = (c) => `--tint:light-dark(${mix(c, "#FFFFFF", 0.66)},${mix(c, "#0F1115", 0.72)})`;
const h = (s) => String(s).replace(/[&<>"]/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" })[c]);
const list = (l, cls = "") => `<ul${cls && ` class="${cls}"`}>${l.map((t) => `<li>${h(t)}</li>`).join("")}</ul>`;
const badge = (level) => `<span class="state ${level.replace(" ", "-")}" title="${h(LEVELS[level].long)}">${LEVELS[level].word}</span>`;

// ---- the 3D models ----

const hash = (...parts) => { const s = crypto.createHash("sha256"); for (const p of parts) s.update(p); return s.digest("hex").slice(0, 10); };
/** What ui/view3d needs to know about each device, worked out here: name of the picture -> look. */
const looks = await (async () => {
  const model = (id) => JSON.parse(read(`ui/models/${id}.json`)), device = (id) => JSON.parse(read(`core/devices/${id}.json`));
  const all = {
    "wobkey-rainy-75": ["keyboard", { keys: device("wobkey-rainy-75").keyboard.keys.map((k) => ({ ...k, h: k.h ?? 1 })) }], "vortexseries-ignix-f7": ["mouse"], "8bitdo-ultimate-2": ["controller", { labels: "nintendo", buttons: 22 }],
    "obsbot-meet-2": ["webcam"], "rode-nt-usb-mini": ["mic"], "focusrite-scarlett-solo-3": ["interface"], "aoc-24g4": ["monitor"], "aoc-u27g4xm": ["monitor"],
    mouse: ["mouse", { body: "#EE8062" }], keyboard: ["keyboard", { body: "#6E94DB" }], controller: ["controller", { body: "#E99AB5", labels: "xbox" }],
  };
  const out = new Map();
  for (const [name, [kind, about]] of Object.entries(all)) {
    const exact = name !== kind, m = exact ? await load(name, model, kind) : null;
    out.set(name, JSON.stringify({ key: name, kind, exact, model: m, choice: m ? Object.keys(m.finishes)[0] : "", body: "", ...about }));
  }
  return out;
})();
/** The code and data of the 3D view, in a folder whose name changes with them, so that no browser mixes old and new. */
const three = (() => {
  const files = new Map([["live.js", read("site/live.js")], ["vendor/three.js", read("ui/vendor/three.js")], ["vendor/three-LICENSE.txt", read("ui/vendor/three-LICENSE.txt")],
    // Marks of makers are only for the screen of a connected monitor in the app.
    ["brands.js", "export const MARKS = {};\n"]]);
  for (const f of ["world", "generic", "legend", "shape", "parts", "mouse", "pad", "keyboard", "desk", "cache", "frame"]) files.set(`view3d/${f}.js`, read(`ui/view3d/${f}.js`));
  for (const [name, text] of looks) files.set(`looks/${name}.json`, text);
  return { at: `3d-${hash(...files.values())}/`, files };
})();
const STYLE = `style.css?${hash(read("site/style.css"))}`, SCRIPT = `site.js?${hash(read("site/site.js"))}`;

// Each system has its mark on its button.
const ICONS = JSON.parse(read("site/icons.json"));
const os = (name) => `<svg class="os" viewBox="0 0 24 24" aria-hidden="true"><path d="${ICONS[name]}"/></svg>`;

function picture(d, first) {
  const alt = d.plain ? `A plain ${d.kind}, not this exact model` : `3D model of the ${full(d)}`;
  return `<span class="pic${d.wide ? " wide" : ""}" data-look="${d.picture}"><img src="${P}pictures/${d.picture}.webp" width="${d.wide ? 1000 : 640}" height="520" alt="${h(alt)}"${first ? "" : ' loading="lazy"'}></span>`;
}
const card = (d, i = 9) => `<a class="card${d.wide || d.broad ? " wide" : ""}" style="${tint(d.color)}" href="${P}devices/${d.id}/">${picture(d, i < 4)}<b>${h(d.maker)} ${h(d.name)}</b><span class="sub">${LEVELS[d.level].word}</span></a>`;

function page({ at, title, about, body, crumbs = [], more, color }) {
  const url = HOST + P + at;
  const ld = [more, crumbs.length && { "@context": "https://schema.org", "@type": "BreadcrumbList", itemListElement: crumbs.map(([name, to], i) => ({ "@type": "ListItem", position: i + 1, name, item: HOST + P + to })) }].filter(Boolean);
  return `<!doctype html>
<html lang="en">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>${h(title)}</title>
<meta name="description" content="${h(about)}">
<link rel="canonical" href="${url}">
<meta name="color-scheme" content="light dark">
<meta property="og:type" content="website">
<meta property="og:site_name" content="Desktopus">
<meta property="og:title" content="${h(title)}">
<meta property="og:description" content="${h(about)}">
<meta property="og:url" content="${url}">
<meta property="og:image" content="${HOST}${P}pictures/share.jpg">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="${P}desktopus.svg" type="image/svg+xml">
<link rel="preload" href="${P}fonts/onest-latin-wght-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="${P}${STYLE}">
<script src="${P}${SCRIPT}" data-live="${P}${three.at}live.js" defer></script>
${ld.map((l) => `<script type="application/ld+json">${JSON.stringify(l).replaceAll("<", "\\u003c")}</script>\n`).join("")}<div class="page"${color ? ` style="${tint(color)}"` : ""}>
<header>
<a class="logo" href="${P}"><img src="${P}desktopus.svg" width="34" height="34" alt="">Desktopus</a>
<nav><a href="${P}devices/">Devices</a><a href="${P}customize/">Customize</a><a href="${REPO}">GitHub</a><a class="get" href="${P}#download">Download</a></nav>
</header>
<main>
${crumbs.length > 1 ? `<nav class="crumbs" aria-label="You are here">${crumbs.map(([name, to], i) => (i < crumbs.length - 1 ? `<a href="${P}${to}">${h(name)}</a>` : `<span>${h(name)}</span>`)).join("")}</nav>\n` : ""}${body}
</main>
<footer>
<p>Desktopus is free and open source under the MIT licence. It is not affiliated with any device maker. Product names belong to their owners.</p>
<nav><a href="${P}devices/">All devices</a><a href="${P}customize/">Customize</a><a href="${REPO}/blob/main/docs/adding-a-device.md">Add a device</a><a href="${REPO}/blob/main/CHANGELOG.md">What is new</a><a href="${REPO}/blob/main/SECURITY.md">Security</a></nav>
</footer>
</div>
</html>
`;
}

const KINDS = [
  ["Mouse", "Buttons, DPI stages, polling rate, sleep time and battery"], ["Keyboard", "Every key on every layer, macros and lighting"],
  ["Controller", "Live view, button profiles, stick and trigger range, lights"], ["Monitor", "Brightness, contrast, colour, input, HDR and ready-made scenes"],
  ["Camera", "Colour looks through OBS Studio, exposure, focus, white balance"], ["Microphone", "Level, mute, noise suppression and other effects through OBS Studio"],
  ["Sound", "An equalizer with presets and a blind comparison, through Equalizer APO"],
];

function home({ own, waiting, many }) {
  const all = own.length + waiting.length + many.length;
  return page({
    at: "", title: "Desktopus: one open source app for your mouse, keyboard, controller and monitor",
    about: "Set up your mouse, keyboard, controller, monitors, camera and microphone in one small free app, instead of one heavy vendor app per brand. For Windows, Mac and Linux.",
    more: { "@context": "https://schema.org", "@type": "SoftwareApplication", name: "Desktopus", applicationCategory: "UtilitiesApplication", operatingSystem: "Windows 10, Windows 11, macOS 13, Linux", license: "https://opensource.org/license/mit", url: HOST + P, downloadUrl: `${REPO}/releases/latest`, offers: { "@type": "Offer", price: "0", priceCurrency: "USD" } },
    body: `<section class="hero">
<h1>One small app for everything on your desk</h1>
<div><p>Set up your mouse, keyboard, controller, monitors, camera and microphone in one place, instead of one heavy app per brand. Free and open source.</p>
<p class="do"><a class="big" href="${GET}Desktopus-Setup.exe">${os("windows")}Download for Windows</a><a class="big soft" href="#download">${os("apple")}${os("linux")}Mac and Linux</a></p></div>
</section>
<section class="grid" aria-label="Tested devices">${own.map((d, i) => card({ ...d, broad: i === own.length - 1 }, i)).join("")}<a class="card wide plus" href="${REPO}/blob/main/docs/adding-a-device.md"><i></i><b>Add yours</b><span class="sub">One data file, no code</span></a></section>
<section>
<h2>Will it work with mine?</h2>
<p class="lead">Desktopus knows ${all} devices. The ${own.length} above were tried on a real desk, and each page says exactly what was seen working.</p>
<form class="find" action="${P}devices/" role="search"><label for="q">Name, brand or USB id</label><input id="q" name="q" type="search" placeholder="G502, DeathAdder, 046d:c08b" autocomplete="off"><button class="big">Look it up</button></form>
</section>
<section>
<h2>What you can set</h2>
<dl class="kinds">${KINDS.map(([k, t]) => `<div><dt>${k}</dt><dd>${t}</dd></div>`).join("")}</dl>
</section>
<section class="why">
<div><h2>Light</h2><p>Written in Rust, with no browser inside. It uses about 15 MB of memory in the tray, and 30 to 50 MB with its window open.</p></div>
<div><h2>Private</h2><p>It works offline, with no account and no tracking. It only asks GitHub for a new version, and you can turn that off.</p></div>
<div><h2>Careful</h2><p>It saves a backup before the first change and reads every change back. Changing settings never touches firmware.</p></div>
</section>
<section class="split" id="download">
<div><h2>Download Desktopus</h2>
<p class="lead">Tested on Windows. The Mac and Linux versions pass their automatic tests and need people to try them with real devices.</p></div>
<ul class="downloads">
<li><a class="big" href="${GET}Desktopus-Setup.exe">${os("windows")}Windows 10 and 11</a><span>Installer, no administrator rights. Or take the <a href="${GET}Desktopus.exe">single file</a>. Windows may warn about an unknown publisher, because the file is not signed yet.</span></li>
<li><a class="big soft" href="${GET}Desktopus.dmg">${os("apple")}Mac</a><span>macOS 13 or newer, Apple and Intel. The first time, allow it under System Settings > Privacy & Security.</span></li>
<li><a class="big soft" href="${GET}Desktopus.deb">${os("ubuntu")}Ubuntu</a><a class="big soft" href="${GET}Desktopus.deb">${os("debian")}Debian</a><a class="big soft" href="${GET}Desktopus.rpm">${os("fedora")}Fedora</a><span>They set the permissions for the devices. Ubuntu and Debian use the same file.</span></li>
</ul>
</section>
<section class="split">
<div><h2>Every contribution is welcome</h2></div>
<div><p class="lead">Written by hand or with AI, both are fine. As long as it is tested and safe for the device, feel free to contribute. Desktopus itself is a side project that is made with the help of AI.</p>
<p class="do"><a class="big soft" href="${REPO}/blob/main/CONTRIBUTING.md">How to contribute</a></p></div>
</section>
<section class="split">
<div><h2>Need more?</h2></div>
<div><p class="lead">Your device, your rules. Build what is missing with your AI assistant or by hand: a layout, a 3D model, or a setting that only the maker's app has so far.</p>
<p class="do"><a class="big soft" href="${P}customize/">Customize your device</a></p></div>
</section>
<section class="split">
<div><h2>Yours is missing?</h2></div>
<div><p class="lead">A device is one data file, no code. Make it once, share it as a file, and anyone can open it in Desktopus. No account and no waiting for a new version.</p>
<p class="do"><a class="big soft" href="${REPO}/blob/main/docs/adding-a-device.md">How to add a device</a><a class="big soft" href="${REPO}/issues/new/choose">Ask for it</a></p></div>
</section>`.replaceAll(" > ", " &gt; ").replaceAll("Privacy & S", "Privacy &amp; S"),
  });
}

function device(d, all) {
  const name = full(d), tested = all.own.includes(d);
  const others = [...all.own.filter((o) => o !== d && o.kind === d.kind), ...all.own.filter((o) => o !== d && o.kind !== d.kind)].slice(0, 4);
  const rows = [["State", LEVELS[d.level].long], ["Kind", d.kind[0].toUpperCase() + d.kind.slice(1)], ["Connection", d.connection], ["Tested with", d.system], ["USB ids", d.ids.join(", ")]].filter((r) => r[1]);
  return page({
    at: `devices/${d.id}/`, color: d.color, crumbs: [["Desktopus", ""], ["Devices", "devices/"], [name, `devices/${d.id}/`]],
    title: `${name} software, free and open source | Desktopus`,
    about: `${tested ? `Tested: ${d.works.join(", ")}.` : `${LEVELS[d.level].long}.`} Desktopus sets up the ${name} without the maker's app.`,
    body: `<article class="device">
<div class="stage">${picture(d, true)}<span class="hint">Drag to turn</span></div>
<div class="facts"><h1>${h(name)}</h1><p>${badge(d.level)}</p><p class="lead">${h(d.about)}</p><p class="do"><a class="big" href="${P}#download">Download Desktopus</a></p></div>
</article>
<section class="cols">
${d.works.length ? `<div><h2>Seen working</h2>${list(d.works, "yes")}</div>` : ""}
<div><h2>Not tried yet</h2>${list(d.waits, "no")}<p>Do you own one? <a href="${REPO}/issues/new/choose">Tell us how it goes</a>.</p></div>
${d.know.length ? `<div><h2>Good to know</h2>${d.know.map((k) => `<p>${h(k)}</p>`).join("")}</div>` : ""}
</section>
<section><table class="plain">${rows.map(([a, b]) => `<tr><th scope="row">${a}</th><td>${h(b)}</td></tr>`).join("")}</table></section>
<section><h2>Other tested devices</h2><div class="grid small">${others.map((o) => card({ ...o, wide: false })).join("")}</div></section>`,
  });
}

const line = (m) => `<tr data-k="${m.kind}"><td>${m.id ? `<a href="${P}devices/${m.id}/">${h(full(m))}</a>` : h(m.name)}</td><td>${h(m.kind)}</td><td>${badge(m.level)}</td><td class="ids">${m.ids.map(h).join(" ")}</td></tr>`;
const table = (rows) => `<table class="all"><thead><tr><th>Device</th><th>Kind</th><th>State on Windows</th><th>USB id</th></tr></thead><tbody>${rows.map(line).join("")}</tbody></table>`;
const meaning = `<dl class="meaning">${["works", "reads", "perihub", "live", "experimental", "read only", "closed"].map((l) => `<div><dt>${badge(l)}</dt><dd>${LEVELS[l].long}.</dd></div>`).join("")}</dl>`;

function devices(all) {
  const { own, waiting, many, brands } = all, count = own.length + waiting.length + many.length;
  return page({
    at: "devices/", crumbs: [["Desktopus", ""], ["Devices", "devices/"]],
    title: `Supported mice, keyboards, controllers and monitors | Desktopus`,
    about: `All ${count} devices that Desktopus knows, with what was tested on a real one and what was not. Search by name, brand or USB id.`,
    body: `<section class="top"><h1>${count} devices</h1><p class="lead">The first ${own.length} were tried with Desktopus on a real desk. Many more come from the drivers of the PeriHub project, and wait for someone who owns them.</p>
<form class="find" role="search" id="search"><label for="q">Name, brand or USB id</label><input id="q" name="q" type="search" placeholder="G502, DeathAdder, 046d:c08b" autocomplete="off"><span id="found" role="status"></span></form>
${table([...own, ...waiting, ...many])}
<p id="none" hidden>Desktopus does not know this one yet. Any monitor with DDC/CI and any keyboard with a VIA file can still work. <a href="${REPO}/issues/new/choose">Ask for a device</a> or <a href="${REPO}/blob/main/docs/adding-a-device.md">add it yourself</a>.</p></section>
<section><h2>What the states mean</h2>${meaning}</section>
<section><h2>By brand</h2><p class="brands">${brands.map((b) => `<a href="${P}devices/${b.slug}/">${h(b.name)} <span>${b.list.length}</span></a>`).join("")}</p></section>`,
  });
}

function brand(b, all) {
  const n = (f) => b.list.filter(f).length, kinds = Map.groupBy(b.list, (m) => m.kind);
  const words = [...kinds].map(([k, l]) => `${l.length} ${k === "mouse" ? (l.length > 1 ? "mice" : "mouse") : k + (l.length > 1 ? "s" : "")}`).join(" and ");
  const good = b.list.filter((m) => m.level === "perihub"), color = { mouse: "#EE8062", keyboard: "#6E94DB" }, main = (kinds.get("mouse")?.length ?? 0) >= (kinds.get("keyboard")?.length ?? 0) ? "mouse" : "keyboard";
  return page({
    at: `devices/${b.slug}/`, color: color[main], crumbs: [["Desktopus", ""], ["Devices", "devices/"], [b.name, `devices/${b.slug}/`]],
    title: `${b.name} ${[...kinds.keys()].join(" and ")} software, open source | Desktopus`,
    about: `${words} from ${b.name} that Desktopus knows, with USB ids and an honest state for each.`,
    body: `<article class="device">
<div class="stage">${picture({ picture: main, wide: main === "keyboard", plain: true, kind: main }, true)}<span class="hint">Drag to turn</span></div>
<div class="facts"><h1>${h(b.name)} devices</h1><p class="lead">Desktopus knows ${words} from ${h(b.name)}. It can change settings on ${n((m) => m.changes)} of them on Windows. ${good.length ? `PeriHub tested ${good.length} of its drivers on a real device: ${h(good.map((m) => m.name.replace(b.name + " ", "")).join(", "))}.` : "None of them was tested on a real device yet."}</p><p class="do"><a class="big" href="${P}#download">Download Desktopus</a></p></div>
</article>
<section><p>The drivers come from <a href="https://github.com/hex-dump/perihub">PeriHub</a>, an open source project. Nobody has tried them in Desktopus yet, so it saves a backup and asks before the first change. Own one? <a href="${REPO}/issues/new/choose">Tell us how it goes</a>.</p>
${table(b.list)}</section>
<section><h2>What the states mean</h2>${meaning}</section>`,
  });
}

const doc = (name, words) => `<a href="${REPO}/blob/main/${name}">${words}</a>`;
/** The app makes the same text with the device filled in: native/kit/src/page.rs. */
const PROMPT = `Help me with a device on my desk in Desktopus, the app for my desk setup. It is installed on this computer.

You need to run commands on this computer. If you cannot, say so and stop.

1. Find the program. On Windows its folder is in the InstallLocation that Windows keeps for installed apps, under HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall. On a Mac look in /Applications/Desktopus.app/Contents/MacOS. On Linux it is /usr/bin/Desktopus. If you cannot find it, ask me.
2. Run it with the words: scan
   In PowerShell put "| Out-String" behind every command. If it does not answer, my version is older than 0.1.4. Tell me to update it, and stop.
3. Show me the devices it found and ask me which one I mean and what I want.
4. Run it with the words: guide customize
   If my device does not work with Desktopus yet, use this one instead: guide
   Follow what it prints.

Start with what works without code. Ask me before you download or install anything, or change a setting. Never send firmware, reset or pairing commands, and never try commands you do not know.`;
function customize() {
  const ways = [
    ["Set it up", "None", "Keys and layers, macros, DPI stages, lights, button profiles", "In the app, on the tabs of your device"],
    ["A look of your own", "None", "Monitor scenes, equalizer presets, camera looks", "In the app. It also opens AutoEq, Peace and .cube files"],
    ["A device file", "None", "Its name, which button sits where, a keyboard's layout", doc("docs/adding-a-device.md", "How to write one")],
    ["A 3D model", "None", "The shape and colors of the real thing", doc("docs/adding-a-3d-model.md", "How to make one")],
    ["A new setting", "Some Rust", "What only the maker's app can do so far", '<a href="#new">Find the command yourself</a>'],
  ];
  const steps = [
    ["Look for existing work", `Somebody may have done it already. Search for the USB id of your device in <a href="https://opendevicedb.org">OpenDeviceDB</a>. It is under About this device in Desktopus.`],
    ["Record the maker's app", `Install it once more, together with <a href="https://github.com/emirmrkaljevic/usb-rea">usb-rea</a> and a USB recorder. Change one setting at a time, with at least three values for each, and label every click. Recording only listens. It also hears what you type on that USB bus, so type no passwords and keep the recordings to yourself.`],
    ["Read the report", "usb-rea compares the clicks and shows which bytes changed with them. It can also play a recording back to the device. Leave that alone, because a wrong byte can be saved for good."],
    ["Teach it to Desktopus", `Get the source, and first only read the setting and compare it with the maker's app. Then change one small thing, read it back and put it back. ${doc("CONTRIBUTING.md", "The whole way, step by step")}.`],
    ["Keep it or share it", "It works in your own copy of Desktopus at once. If you like, offer it with a pull request, and everybody with this device gets it."],
  ];
  return page({
    at: "customize/", crumbs: [["Desktopus", ""], ["Customize", "customize/"]],
    title: "Customize your mouse, keyboard or controller beyond its app | Desktopus",
    about: "Need more than the settings? Build it with your AI assistant or by hand: macros, device files, 3D models, and new settings found with usb-rea.",
    body: `<section class="top"><h1>Make it do more</h1><p class="lead">Your device works in Desktopus, but you want something of your own? Let your AI assistant build it, or build it yourself. Most of it needs no code.</p>
<p class="do"><a class="big" href="#ai">Build with AI</a><a class="big soft" href="#hand">Build it yourself</a></p></section>
<section class="split" id="ai"><div><h2>Build with AI</h2></div>
<div><ol class="steps"><li><b>Open your device in Desktopus</b> and press Customize at the top. You need version 0.1.4 or newer.</li><li><b>Press Copy for your AI</b> and paste the text to an assistant that can run commands on your computer, such as Claude Code.</li><li><b>Say what you want.</b> For example: "Put a number pad on the second layer" or "The maker's app can turn off the logo light, I want that here".</li></ol>
<div class="prompt"><p><b>Or copy it here.</b> This one fits every device. Your assistant finds yours by asking Desktopus, also from version 0.1.4.</p><pre id="prompt" tabindex="0">${h(PROMPT)}</pre><p class="do"><button class="big" type="button" data-copy="prompt">Copy for your AI</button><span role="status"></span></p></div>
<p class="lead">The text from the app tells it which device you have and how to talk to Desktopus. It is told to ask before it changes or installs something, and never to touch firmware. An assistant can still be wrong, so read what it asks. ${doc("docs/ai-customize.md", "What your AI is told")}</p></div></section>
<section id="hand"><h2>Build it yourself</h2>
<table class="ways"><thead><tr><th>What</th><th>Code</th><th>Good for</th><th>Where</th></tr></thead><tbody>${ways.map(([a, b, c, d]) => `<tr><th scope="row">${a}</th><td>${b}</td><td>${c}</td><td>${d}</td></tr>`).join("")}</tbody></table></section>
<section class="split" id="new"><div><h2>Find a new setting</h2><p class="lead">The maker's app only sends a few bytes over USB. You can find out which ones.</p></div>
<ol class="steps">${steps.map(([a, b]) => `<li><b>${a}</b><br>${b}</li>`).join("")}</ol></section>
<section class="split"><div><h2>Where to stop</h2></div><div><p class="lead">Never try command numbers you do not know, and never send firmware, reset or pairing commands: a device can stop working for good. Custom firmware has ${doc("docs/firmware.md", "its own rules")}. Cameras stay out of this, because some of their maker's commands can break them for good.</p>
<p class="do"><a class="big soft" href="${REPO}/issues/new/choose">Ask or show what you made</a></p></div></section>`,
  });
}

/** Every file of the website: name -> text or bytes. */
export function site(all = data()) {
  const out = new Map([["index.html", home(all)], ["devices/index.html", devices(all)], ["customize/index.html", customize()]]);
  for (const d of [...all.own, ...all.waiting]) out.set(`devices/${d.id}/index.html`, device(d, all));
  for (const b of all.brands) out.set(`devices/${b.slug}/index.html`, brand(b, all));
  const urls = [...out.keys()].map((f) => HOST + P + f.replace("index.html", ""));
  out.set("sitemap.xml", `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.map((u) => `<url><loc>${u}</loc></url>\n`).join("")}</urlset>\n`);
  out.set("404.html", page({ at: "404.html", title: "Not found | Desktopus", about: "This page does not exist.", body: `<section class="top"><h1>This page does not exist</h1><p class="lead">Maybe the <a href="${P}devices/">list of devices</a> has what you were looking for.</p></section>` }).replace('<link rel="canonical"', '<meta name="robots" content="noindex">\n<link rel="canonical"'));
  const copy = (from, to) => out.set(to, fs.readFileSync(path.join(root, from)));
  for (const f of ["style.css", "site.js"]) copy(`site/${f}`, f);
  for (const f of fs.readdirSync(path.join(root, "site/pictures"))) copy(`site/pictures/${f}`, `pictures/${f}`);
  for (const f of fs.readdirSync(path.join(root, "ui/assets/fonts"))) copy(`ui/assets/fonts/${f}`, `fonts/${f}`);
  for (const [f, text] of three.files) out.set(three.at + f, text);
  copy("ui/assets/desktopus.svg", "desktopus.svg");
  return out;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [what] = process.argv.slice(2);
  if (what === "--docs") fs.writeFileSync(path.join(root, "docs/tested-devices.md"), docs());
  else if (what === "--serve") {
    const types = { html: "text/html; charset=utf-8", css: "text/css", js: "text/javascript", svg: "image/svg+xml", webp: "image/webp", jpg: "image/jpeg", woff2: "font/woff2", xml: "text/xml" };
    http.createServer((q, r) => {
      const at = decodeURI(new URL(q.url, "http://x").pathname), files = site();
      const f = at.startsWith(P) ? at.slice(P.length).replace(/(^|\/)$/, "$1index.html") : "";
      r.writeHead(files.has(f) ? 200 : 404, { "content-type": types[(files.has(f) ? f : "404.html").split(".").pop()] ?? "text/plain" }).end(files.get(f) ?? files.get("404.html"));
    }).listen(4173, "127.0.0.1", () => console.log(`http://localhost:4173${P}`));
  } else {
    const to = path.join(root, "dist/site"), files = site();
    for (const [f, text] of files) { fs.mkdirSync(path.dirname(path.join(to, f)), { recursive: true }); fs.writeFileSync(path.join(to, f), text); }
    console.log(`${files.size} files in dist/site`);
  }
}
