// Guards against code that hides something. Run with: node --test tests/safety.test.mjs
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import { test } from "node:test";

const root = new URL("../", import.meta.url);
const files = execFileSync("git", ["ls-files", "-z"], { cwd: root, encoding: "utf8" }).split("\0").filter(Boolean);
const read = (f) => fs.readFileSync(new URL(f.split("/").map(encodeURIComponent).join("/"), root), "utf8");
// Everything that is not a picture or a font is text, also files with an ending nobody thought of.
const BINARY = /\.(png|jpg|webp|ico|icns|ttf|woff2)$/;

test("no invisible characters that make code read differently from what it does", () => {
  // Direction marks, zero width characters, blanks that look like nothing, commands to a terminal, and tags. A byte order mark may stand at the start.
  const hidden = /[\0-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f\xad\u034f\u061c\u115f\u1160\u180e\u200b-\u200f\u2028-\u202e\u2060-\u206f\u3164\ufeff\uffa0\ufff9-\ufffb]|[\u{e0000}-\u{e0fff}]|\r(?!$)/u;
  for (const f of files.filter((f) => !BINARY.test(f))) {
    const at = read(f).replace(/^\ufeff/, "").split("\n").findIndex((l) => hidden.test(l));
    assert.equal(at, -1, `${f}:${at + 1} holds an invisible character`);
  }
});

test("the interface runs no text as code and loads nothing from the internet", () => {
  const bad = /innerHTML|outerHTML|insertAdjacentHTML|document\.write|\beval\(|new Function|srcdoc|new WebSocket|XMLHttpRequest|sendBeacon|["'`]javascript:/;
  const outside = /(?:fetch|import|open)\(\s*["'`]https?:|(?:src|href|action)\s*=\s*["']?(?:https?:)?\/\/|url\(\s*["']?(?:https?:)?\/\//;
  for (const f of files.filter((f) => /^ui\/.*\.(js|html|css)$/.test(f) && !f.startsWith("ui/vendor/"))) {
    for (const [i, line] of read(f).split("\n").entries()) assert.ok(!bad.test(line) && !outside.test(line), `${f}:${i + 1}: ${line.trim().slice(0, 120)}`);
  }
});

test("no programs or archives are in the repository", () => {
  assert.deepEqual(files.filter((f) => /\.(exe|dll|so|dylib|msi|dmg|bin|zip|7z|rar|gz|jar|apk|bat|cmd|ps1|vbs|scr|lnk|wasm|node)$/i.test(f)), []);
});

test("workflows name their actions by exact commit and never give a pull request write access", () => {
  for (const f of files.filter((f) => f.startsWith(".github/workflows/"))) {
    const text = read(f);
    for (const [, action] of text.matchAll(/uses:\s*(\S+)/g)) assert.match(action, /^[\w./-]+@[0-9a-f]{40}$/, `${f}: ${action}`);
    assert.ok(!text.includes("pull_request_target"), `${f}: pull_request_target runs with the rights of the repository`);
    assert.match(text, /^permissions:\r?\n  contents: read\r?$/m, `${f} must start with read access only`);
  }
});

test("the Linux rules open every device we have a file for, and never what is typed", () => {
  const rules = read("packaging/70-desktopus.rules").split(/\r?\n/).filter((l) => l.includes("uaccess"));
  const parts = rules.map((l) => ({ vid: l.match(/idVendor}=="(\w{4})"/)?.[1], pids: l.match(/idProduct}=="([\w|]+)"/)?.[1].split("|") ?? [], one: /INTERFACE_NUM}=="\d\d"/.test(l) }));
  for (const r of parts) assert.ok(r.vid && r.pids.length, "a rule must name the maker and the product");
  for (const f of files.filter((f) => /^core\/devices\/.*\.json$/.test(f))) {
    const d = JSON.parse(read(f));
    if (d.family === "detect-only") continue;
    for (const { vid, pid } of d.match) {
      const own = parts.filter((r) => r.vid === vid && r.pids.includes(pid));
      assert.ok(own.length, `${f}: ${vid}:${pid} has no rule`);
      if (d.kind !== "controller") assert.ok(own.every((r) => r.one), `${f}: the rule must name one interface, or programs can read what is typed`);
    }
  }
});

test("the repository holds only plain files", () => {
  // A link can lead out of the repository, and a repository inside this one is code nobody saw in the pull request.
  const odd = execFileSync("git", ["ls-files", "-s"], { cwd: root, encoding: "utf8" }).split("\n").filter((l) => /^1[26]0000 /.test(l));
  assert.deepEqual(odd, []);
});

test("packages come from crates.io, and only known files run while building", () => {
  const sources = new Set([...read("Cargo.lock").matchAll(/^source = "(.+?)"\r?$/gm)].map(([, s]) => s));
  assert.deepEqual([...sources], ["registry+https://github.com/rust-lang/crates.io-index"]);
  // These run on the computer of everybody who builds the app. A new one must be added here on purpose.
  assert.deepEqual(files.filter((f) => /(^|\/)build\.rs$/.test(f)), ["app/build.rs", "core/build.rs", "native/app/build.rs"]);
  assert.deepEqual(files.filter((f) => /(^|\/)(\.cargo\/|rust-toolchain|\.npmrc|\.gitattributes$|\.gitmodules$|package(-lock)?\.json$|\.vscode\/|\.claude\/|\.mcp\.json$|\.devcontainer)/.test(f)), []);
  for (const f of files.filter((f) => f.endsWith("Cargo.toml"))) {
    const text = read(f);
    assert.doesNotMatch(text, /(?<![\w-])(git|registry)\s*=\s*"|proc-macro\s*=\s*true|^\s*build\s*=(?!\s*false)/m, `${f} brings code from elsewhere`);
    for (const [, to] of text.matchAll(/\bpath\s*=\s*"([^"]+)"/g)) assert.ok(new URL(`${f}/../${to}`, root).href.startsWith(root.href), `${f}: ${to} is outside the repository`);
  }
});

test("only the workflows we know exist, and only they get more than reading", () => {
  const all = Object.fromEntries(files.filter((f) => /^\.github\/(workflows|actions)\//.test(f)).map((f) => [f.split("/").pop(), [...new Set([...read(f).matchAll(/^\s+([\w-]+): write\r?$/gm)].map(([, w]) => w))].sort()]));
  assert.deepEqual(all, { "ci.yml": [], "security.yml": [], "site.yml": ["id-token", "pages"], "release.yml": ["attestations", "contents", "id-token"] });
  // What a stranger writes, such as the title of a pull request, must never become a part of a command.
  for (const f of Object.keys(all)) assert.doesNotMatch(read(`.github/workflows/${f}`), /secrets\.|github\.event\.(pull_request|issue|comment|review|head_commit)|github\.head_ref|write-all|workflow_run|issue_comment|self-hosted/, f);
});

test("what AI assistants are told keeps its limits", () => {
  for (const f of ["AGENTS.md", "docs/ai-guide.md", "docs/ai-customize.md"]) {
    const text = read(f);
    assert.match(text, /## Never\r?\n/, f);
    assert.match(text, /firmware, bootloader, reset, erase or pairing/, f);
    // Other places an instruction could send an assistant to.
    for (const [, to] of text.matchAll(/https?:\/\/([^/)\s]+)/g)) assert.ok(["github.com", "opendevicedb.org"].includes(to), `${f} leads to ${to}`);
    assert.doesNotMatch(text, /curl |wget |Invoke-WebRequest|\biwr\b|\biex\b|\| *(ba)?sh\b/, f);
  }
});
