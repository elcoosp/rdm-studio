# HANDOFF — M18 close → M19 close (Session 32, IN PROGRESS)

> Status of this working tree: **dirty, uncommitted, mid-session**. This file is the
> exact continuation point for the next session. Do not trust `STATUS.md` yet — it
> still describes Session 31.

## Environment facts (this sandbox)

- Repo: `/home/z/my-project/rdm-studio`, clone of `github.com/elcoosp/rdm-studio`, HEAD `2c9d40c` (origin/main), branch `main`, tree dirty.
- Toolchain installed this session: rustup stable **1.100.1** (`~/.cargo/bin` — ALWAYS `export PATH="$HOME/.cargo/bin:$PATH"`), wasm32-unknown-unknown target, rustfmt, clippy, **wasm-pack 0.15.1**, **pnpm 12.18.0** (npm -g), **ship 0.2.1**.
- **DISK IS TIGHT (9.9 GB root)**: always run cargo with
  `export CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0` and `rm -rf target/debug` between phases (debug target dir balloons to ~6 GB). Workspace `Cargo.toml` now has `[profile.dev] opt-level = 1` + `[profile.dev.package."*"] opt-level = 3` (needed so the 2 000-DOF dense cross-check stays seconds).
- pnpm install for the web workspace has NOT been run yet (`pnpm install` from repo root; expect ~1-2 GB).

## PART A — state

### A1 (M19.17/18) — DONE, all tests green ✅

`crates/rdm-solver/src/eigen_sparse.rs` — rewrote `largest_eigenpairs_of_kinv_b`:
- Root cause of the old failure ("witness rejects all Ritz pairs, residual ≈ 1"): the old basis was **Euclidean**-orthonormal while `A = K⁻¹B` is only **B-self-adjoint** → the tridiagonal projection assumption breaks for `B = M ≠ I` (Laplacian tests with `B = I` passed, structural witness failed).
- New design: **B-orthogonal Lanczos** (2-pass full reorth in B-inner product) + **exact dense symmetric projection** `T = VᵀBAV` maintained incrementally (cached `A·v`/`B·A·v` images, stride-`cap` row-major, cap 120/96/64 by n) + `faer::Mat::self_adjoint_eigen(Side::Lower)` per extraction + Ritz vectors `Y = V·S` **2-pass B-orthonormalized** before the true-residual filter + **thick restart** at cap (keep best Ritz + 1 fresh random, rebuild = counted steps). Sparse tol in `modal_sparse_report` tightened to `1.0e-11`.
- **Critical companion fix in `crates/rdm-solver/src/modal.rs` (`assemble_modal_maps`)**: the rotated element mass `Rᵀ·m_local·R` carried floor-level rounding asymmetries (one-sided 1e-25…1e-9 entries, 181 mirror-missing keys) → the mass map violated the "full symmetric pattern" contract of `RowMat::from_map` (sparse path silently dropped entries; dense fold kept them). Fixed by symmetrizing per element: `let m_global = (&rotated + rotated.transpose()) * 0.5;`. This was REQUIRED for 1e-8 parity (it alone moved parity from 3.2e-8 → 4e-14).
- **Dense reference rewritten** (`modal_dense_report` in modal.rs): the retired deflated inverse iteration stalls at 2e-4 on jitter-split double modes (M17.06 floor) and the `M = L·Lᵀ`-transformed full EVD loses ~1e-7 (cond²(M): rotational inertia ~1e7 below translational). Final design: **Rayleigh–Ritz subspace iteration in the original (K,M) form** (block = 2·requested+8, DenseCholesky(K) applications, RowListMat matvecs, small p×p RR via faer EVD, cycle_cap 400, accept all-wanted residuals < 1e-10, floor-accept < 1e-8 for degenerate twin-span witnesses). New public API: `modal_analysis_dense` / `modal_analysis_dense_with` (exported from lib.rs).
- Tests in `eigen_sparse.rs`: `frame_witness_3888_dof_ritz_pairs_certified` (the formerly-OPEN witness, ungated, asserts residual < 1e-8 + Sturm certificate == 10) and `sparse_matches_dense_reference_at_2000_dof` (7×6×8 lattice = 2 016 DOF, 1e-8 ω parity + 1e-6 mass-ratio parity vs `modal_analysis_dense`). All green; full `cargo test -p rdm-solver --lib` = 56/56.
- `crates/rdm-solver/tests/progress_cancel.rs`: fixed 3 PRE-EXISTING failures (verified on pristine HEAD): beam witness grew a 3rd node (12 free DOFs so `n_free/3 ≥ 3`), and the buckling cancel test no longer pre-cancels the flag directly (it defeated the sink's cancel timestamp). 8/8 green.
- ⚠️ NOTE: do NOT change the `n_free/3` mode-count clamp — `rdm-api` seismic CQC/SRSS calibration (`cqc_lifts_closely_spaced_modes_over_srss`) depends on it (verified: passes on HEAD with clamp, fails without).
- **OPEN test failure**: `crates/rdm-api/tests/golden.rs::every_golden_endpoint_serializes_stable_json` (FAILED after my modal changes — presumably a golden JSON snapshot with modal fields that shifted; run `cargo test -p rdm-api --test golden` and either the golden needs regeneration per the crate's snapshot procedure, or a tolerance is needed). Everything else in rdm-solver/rdm-api lib tests is green.
- **Cleanup before delivery**: delete `crates/rdm-solver/tests/probe_residuals.rs` (temp diagnostic probe, references nothing in prod; it compiles green but is scratch).

### A2 (M19.20) — NOT STARTED ❌

`crates/rdm-solver/src/pushover.rs`. Plan (fully designed, see below):
- Per hinge event the working structure changes releases on ONE member end (local dofs 4,5) → `ΔK = −U·K_cc⁻¹·Uᵀ` with `U = Rᵀ·G_local` (G_local = coupling columns of the released dofs from the BEFORE-element's `k_retained` + retained_local_dof mapping; `data.rotation` maps local→global as `k_global = Rᵀ k_local R`), a **rank-2 Woodbury downdate**. Maintain a stack of `(U_j, P_j = K_prev⁻¹U_j, M_j = (−K_cc⁻¹)⁻¹ + U_jᵀP_j)⁻¹`; apply operator = LLᵀ solve + Σ rank terms. **Rank cap ~48** → refactorize via `refactorize_with_symbolic` (same symbolic) and clear the stack (bounds memory + error reset).
- RHS updates: plastic nodal moments appended to loads (cheap) + the released member's fixed-end-force change (rebuild only that member's element, use `scatter_element_load` from loads.rs; `build_elements` data is release-independent, releases are read inside `build_case_element` from the Beam).
- Response: end forces per member from displacements (`element.end_forces`) + reactions via `K_0·u` on locked DOFs (walk `stiffness_upper` map + rank corrections). Fall back to the full `solve_pattern` path when `settings.p_delta`, tension/compression-only members, or settlements are present.
- Add `#[serde(skip)] pub sparse_stats: PushoverSparseStats { n_factorizations, n_woodbury_updates }` on `PushoverReport` (serde(skip) keeps JSON stable — verify report_snapshots still pass).
- Tests: (1) parity fast-vs-reference on the portal frame (`hinge λ` sequence within 1e-9) — keep the old full-refactor path as a private `pushover_analysis_reference`; (2) perf gate `pushover_100_members_200_events_within_1s` in `crates/rdm-api/tests/handle_perf.rs` — **ungated** (runs in `cargo test --workspace --release`), 5×5-bay/story X-braced grid ≈ 105 members / 36 nodes, tiny sections so all 200 ends hinge, `max_hinges: 200`; assert `hinges.len() == 200`, `sparse_stats.n_factorizations` ≤ 3, `n_woodbury_updates == 200`, wall ≤ 1 s **only when `!cfg!(debug_assertions)`**.
- DoD ref: `docs/roadmap/M19.md` M19.20.

### A3 (M19.11/21/22) — NOT STARTED ❌

- `bindings/rdm-wasm/src/handle_api.rs`: the 9 exports already exist (`handle_open/apply_patch/undo/query_summary/query_case/query_stats/query_repro_stamp/export_json/close`).
- Wire them into `apps/web/src/wasmBridge/fea.worker.ts` (add `HANDLE_OPEN | HANDLE_APPLY_PATCH | HANDLE_UNDO | HANDLE_QUERY_SUMMARY | HANDLE_QUERY_CASE | HANDLE_QUERY_STATS | HANDLE_QUERY_REPRO_STAMP | HANDLE_EXPORT_JSON | HANDLE_CLOSE` request types; registry handleId is a number) and `apps/web/src/wasmBridge/workerClient.ts` (typed DTOs + FeaClient methods; patch payloads < 2 KB).
- `apps/web/src/state/projectStore.ts`: connect interactive edits (`moveNode`, `addBeam`, `deleteBeam`/`removeNode`, `setSupport`, `addLoad`/`addBeamSpanLoad`, `updateLoad`/`updateBeam`) to typed `Patch` commands (mirror `rdm-api::patch` 18-variant vocabulary, JSON-serialized) + `zundo` temporal history stores the INVERSE patch (from PatchOutcome) — undo/redo parity; live-drag path ≥ 30 updates/s (coalesce via the existing LIVE_SOLVE lane / latest-wins token).
- Desktop: `crates/rdm-desktop-core/src/commands.rs` expose the `handle_*` endpoints (mirror the wasm registry over a `Mutex<BTreeMap<u32, ProjectHandle>>`; commands `handle_open`, `handle_apply_patch`, `handle_undo`, `handle_query_summary`, `handle_query_case`, `handle_query_stats`, `handle_query_repro_stamp`, `handle_export_json`, `handle_close`), and `apps/web/src/wasmBridge/engineTransport.ts` `TauriTransport` routes them (they ride the existing `engine_call(endpoint, args)` seam — check `apps/desktop/src-tauri/src/main.rs` endpoint dispatch table needs the new endpoint names). G11 = desktop transport parity test suite (find `G11` in e2e/desktop tests; was 21/21 green at M18).
- There is a worker test pinning < 2 KB boundary traffic per edit (M19.10) — keep it green.

### A4 (M19.24) — NOT STARTED ❌

- Write `docs/migration-v2-to-v3.md` (FR + EN): `PROJECT_FORMAT_VERSION = 3`, typed arenas (`NodeId`/`MemberId`/`SurfaceId`/`LoadId`), `MemberHinge`/`hinges`/`stages` schema v3, the typed reversible `Patch` API + `ProjectHandle`, migration chaining v1→v2→v3 (idempotent, golden-tested), what breaks (`.rdm` breaking release v3.0.0).
- Tick ALL boxes `M19.01`–`M19.24` in `docs/roadmap/M19.md` (flip `- [ ]` → `- [x]`), update `STATUS.md` (root) + `docs/STATUS.md` (docs/STATUS.md does NOT exist yet — check; if missing, create following the root STATUS.md format) and `docs/perf/baseline-M19.md` (close the "OPEN: witness rejects all pairs" paragraph).

## PART B — NOT STARTED ❌ (packages/ui as single source of truth)

Measured duplication to eliminate: 5 fragmented CSS files, 579 raw hex colors in 77 files, 1 077 arbitrary `text-[...px]`, 344 `rounded-[...px]`, 129 hand-styled `<button>`, 28 `<input>`, 30 `<table>`, 297 `border-hairline` cards, 18 custom modals, 6 local primitives in `apps/web/src/components/ui/`, duplicate `EngineeringIcons.tsx` / `NumberFlowValue.tsx`.

- B1: extend `packages/ui/src/tokens.css` with type scale (`--text-micro: 0.625rem`, `--text-caption: 0.6875rem`, `--text-body-sm: 0.75rem`, `--text-body: 0.8125rem`, `--text-title-sm: 0.875rem`, `--text-kpi: 1.375rem`), radius scale (`--radius-xs: 2px` … `--radius-lg: 8px`), SVG semantic tokens (`--svg-accent`, `--svg-accent-soft`, `--svg-danger`, `--svg-ok`, `--svg-warn`, `--svg-grid`, `--svg-ink`, `--svg-ink-muted`, `--svg-surface`); keep WCAG AA `--color-ink-muted: #526071`. Move `apps/web/src/app-tour.css` → `packages/ui/src/tour.css` + `"./tour.css"` export in `packages/ui/package.json`; create `packages/ui/src/viewport/palette.ts` for shared Three.js colors consumed by `BeamMeshes.tsx`, `ForceDiagrams3D.tsx`, `HeroViewport3D.tsx`, `engineeringCatalog.ts`; strip duplicate rules from `apps/web/src/app.css`, `apps/site/src/styles/app.css`, `apps/docs/src/styles/custom.css`.
- B2: move `table.tsx`, `data-table.tsx`, `slider.tsx`, `toggle-group.tsx`, `scroll-area.tsx`, `resizable.tsx` from `apps/web/src/components/ui/` → `packages/ui/src/primitives/`, export via `@rdm-studio/ui/primitives`, leave 1-line re-exports in place (imports elsewhere keep working). Delete `apps/web/src/components/icons/EngineeringIcons.tsx` + `apps/web/src/components/NumberFlowValue.tsx` (import from `@rdm-studio/ui/icons` and `@rdm-studio/ui/interior`). Extend `Button.tsx` (`variant: primary|secondary|ghost|outline|danger|subtle`, `size: xs|sm|md|icon-xs|icon-sm`, `active?`, `shortcut?`, `leadingIcon?`) and `Input.tsx` (`size: xs|sm|md`, `mono?`, `unit?`).
- B3: build 8 composed components in `packages/ui/src/interior/` (exported from `@rdm-studio/ui/interior`): `StudioModal`, `SurfacePanel`, `KpiTile`+`KpiStrip`, `InspectorSection`, `MetrologyTable`, `PresetChipGroup`, `SvgDiagramFrame`, `ExportActionButton` — prop contracts listed in the task text; build on the existing `dialog.tsx`/Base UI primitives in the same folder.
- B4: migrate the 18 modals (list in task: CadImportDialog … WhatsNewModal) + 5 studio routes (`results.tsx`, `report.tsx`, `loads.tsx`, `geometry.tsx`, `supports.tsx`) + panels to `@rdm-studio/ui` — PRESERVE every `data-testid` and `aria-*`. Replace arbitrary `rounded-[...]`/`text-[...px]` across `apps/web/src/`, `apps/site/src/`, `apps/docs/src/`. Add `packages/ui/src/designSync.test.ts` (vitest, linkedom like the other ui tests) enforcing ZERO `rounded-[` occurrences and ZERO direct `@base-ui/react` imports inside `apps/`.

## Gates to run at the end (in this order, fix until green)

```bash
export PATH="$HOME/.cargo/bin:$PATH" CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
RUSTFLAGS="-D warnings" cargo test --workspace --release   # release profile is the task's stated gate
wasm-pack build bindings/rdm-wasm --target web --out-dir ../../apps/web/src/wasm-pkg
pnpm install   # not yet run
pnpm --filter @rdm-studio/ui build
pnpm --filter web i18n:extract && pnpm --filter web i18n:compile
pnpm --filter web exec tsc --noEmit
pnpm --filter web test:unit
pnpm --filter site exec tsc --noEmit
pnpm --filter web build
node apps/web/scripts/egress-lint.mjs apps/web/dist
pnpm --filter web exec playwright test --last-failed   # G11 transport parity lives here/desktop
```

## Handoff artifacts still to produce (AGENTS.md §5 — leave tree dirty, NO commits)

1. Update `STATUS.md` (+ create `docs/STATUS.md` if the task means it).
2. `.github/pr-body.md` (gitignored): reconciliation, milestones shipped, modules/seams, test evidence, remaining gaps, ending `Per-file history lives on main.`
3. `ship.toml` (gitignored): `base_commit = "2c9d40c…"`, Conventional Commits ≤ 72 chars, **exactly one `[[commit]]` block per dirty file** (including `ship.toml`, `.github/pr-body.md`, `STATUS.md`), ordered types → impl → tests → config/STATUS.md. Run `ship validate` until exit 0.
4. Zip clean tree → `/home/z/my-project/download/rdm-studio-m19-ui-dry.zip` excluding `.git/`, `target/`, `node_modules/`, `dist/`, caches, core dumps; prove with `unzip -l` (file count + size).
5. Delete `crates/rdm-solver/tests/probe_residuals.rs` before zipping.
