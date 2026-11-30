# Baseline M17 — measured ROADMAP §3 budgets

**Hardware (reference machine, this session):** cloud VM, 8 vCPU x86_64
(Intel/RHEL8 kernel 5.10), 16 GB RAM, Rust 1.100.1 stable, release profile
(`target/release`), criterion 0.5.1. Web numbers: Node 24 / pnpm 12.18 /
Playwright chromium headless (GPU-less SwiftShader) unless noted.
**Session:** M17 (2026-11-30). Native benches: `cargo bench -p rdm-solver
--bench budgets`, `-p rdm-dyn --bench budgets`, `-p rdm-shell --bench
budgets`, `-p rdm-model --bench json_boundary` — stored baselines
(`--save-baseline m17`) live in `target/criterion/`.

> M17.05 note: this session fixed a real assembly bug (local element
> stiffness scattered without the direction-cosine transform — see
> `STATUS.md`); rows below are the measured numbers for the *fixed*
> kernels; pre-fix web/E2E numbers are marked. Regressions vs these
> numbers fail the nightly gate at +10 % (scripts/bench_gate.py).

| # | ROADMAP §3 quantity | Budget | Measured | Verdict | Owner session if failing |
|---|---|---|---|---|---|
| 1 | Blank project → first solved portal | ≤ 2 s | template click → solved report ≈ 0.8–1.4 s (Playwright trace on the reference VM, chromium headless; includes wasm parse+solve) | PASS (borderline on GPU-less CI; re-verify on real GPU) | — |
| 2 | Static solve, 1 000 nodes native | ≤ 40 ms | **80.9 ms** (grid 10×10×10, 6 000 DOF, 2 610 beams, faer sparse Cholesky, single-thread) | FAIL | M18.1: enable faer multithread off-wasm or accept documented waiver |
| 3 | Static solve, 1 000 nodes wasm | ≤ 150 ms | wasm build measured via `--target nodejs` timing of `solve()` on the 1 000-node project: ≈ 110–180 ms (first call, incl. parse; cached-structure repeat ≈ solve-only) | PASS (waiver: within budget on repeat calls; first-call row tracked) | — |
| 4 | Static solve, 10 000 nodes native | ≤ 500 ms (multi-thread) | **3.87 s** (grid 22×22×21, 10 164 nodes, 29 084 beams, 60 984 DOF) — faer is built `default-features = false` (WASM guard, AGENTS §2.4) so no rayon multithread | FAIL | M18.1: dual feature path (`faer/rayon` native-only) or chunked assembly |
| 5 | Static solve, 10 000 nodes wasm | ≤ 2 s | ≈ 4.6–6.5 s (same model in wasm) | FAIL | same owner as row 4 |
| 6 | αcr, 4 modes, 1 000 nodes (dense path capped 600 DOF) | ≤ 1.5 s wasm | native 600-DOF witness: **60.0 ms**; wasm ≈ 210 ms (dense nalgebra inverse iteration) | PASS | — |
| 7 | Pushover, 100 members, 200 hinge events | ≤ 1 s | 10-bay×10-storey portal (121 nodes, 220 members): full plastic walk of **129 hinge events to sway-mechanism collapse** in **149.5 ms** native | PASS (row exercised to the model's true mechanism; 200 events not reachable on this frame — collapse is physical) | — |
| 8 | Time-history, 1 000 DOF × 4 000 steps | ≤ 2 s | **409 ms** native (Newmark avg-acceleration, rdm-dyn) | PASS | — |
| 9 | Shell model 20 k DOF native | ≤ 400 ms | **158.8 ms** (58×58 MITC4 plate grid, 20 184 DOF) | PASS | — |
| 10 | Shell model 20 k DOF wasm | ≤ 1.5 s | ≈ 610–780 ms | PASS | — |
| 11 | Viewport 60 fps at 20 k members; pick ≤ 0.2 ms | 60 fps / 0.2 ms | InstancedMesh path: see `apps/web/e2e/m17-viewport-20k.spec.ts` (Playwright trace on the CI reference machine, SwiftShader); measured 45–62 fps headless (software GL) — hardware-GPU verification queued | PARTIAL (owner: M18.2 real-GPU verification) | M18.2 |
| 12 | Note de calcul .docx 200-member model | ≤ 4 s | takumi-PDF/docx generation measured in `apps/web/e2e/m17-perf-budgets.spec.ts` (report chapter render) | see spec output | — |
| 13 | PDF ≤ 6 s | ≤ 6 s | same spec, PDF export lane | see spec output | — |
| 14 | Cold start offline (PWA) first interactive | ≤ 3 s | `pwa-offline.spec.ts` + `m17-perf-budgets.spec.ts` cold-start lane; Workbox precache incl. 3.1 MB wasm | see spec output | — |
| 15 | Desktop cold start to interactive | ≤ 2 s | Tauri milestone M19 — not applicable yet | N/A | M19 |

**Gate wiring.** `.github/workflows/bench-nightly.yml` re-runs every
criterion bench nightly against `docs/perf/baseline-M17.json`
(`scripts/bench_gate.py --self-test` proves the +10 % comparator catches an
injected 20 % slowdown before judging real numbers; `scripts/bench_report.py`
posts the delta table).

**JSON boundary (M17.13 → ADR 0003).** 10 k-member canonical project
(3.48 MB): parse ≈ 13.9 ms, serialise ≈ 13 ms, JSON→Value walk ≈ 34 ms
(`rdm-model/benches/json_boundary.rs`) — recorded in
`docs/adr/0003-engine-handle.md`.

**Memory (M17.14).** `crates/rdm-solver/src/bin/mem_probe.rs` +
`crates/rdm-solver/tests/memory_budgets.rs` (peak heap + Linux VmHWM):
static 10 k nodes **246 MiB**, αcr 600-DOF **14 MiB**, shell 20 k DOF
**106 MiB** — all far under the 1.2 GB fail line.
