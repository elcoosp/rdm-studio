# RDM Studio — Executable Roadmap (M13 → 2030)

Audience: the autonomous agent that runs 1-hour sessions, 5 to 10 per day, and the owner who reviews them.
Basis: `main` @ `a575718` (v2.5.0 + AGENTS.md update). M13 is in flight (v2.6.0) and is not in the tree I reviewed.
Everything below is a plan. Facts about the code were read from source, not executed (no toolchain in the planning sandbox). Every defect is therefore tagged **verify-first**: write the failing test before the fix.

---

## 0. How a session works (read this every time, it is short)

**Unit.** One session = one hour = one line `- [ ] **Mxx.nn**` in a milestone file under `docs/roadmap/`. IDs never change.

**Loop.**
1. Read `STATUS.md` top line `NEXT:` (an ID such as `M14.07`). If absent, take the first unchecked ID in the lowest-numbered unfinished milestone file in the ledger (§7).
2. Read, in this order and nothing else: this §0–§3, the milestone file header (Goal, Fixtures, Milestone DoD), and the single session line. Then read only the source files that line names. (`AGENTS.md` "context-lean wave execution".)
3. If the session line names a fixture `FX-…` that is missing from `docs/fixtures/`, **stop that session**: write `NEEDS-FIXTURE FX-…` in STATUS.md, set `NEXT:` to the next session that does not depend on it (`Needs:` tags say who depends on whom), and continue. Never fill a coefficient from memory.
4. Write the failing test first for any formula, parser or bug. Then implement. Then run the gates (§2) for the layers touched.
5. If you cannot finish in the hour, do **not** leave partial code: revert to the last green state, record what you learned under `BLOCKED Mxx.nn` in STATUS.md, and take the next independent session.
6. Close: tick the box (`[x]`), append a 5-line STATUS entry (ID, what shipped, gate results, numbers that matter, `NEXT:`), conventional-commit message ≤ 72 chars. The full `.github/pr-body.md` + `ship.toml` packaging of `AGENTS.md` §5 is done **only on the last session of a milestone** (the one named `… close`), not every hour.

**First run.** `STATUS.md` has no `NEXT:` line yet: add `NEXT: M13.01` as its first line and begin there.

**Order is strict** unless a line says `Needs:`. Do not start a later milestone because it looks more fun.

**Session sizing rule.** A line is sized to fit 60 minutes including gates. If you find a line is larger, split it as `Mxx.nn-a/-b` in the file and carry on; never silently shrink acceptance.

## 1. Who we are building for

Primary users: **dessinateurs / projeteurs and engineers in bureaux d'études (BET)** working in four trades.

| Trade | Typical jobs | What "fast and traceable" means |
|---|---|---|
| Charpente métallique | halls, portiques, fermes, pannes/lisses, contreventements, passerelles, assemblages, pieds de poteaux | portal frame → loads → verified members → connection → note de calcul in under 10 minutes; nomenclature (profils, masses, surfaces à peindre) in one click |
| Levage / manutention | ponts roulants, chemins de roulement, palonniers, berceaux, poutres de levage, œillets, structures de portiques | dynamic factors and load groups applied automatically; accessory checks (œillet, manille, élingues) with explicit capacity trace |
| Naval / offshore | seafastening, grillages, sea-fastening loads from ship motions, skids, jackets, lifting in marine operations, plated structures | motion → acceleration cases in one step; local plate/stiffener checks; fatigue hot-spot screening |
| Génie civil | portiques béton, planchers, voiles, semelles, murs de soutènement, descente de charges, pieux | slab/wall from the 3D model (shell), Wood–Armer to bars, fondations from reactions, EC8 where required |

**Non-negotiable product promises** (each has a test, §2 G7–G9):
- **P1 Rapidité CAO-calcul.** Budgets are in §3. They are CI gates, not aspirations.
- **P2 Note de calcul traçable.** Every number in a `.docx`/PDF note links to a clause, formula, inputs and units, and carries model hash, solver version and standards-pack versions. Revision index, checker visa and diff between indices are first-class.
- **P3 Confidentialité stricte.** `0 bytes cloud`: no model data, no filename, no usage event leaves the machine. Studio builds and the Tauri desktop build contain **no analytics code path** and a CSP/capability set that makes egress impossible. A Playwright test records every network request during a full workflow and fails on any third-party origin. (`apps/web/src/lib/productTelemetry.ts` can forward to Umami Cloud when `VITE_UMAMI_WEBSITE_ID` is set; M13.07 removes that path from the studio and keeps analytics for the marketing site only.)
- **P4 Desktop companion.** Tauri v2 from M18, native multi-threaded numerics, no 4 GB wasm32 ceiling, encrypted project files at rest, air-gapped installers and updates.

## 2. Gates (extends `AGENTS.md` §4)

| Gate | Command / rule | Applies when |
|---|---|---|
| G0 | fmt + clippy `-D warnings` + oxfmt + oxlint (as in AGENTS §4) | always |
| G1 | `RUSTFLAGS="-D warnings" cargo test --workspace --all-features` | Rust touched |
| G2 | wasm-pack build | bindings/solver touched |
| G2.5–G5 | tsr generate, i18n extract+compile (en 0 missing), tsc, unit tests | web touched |
| G6 | Playwright: chromium + firefox + **webkit (CI runner)** for flows changed | UI flow changed |
| G7 | **Zero-egress test** (§1 P3) | every milestone close; every session touching network, storage, export or share |
| G8 | **Perf budget** (§3) via `criterion` (Rust) and `vitest bench`/Playwright trace (web); regression > 10 % fails | kernel or hot path touched |
| G9 | **Traceability test**: every number rendered in a new report table has a trace id resolvable in the calculation graph (from M20; before that, a `CalcTrace` entry) | any new check or report section |
| G10 | `cargo deny check` + `pnpm audit --prod` (no high/critical) | milestone close |
| G11 | Cross-target determinism: wasm and native outputs agree to 1e-9 relative on the golden set | from M18, milestone close |

## 3. Performance budgets (targets; first measurement session records the baseline)

| Quantity | Budget |
|---|---|
| Blank project → first solved portal (template, 1 click, user typing nothing) | ≤ 2 s |
| Static solve, 1 000 nodes (wasm) / (native) | ≤ 150 ms / ≤ 40 ms |
| Static solve, 10 000 nodes (wasm) / (native, multi-thread) | ≤ 2 s / ≤ 500 ms |
| αcr, 4 modes, 1 000 nodes | ≤ 1.5 s wasm (from M19.19; before that, dense path capped at 600 DOF) |
| Pushover, 100 members, 200 hinge events | ≤ 1 s |
| Time-history, 1 000 DOF × 4 000 steps | ≤ 2 s |
| Shell model 20 k DOF | ≤ 1.5 s wasm, ≤ 400 ms native |
| Viewport | 60 fps at 20 k members; pick ≤ 0.2 ms |
| Note de calcul `.docx` for a 200-member model | ≤ 4 s; PDF ≤ 6 s |
| Cold start offline (PWA), first interactive | ≤ 3 s |
| Desktop cold start to interactive | ≤ 2 s |

## 4. Definition of Done

**Session DoD (every line):** S1 failing test first for formulas/bugs · S2 gates of §2 for touched layers green · S3 no `unwrap/expect/panic` in solver, cad, wasm, tauri command layer · S4 no stub, no TODO, no commented-out code · S5 every coefficient from `data/*.json` with `source`, never from memory · S6 UI strings via Lingui, `fr` source, `en` complete · S7 UI is keyboard-reachable and has a command-palette entry · S8 STATUS.md updated.

**Milestone DoD (the `close` session):** every session ticked · G0–G11 green on chromium, firefox, webkit · criterion baselines committed · Validation Book entries generated for each new benchmark · docs page FR+EN · release notes per `AGENTS.md` §6 · `docs/roadmap/` file marked `CLOSED` with measured numbers filled in · human review checklist appended (what a licensed engineer must sign).

## 5. Standards data and fixtures protocol

- All coefficients live in `crates/*/data/**.json` with fields `source` (standard + clause/table + edition + annex), `reviewer`, `reviewed_on`. Packs without a reviewer run in **draft** mode and every result they produce is labelled "brouillon" in UI and notes.
- **Fixtures** are provided by a human under `docs/fixtures/<standard>/FX-<id>.{md,json}`: a hand-calculation or a public worked example with inputs and expected values. The agent never invents them. Each milestone header lists the `FX-` ids it needs; `docs/roadmap/fixtures-needed.md` aggregates them so the owner can prepare them in parallel.
- **N-version rule.** For each new numeric kernel, a Python reference (numpy/sympy) in `tools/ref/` produces the expected values, written from the fixture or the closed form, not from the Rust. Rust tests compare against its JSON output.
- Do not copy normative text into the repo; store coefficients and clause references only.

## 6. Locked decisions (do not reopen)

1. **M13 (v2.6.0) is in flight.** `crates/rdm-mesh` (2D Delaunay), `fem2d.rs` (plane stress/strain, Mindlin plate), `Fem2dStudioModal`, `WhatsNewModal` + `driver.js` tours. **M15 extracts and reuses M13's kernels into `crates/rdm-shell`; no rewrite.**
2. **Tauri v2 desktop companion is M18**, immediately after the M17 hardening milestone.
3. Default locale `fr`, default national annex France, `en` complete.
4. Swiss Metrology design system stays; no new top-level steps; new analyses appear as **lenses** in Step 4 plus ⌘K entries.
5. Breaking changes to `.rdm` are allowed; every break ships with a migration and golden migration tests.
6. AI never produces a design-check number. It may build models, explain traces and flag anomalies (charter E-O).

## 7. Ledger (generated; do not hand-edit counts)

| Milestone | Title | Sessions | Release | File |
|---|---|---|---|---|
| M13 | Wrap-up, P0 fixes and v2.6.0 (12 sessions) | 12 | v2.6.0 | `docs/roadmap/M13.md` |
| M14 | Climatic loads (EN 1991-1-3/1-4), sway classifier, plastic pushover (42 sessions) | 42 | v2.7.0 | `docs/roadmap/M14.md` |
| M15 | Unified 3D shell-and-beam solver (45 sessions) | 45 | v2.8.0 | `docs/roadmap/M15.md` |
| M16 | Time-history dynamics, footing design (EC2/EC7), encrypted review links (46 sessions) | 46 | v2.9.0 | `docs/roadmap/M16.md` |
| M17 | Hardening: proof, performance, accessibility, resilience (25 sessions) | 25 | v2.10.0 | `docs/roadmap/M17.md` |
| M18 | Tauri v2 desktop companion (42 sessions) | 42 | v2.11.0 | `docs/roadmap/M18.md` |
| M19 | Model v3, engine handle, incremental analysis (24 sessions) | 24 | v3.0.0 | `docs/roadmap/M19.md` |
| M20 | Calculation graph and BET-grade Note de calcul (32 sessions) | 32 | v3.1.0 | `docs/roadmap/M20.md` |
| M21 | CAO speed for dessinateurs and projeteurs (40 sessions) | 40 | v3.2.0 | `docs/roadmap/M21.md` |
| M22 | Charpente métallique pack (40 sessions) | 40 | v3.3.0 | `docs/roadmap/M22.md` |
| M23 | Hardening II (16 sessions) | 16 | v3.4.0 | `docs/roadmap/M23.md` |
| M24 | Levage et manutention pack (40 sessions) | 40 | v3.5.0 | `docs/roadmap/M24.md` |
| M25 | Naval and offshore pack (44 sessions) | 44 | v3.6.0 | `docs/roadmap/M25.md` |
| M26 | Génie civil pack: reinforced concrete, foundations, seismic RC (44 sessions) | 44 | v3.7.0 | `docs/roadmap/M26.md` |
| M27 | Hardening III (16 sessions) | 16 | v3.8.0 | `docs/roadmap/M27.md` |
| M28 | Timber (EC5) and aluminium (EC9) (24 sessions) | 24 | v3.9.0 | `docs/roadmap/M28.md` |
| M29 | Seismic workflow EN 1998-1 (28 sessions) | 28 | v3.10.0 | `docs/roadmap/M29.md` |
| M30 | Nonlinear and staged analysis (28 sessions) | 28 | v3.11.0 | `docs/roadmap/M30.md` |
| M31 | Firm libraries, signed packs, review workflow (20 sessions) | 20 | v3.12.0 | `docs/roadmap/M31.md` |
| M32 | Performance engineering and scale (24 sessions) | 24 | v3.13.0 | `docs/roadmap/M32.md` |
| M33 | Independent verification program (18 sessions) | 18 | v3.14.0 | `docs/roadmap/M33.md` |
| M34 | BIM interchange and drawing output (24 sessions) | 24 | v3.15.0 | `docs/roadmap/M34.md` |
| M35 | Headless engine, scripting and plugins (18 sessions) | 18 | v3.16.0 | `docs/roadmap/M35.md` |
| M36 | v4.0 launch readiness (16 sessions) | 16 | v4.0.0 | `docs/roadmap/M36.md` |
| M37+ | Chartered epics (23) | ≈ 3860 | — | `docs/roadmap/charters.md` |
| **Total** | | **708 detailed + ≈ 3860 chartered = ≈ 4568** | | |

- At 5 sessions/day: detailed block ≈ 142 working days (~6.7 months); everything ≈ 914 working days (~3.6 years).
- At 10 sessions/day: detailed block ≈ 71 working days (~3.4 months); everything ≈ 457 working days (~1.8 years).

## 8. Cadence math

At 5 sessions/day the detailed block (M13–M36, 708 sessions) is about 7 months of work; at 10/day about 3.5 months. The chartered epics (M37+, `docs/roadmap/charters.md`) cover the remaining multi-year horizon. **Expansion rule:** before the first session of a chartered epic, run a planning session `Pxx` that expands the charter into session lines in the same format, adds its fixtures list and milestone DoD, and gets human sign-off. Never execute from a charter directly.

## 9. Standing risks

- **Wrong coefficient from the agent.** Controls: §5, mutation testing, human sign-off per pack.
- **Review bottleneck.** 5–10 sessions a day produce more than one person can verify. Every 4th–5th milestone is a hardening milestone and every milestone close carries a human review checklist; do not skip them to save time.
- **Webview differences on desktop** (WebView2, WKWebView, WebKitGTK): WebGL performance and quirks differ; M18 tests all three.
- **Liability.** Output informs real structures. Terms, "brouillon" labelling, and independent verification (M33) are part of the product, not paperwork.
