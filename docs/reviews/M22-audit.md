The repository exists — it's a large monorepo (Rust 45%, TS 43%, approximately 52MB, 1,966 commits, v3.0.0). The clone timed out on the first attempt, so I'll fetch it a different way: I'll kick off the tarball download in the background, and in parallel grab the file tree via the API.
Network works in the sandbox. Pulling the full file tree while the tarball downloads.
Full source extracted (1,336 files). Now let me map the workspace and read the key architecture docs.

# Deep-dive audit — `elcoosp/rdm-studio` @ `main` (`0ef63a3`, Dec 2 2026)

Cloned and scanned the full tree: **1,336 files, 634 code files, ~193k LOC** (99k Rust / 75k TS+TSX / 18k vendored JS). Every count below is from a full-text scan, with test/e2e/generated code separated out. I'll be blunt where it matters and precise where your instincts need correcting.

**The headline:** your problem is _not_ `any` — there is exactly **one** hand-written production `any` in the whole repo. Your problem is **`unknown` + assertion-casts at the WASM boundary, and a culture of defensive defaults that silently fabricate physics**. In a Eurocode checking tool, `unwrap_or(0.0)` on a bending moment is worse than a crash: it produces a _verifying_ report for an unverified structure.

---

## Scorecard

| Metric (production code only)                     | Count                                      | Verdict                              |
| ------------------------------------------------- | ------------------------------------------ | ------------------------------------ |
| TS `as` casts (non-`const`)                       | **691** in 173 files                       | 🔴 boundary runs on assertions       |
| `as unknown as` double-casts                      | 51                                         | 🔴                                   |
| `unknown` mentions                                | ~400 (76 in `workerClient.ts` alone)       | 🟡 fine _if narrowed_ — mostly isn't |
| Explicit `any` (type position, hand-written)      | **1** (`fea.worker.ts:943`)                | 🟢                                   |
| `?? []` / `?? 0` / `?? {}` fallbacks              | **545**                                    | 🔴 fabricates data                   |
| Optional chains `?.`                              | 592                                        | 🟡 symptom of untyped payloads       |
| `catch` blocks / `JSON.parse`                     | 198 / 64                                   | 🟡 mostly fallback-on-error          |
| Rust `.unwrap()` / `.expect()`                    | **2 / 65**                                 | 🔴 violates your own AGENTS.md       |
| `panic!/unreachable!` family                      | 13 (2 in lib code)                         | 🔴                                   |
| `unwrap_or*` (silent defaults)                    | **325**                                    | 🔴 worst in solver/API               |
| Numeric `as` casts                                | 368 — with cast lints **globally allowed** | 🔴                                   |
| `map_err(\|e\| e.to_string())`                    | **117**                                    | 🔴 stringly-typed errors             |
| `serde_json::Value` in core crates                | 124                                        | 🟠                                   |
| `#[serde(default)]`                               | 143                                        | 🟠 accepts malformed models          |
| `#[allow]/#[expect]` attrs (AGENTS says zero)     | 29                                         | 🟠                                   |
| `.clone()`                                        | 375                                        | 🟡                                   |
| `.toFixed()` / raw `*1e3, *1e6` conversions in UI | **238 / 160**                              | 🔴 no units/format module            |

---

## S0 — Silent physics fabrication (fix first)

These are defensive patterns that produce **wrong engineering answers instead of errors**:

1. **Zero-filled force envelopes** — `crates/rdm-api/src/static_solve.rs` (pattern envelope):

   ```rust
   let my = sol.beam_end_forces.get(base + 4).copied().unwrap_or(0.0);
   ```

   If the solver output vector is short (indexing regression), the envelope reports **0 kN·m** and the EC3 check passes. Same pattern in `loads.rs`, `pushover.rs`, `tracegraph.rs` — the bulk of your 325 `unwrap_or*`.
2. **The solver invents boundary conditions** — `crates/rdm-api/src/shell.rs:230-239`: when `spec.supports.is_empty()`, it silently locks uz at "corners" (assumed = nodes 0–3!) and all-but-drilling at node 0. And `shell.rs:226`: `if *node < mesh.nodes.len()` **silently drops out-of-range support ids** — a typo'd support becomes a free node. This must be a `ModelIssue`, never a guess.
3. **The PDF report re-does physics in TypeScript, with invented defaults** — `apps/web/src/export/pdfBetChapters.ts`:
   - hardcoded ULS/SLS fallback `[["G",1.35],["Q",1.5]]`, hardcoded L/250, reactions re-summed client-side via `rx += f * (r[ni] ?? 0)`;
   - **hardcoded `STEEL_GRADES` table** (fy/fu as French-comma _strings_, E="210 000", γM inline) with `?? {fy:"235,0", fu:"360,0"}` — an unknown grade gets **S235 properties in a legally-signed note de calcul**. Direct violation of AGENTS.md "Zero Hardcoding"; the solver's catalog can disagree with the PDF.
   - `formatSupportDofs`: a support with all-false DOFs prints **"Ux, Uy, Uz"** — a free node rendered as fixed.
   - `fmt = v => Number.isFinite(v) ? v.toFixed(d) : "—"` — NaN becomes an em-dash, hiding broken values.
4. **`?? 0` on flat SoA arrays everywhere** — `SurfaceMeshes.tsx:82-83`, `pdfBetChapters` resultats chapter, `BeamMeshes.tsx`: `nodes[q0*3] ?? 0` fabricates coordinates at the origin. Root cause: untyped stride-contract buffers + `noUncheckedIndexedAccess` (good setting!) appeased with defaults instead of proven indexing.
5. **Reproducibility stamp hashing** — `rdm-model/src/canonical_hash.rs`: `raw.as_u64().unwrap_or_default() as u32` and a stringly `ID_REF_KEYS` list. A malformed id hashes as 0; a future entity with a new ref key silently escapes normalization — in the _audit-trail hash_.
6. **Persistence accepts anything** — `projectStore.ts:1433-1451` `normalizePersisted` checks the envelope then `raw as ProjectData` / `raw as PersistedEnvelope`. Your 230-line valibot `project.schema.ts` is used **only** for file import and URL share — not rehydration, not the WASM boundary. Even the schema itself is weak: `locked_dofs: v.array(v.boolean())` accepts any length (should be a 6-tuple), and `v.optional(..., default)` mirrors the Rust `#[serde(default)]` accept-and-fill culture.

## S1 — Panic paths in WASM (your AGENTS.md invariant is broken)

AGENTS.md §2: _"Never `.unwrap()`, `.expect()`, `todo!()`, `panic!()` in rdm-solver, rdm-cad, bindings/rdm-wasm."_ Reality:

| Site                              | Evidence                                                                                                                                                                                                                    |
| --------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `rdm-solver/src/validation.rs`    | **43 × `.expect("solve")`** — and this module is _exposed through the WASM bridge for the in-app Validation modal_ (its own doc comment). A benchmark regression panics the user's modal instead of reporting a failed row. |
| `rdm-cad/src/undo.rs:234-298`     | 4 × `.expect("undo"/"redo")` inside `pub fn thirty_scripted_sequences()` — a test scenario **compiled into production** (cfg(test) starts at line 307).                                                                     |
| `rdm-cad/src/modify.rs:512`       | `unreachable!("pending is always a trapezoid")`                                                                                                                                                                             |
| `rdm-shell/src/solver.rs:565-566` | `u_e.try_into().unwrap()` ×2 in stress recovery                                                                                                                                                                             |
| `rdm-note/src/note.rs:155`        | bare `unreachable!()`                                                                                                                                                                                                       |
| `rdm-api/src/handle.rs:358`       | `.expect("just ensured")` on the hot solve path                                                                                                                                                                             |
| `rdm-wasm/src/buffers.rs`         | `assert!(!slice.is_empty())` — an empty result is a legitimate state, not a panic                                                                                                                                           |
| `rdm-eurocode/src/lib.rs:88,102`  | catalog `.expect(...)` in OnceLock init (embedded data — lower risk, still a panic path)                                                                                                                                    |

Also: `validation.rs`'s 1,771 lines are benchmark _data-as-code_; it should be a table-driven runner returning `Result` rows.

## S2 — The WASM boundary is four competing decode lanes, and the safe one is dead code

This is the architectural core of the audit:

1. `workerClient.ts` raw lane: `engineCall(fn, ...args: unknown[]): Promise<unknown>` then **40 × `as Promise<X>`** casts, 17 methods that just return `Promise<unknown>` (pushing `unknown` into React → the 545 `??` fallbacks in `results.tsx`/`report.tsx`), plus the copy-pasted `typeof r === "string" ? JSON.parse(r) as X : r as X` idiom.
2. `wasmBoundary.ts` "fail-fast" lane — **security theater**: `isTraceNodeArray = Array.isArray(value)`, same for `isChapterLayoutArray`, `isG9ViolationArray`. `parseWasmJson` then _asserts_ `TraceNodeDto[]` on any array. The doc comment promises schema validation; the guards check nothing.
3. `engineResult.ts` `toEngineResult<T>` — `raw as T` when no guard passed.
4. `engineResult.ts` `parseValidatedEngineJson` — the **correct** valibot lane… imported **only by its own test file**. You built the right thing and wired it to nothing.

Around it:

- **`EngineFn`: a 66-member string union** mirrored by a **65-arm switch** in `fea.worker.ts` with positional `args[0] as string`, `args[1] as number[]`, and gems like `(args[1] as number) ?? 0` (missing member id silently becomes member 0). Every new endpoint touches 5–6 hand-synced places (EngineFn, worker arm, wasm export, DTO interface, FeaClient method, guard). That's your M22 velocity tax.
- **The only `any`**: `unwrapWasm(v: unknown): any` (`fea.worker.ts:943`) — recursive Map→object converter laundering everything to `any`.
- **Stringly-typed faults both sides**: Rust `ApiFault { kind: String, message: String }` with mixed conventions (`"invalid_model"`, `"Cad"`, `"Fem2d"`, `"surface"`…) ↔ TS `SolveFault { kind: string }` whose guard comment _admits_ it must accept every string. 117 `map_err(|e| e.to_string())` feed it. No discriminated union, no exhaustiveness anywhere.
- **82 endpoints take `project_json: &str`** and re-parse + re-resolve the whole project per call, despite the M19 `ProjectHandle` lane existing. The handle migration is half-done; the JSON lane is still the default.
- `serde_json::Value` in `canonical_hash.rs`, `golden.rs`, `desktop-core/commands.rs`, `rdm-trace` — typed cores with untyped seams.

## S3 — DRY / god modules

**Four hand-maintained mirrors of the same model:** `rdm-model` Rust structs → `project.schema.ts` valibot → `projectStore.ts` `*Data` interfaces → `workerClient.ts` **~60 DTO interfaces** (960 lines of declarations). Zero codegen. Drift is guaranteed; `SolveFault` already drifted.

**Three renderers of the same BET note:** `rdm-note` (Rust docx/PDF-A, `pdf.rs` 1,301 LOC), `pdfBetChapters.ts` (TS HTML→takumi-pdf), and React chapter components in `report.tsx` (`ConnectionReportChapter`, `DriftReportChapter`, `CoquesReportChapter`, `CompositeReportChapter`…). Drift/coques/composite/connections tables exist in all three stacks, each with its own formatting and fallbacks.

**God files (LOC):** `results.tsx` 2,310 · `rdm-mesh/lib.rs` 2,202 · `workerClient.ts` 2,082 (DTOs + transport + client + React hooks + singleton) · `rdm-cad/sections.rs` 1,927 · `report.tsx` 1,836 · `loads.tsx` 1,774 · `geometry.tsx` 1,623 · `projectStore.ts` 1,579 (model types + templates + quick-start geometry + id allocation + batch selection + dual persistence + undo sync + telemetry).

**Formatting/units anarchy:** 238 `.toFixed()` + 160 raw `*1000`/`*1e6` (63 in `CompositeSectionStudio.tsx` alone), while AGENTS mandates `Intl.NumberFormat` — which appears **twice** in the whole repo. French decimal commas are hand-baked into report strings. No `units.ts`, no formatter module.

**Persistence race machinery** (`projectStore.ts:1453-1578`): synchronous localStorage mirror on _every_ store change + debounced IDB, "newest `saved_at` wins" reconciliation, backfill of the loser, `.catch(() => undefined)` on writes (silent data loss), comments documenting E2E-race workarounds (M12.3, M14.0). This is complexity accreted to satisfy tests rather than one reliable write-behind pipeline.

**Unmaintainable dense files:** `pdfBetChapters.ts` is 48 "lines" at **635 chars/line average** (~30KB of single-line HTML template functions); `packages/emails/EmailLayout.tsx` 703 chars/line; `og-card.tsx` 352. These are agent-written files dodging review by shape.

## S4 — Hygiene & enforcement gaps

- **Workspace `Cargo.toml` globally allows `cast_precision_loss`, `cast_possible_truncation`, `cast_sign_loss`** — you disabled the exact lints that catch SI-unit bugs, then wrote 368 `as` casts.
- 29 `#[allow]/#[expect]` despite the "zero allow" rule; 4 are `allow(dead_code)` keeping corpses alive (`RNodeFireUnused` in `multi_material.rs`, unused `gauss_legendre_16` in `moment_diagram.rs`).
- oxlint runs **correctness-only**, and CI _weakens it further_: `--allow no-unused-vars --allow no-unused-expressions`. No `no-explicit-any`, no type-aware rules, no budget on casts.
- `apps/web/src/lib/domCaptureEngine.js` — a JS file fully lint-ignored inside a strict TS app; 18k LOC of vendored `three.module.js` lives in `src/export/vendor/` instead of resolving the pinned package.
- AGENTS.md invariants (zero panics, zero hardcoding, zero allow) are **prose, not gates** — every one of them is currently violated somewhere.

## What's genuinely good (build on this, don't rewrite it)

`strict` + `noUncheckedIndexedAccess`; zero `@ts-ignore` in hand-written code; zero empty catches; typed `thiserror` errors in the solver core; the G0–G6 CI ladder **plus G11 native-vs-wasm golden parity at 1e-9**; fuzz harness + `mutants.toml`; proptest/insta; the M19 handle/patch lane; and `parseValidatedEngineJson` itself. The skeleton of a rigorous system exists — the discipline just isn't mechanical.

---

# Ambitious action plan — 6 refactor milestones, ~12 agent sessions

North star: **zero fabricated physics, zero panic paths, one typed boundary, one model schema, one note view-model.** Run R1 immediately (it's cheap and stops the bleeding while M22 is in flight); R2–R3 before closing v3.3.0 since the WIP BET report is exactly the danger zone.

### R1 — The Ratchet (1 session): make AGENTS.md executable

- Fix the ~10 live panic sites (S1 table): `try_into` → typed error, `unreachable!` → fault, `buffers.rs` assert → empty-view support, move `thirty_scripted_sequences` behind `#[cfg(test)]`/fuzz.
- Workspace lints: `unwrap_used = "deny"`, `expect_used = "deny"`, `panic = "deny"` for lib targets (test carve-outs via `#![cfg_attr(test, allow(...))]`); re-enable the three cast lints **per crate** with reviewed exceptions.
- oxlint: enable `typescript` + `suspicious` categories, `no-explicit-any`; drop the CI `--allow` flags.
- Add `scripts/lint-budget.mjs` with **ratcheting counts** checked in CI: as-casts ≤ 691, `??`-fallbacks ≤ 545, `unwrap_or*` ≤ 325, `to_string` errors ≤ 117, panic-family = 0 in WASM-reachable crates. Numbers may only go down.
- **Gate:** CI red on any new violation; budgets committed.

### R2 — One Boundary (2–3 sessions): kill the four lanes

- New `packages/protocol`: **codegen DTOs from Rust** (`ts-rs` or `schemars`→JSON-Schema→valibot) — deletes the 60 hand-written interfaces and the valibot mirror drift.
- One `EndpointMap` type: `{ [K in EngineFn]: { args: [...]; result: DTO } }`. `FeaClient.call<K>` becomes generic; the worker's 65-arm switch becomes one typed dispatch table; positional `args[i] as X` disappears.
- **Every** response goes through `parseValidatedEngineJson` (wire the dead lane); delete `unwrapWasm: any`, the shallow `Array.isArray` guards, and the `as Promise<X>` lane.
- Faults: Rust `ApiFault` becomes an enum (`#[serde(tag="kind")]`, snake_case everywhere) → generated TS discriminated union; delete the 117 `to_string` funnels as you touch each endpoint.
- SoA buffers: one `strides.ts` module that validates lengths **once** at decode, then exposes typed tuple accessors — the `?? 0` soup dies with it.
- **Gate:** `as` budget in `wasmBridge/` ≈ 0; contract test per endpoint generated from `EndpointMap`; G11 still 1e-9.

### R3 — Physics Integrity (2 sessions): no silent answers

- Solver/API: every `unwrap_or(0.0)` on a force/displacement path becomes an `ApiFault`; auto-supports in `shell.rs` become an explicit template or a `ModelIssue`; out-of-range supports rejected.
- **Reports become pure renderers**: combination reactions, envelopes, deflection limits computed Rust-side (extend `SolveReport`); delete client-side recombination, the 1.35/1.5 fallbacks, `STEEL_GRADES` (use `catalog_materials`), the S235 fallback, and the `formatSupportDofs` bug. NaN renders a fault card, never "—".
- `canonical_hash`: typed serde instead of `Value` + string keys; golden-hash tests for renumbered models.
- Persistence: rehydration through the (codegen'd) project schema with real migrations; collapse IDB+LS race machinery into one write-behind store with a durable outbox; write failures surface a toast, not `.catch(() => undefined)`.
- **Gate:** golden PDF/HTML report fixtures byte-stable; a "corrupt payload" fuzz corpus that must produce faults, never numbers.

### R4 — Decompose (2–3 sessions)

- Split `workerClient.ts` → `protocol/` (generated), `client/` (transport, ~200 LOC), `hooks/`; `projectStore.ts` → `model/`, `persistence/`, `selection/`, `templates/` slices; `results/report/loads/geometry.tsx` → feature folders with ≤400-LOC components.
- `units.ts`: branded SI types + one locale-aware formatter; mechanically replace 238 `toFixed` + 160 raw multipliers (codemod + budget gate).
- One **chapter view-model** shared by React preview, takumi-pdf, and `rdm-note` docx; reformat `pdfBetChapters.ts` into real per-chapter modules; unify its private `tr()` with Lingui.
- Vendor hygiene: import `three` from the pinned package for the standalone export; port or properly isolate `domCaptureEngine.js`.

### R5 — Rust Core (2 sessions)

- `validation.rs` → data-driven benchmark table, `Result` rows, failures are data in the modal.
- Audit all 325 `unwrap_or*`: classify _legitimate physical default_ vs _error in disguise_; document each survivor.
- Delete dead code + all 29 allow attrs (or justify in Cargo.toml per your own rule); clone audit on hot paths against the existing criterion budgets.
- Finish the handle-first migration: the 82 `project_json: &str` endpoints become thin adapters over `ProjectHandle` queries.

### R6 — Keep It Honest (1 session, then permanent)

- Type-coverage ≥95% ratchet on `apps/web`; mutation-score gate on solver crates (you already ship `mutants.toml`); extend G11 parity to report view-models; rewrite AGENTS.md so every invariant points at the CI gate that enforces it.

**Priority order if you only do three things:** R1's panic fixes + budget ratchet → R2's single typed boundary → R3's report/solver de-fabrication. Those three convert this from "an impressive agent-built monorepo that can silently lie" into "a structural tool whose type system and CI make lying impossible."
