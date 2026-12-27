// Prints the licences of everything inside the app, for the release page.
// Run with: node tools/notices.mjs, and the name of a Rust target when it is not Windows.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";

const TARGET = process.argv[2] ?? "x86_64-pc-windows-msvc";
const { packages, resolve } = JSON.parse(execFileSync("cargo", ["metadata", "--format-version", "1", "--locked", "--filter-platform", TARGET], { maxBuffer: 2 ** 28 }));
const crates = new Map(packages.map((p) => [p.id, p]));
const nodes = new Map(resolve.nodes.map((n) => [n.id, n]));

// Only what ends up in the app: no build tools, no tests.
const used = new Set();
const visit = (id) => {
  if (used.has(id)) return;
  used.add(id);
  for (const d of nodes.get(id).deps) if (d.dep_kinds.some((k) => k.kind === null)) visit(d.pkg);
};
visit(packages.find((p) => p.name === "desktopus-native").id);

const read = (file) => fs.readFileSync(file, "utf8").replaceAll("\r\n", "\n").trim();
const texts = new Map(); // licence text -> who uses it
const add = (text, who) => texts.set(text, [...(texts.get(text) ?? []), who]);
const list = [];
for (const p of [...used].map((id) => crates.get(id)).filter((p) => p.source).sort((a, b) => a.name.localeCompare(b.name))) {
  const who = `${p.name} ${p.version}`;
  list.push(`${who}  ${p.license ?? "see its licence file"}  https://crates.io/crates/${p.name}/${p.version}`);
  const folder = path.dirname(p.manifest_path);
  const files = fs.readdirSync(folder).filter((f) => /^(licen[cs]e|copying|notice|copyright)/i.test(f) && fs.statSync(path.join(folder, f)).isFile());
  for (const f of files) add(read(path.join(folder, f)), who);
  if (!files.length) add(`Copyright ${p.authors.map((a) => a.replace(/ <.*/, "")).join(", ") || `the ${p.name} authors`}. Licence: ${p.license}. The package has no licence file of its own.\nThe standard text is at https://spdx.org/licenses/`, who);
}
for (const [who, file] of [
  ["PeriHub", "vendor/perihub-core/LICENSE"], ["Projects PeriHub builds on", "vendor/perihub-core/THIRD-PARTY-NOTICES.md"],
  ["iced, whose drawing code is changed in native/vendor", "native/vendor/iced_tiny_skia/LICENSE"], ["Onest, the typeface", "ui/assets/fonts/ONEST-LICENSE.txt"], ["Desktopus", "LICENSE"], ["Research Desktopus stands on", "CREDITS.md"],
]) add(read(file), who);

const line = "=".repeat(78);
console.log(`Desktopus contains the open source software below. The source of each Rust package is at its
address. Only the changed ones are in this project, in its folders vendor and native/vendor. Thank you to everyone who wrote it.

${list.join("\n")}
${[...texts].map(([text, who]) => `\n${line}\n${who.join(", ")}\n${line}\n\n${text}`).join("\n")}`);
