// Shows the 3D models in a normal browser, for people who make one:
//   node tools/model-preview.mjs [port]
// It serves the interface, the device files and the preview page to this computer
// only. Nothing here is part of the app.
import fs from "node:fs";
import http from "node:http";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".woff2": "font/woff2", ".webp": "image/webp" };
const names = (folder) => fs.readdirSync(path.join(root, folder)).filter((f) => f.endsWith(".json")).map((f) => f.slice(0, -5));

const server = http.createServer((ask, answer) => {
  const send = (code, type, body) => {
    // The page may load from here and nowhere else, so a photo cannot leave the browser.
    answer.writeHead(code, { "content-type": /^font|^image/.test(type) ? type : `${type}; charset=utf-8`, "cache-control": "no-store", "content-security-policy": "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' blob:; form-action 'none'" });
    answer.end(body);
  };
  try {
    const where = decodeURIComponent(new URL(ask.url, "http://localhost").pathname);
    if (where === "/list") return send(200, TYPES[".json"], JSON.stringify({ models: names("ui/models"), devices: names("core/devices") }));
    const file = path.join(root, where === "/" ? "tools/model-preview.html" : where);
    const open = ["ui", "tools", path.join("core", "devices")].some((f) => file.startsWith(path.join(root, f) + path.sep));
    if (ask.method !== "GET" || !open || !TYPES[path.extname(file)]) return send(404, "text/plain", "Not here");
    send(200, TYPES[path.extname(file)], fs.readFileSync(file));
  } catch { send(404, "text/plain", "Not here"); }
});
server.on("error", (e) => { console.error(e.code === "EADDRINUSE" ? "That port is taken. Try: node tools/model-preview.mjs 8200" : e.message); process.exit(1); });
server.listen(Number(process.argv[2] ?? 8123), "127.0.0.1", () => console.log(`Open http://127.0.0.1:${server.address().port}/ and stop with Ctrl+C`));
