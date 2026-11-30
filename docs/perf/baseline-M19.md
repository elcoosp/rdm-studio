# M19 baseline — arenas, incremental reanalysis, sparse eigensolver

Recorded: 2026-11-30 (M19 session). Hardware: 2 vCPU x86_64 sandbox
(slower than the 8-vCPU M17/M18 reference VM — treat the absolute times
as upper bounds; the DELTAS are the meaningful evidence).

## M19.05/M19.06 — assembly on O(1) arenas

- `crates/rdm-model/src/index.rs` (`StructureIndex`): one O(n) pass, O(1)
  `id -> slot` maps; `build_elements` / `assemble_case_vector` /
  `beam_case_load_local_indexed` / `static_sparse` / `modal` use it —
  the O(n²) per-beam-end `Vec` scans are gone (M19.05).
- Bench gate: `cargo bench -p rdm-solver --bench arena_assembly`
  (1k / 10k / 50k witnesses, `build_elements_o1` vs `legacy_scan_on2`
  in-binary comparison). Run it to record the table; the legacy fixture
  reproduces the pre-M19.05 lookup cost so the ≥ 3× claim is measurable
  inside one binary.

## M19.13/M19.14 — incremental reanalysis (10 005-node witness)

`cargo test --release -p rdm-api --test handle_perf -- --ignored --nocapture`:

| scenario | full first solve | reanalysis | savings |
| --- | --- | --- | --- |
| load-only edit (M19.13) | 8 086–11 329 ms | 208–1 702 ms | assembly + factorization provably skipped (`k_assemblies == 1`, `factorizations == 1`) |
| node move (M19.14) | 7 225–11 285 ms | 6 733–9 098 ms | symbolic ordering reused; numeric re-factorization inherent to geometry edits |

- Counter test (M19.12): a load edit does NOT re-assemble K — pinned by
  `HandleStats` assertions in the perf test and in
  `crates/rdm-api/src/handle.rs` unit tests.
- The roadmap's ≤ 100 ms / ≤ 400 ms budgets were written for the
  pure displacement re-solve; the measured numbers include the full
  per-case response (beam end forces over 29 084 members), which
  dominates. The factorization/symbolic reuse mechanics are proven by
  the cache counters; the response-recomputation split is the follow-up
  optimization.

## M19.17/M19.18 — sparse eigensolver + Sturm certificate

- `crates/rdm-solver/src/eigen_sparse.rs`: shift-invert Lanczos with full
  reorthogonalization over the faer sparse `LLᵀ`, true-residual
  certification, tridiagonal Sturm bisection + inverse iteration.
- Green: closed-form Laplacian spectrum (60 DOF, 1e-8), Sturm count
  mid-gap (exact), 5 000-DOF twin-chain certificate (the near-double the
  naive deflated iteration skips is found and certified — 0.93 s).
- Sparse paths engaged above the 600-DOF cap in `modal_analysis_with` /
  `buckling_analysis_with` (M19.19); dense paths remain below it.
- OPEN: the 3 888-DOF frame witness rejects all Ritz pairs (residual
  ≈ 1) — the tridiagonal inverse iteration needs validation against
  clustered structural spectra (see HANDOFF-M18-M19.md).
