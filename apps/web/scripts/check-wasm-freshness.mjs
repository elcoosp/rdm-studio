import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const repoRoot = path.resolve(__dirname, "../../..");
const wasmPath = path.join(repoRoot, "apps/web/src/wasm-pkg/rdm_wasm_bg.wasm");

function newestRsMtime(dir) {
  let newest = 0;
  if (!fs.existsSync(dir)) return newest;
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === "target" || entry.name === "node_modules") continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      newest = Math.max(newest, newestRsMtime(full));
    } else if (entry.name.endsWith(".rs") || entry.name === "Cargo.toml") {
      newest = Math.max(newest, fs.statSync(full).mtimeMs);
    }
  }
  return newest;
}

if (!fs.existsSync(wasmPath)) {
  console.error(
    `[check-wasm] Missing ${wasmPath}. Run: wasm-pack build bindings/rdm-wasm --target web --out-dir pkg`,
  );
  process.exit(1);
}

const wasmMtime = fs.statSync(wasmPath).mtimeMs;
const latestRust = Math.max(
  newestRsMtime(path.join(repoRoot, "crates")),
  newestRsMtime(path.join(repoRoot, "bindings/rdm-wasm/src")),
);

if (latestRust > wasmMtime + 1000) {
  console.error(
    "[check-wasm] Rust sources in crates/ or bindings/rdm-wasm/src/ are newer than rdm_wasm_bg.wasm.\n" +
      "Run: wasm-pack build bindings/rdm-wasm --target web --out-dir pkg",
  );
  process.exit(1);
}

console.log("[check-wasm] OK — rdm_wasm_bg.wasm is up to date with Rust sources.");
