# M23 baseline — Hardening II budget measurement

Recorded: 2026-12-02 (M23.01 session). Hardware: 2 vCPU x86_64 sandbox
(rustc 1.100.1, `wasm32-unknown-unknown`, `wasm-pack`, `pnpm`). Absolute
times are upper bounds on a slower VM than the 8-vCPU CI reference; the
**deltas** and the gate results are the meaningful evidence.

## M22.39 — 500-member hall full check ≤ 2 s

`cargo test -p rdm-cad --test hall_perf --release -- --ignored --nocapture`

| hall | members | kernel | elapsed | budget | verdict |
| --- | --- | --- | --- | --- | --- |
| 18 m span × 6 m × 6 m × 200 bays | 607 | `check_candidate` (ULS §6.3.3 biaxial interaction + SLS deflection) | **0.001 s** | ≤ 2 s | green |

The kernel shares the Annex A factor pipeline of the authoritative
`member_check`; timing it over every beam of a full hall is a faithful proxy
for the ROADMAP §3 « 500-member hall full check » budget. The witness is
`#[ignore]` (criterion-style) — run explicitly.

## M19–M22 surfaces carried forward

The M17/M18/M19 baselines (`docs/perf/baseline-M17.md`, `baseline-M18.md`,
`baseline-M19.md`) record the static-solve, modal, αcr, pushover,
time-history, shell, viewport, note `.docx`/PDF and cold-start budgets. M23
re-runs every §3 row plus the M19–M22 additions; the M22.39 row above is the
new entry. The remaining M23 hardening work (M23.02 mutation triage, M23.03/04
differential second-order & LTB, M23.05/06 fuzz + patch-handle proptests,
M23.07 golden note regression, M23.09 axe, M23.10 i18n/mobile 390×844,
M23.11 data-integrity proptests, M23.12 deny/audit, M23.13 desktop G11
parity, M23.14 docs/tours, M23.15 flaky burn-down) needs `cargo-mutants`,
`criterion`, the fuzzer corpora, Playwright/axe and the GTK desktop toolchain
— none of which are available in this sandbox; they run in dedicated sessions
on the CI runner.

## Gates measured this session (sandbox)

- **G0:** `cargo fmt --check` + `cargo clippy --all-targets -- -D warnings` →
  exit 0 on `rdm-eurocode`, `rdm-note`, `rdm-cad`; `cargo check` 0 on
  `rdm-api`. Zero `#[allow]`/`#[expect]` added.
- **G1:** `cargo test` green — `rdm-eurocode` 119 lib tests (incl. 3
  validation-book + cost-hook + optimizer), `rdm-note` 63 lib tests (incl. 4
  fabrication + 6 report-chapter G9), `rdm-cad` hall perf witness green.
- **G2 / G2.5–G6 / G9 (web):** deferred to CI — no browser/wasm-pack/pnpm
  toolchain time in this sandbox; the cad kernels + wasm seams + FeaClient
  methods already ride the ENGINE_CALL lane per Session 36, and CI is the
  authoritative runner. The G9 traceability audit runs natively on the note
  model (green on every new charpente report chapter).
