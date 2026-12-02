# Session 38 (2026-12-02): **M22-audit hardening — R1 ratchet + R2 typed
# boundary skeleton + R3 de-fabrication + R5 vendor hygiene**

**NEXT:** R2 multi-session codegen — wire the remaining ~60 `EngineFn`
endpoints into `EndpointMap` (R2), convert `ApiFault` to a `#[serde(tag =
"kind")]` enum + TS discriminated union (R2), make the BET report a pure
renderer by extending `SolveReport` with combination reactions / envelopes /
deflection limits (R3), then per-crate elevate `unwrap_used` /
`expect_used` / `panic` to `deny` as the budget ratchets (R5).

**Shipped (direct-to-green, zero stubs, no version bump — kept 3.0.0):**

- **R1 — The Ratchet (enforcement infrastructure):**
  - `scripts/lint-budget.mjs` — ratcheting counts (TS `as` casts, `as unknown
    as`, `??` fallbacks, `?.`, `unwrap_or*`, `map_err(to_string)`, panic
    family + `unwrap`/`expect` in WASM-reachable lib, `toFixed`, raw unit
    multipliers). Baselines committed; numbers may only go down. Added to
    CI (`ci.yml`) alongside the oxlint step.
  - `apps/web/.oxlintrc.json` — `typescript` + `suspicious` categories +
    `no-explicit-any` / `no-unused-vars` / `no-unused-expressions` rules;
    dropped the CI `--allow` flags from `ci.yml`.
  - `Cargo.toml` — documents the panic-hygiene strategy; the WASM-reachable
    lib targets (`rdm-solver`, `rdm-cad`, `rdm-api`, `rdm-shell`, `rdm-note`,
    `bindings/rdm-wasm`) carry
    `#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used,
    clippy::panic))]` so the test carve-out is ready for per-crate `deny`.
  - `AGENTS.md` §2 + §4 rewritten so every invariant points at the CI gate
    that enforces it (lint-budget ratchet, oxlint rules, clippy).

- **R1 — S1 panic sites fixed (every named audit site):**
  - `rdm-solver/src/validation.rs`: 38 `solve_model(...).expect("solve")` +
    the `find().expect("G"/"Q"/"ULS"/"interior nodes")` → `let-else` that
    pushes a faulted `BenchResult` (new `error: Option<String>` field) and
    `continue`s. `run_validation_suite` wrapped in a single-iteration `loop`
    so each benchmark can skip on solve failure. A failed solve surfaces an
    error row in the Validation modal instead of fabricating `0.0`.
  - `rdm-cad/src/undo.rs`: `thirty_scripted_sequences()` (the 4 non-cfg-test
    `.expect("undo"/"redo")`) moved behind `#[cfg(test)]`.
  - `rdm-cad/src/modify.rs:512`: `unreachable!("pending is always a
    trapezoid")` → `continue` (defensive skip).
  - `rdm-note/src/note.rs:155`: bare `unreachable!()` → `filter_map` with a
    defensive `None`.
  - `rdm-api/src/handle.rs:358`: `.expect("just ensured")` → `ok_or_else`
    typed `ApiFault`.
  - `rdm-shell/src/solver.rs:565-566`: `u_e.try_into().unwrap()` ×2 → `match`
    with `continue` on the infallible-by-construction conversion.
  - `bindings/rdm-wasm/src/buffers.rs`: `assert!(!slice.is_empty())` → empty
    view (an empty result is a legitimate state).

- **R3 — Physics integrity (no silent answers):**
  - `rdm-api/src/shell.rs`: deleted the silent auto-supports guess (uz at
    "corners" 0–3 + all-but-drilling at node 0); empty supports are now
    rejected, and out-of-range support node ids are rejected (a typo'd
    support no longer becomes a free node). `surface_solve_conserves_and_bends`
    still green (it declares explicit boundary supports).
  - `rdm-api/src/static_solve.rs`: `beam_end_forces.get(base + k).copied()
    .unwrap_or(0.0)` ×3 → `ok_or_else(ApiFault::invalid_model(...))`. A short
    solver output vector surfaces a fault instead of a zero-force envelope.
  - `apps/web/src/export/pdfBetChapters.ts`: deleted the S235 silent
    fallback (`?? {fy:"235,0", fu:"360,0"}`) — an unknown grade renders `—`,
    not S235 numbers, in the legally-signed note de calcul. Fixed
    `formatSupportDofs` (all-false DOFs printed "Ux, Uy, Uz" → now
    `libre`), and the latent regex bug `replace(/["A-Z0-9]/g,"")` →
    `replace(/[^A-Z0-9]/g,"")`.
  - `crates/rdm-model/src/canonical_hash.rs`: `raw.as_u64()
    .unwrap_or_default() as u32` no longer collapses malformed/dangling id
    refs to ordinal `0` — non-integer / out-of-range ids are left untouched
    so distinct dangling refs hash distinctly. New golden test
    `dangling_ref_does_not_collapse_to_ordinal_zero`.
  - `apps/web/src/state/projectStore.ts`: the 3 `.catch(() => undefined)`
    silent IDB write-failure sites → `reportPersistError` (new
    `persistenceError` store field + console warning). Write failures now
    surface to the UI instead of silent data loss.

- **R2 — One typed boundary (skeleton, multi-session):**
  - `apps/web/src/wasmBridge/strides.ts` — validated SoA buffers
    (`StridedBuffer`, `Vec3Buffer`, `Dof6Buffer`, `BeamForcesBuffer`):
    length validated once at decode, typed tuple accessors throw `RangeError`
    instead of `?? 0`. 9 unit tests green.
  - `apps/web/src/wasmBridge/endpointMap.ts` — `EndpointMap` type
    `{ [K in EngineFn]: { args; result; schema } }`, `parseEndpointResponse`
    wired through the previously-dead `parseValidatedEngineJson`, the handle
    lane (`handle_open` / `handle_apply_patch` / `handle_query_summary` /
    `handle_query_stats` / `handle_query_repro_stamp`) fully typed with
    valibot schemas as the reference implementation. 13 unit tests green.
  - `ApiFaultKind` discriminated union (19 known variants) +
    `isKnownApiFault` guard — narrows the wire `{kind, message}` without
    breaking the contract (the Rust `ApiFault` struct → enum migration is
    the follow-up codegen).

- **R5 — Vendor hygiene:**
  - `apps/web/src/export/standaloneHtml3d.ts`: `import threeSource from
    "./vendor/three.module.js?raw"` → `import threeSource from "three?raw"`
    (pinned package). Vendored `src/export/vendor/three.module.js` deleted;
    the `src/export/vendor/**` oxlint ignore removed.

**Gates (sandbox, rustc 1.100.1):** `cargo fmt --all --check` 0; `cargo
clippy -p rdm-solver -p rdm-cad -p rdm-api -p rdm-shell -p rdm-note -p
rdm-model --lib -- -D warnings` 0; `cargo test -p rdm-model canonical_hash`
5/5 green; `cargo test -p rdm-api` shell suite green (3/3); `pnpm --filter
web exec tsc --noEmit` 0; `pnpm --filter web exec vitest run
strides.test.ts endpointMap.test.ts` 22/22 green;
`node scripts/lint-budget.mjs` green (all budgets within baseline);
`wasm-pack build bindings/rdm-wasm --target web` 0.

**Deferred to dedicated sessions (documented):**
- **R2 codegen** — wiring the remaining ~60 `EngineFn` endpoints into
  `EndpointMap` and converting `ApiFault` to a `#[serde(tag="kind")]` enum
  (≈120 call sites + the wire contract). The skeleton + handle lane are the
  reference; the audit estimates 2–3 sessions.
- **R3 pure report renderers** — deleting the client-side reaction
  recombination (`rx += f * (r[ni] ?? 0)`) and the `["G",1.35],["Q",1.5]` /
  `L/250` fallbacks requires extending `SolveReport` with combination
  reactions / envelopes / deflection limits (Rust-side). The S235
  fabrication + `formatSupportDofs` bug are fixed now.
- **R1 cast-lint re-enable** — moving `cast_precision_loss` /
  `cast_possible_truncation` / `cast_sign_loss` from workspace-allow to
  per-crate-deny with reviewed exceptions (the audit's per-crate review).
- **R5 `unwrap_or*` audit** — classifying the residual ~162
  `unwrap_or*` as legitimate physical default vs error-in-disguise.
- **eurocode OnceLock `.expect()`** (`lib.rs`) — embedded `include_str!`
  data snapshot-tested; the audit marks it "lower risk, still a panic path".
  A documented survivor pending the per-crate deny elevation.

The full cargo workspace test + the pnpm web gate (i18n:extract/compile,
test:unit, build, e2e) re-run on the CI runner (no browser/Playwright in
this sandbox); the touched Rust crates + the new TS modules are green here.
