// Asks osv.dev whether a Rust package in Cargo.lock has a known security hole. Run with: node tools/audit.mjs
import fs from "node:fs";

const ask = async (path, body) => {
  const r = await fetch(`https://api.osv.dev/v1/${path}`, body && { method: "POST", body: JSON.stringify(body) });
  if (!r.ok) throw new Error(`osv.dev answered ${r.status}`);
  return r.json();
};
const lock = fs.readFileSync(new URL("../Cargo.lock", import.meta.url), "utf8").replaceAll("\r\n", "\n");
const packages = [...lock.matchAll(/name = "(.+)"\nversion = "(.+)"\nsource = /g)].map(([, name, version]) => ({ name, version }));
if (packages.length < 100) throw new Error("Cargo.lock could not be read");

const { results } = await ask("querybatch", { queries: packages.map(({ name, version }) => ({ package: { name, ecosystem: "crates.io" }, version })) });
let holes = 0;
for (const [i, { vulns = [] }] of results.entries()) {
  for (const { id } of vulns) {
    const about = await ask(`vulns/${id}`);
    // "unmaintained" and the like are worth knowing, but no hole.
    const note = about.affected?.map((a) => a.database_specific?.informational).find(Boolean);
    if (!note) holes++;
    console.log(`${note ?? "SECURITY HOLE"}: ${packages[i].name} ${packages[i].version}, ${about.summary} https://osv.dev/${id}`);
  }
}
console.log(`${packages.length} packages, ${holes} with a known security hole`);
process.exitCode = holes ? 1 : 0;
