# Session 27 (2026-11-28): **Milestone M14 — Audit Hardening, 3D Wind &
# Snow EN 1991-1-3/1-4, Sway Classifier & Auto-Buckling EN 1993-1-1
# §5.2.2, Plastic Hinge Pushover EN 1998-1** on top of origin/main
# a9387c9, tree left dirty (zero commits, see ship.toml +
# .github/pr-body.md).

## M14 shipped in this session (implemented + tested)

1. **M14.0 — M13 residual E2E polish & engineering audit fixes:**
   - **M12.3 full-suite race:** `rehydrateProject()` now reads BOTH the
     IndexedDB entry and the synchronous localStorage mirror and loads the
     NEWEST `saved_at` stamp (monotonic `PersistedEnvelope` written on
     every change; legacy raw snapshots migrate to stamped envelopes on
     backfill; IDB writes are rejection-safe). The stale-debounce /
     late-pagehide write can no longer beat the fresh snapshot.
     4 new vitest cases (stamped envelope, legacy migration, corrupt
     snapshot, empty store) — 22/22 GREEN.
   - **EN 1998-1 §3.2.2.2 ascending branch:** `elastic_spectrum` now
     computes the exact `Se(T) = ag·S·[1 + (T/TB)(η·2.5 − 1)]` on
     `0 ≤ T ≤ TB` (was the wrong `2.5 + 0.5·T/TB` ramp: Se(0) = 2.5·ag·S!).
     New `damping_correction` (ξ in percent) + `elastic_spectrum_with_damping`;
     unit tests at T = 0, TB/2, TB + monotone rise + corner continuity for
     all 10 ground/type pairs. The WASM `seismic_spectrum_json` rides the
     fixed core through a native-testable `seismic_spectrum_ordinals`.
   - **CQC modal combination wiring:** Der Kiureghian correlation FIXED to
     the standard `ρ = 8ξ²(1+β)β^1.5 / [(1−β²)² + 4ξ²β(1+β)²]` (the old
     form saturated to 1 at β ≥ 0.9). New `seismic_modal_combine_json`
     (project → 6 modes → per-mode Se(T) → SRSS|CQC combined ×g +
     cumulative mass) + `SRSS | CQC` + X/Y/Z SegmentedControls in the Step 4
     seismic panel with the per-mode contribution table. Solver tests:
     ρ(1)=1, ρ(0.9)=0.473, monotone rise, CQC > SRSS for closely spaced
     modes; WASM tests: two parallel spans (β ≈ 0.7) correlate strictly.
   - **Zero-bytes-cloud `#p=` sharing:** `buildShareUrl` emits
     `<origin><path>#p=<lz-string>`; `readSharedPayload` reads the hash
     FIRST with the legacy `?p=` query fallback (raw regex — URLSearchParams
     would decode `+` and corrupt the lz-string alphabet); the payload is
     stripped from the address bar after hydration. `_studio.tsx` hydrates
     `#p=` before the first render; `report.tsx` emits the fragment form.
     5 new urlShare vitest cases (7/7 GREEN).
2. **M14.1 — `crates/rdm-climate` (NEW workspace crate, zero panics,
   pedantic-clean):**
   - EN 1991-1-4: terrain categories 0..IV (z0/zmin), kr, cr(z), Iv(z),
     qb, exact qp(z); Table 7.1 walls (A/B/C constant, D +0.8/+0.7,
     E −0.7/−0.5/−0.3 interpolated on h/d); Table 7.2 flat roofs
     (F −1.8, G −1.2, H −0.7, I ±0.2); Table 7.3a monopitch (θ=0/180
     anchors + interpolation); Table 7.4a duopitch (10 anchor rows × 5
     zones, same-sign interpolation, no crossing the ±5° flat gap) —
     every number verified against BS EN 1991-1-4:2005+A1:2010 pages
     37-45 (norm PDF, table images read directly).
   - EN 1991-1-3: French zones A1..E base sk, Ce/Ct, μ1/μ2 (Table 5.2),
     the three Figure 5.3 arrangements (undrifted μ1|μ1, drifted
     0.5μ1|μ1 and μ1|0.5μ1), s = μ·Ce·Ct·sk.
   - Member classification (windward/leeward columns, roof members per
     slope with zone-band ordering per Figure 7.8) projects tributary
     line loads (kN/m) into load cases W and S.
   - WASM `generate_climatic_loads_json(project, params)` returns the
     summary + preview + canonical `Load` array as a JSON STRING (the
     Vec<Load> serde-flatten guardrail); typed worker bridge
     `generateClimaticLoads`; Swiss Metrology `ClimaticLoadsModal.tsx`
     (vb/map, terrain, wind direction, spacing, zone, sk override, Ce/Ct,
     arrangement, live qp(z) & s preview, loads table, 1-click idempotent
     injection) with triggers: Step 3 `open-climatic-loads` + ⌘K palette
     `Générateur Vent & Neige (EN 1991)` + shell event.
   - 19 rdm-climate tests + 1 wasm test GREEN.
3. **M14.2 — Sway classifier & auto buckling lengths (EN 1993-1-1 §5.2.2):**
   - `buckling.rs`: `SwayClass::from_alpha_cr` (αcr ≥ 10 → non-sway);
     `column_buckling_lengths` derives per-column `k_y`/`k_z` from an
     EXACT local spring-column eigenvalue analysis (4-segment Hermite
     subdivision, end rotational springs = Σ 3EI_b/L_b of the connected,
     release-aware beams — the Wood η1/η2 restraint ratios, reported per
     end). Verified against the classical factors: k = 1.0 pinned-pinned
     (Ncr = π²EI/L²), k = 0.5 fixed-fixed, k = 0.699 fixed-pinned
     (ε = 4.493). Tension members return k = 0.
   - WASM `auto_buckling_lengths_json` (αcr + sway badge + per-column
     table) via the native-testable `auto_buckling_structure`;
     `AutoBucklingCard` in the Step 4 advanced rail: αcr readout, sway
     badge, column factor table, `auto-buckling-btn` applies (ky, kz) to
     every compressed column in 1 click. 2 wasm tests GREEN.
4. **M14.3 — Plastic hinge pushover (EN 1998-1):**
   - `pushover.rs`: exact event-to-event elastic-perfectly-plastic
     analysis — between hinge events the response scales linearly, so
     each hinge factor is exact (λ = 1/D(λ=1), monotone-clamped for
     same-level redistribution); hinge criterion
     `|My/Mpl,y| + |Mz/Mpl,z| + (N/Npl)² ≥ 1`; formed hinges release the
     end bending and inject the plastic capacity as nodal moments;
     mechanism collapse = solve failure; capacity curve (λ, δ_roof, Vb)
     recorded per event. Cantilever test: base hinge at the exact
     λ = Mpl/(P·L) and the cantilever mechanism closes right there;
     portal test: base-hinge chain walks up to the sway mechanism
     (monotone hinge sequence, ≥ 3 hinges, collapse detected).
   - WASM `pushover_analysis_json` + `PushoverPanel` in the Step 4
     advanced rail: uPlot capacity curve (δ cm / Vb kN), collapse badge,
     hinge formation table. 2 wasm tests GREEN.
5. **M14.4 — i18n, changelog & E2E:**
   - `v2.7.0` + `v2.6.0` USER_CHANGELOG entries (Lingui msg descriptors,
     spotlight-tour stops targeting the new M14 testids); brand-studio
     sync regenerated `releaseMeta.generated.ts` (19 releases);
     `i18n:extract` + `i18n:compile` run; en.po 100 % translated
     (the en.po completeness vitest gate GREEN — 11 files, 108 tests).
   - `apps/web/e2e/m14-climate-buckling-pushover.spec.ts`: 4 tests
     (#p= hash deep link, climatic generator + injection, auto-buckling
     αcr + (ky,kz), pushover curve + hinge table).
6. **Workspace:** `crates/rdm-climate` registered (7 members); wasm crate
   gains the rdm-climate dependency; `cargo fmt --all` applied.

## Verification gates run in this session

- `cargo test --workspace --all-features` ✓ 145/145 across the workspace
  (rdm-model 11 · rdm-eurocode 52 · rdm-mesh 6 · rdm-climate 19 ·
  rdm-solver 46 incl. 10 seismic + 5 buckling + 4 pushover · rdm-cad 2+9 ·
  rdm-wasm 25 incl. the new seismic/climate/M14 modules).
- `wasm-pack build bindings/rdm-wasm --target web --out-dir
  ../../apps/web/src/wasm-pkg` ✓ (rebuilt after every Rust change).
- `pnpm --filter web exec tsc --noEmit` ✓ · `pnpm --filter web i18n:extract
  && i18n:compile` ✓ · `pnpm --filter web test:unit` ✓ 11 files, 108 tests
  · `pnpm --filter web build` ✓ (171 precache entries).
- `pnpm --dir packages/brand-studio sync` ✓ (19 releases).
- `cargo fmt --all` ✓ applied; `cargo clippy -p rdm-climate -p rdm-solver
  -p rdm-wasm` ✓ 0 warnings on every M14 crate.
- NOT green at cutoff (documented residuals):
  1. `cargo clippy --workspace` — 14 pre-existing errors in
     `crates/rdm-mesh` (M13 baseline: map-with-zero-sized-value,
     manual midpoint, single-char bindings; last session skipped full
     clippy). NOT touched this session.
  2. Playwright e2e suite (chromium+firefox) not executed in-sandbox —
     the 4 M14 tests are authored against the locked testids.
  3. `pnpm --filter @rdm-studio/ui build`, site typecheck/build not run
     (time budget).

## Remaining for next session

1. Fix the 14 rdm-mesh clippy pedantic errors (M13 baseline), then the
   full `cargo clippy --workspace -D warnings` gate.
2. Run the full Playwright matrix (m12 + m13 + m14 specs, chromium +
   firefox) against a production build.
3. `pnpm --filter @rdm-studio/ui build` and `pnpm --filter site
   typecheck && build`.
