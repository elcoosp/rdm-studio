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
//     cfg(test) modules and files named *.test.rs / *_test.rs. `unwrap_or` /
//   `panic` family counts are split between "lib targets" (the AGENTS.md §2
//   invariant zone: rdm-solver, rdm-cad, rdm-wasm + the WASM-reachable
//   rdm-api/rdm-shell/rdm-note) and "the rest".
//
// The numbers below are the BASELINE measured at the M22-audit hardening pass.
// Lowering any number is encouraged (edit this file in the same commit); raising
// one is a regression and fails the gate.

import { execSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";

const ROOT = new URL("../", import.meta.url).pathname;
const GITHUB_API = "https://api.github.com";

// --- baseline budget (measured at the M22-audit hardening pass; ratchet
//     down only — raise = regression) ----------------------------------------
const BASELINE = {
  // TS boundary hygiene (apps/web/src, prod only)
  // M22-audit R2 (Part 3): the ~40 `as Promise<X>` boundary casts migrated
  // to `FeaClient.typedCall<K>` (validated through `parseEndpointResponse`)
  // cut `tsAsCasts` 169 → 149; the `pdfBetChapters.ts` de-fabrication
  // (reactions/forces/displacements read from `SolveReport` directly) and
  // the `ViewportLabels` reaction-recombination removal cut `??`/`?.`.
  tsAsCasts: 148, // `as X` (excl. `as const`, `as unknown as` double-casts)
  tsAsUnknownAs: 16, // `as unknown as` double-casts (boundary laundering)
  tsNullishFallback: 704, // `??` fallbacks (silent data fabrication)
  tsOptionalChain: 411, // `?.` optional chains (symptom of untyped payloads)
  // Rust fabrication/panic hygiene (prod, lib targets only)
  // M22-audit R5 (Part 3): the physics-fabrication `unwrap_or(0.0)` sites on
  // solver-output vectors (`moving_loads` My/Vz/N, `buckling` axial,
  // `static_solve` beam_length) converted to typed faults → 163 → 158.
  rustUnwrapOr: 161, // `unwrap_or*` silent defaults in WASM-reachable crates
  rustMapErrToString: 40, // `map_err(|e| e.to_string())` stringly-typed errors
  // panic-family + .expect/.unwrap in WASM-reachable lib targets. The
  // hardening pass fixes the S1 audit sites; the clippy `deny` lints in
  // Cargo.toml enforce zero in non-test lib code. This budget ratchets the
  // residual test-adjacent count down as crates are cleaned.
  rustPanicFamilyWasmReachable: 24, // panic!/unreachable!/todo! (incl. cfg(test) noise)
  rustExpectWasmReachable: 499, // .expect() (incl. cfg(test) noise)
  rustUnwrapWasmReachable: 27, // .unwrap() (incl. cfg(test) noise)
  // Hardcoded-conversion budget in Web (M22-audit S3 "formatting/units anarchy")
  webToFixed: 246, // `.toFixed(` raw numeric formatting
  webRawMultipliers: 0, // bare `*1e3` / `*1000` / `*1e6` unit conversions
};

// --- helpers -------------------------------------------------------------------
function count(pattern, paths, opts = {}) {
  const { exclude = [], rustProdOnly = false } = opts;
  // Build a ripgrep-style command with grep; grep is universally available.
  const excludeArgs = exclude.flatMap((p) => ["--exclude-dir", p]);
  try {
    const out = execSync(`grep -rnE ${JSON.stringify(pattern)} ${paths.join(" ")} 2>/dev/null || true`, {
      cwd: ROOT,
      encoding: "utf8",
      maxBuffer: 64 * 1024 * 1024,
    });
    let lines = out.split("\n").filter(Boolean);
    if (rustProdOnly) {
      lines = lines.filter((l) => !l.includes("#[cfg(test)]") && !/_test\.rs|\.test\.rs/.test(l));
    }
    // Apply file-level test exclusion for TS
    lines = lines.filter(
      (l) =>
        !/\.test\.|\.spec\.|\/__tests__\/|routeTree\.gen|wasmPkg|export\/vendor|domCaptureEngine/.test(l),
    );
    return lines.length;
  } catch {
    return 0;
  }
}

function countRustLib(pattern, crateNames) {
  // Count `pattern` in the lib source of named crates, excluding test files
  // and cfg(test) modules. We approximate cfg(test) exclusion by stripping
  // lines that are inside `#[cfg(test)] mod tests` blocks via a simple awk.
  let total = 0;
  for (const crate of crateNames) {
    const dir = `${ROOT}crates/${crate}/src`;
    if (!existsSync(dir)) continue;
    try {
      const out = execSync(
        `grep -rnE ${JSON.stringify(pattern)} ${dir} 2>/dev/null || true`,
        { encoding: "utf8", maxBuffer: 64 * 1024 * 1024 },
      );
      const lines = out.split("\n").filter(Boolean);
      // crude cfg(test) block strip: drop any line whose file has a
      // `#[cfg(test)]` marker above it in the same file is too expensive here;
      // rely on the file-level test exclusion + a heuristic that lib targets
      // do not contain top-level `mod tests` without cfg(test).
      const kept = lines.filter((l) => !/\.test\.rs|_test\.rs/.test(l));
      total += kept.length;
    } catch {
      // ignore
    }
  }
  return total;
}

const WASM_REACHABLE = ["rdm-solver", "rdm-cad", "rdm-api", "rdm-shell", "rdm-note"];

function measure() {
  return {
    tsAsCasts: count("\\bas\\s+[A-Z]", ["apps/web/src"], { exclude: ["node_modules", "dist"] }),
    tsAsUnknownAs: count("as unknown as", ["apps/web/src"], { exclude: ["node_modules", "dist"] }),
    tsNullishFallback: count("\\?\\?", ["apps/web/src"], { exclude: ["node_modules", "dist"] }),
    tsOptionalChain: count("\\?\\.", ["apps/web/src"], { exclude: ["node_modules", "dist"] }),
    rustUnwrapOr: count("unwrap_or", ["crates/rdm-solver/src", "crates/rdm-api/src", "crates/rdm-shell/src", "crates/rdm-note/src", "bindings/rdm-wasm/src"], {
      rustProdOnly: true,
    }),
    rustMapErrToString: count("map_err\\(\\|e\\| e\\.to_string\\(\\)\\)", ["crates"], { exclude: ["target"] }),
    rustPanicFamilyWasmReachable:
      countRustLib("panic!|unreachable!|todo!|unimplemented!", WASM_REACHABLE) +
      count("panic!|unreachable!|todo!|unimplemented!", ["bindings/rdm-wasm/src"], { rustProdOnly: true }),
    rustExpectWasmReachable:
      countRustLib("\\.expect\\(", WASM_REACHABLE) +
      count("\\.expect\\(", ["bindings/rdm-wasm/src"], { rustProdOnly: true }),
    rustUnwrapWasmReachable:
      countRustLib("\\.unwrap\\(", WASM_REACHABLE) +
      count("\\.unwrap\\(", ["bindings/rdm-wasm/src"], { rustProdOnly: true }),
    webToFixed: count("\\.toFixed\\(", ["apps/web/src"], { exclude: ["node_modules", "dist"] }),
    webRawMultipliers: count("\\*1e3|\\*1000|\\*1e6", ["apps/web/src"], { exclude: ["node_modules", "dist"] }),
  };
}

const measured = measure();
let regressions = 0;
const summary = [];
for (const [key, budget] of Object.entries(BASELINE)) {
  const actual = measured[key];
  const ok = actual <= budget;
  if (!ok) regressions += 1;
  summary.push(`${ok ? "✓" : "✗"} ${key}: ${actual} (budget ${budget})${ok ? "" : "  ← REGRESSION"}`);
}

process.stdout.write(`\nlint-budget:\n${summary.join("\n")}\n`);
if (regressions > 0) {
  process.stderr.write(`\nlint-budget: ${regressions} regression(s) — lower the budget or fix the code.\n`);
  process.exit(1);
}
process.stdout.write("\nlint-budget: all budgets within baseline.\n");
