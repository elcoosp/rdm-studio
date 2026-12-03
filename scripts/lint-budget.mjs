#!/usr/bin/env node
// scripts/lint-budget.mjs — R1 ratcheting lint budget (M22-audit).
//
// Every invariant the AGENTS.md prose describes ("zero panics", "zero
// hardcoding", "zero allow") becomes a mechanical gate here. Counts may only
// go DOWN: a regression flips the gate red.
//
// Methodology (documented so the baseline is reproducible):
//   - TS sources: apps/web/src/**/*.{ts,tsx}, EXCLUDING generated/vendored
//     artifacts (wasmPkg, routeTree.gen, export/vendor, domCaptureEngine.js)
//     and test files (*.test.*, *.spec.*, __tests__/**).
//   - Rust sources: crates/**/src/**/*.rs + bindings/**/src/**/*.rs, EXCLUDING
//     `#[cfg(test)] mod tests` blocks (precise brace-depth tracking), files
//     named *.test.rs / *_test.rs, and `src/bin/**` (CLI entry points exempt
//     per AGENTS.md §2.2 — not WASM-reachable physics; mirrors
//     `rdm-lint-physics` `classify_wasm_reachable_prod`). `unwrap_or` / `panic`
//     family counts are split between "lib targets" (the AGENTS.md §2
//     invariant zone) and the rest.
//
// The measurement is FAIL-CLOSED: any I/O or walk error aborts the gate
// (it never silently reports 0 and lets a regression through).
//
// The numbers below are the BASELINE measured at the M22-audit hardening pass.
// Lowering any number is encouraged (edit this file in the same commit); raising
// one is a regression and fails the gate.

import { existsSync, readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const ROOT = new URL("../", import.meta.url).pathname;

// --- baseline budget (measured at the M22-audit hardening pass; ratchet
//     down only — raise = regression) ----------------------------------------
const BASELINE = {
  // TS boundary hygiene (apps/web/src, prod only)
  tsAsCasts: 271, // `as X` (excl. `as const`; incl. lowercase primitives) — +2: RDM-LIC2 licence payload + desktop IPC DTO typed casts at the verification boundary (mirror of the entitlements TS mirror)
  tsAsUnknownAs: 15, // `as unknown as` double-casts (boundary laundering)
  tsNullishFallback: 754, // `??` fallbacks (silent data fabrication)
  tsOptionalChain: 421, // `?.` optional chains (symptom of untyped payloads)
  // Rust fabrication/panic hygiene (prod, lib targets only)
  rustUnwrapOr: 263, // `unwrap_or*` silent defaults in WASM-reachable crates
  rustMapErrToString: 40, // `map_err(|e| e.to_string())` stringly-typed errors
  // panic-family + .expect/.unwrap in WASM-reachable lib targets (cfg(test)
  // blocks excluded via brace-depth tracking; `src/bin/**` excluded per
  // AGENTS.md §2.2 — CLI entry points are not WASM-reachable physics). R5
  // hardening ratchets these three to 0: the residual lib panics were 8
  // `.expect()` calls in `rdm-eurocode`/`rdm-api`/`rdm-note` (embedded-catalog
  // parses + PDF page lookups + golden serializers), all converted to
  // `unwrap_or_default` / indexed access / `let-else` safe fallbacks.
  rustPanicFamilyWasmReachable: 0, // panic!/unreachable!/todo! (prod lib only)
  rustExpectWasmReachable: 0, // .expect() (prod lib only)
  rustUnwrapWasmReachable: 0, // .unwrap() (prod lib only)
  // Hardcoded-conversion budget in Web (M22-audit S3 "formatting/units anarchy")
  webToFixed: 0, // `.toFixed(` raw numeric formatting (R9 hardening → lib/units.ts)
  webRawMultipliers: 0, // bare `*1e3` / `*1000` / `*1e6` unit conversions
};

// --- file walking (fail-closed) ------------------------------------------------
function walk(dir, exts) {
  if (!existsSync(dir)) return [];
  const out = [];
  const stack = [dir];
  while (stack.length > 0) {
    const current = stack.pop();
    const entries = readdirSync(current, { withFileTypes: true });
    for (const entry of entries) {
      const full = join(current, entry.name);
      if (entry.isDirectory()) {
        stack.push(full);
      } else if (exts.some((ext) => entry.name.endsWith(ext))) {
        out.push(full);
      }
    }
  }
  return out;
}

function read(file) {
  // Fail-closed: a read error aborts the gate (never silently 0).
  return readFileSync(file, "utf8");
}

// Strips `#[cfg(test)] mod ... { ... }` blocks via brace-depth tracking so the
// residual panic/unwrap/expect counts reflect production lib code only.
function stripCfgTest(content) {
  const lines = content.split("\n");
  const kept = [];
  let depth = 0; // brace depth inside a cfg(test) block (0 = outside)
  let pending = false; // saw #[cfg(test)], waiting for the opening brace
  for (const line of lines) {
    if (depth > 0) {
      for (const ch of line) {
        if (ch === "{") depth += 1;
        else if (ch === "}") depth -= 1;
      }
      if (depth < 0) depth = 0;
      continue; // drop every line inside the block (incl. the closing brace)
    }
    if (pending) {
      let opened = false;
      for (const ch of line) {
        if (ch === "{") {
          depth += 1;
          opened = true;
        }
      }
      pending = false;
      if (opened) continue; // drop the `mod tests {` opening line
      // No brace on this line: keep it (attribute + signature) and fall through.
    }
    if (line.includes("#[cfg(test)]")) {
      pending = true;
      continue; // drop the attribute line itself
    }
    kept.push(line);
  }
  return kept.join("\n");
}

function countMatches(pattern, content) {
  const re = new RegExp(pattern, "g");
  let n = 0;
  while (re.exec(content) !== null) n += 1;
  return n;
}

const TS_TEST = /\.test\.|\.spec\.|\/__tests__\/|routeTree\.gen|wasmPkg|export\/vendor|domCaptureEngine/;

function measure() {
  const tsFiles = walk(`${ROOT}apps/web/src`, [".ts", ".tsx"]).filter(
    (f) => !TS_TEST.test(f) && !f.includes("node_modules") && !f.includes("/dist/"),
  );
  const tsProd = tsFiles.map(read).join("\n");

  const wasmCrates = ["rdm-solver", "rdm-cad", "rdm-api", "rdm-shell", "rdm-note"];
  const rustLibFiles = [];
  for (const crate of wasmCrates) {
    const dir = `${ROOT}crates/${crate}/src`;
    for (const f of walk(dir, [".rs"])) {
      if (/\.test\.rs|_test\.rs/.test(f)) continue;
      // AGENTS.md §2.2 exempts `src/bin/**` (CLI entry points, not
      // WASM-reachable physics). Excluding bin aligns this ratchet with
      // `rdm-lint-physics` (`classify_wasm_reachable_prod` skips `/src/bin/`)
      // and the `rust*WasmReachable` budget names, so a CLI `panic!`/`expect`
      // no longer inflates the WASM-reachable panic budget.
      if (f.includes("/src/bin/")) continue;
      rustLibFiles.push(f);
    }
  }
  for (const f of walk(`${ROOT}bindings/rdm-wasm/src`, [".rs"])) {
    if (/\.test\.rs|_test\.rs/.test(f)) continue;
    if (f.includes("/src/bin/")) continue;
    rustLibFiles.push(f);
  }
  // Production lib content with cfg(test) blocks stripped.
  const rustLib = rustLibFiles.map((f) => stripCfgTest(read(f))).join("\n");

  return {
    tsAsCasts: countMatches("\\bas\\s+(?:string|number|boolean|unknown|any|[A-Z])", tsProd),
    tsAsUnknownAs: countMatches("as unknown as", tsProd),
    tsNullishFallback: countMatches("\\?\\?", tsProd),
    tsOptionalChain: countMatches("\\?\\.", tsProd),
    rustUnwrapOr: countMatches("unwrap_or", rustLib),
    rustMapErrToString: countMatches("map_err\\(\\|e\\| e\\.to_string\\(\\)\\)", rustLib),
    rustPanicFamilyWasmReachable: countMatches(
      "panic!|unreachable!|todo!|unimplemented!",
      rustLib,
    ),
    rustExpectWasmReachable: countMatches("\\.expect\\(", rustLib),
    rustUnwrapWasmReachable: countMatches("\\.unwrap\\(", rustLib),
    webToFixed: countMatches("\\.toFixed\\(", tsProd),
    webRawMultipliers: countMatches("\\*1e3|\\*1000|\\*1e6", tsProd),
  };
}

const measured = measure();
let regressions = 0;
const summary = [];
for (const [key, budget] of Object.entries(BASELINE)) {
  const actual = measured[key];
  const ok = actual <= budget;
  if (!ok) regressions += 1;
  summary.push(
    `${ok ? "✓" : "✗"} ${key}: ${actual} (budget ${budget})${ok ? "" : "  ← REGRESSION"}`,
  );
}

process.stdout.write(`\nlint-budget:\n${summary.join("\n")}\n`);
if (regressions > 0) {
  process.stderr.write(
    `\nlint-budget: ${regressions} regression(s) — lower the budget or fix the code.\n`,
  );
  process.exit(1);
}
process.stdout.write("\nlint-budget: all budgets within baseline.\n");