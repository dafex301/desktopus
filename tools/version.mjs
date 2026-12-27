// One version for the whole app, in every file that names it.
//   node tools/version.mjs                 checks that all files agree
//   node tools/version.mjs 0.2.0           sets a new version, and gives "Unreleased" in CHANGELOG.md its number and date
//   node tools/version.mjs --tag v0.2.0    checks that this version is ready to be released under this tag
//   node tools/version.mjs --latest out    writes out/latest.json about the downloads in that folder
//   node tools/version.mjs --notes         prints what CHANGELOG.md says about the current version
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const CONFIGS = ["native/app/tauri.conf.json", "app/tauri.conf.json"];
const CARGO = /(\[workspace\.package\]\r?\nversion = ")([^"]*)(")/;
const CONFIG = /("version":\s*")([^"]*)(")/;
// Packages from outside have a source, ours do not.
const locked = (name) => new RegExp(`(\\[\\[package\\]\\]\\r?\\nname = "${name}"\\r?\\nversion = ")([^"]*)("\\r?\\n)(?!source)`);

const parts = (v) => {
  const m = /^(0|[1-9]\d{0,4})\.(0|[1-9]\d{0,4})\.(0|[1-9]\d{0,4})$/.exec(v ?? "");
  if (!m) throw new Error(`"${v}" is not a version. It must look like 0.2.0`);
  return m.slice(1).map(Number);
};
export const compare = (a, b) => parts(a).map((n, i) => n - parts(b)[i]).find(Boolean) ?? 0;

/** The entries of the changelog, newest first. `version` is null for "Unreleased". */
export function entries(text) {
  return text.replaceAll("\r\n", "\n").split(/^## /m).slice(1).map((part) => {
    const [title, ...rest] = part.split("\n");
    const m = /^(?:Unreleased|(\d+\.\d+\.\d+) - (\d{4}-\d\d-\d\d))$/.exec(title.trim());
    if (!m) throw new Error(`CHANGELOG.md: "## ${title}" must be "## Unreleased" or like "## 0.2.0 - 2027-01-31"`);
    return { version: m[1] ?? null, date: m[2] ?? null, notes: rest.join("\n").trim() };
  });
}

function load(root) {
  const read = (f) => fs.readFileSync(path.join(root, f), "utf8");
  const files = Object.fromEntries(["Cargo.toml", "Cargo.lock", "CHANGELOG.md", ...CONFIGS].map((f) => [f, read(f)]));
  const members = JSON.parse(/^members = (\[[^\]]*\])/m.exec(files["Cargo.toml"])[1].replace(/,\s*\]/, "]"));
  const names = members.map((m) => {
    const text = read(`${m}/Cargo.toml`);
    if (!/^version\.workspace = true/m.test(text)) throw new Error(`${m}/Cargo.toml must say version.workspace = true`);
    return /^name = "([^"]+)"/m.exec(text)[1];
  });
  // Every place that names the version: its file, how to find it, and what to call it.
  const places = [["Cargo.toml", CARGO, "Cargo.toml"], ...CONFIGS.map((f) => [f, CONFIG, f]), ...names.map((n) => ["Cargo.lock", locked(n), `Cargo.lock, ${n}`])];
  return { files, places };
}
const find = ({ files }, [file, pattern, label]) => {
  const m = pattern.exec(files[file]);
  if (!m) throw new Error(`${label}: no version found`);
  return m[2];
};

/** Returns the version all files agree on, or throws with everything that differs. With a tag, it must also have its entry. */
export function check(root, tag) {
  const all = load(root);
  const version = find(all, all.places[0]);
  parts(version);
  const wrong = all.places.map((p) => [p[2], find(all, p)]).filter(([, v]) => v !== version).map(([label, v]) => `${label} says ${v}`);
  const log = entries(all.files["CHANGELOG.md"]);
  const newest = log.find((e) => e.version)?.version;
  // The number may already be raised while its changes are still "Unreleased".
  const coming = !log[0]?.version && (!newest || compare(newest, version) < 0);
  if (newest !== version && !coming) wrong.push(`CHANGELOG.md says ${newest ?? "nothing"}`);
  if (tag !== undefined) {
    if (tag !== `v${version}`) wrong.push(`the tag says ${tag}`);
    if (log[0]?.version !== version) wrong.push(`the first entry of CHANGELOG.md is not ${version}. Run: node tools/version.mjs ${version}`);
    else if (!log[0].notes) wrong.push("CHANGELOG.md says nothing about it");
  }
  if (wrong.length) throw new Error(`The version is ${version} in Cargo.toml, but:\n${wrong.map((w) => `- ${w}`).join("\n")}`);
  return version;
}

export function set(root, version, date = new Date().toISOString().slice(0, 10)) {
  parts(version);
  const all = load(root);
  const now = find(all, all.places[0]);
  if (compare(version, now) < 0) throw new Error(`${version} is lower than ${now}`);
  const log = entries(all.files["CHANGELOG.md"]);
  const newest = log.find((e) => e.version)?.version;
  if (newest && compare(version, newest) <= 0) throw new Error(`CHANGELOG.md already has ${newest}, so ${version} is not new`);
  if (log[0]?.version !== null || !log[0].notes) throw new Error('CHANGELOG.md must start with "## Unreleased" and what is new');
  for (const p of all.places) {
    find(all, p);
    all.files[p[0]] = all.files[p[0]].replace(p[1], `$1${version}$3`);
  }
  all.files["CHANGELOG.md"] = all.files["CHANGELOG.md"].replace(/^## Unreleased[ \t]*(?=\r?$)/m, `## ${version} - ${date}`);
  for (const [f, text] of Object.entries(all.files)) fs.writeFileSync(path.join(root, f), text);
  return check(root, `v${version}`);
}

/** The text of a version's entry. While it is not released, that is the "Unreleased" one. */
export function notes(root) {
  const version = check(root);
  const log = entries(fs.readFileSync(path.join(root, "CHANGELOG.md"), "utf8"));
  return (log.find((e) => e.version === version) ?? log[0]).notes;
}

// Everything a release must have. The app looks for these names.
export const DOWNLOADS = ["Desktopus-Setup.exe", "Desktopus.exe", "Desktopus.dmg", "Desktopus-macOS.tar.gz", "Desktopus.deb", "Desktopus.rpm"];

/** Writes what installed apps read to find an update (native/update). Call it when the files no longer change. */
export function latest(root, folder) {
  const version = check(root);
  const files = Object.fromEntries(DOWNLOADS.map((name) => {
    const file = path.join(folder, name);
    const bytes = fs.existsSync(file) ? fs.readFileSync(file) : "";
    if (!bytes.length) throw new Error(`${name} is missing or empty in ${folder}`);
    return [name, { size: bytes.length, sha256: createHash("sha256").update(bytes).digest("hex") }];
  }));
  const about = { version, notes: notes(root), page: `https://github.com/dafex301/desktopus/releases/tag/v${version}`, files };
  fs.writeFileSync(path.join(folder, "latest.json"), `${JSON.stringify(about, null, 1)}\n`);
  return about;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = fileURLToPath(new URL("../", import.meta.url));
  const [what, value, ...more] = process.argv.slice(2);
  try {
    if (more.length || (["--tag", "--latest"].includes(what) ? !value : value !== undefined)) throw new Error("Use: node tools/version.mjs [0.2.0 | --tag v0.2.0 | --latest folder | --notes]");
    if (what === "--notes") console.log(notes(root));
    else if (what === "--latest") console.log(`latest.json is about ${latest(root, value).version}`);
    else if (what === undefined || what === "--tag") console.log(`${check(root, value)}, the same everywhere`);
    else console.log(`${set(root, what)} is set. Look at the changes, commit them, then tag that commit v${what}.`);
  } catch (e) {
    console.error(e.message);
    process.exitCode = 1;
  }
}
