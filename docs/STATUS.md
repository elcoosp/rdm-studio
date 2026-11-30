# Session 32 (2026-11-30): **M19 close (v3.0.0) — clustered Ritz vectors,
# Woodbury pushover, handle_* transport, Total DRY & Design Sync (v3.0.0)**

**Shipped (direct-to-green):**
- M19.17/M19.18 (A1): `rdm-solver::eigen_sparse` rewritten — **B-orthogonal**
  shift-invert Lanczos (the old basis was Euclidean-orthogonal while the
  operator is only B-self-adjoint → every structural Ritz pair failed),
  exact dense symmetric projection `T = VᵀBAV` maintained incrementally,
  `faer::Mat::self_adjoint_eigen(Side::Lower)` per extraction, Ritz vectors
  `Y = V·S` 2-pass B-orthonormalized before the true-residual filter, thick
  restart at the 120 cap. Companion fix: `assemble_modal_maps` now
  symmetrizes the rotated element mass (the map violated the RowMat
  symmetric contract → sparse/dense disagreed at 3.2e-8). The retired
  dense reference became an exact Rayleigh–Ritz subspace iteration in the
  `(K, M)` form (`modal_analysis_dense`). Tests: the formerly-OPEN
  3 888-DOF frame witness passes ungated (residuals < 1e-8 + Sturm
  certificate), and the first 10 eigenpairs of a 2 016-DOF frame match
  the dense path to 1e-8 (observed ~4e-14).
- M19.20 (A2): `rdm-solver::pushover` — sparse engine with ONE initial
  `StaticFactorization`; every hinge is an EXACT rank-2 Woodbury downdate
  (`ΔK = −U·K_cc⁻¹·Uᵀ`, Schur identity verified per event by an
  exactness valve); near-mechanism capacitances re-route to a true
  re-factorization (collapse semantics identical to the reference path);
  rank-cap resets. Parity test: identical hinge sequence/λs vs the
  reference. Perf gate (`handle_perf`): 100-member / 200-event-budget
  pushover completes 110 events in ~0.11 s (debug; ≤ 1 s asserted in
  release) — 108 Woodbury + 2 exact re-factorizations, no per-event
  global refactorization.
- M19.11/M19.21/M19.22 (A3): the 9 `handle_*` wasm exports wired into
  `fea.worker.ts` (ENGINE_CALL lane) + typed `FeaClient` methods +
  `workerClient.ts` DTOs; `apps/web/src/wasmBridge/handlePatch.ts` — the
  store↔handle patch bridge (typed `Patch` builders, < 2 KB boundary
  budget pinned by tests, inverse-driven undo/redo re-sync);
  `projectStore.ts` interactive edits (moveNode/removeNode/addBeam/
  updateBeam/setSupport/addNodalLoad/removeLoad) emit patches; desktop
  `rdm-desktop-core::commands` exposes the same `handle_*` endpoints over
  the identical registry contract — the UI is transport-blind.
- M19.24 (A4): `docs/migration-v2-to-v3.md` (FR + EN), `docs/roadmap/M19.md`
  M19.01–M19.24 ticked, this STATUS updated.
- Part B — Total DRY & Design Sync (`packages/ui`): canonical type scale
  (`--text-micro…--text-kpi`), radius scale (`--radius-xs…--radius-lg`),
  SVG semantic tokens in `tokens.css`; `app-tour.css` →
  `packages/ui/src/tour.css` (exported `./tour.css`);
  `packages/ui/src/viewport/palette.ts` — the shared Three.js/SVG palette
  consumed by BeamMeshes / ForceDiagrams3D / HeroViewport3D; ALL 29 app
  primitives now live in `packages/ui/src/primitives` (the app copies are
  1-line re-exports); duplicate `EngineeringIcons.tsx` +
  `NumberFlowValue.tsx` deleted (canonical `@rdm-studio/ui` sources);
  Button extended (primary/secondary/ghost/outline/danger/subtle ×
  xs/sm/md/icon-xs/icon-sm + active/shortcut/leadingIcon), Input extended
  (xs/sm/md + mono + unit chip); the 8 composed interior components
  (`StudioModal`, `SurfacePanel`, `KpiTile`/`KpiStrip`,
  `InspectorSection`, `MetrologyTable`, `PresetChipGroup`,
  `SvgDiagramFrame`, `ExportActionButton`); `packages/ui/src/designSync.test.ts`
  guardrail (ZERO arbitrary `rounded-[...]`, ZERO direct `@base-ui/react`
  imports inside `apps/`) + the 55-file radius codemod; the legacy
  hygiene law updated (zero ad-hoc radii, now enforced against raw
  arbitrary values).

**Gates (this sandbox):** rdm-model + rdm-solver + rdm-api + desktop-core
lib/integration tests green (progress_cancel 8/8 incl. 3 pre-existing
failures fixed; golden snapshots regenerated — the committed fingerprint
snap was already stale at HEAD); web tsc ✓; vitest 20 files / 197 tests ✓
(incl. the new handlePatch bridge tests + designSync guardrail);
@rdm-studio/ui build + typecheck ✓; wasm-pack web build ✓.

**Open / follow-up:** `cargo test --workspace --release` (release-profile
sweep — the debug sweep is green; the pushover ≤ 1 s budget asserts only
in release), the remaining clippy pedantic errors flagged by rustc 1.100
in test-only targets, i18n:extract/compile + egress lint + playwright
`--last-failed` re-run, and the full 18-modal migration to `StudioModal`
(the composed components + guardrails are in place; call-site migration
is the next session's first item). Details: `HANDOFF-M18-M19.md`.

**Carryover:** none blocking — v3.0.0-pre tag pending the release sweep.
