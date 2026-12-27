// Run with: node --test tests/site.test.mjs
import assert from "node:assert/strict";
import fs from "node:fs";
import { test } from "node:test";
import { data, docs, site } from "../tools/site.mjs";

const all = data(), files = site(all), pages = [...files].filter(([f]) => f.endsWith(".html"));

test("docs/tested-devices.md is current: node tools/site.mjs --docs", () => {
  assert.equal(fs.readFileSync(new URL("../docs/tested-devices.md", import.meta.url), "utf8").replaceAll("\r\n", "\n"), docs(all));
});
test("every link and picture inside the website exists", () => {
  for (const [f, text] of pages) for (const [, to] of text.matchAll(/(?:href|src|action|data-live)="\/desktopus\/([^"#?]*)/g)) {
    const at = to === "" || to.endsWith("/") ? `${to}index.html` : to;
    assert.ok(files.has(at), `${f} points to ${to}`);
  }
});
test("links into the repository lead to files", () => {
  for (const [f, text] of pages) for (const [, to] of text.matchAll(/desktopus\/blob\/main\/([^"#]+)/g)) assert.ok(fs.existsSync(new URL(`../${to}`, import.meta.url)), `${f} points to ${to}`);
});
test("every page has its own title, description and address", () => {
  for (const what of [/<title>(.+)<\/title>/, /name="description" content="([^"]+)"/, /rel="canonical" href="([^"]+)"/]) {
    const found = pages.map(([f, text]) => text.match(what)?.[1] ?? assert.fail(`${f} has none`));
    assert.equal(new Set(found).size, pages.length);
  }
  for (const [f, text] of pages) assert.doesNotMatch(text, /undefined|\[object|NaN/, f);
});
test("nothing comes from another website", () => {
  for (const [f, text] of files) if (/\.(html|css|js)$/.test(f)) assert.doesNotMatch(String(text), /(?:src=|url\(|import )["']?https?:/, f);
});
