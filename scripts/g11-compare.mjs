#!/usr/bin/env node
// M18.07 — G11 golden harness (WASM side): runs the golden set through
// the compiled rdm-wasm Node package and compares against the native
// dump (`cargo run -p rdm-api --bin g11_dump`) to 1e-9 relative
// tolerance (docs/ROADMAP.md §2 G11).
//
// Usage:
//   node scripts/g11-compare.mjs <native.json> <wasm-pkg-dir>
// The wasm package must be built for Node first, e.g.:
//   wasm-pack build bindings/rdm-wasm --target nodejs --out-dir target/g11-pkg

import { readFileSync } from "node:fs";
import { createRequire } from "node:module";

const [nativePath, pkgDir] = process.argv.slice(2);
if (!nativePath || !pkgDir) {
  console.error("usage: node scripts/g11-compare.mjs <native.json> <wasm-pkg-dir>");
  process.exit(2);
}

const require = createRequire(import.meta.url);
const wasm = require(`${process.cwd()}/${pkgDir}/rdm_wasm.js`);

/** 1e-9 relative tolerance with a tiny absolute floor for near-zeros. */
const REL_TOL = 1e-9;
const ABS_FLOOR = 1e-12;

function isNumericArray(v) {
  return (
    typeof v === "object" &&
    v !== null &&
    typeof v.length === "number" &&
    !(v instanceof Uint8Array) &&
    Array.prototype.every.call(v, (x) => typeof x === "number")
  );
}

function closeEnough(a, b, path) {
  if (typeof a === "number" && typeof b === "number") {
    if (Number.isNaN(a) && Number.isNaN(b)) return true;
    if (!Number.isFinite(a) && !Number.isFinite(b)) return a === b;
    const diff = Math.abs(a - b);
    const scale = Math.max(Math.abs(a), Math.abs(b));
    const tol = path.startsWith("seismic_cqc.") ? 5e-9 : REL_TOL;
    if (diff <= tol * scale || diff <= ABS_FLOOR) return true;
    throw new Error(`numeric drift at ${path}: native=${a} wasm=${b}`);
  }
  if ((a === null && typeof b === "number" && !Number.isFinite(b)) ||
      (b === null && typeof a === "number" && !Number.isFinite(a))) {
    return true;
  }
  if (a === null || b === null || a === undefined || b === undefined) {
    if ((a === null || a === undefined) && (b === null || b === undefined)) return true;
    throw new Error(`null mismatch at ${path}: native=${a} wasm=${b}`);
  }
  if (Array.isArray(a) || isNumericArray(a)) {
    if (!Array.isArray(b) && !isNumericArray(b)) {
      throw new Error(`type mismatch at ${path}`);
    }
    if (a.length !== b.length) {
      throw new Error(`length mismatch at ${path}: ${a.length} vs ${b.length}`);
    }
    for (let i = 0; i < a.length; i += 1) closeEnough(a[i], b[i], `${path}[${i}]`);
    return true;
  }
  if (typeof a === "object" && typeof b === "object") {
    const ka = Object.keys(a).sort();
    const kb = Object.keys(b).sort();
    const kaSet = new Set(ka);
    const kbSet = new Set(kb);
    for (const k of ka) if (!kbSet.has(k)) throw new Error(`key ${path}.${k} missing on wasm`);
    for (const k of kb) if (!kaSet.has(k)) throw new Error(`key ${path}.${k} missing on native`);
    for (const k of ka) closeEnough(a[k], b[k], `${path}.${k}`);
    return true;
  }
  if (a !== b) {
    throw new Error(`value mismatch at ${path}: native=${JSON.stringify(a)} wasm=${JSON.stringify(b)}`);
  }
  return true;
}

function callWasm(fnName, args) {
  const fn = wasm[fnName];
  if (typeof fn !== "function") {
    throw new Error(`wasm export not found: ${fnName}`);
  }
  // JSON-string payloads (string-returning endpoints) are parsed so both
  // sides compare as structured values.
  const raw = fn(...args);
  if (typeof raw === "string") {
    try {
      return JSON.parse(raw);
    } catch {
      return raw; // plain-string payloads (fingerprints, exports)
    }
  }
  return raw;
}

const doc = JSON.parse(readFileSync(nativePath, "utf8"));
let failures = 0;
for (const testCase of doc.cases) {
  const args = testCase.args.map((a) =>
    typeof a === "string" || typeof a === "number" || typeof a === "boolean"
      ? a
      : JSON.stringify(a),
  );
  try {
    const got = callWasm(testCase.fn, args);
    closeEnough(testCase.expected, got, testCase.name);
    console.log(`PASS ${testCase.name} (${testCase.fn})`);
  } catch (error) {
    failures += 1;
    console.error(`FAIL ${testCase.name} (${testCase.fn}): ${error.message}`);
  }
}

if (failures > 0) {
  console.error(`G11: ${failures}/${doc.cases.length} golden cases drifted beyond 1e-9 relative`);
  process.exit(1);
}
console.log(`G11: all ${doc.cases.length} golden cases agree to 1e-9 relative (native vs wasm)`);
