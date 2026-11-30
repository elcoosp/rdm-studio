# Session 31 (2026-11-30): **M18 close (M18.31/38/40/42) + M19 core on
# schema v3 arenas — ProjectHandle, reversible patches, incremental
# reanalysis, sparse eigensolver (v2.12.0-wip → v3.0.0-pre)**

**Shipped (direct-to-green, 0 stubs):**
- M18.31: `privacy.tsx` in-app/web page ("Aucune donnée ne quitte cette
  machine") with the proof table mapping every statement to its gate
  (egress-lint, `unshare -n` strace job); linked from legal/footer/
  SettingsPopover; i18n extracted and translated in en/fr/de/es/pt_BR,
  `i18n:compile` ✓, en.po completeness test ✓. Egress lint policy
  hardened (domain-likeness filter + documented metadata-host allowlist,
  binary-wasm junk excluded) — `node apps/web/scripts/egress-lint.mjs
  apps/web/dist` exit 0.
- M18.38: `rdm-desktop-core::crashlog` — sanitized local-only crash
  logs under `<app_data_dir>/crash-logs/` (7/7 tests) + panic hook in
  the Tauri shell (`app_data_dir()` resolved pre-builder).
- M18.40: `docs/desktop-install.md` — FR/EN end-user + offline IT
  deployment guide (WebView2 offline NSIS/MSI, dmg notarization,
  AppImage/deb/rpm, `.rdm`/`.rdmx` associations, crash-log paths).
- M19.02/M19.03/M19.04: `rdm-model::arena` (IdAllocator + Arena<T> +
  typed ids, proptest invariants), schema **v3** (`NextIds`, `hinges`,
  `stages`, `MemberHinge`), `migrate_to_v3` chained on load (v1→v2→v3,
  historical steps preserved, idempotence tested).
- M19.05/M19.06: `StructureIndex` O(1) id→slot maps wired through
  build_elements / assemble_case_vector / static_sparse / modal; upper-
  triangle stiffness storage (M18.42); `arena_assembly` criterion bench
  (1k/10k/50k with an in-binary legacy-scan comparison fixture).
- M19.07–M19.09/M19.12/M19.15/M19.16: `rdm-api::patch` (18-variant
  reversible patch vocabulary, atomic validate-then-mutate apply, exact
  inverses, typed errors, LoadArena monotonic load ids) +
  `rdm-api::handle` (`ProjectHandle`: dirty tracking per patch kind,
  content-addressed result cache keyed by the canonical model hash,
  `ReproStamp` with eurocode pack hashes, cache counters) +
  `rdm-model::canonical_hash` (id-gap + key-order independent).
  rdm-api lib tests 58/58.
- M19.13/M19.14: `rdm-solver::static_sparse::StaticFactorization`
  (`factorize_static`, `refactorize_with_symbolic` with pattern-drift
  pre-check + graceful fallback, `solve_case`) — shared single-source
  assembly (`assemble_static`/`symbolic_and_llt`) with the full solve
  path. Perf gates (`--release`, 10 005-node witness): load-only
  reanalysis keeps `k_assemblies == 1` and `factorizations == 1`
  (8.1 s full solve → 0.2–1.7 s re-solve); node move re-factorizes over
  the cached ordering (fallback proven safe on pattern drift).
- M19.17/M19.18/M19.19: `rdm-solver::eigen_sparse` — shift-invert
  Lanczos with full reorthogonalization over the faer sparse `LLᵀ`,
  true-residual certification, tridiagonal Sturm bisection + inverse
  iteration, sparse banded `LDLᵀ` inertia certificate; sparse paths
  engaged above the 600-DOF cap in modal/buckling (dense kept below for
  cross-checks). Green: closed-form Laplacian 1e-8, mid-gap Sturm count,
  5 000-DOF twin-chain certificate (0.93 s).
- M19.10: `bindings/rdm-wasm::handle_api` — `handle_open /
  apply_patch / undo / query_summary / query_case / query_stats /
  query_repro_stamp / export_json / close` over a registry;
  `wasm-pack build --target web` ✓ (pkg in `apps/web/src/wasm-pkg`).

**Gates (this sandbox, 2 vCPU):** rdm-model 28/28 ✓; rdm-desktop-core
crashlog 7/7 ✓; rdm-solver lib 54/54 ✓ (incl. eigen_sparse 3/3);
rdm-api lib 58/58 ✓; web: tsc ✓, vitest 18 files / 188 tests ✓
(incl. en.po completeness), vite build ✓, egress lint exit 0 ✓;
wasm-pack web build ✓.

**Carryover / next session (see HANDOFF-M18-M19.md):** M19.11 store ↔
patches + zundo; M19.20 sparse hinge condensation in pushover; M19.21
desktop handle endpoints + G11 re-run; M19.22 live-drag budget;
M19.23 full regression; M19.24 migration guide + version 3.0.0 +
roadmap ticks; the 3 888-DOF frame witness Ritz-vector validation
(the Laplacian certificate tests pass; the structural witness rejects
all pairs — diagnostic recorded in the perf test + baseline-M19.md).
