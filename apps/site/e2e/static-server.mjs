import http from "node:http";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const DIST_DIR = path.resolve(__dirname, "../dist");
const DEPLOY_DIR = path.join(DIST_DIR, "deploy");
const PORT = 4173;

const MIME = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
  ".xml": "application/xml; charset=utf-8",
  ".txt": "text/plain; charset=utf-8",
  ".ico": "image/x-icon",
};

function resolveFile(urlPath) {
  const clean = decodeURIComponent((urlPath || "/").replace(/\?.*$/, "")) || "/";
  const rel = clean.replace(/^\/+/, "");
  const roots = [DEPLOY_DIR, DIST_DIR];
  for (const root of roots) {
    const candidates = [
      path.join(root, rel),
      path.join(root, rel, "index.html"),
      path.join(root, `${rel}.html`),
      path.join(root, "client", rel),
    ];
    for (const c of candidates) {
      if (c.startsWith(DIST_DIR) && fs.existsSync(c) && fs.statSync(c).isFile()) {
        return c;
      }
    }
  }
  return null;
}

const server = http.createServer((req, res) => {
  const file = resolveFile(req.url || "/");
  if (!file) {
    res.writeHead(404, { "Content-Type": "text/plain" });
    res.end("Not Found");
    return;
  }
  const ext = path.extname(file);
  res.writeHead(200, { "Content-Type": MIME[ext] || "application/octet-stream" });
  fs.createReadStream(file).pipe(res);
});

server.listen(PORT, "127.0.0.1");
