// Run with: node --test tests/version.test.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { check, compare, DOWNLOADS, entries, latest, notes, set } from "../tools/version.mjs";

const repo = fileURLToPath(new URL("../", import.meta.url));
const OLD = "## 0.1.0 - 2026-12-25\n\n- The first one.\n";

/** A small project with the same files. */
function project(t, { version = "0.1.0", log = `# Changelog\n\n## Unreleased\n\n- New thing.\n\n${OLD}`, eol = "\n" } = {}) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), "desktopus-version-"));
  t.after(() => fs.rmSync(root, { recursive: true }));
  const write = (f, text) => { fs.mkdirSync(path.dirname(path.join(root, f)), { recursive: true }); fs.writeFileSync(path.join(root, f), text.replaceAll("\n", eol)); };
  write("Cargo.toml", `[workspace]\nmembers = ["core", "native/app"]\n\n[workspace.package]\nversion = "${version}"\nedition = "2021"\n\n[dependencies]\nother = "0.1.0"\n`);
  write("core/Cargo.toml", '[package]\nname = "core-of-it"\nversion.workspace = true\n');
  write("native/app/Cargo.toml", '[package]\nname = "kit"\nversion.workspace = true\n');
  // A package from outside with the name of one of ours.
  write("Cargo.lock", `version = 4\n\n[[package]]\nname = "core-of-it"\nversion = "${version}"\n\n[[package]]\nname = "kit"\nversion = "0.1.0"\nsource = "registry"\n\n[[package]]\nname = "kit"\nversion = "${version}"\ndependencies = []\n`);
  for (const f of ["app", "native/app"]) write(`${f}/tauri.conf.json`, `{\n  "$schema": "https://schema.tauri.app/config/2",\n  "version": "${version}",\n  "bundle": { "active": true }\n}\n`);
  write("CHANGELOG.md", log);
  return { root, read: (f) => fs.readFileSync(path.join(root, f), "utf8"), write };
}

test("the files of this repository agree on one version", () => {
  assert.match(check(repo), /^\d+\.\d+\.\d+$/);
  assert.ok(notes(repo));
});

test("the changelog stays plain enough for the app, which shows it as text", () => {
  for (const { version, notes } of entries(fs.readFileSync(path.join(repo, "CHANGELOG.md"), "utf8"))) {
    assert.ok(notes, `${version} is empty`);
    for (const line of notes.split("\n")) assert.doesNotMatch(line, /[<>`|]|\]\(|https?:|^\s*[*+] |^#{4}|^#{1,2} /, `${version}: only ### headings and bullets, no links or HTML`);
  }
});

test("a new version is set everywhere, with either kind of line ending", (t) => {
  for (const eol of ["\n", "\r\n"]) {
    const p = project(t, { eol });
    assert.equal(set(p.root, "0.2.0", "2027-01-31"), "0.2.0");
    assert.equal(check(p.root, "v0.2.0"), "0.2.0");
    assert.equal(p.read("Cargo.toml").match(/0\.2\.0/g).length, 1);
    assert.match(p.read("Cargo.toml"), /other = "0\.1\.0"/);
    assert.match(p.read("Cargo.lock"), /version = "0\.1\.0"\r?\nsource/, "packages of others keep theirs");
    assert.equal(p.read("Cargo.lock").match(/0\.2\.0/g).length, 2);
    assert.equal(JSON.parse(p.read("native/app/tauri.conf.json")).version, "0.2.0");
    assert.ok(p.read("CHANGELOG.md").includes(`## 0.2.0 - 2027-01-31${eol}${eol}- New thing.`));
    assert.equal(notes(p.root), "- New thing.");
    if (eol === "\r\n") assert.doesNotMatch(p.read("Cargo.toml") + p.read("CHANGELOG.md"), /[^\r]\n/);
  }
});

test("a number that was raised early is fine, but cannot be released before it has its entry", (t) => {
  const p = project(t, { version: "0.1.1" });
  assert.equal(check(p.root), "0.1.1");
  assert.equal(notes(p.root), "- New thing.");
  assert.throws(() => check(p.root, "v0.1.1"), /first entry of CHANGELOG\.md is not 0\.1\.1/);
  set(p.root, "0.1.1", "2027-01-31");
  assert.equal(check(p.root, "v0.1.1"), "0.1.1");
  assert.throws(() => check(p.root, "v0.1.2"), /the tag says v0\.1\.2/);
  assert.throws(() => check(p.root, "0.1.1"), /the tag says 0\.1\.1/);
});

test("everything that differs is named", (t) => {
  const p = project(t, { log: `# Changelog\n\n${OLD}` });
  p.write("app/tauri.conf.json", '{ "version": "0.0.9" }');
  p.write("Cargo.lock", p.read("Cargo.lock").replace('"core-of-it"\nversion = "0.1.0"', '"core-of-it"\nversion = "0.0.8"'));
  assert.throws(() => check(p.root), (e) => /app\/tauri\.conf\.json says 0\.0\.9/.test(e.message) && /core-of-it says 0\.0\.8/.test(e.message));
  const q = project(t, { version: "0.3.0", log: `# Changelog\n\n${OLD}` });
  assert.throws(() => check(q.root), /CHANGELOG\.md says 0\.1\.0/);
});

test("invalid, lower and repeated versions change nothing", (t) => {
  const p = project(t, { version: "0.1.1" });
  const before = p.read("Cargo.toml") + p.read("CHANGELOG.md");
  for (const bad of ["", "1", "0.2", "v0.2.0", "0.2.0-beta", "0.02.0", "0.2.0 ", "0.2.0.0", "$1", "99999999.0.0"]) assert.throws(() => set(p.root, bad), /is not a version/, bad);
  assert.throws(() => set(p.root, "0.1.0"), /lower/);
  assert.equal(p.read("Cargo.toml") + p.read("CHANGELOG.md"), before);
  const q = project(t, { log: `# Changelog\n\n${OLD}` });
  assert.throws(() => set(q.root, "0.1.0"), /already has 0\.1\.0/);
  assert.throws(() => set(q.root, "0.2.0"), /must start with "## Unreleased"/);
  const empty = project(t, { log: `# Changelog\n\n## Unreleased\n\n${OLD}` });
  assert.throws(() => set(empty.root, "0.2.0"), /what is new/);
  assert.deepEqual([compare("0.10.0", "0.9.9") > 0, compare("1.0.0", "1.0.0"), compare("0.1.9", "0.2.0") < 0], [true, 0, true]);
});

test("latest.json describes the real files, and none may be missing", (t) => {
  const p = project(t);
  set(p.root, "0.2.0", "2027-01-31");
  const out = path.join(p.root, "out");
  for (const name of DOWNLOADS.slice(1)) p.write(`out/${name}`, name === "Desktopus.exe" ? "abc" : name);
  assert.throws(() => latest(p.root, out), /Desktopus-Setup\.exe is missing/);
  p.write("out/Desktopus-Setup.exe", "");
  assert.throws(() => latest(p.root, out), /empty/);
  assert.ok(!fs.existsSync(path.join(out, "latest.json")));
  p.write("out/Desktopus-Setup.exe", "setup");
  latest(p.root, out);
  const about = JSON.parse(p.read("out/latest.json"));
  assert.deepEqual([about.version, about.notes, about.page], ["0.2.0", "- New thing.", "https://github.com/dafex301/desktopus/releases/tag/v0.2.0"]);
  assert.deepEqual(Object.keys(about.files), DOWNLOADS);
  assert.deepEqual(about.files["Desktopus.exe"], { size: 3, sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" });
});

test("the updater asks only for files that a release has", () => {
  const code = fs.readFileSync(path.join(repo, "native/update/src/lib.rs"), "utf8");
  const asked = [...code.matchAll(/How::\w+ => "(Desktopus[^"]+)"/g)].map((m) => m[1]);
  assert.equal(asked.length, 3);
  for (const name of asked) assert.ok(DOWNLOADS.includes(name), name);
});

test("the command says what is wrong and fails", () => {
  const run = (...args) => execFileSync(process.execPath, [path.join(repo, "tools/version.mjs"), ...args], { encoding: "utf8", stdio: "pipe" });
  assert.match(run(), /the same everywhere/);
  assert.equal(run("--notes").trim(), notes(repo));
  for (const args of [["--tag"], ["--tag", "v0.0.1"], ["--latest"], ["--latest", "no such folder"], ["--notes", "x"], ["nonsense"], ["0.2.0", "extra"]]) assert.throws(() => run(...args), (e) => e.status === 1 && e.stderr.length > 0, args.join(" "));
});
