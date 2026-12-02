# Session 35 (2026-12-01): **M21 close (v3.2.0 in flight) — fixtures,
# interchange round-trips, engine tail, web wiring, full gates**

**NEXT: v3.2.0 release sweep** (manifest bumps + release notes + banner
render are the only remaining ship steps; `NEXT: M22.01` after the tag).

**Shipped (direct-to-green):**
- **Step 0 — clippy:** the full workspace `clippy --all-targets
  --all-features -D warnings -W pedantic` exits 0 (rdm-desktop excluded:
  no GTK in this sandbox — CI covers it with the 3a99738 workflow).
  Everything fixed in source; zero `#[allow]`/`#[expect]` added (the
  grep gate is clean). 72+ pedantic lints fixed across rdm-cad, plus
  `midpoint`/`unnested_or_patterns`/`assert_is_empty`/`type_complexity`
  and the rdm-solver/rdm-api stragglers. Two REAL bugs fixed on the way:
  the M21 cad-import handler dropped nodes/beams (export.rs) and the
  pnpm-lock.yaml carried a duplicated second document (restored from
  origin).
- **Step 1 — fixtures + interchange (M21.21/25/26):** 29 authored
  spec-valid fixtures under `docs/fixtures/` (15 DXF R12/AC1015 with
  layers/blocks/arcs/units, 8 IFC4 SPF analytical+geometry files, 6 SAF
  JSON models). `dxf_import_v2` (units → metres, layer→section wizard
  mapping, block explosion, arc/circle chord flattening, skipped-entity
  report) + `import_ifc4_analysis` (point connections, curve members,
  actions, I-shape profiles, materials, extruded-axis geometry members,
  mm→m) — every sample imports with a mapped/skipped report and the
  IFC/SAF round-trips are model-identical (11 integration tests).
- **Step 2 — engine tail + web:** `undo.rs` (grouped journal, 30
  scripted sequences), `studio_tools.rs` (palette v2 fuzzy search +
  recents + macro replay, shortcut conflict detection, template library
  export/import, hover ≤ 16 ms and edit-latency ≤ 16 ms witnesses at
  10 k), `doctor.rs` (15 faulty models + fix-its), `schedules.rs`
  (nomenclature CSV/XLSX with 1e-9 solver-mass parity, paint `Am/V`
  hand-checked on 5 profiles, weights by level + CoG). 9 new wasm
  endpoints (doctor/nomenclature/paint/weights/command-parse/shortcuts/
  dxf-v2-report/layer-suggestions) ride the ENGINE_CALL lane
  (fea.worker.ts + workerClient.ts FeaClient methods) into
  `M21StudioPanels.tsx` mounted in the geometry route — Lingui FR
  source + testIds (`m21.*`). M21.38 E2E benchmark spec
  (`e2e/m21-hall-benchmark.spec.ts`, ≤ 90 s scripted hall). M21.40
  docs FR/EN (`guides/cad-input-speed.mdx`).
- **Gates (this sandbox):** clippy 0 (above); `cargo fmt --all --check`
  0; core tests 164 (rdm-cad lib) + 11 (fixture round-trips) + model/
  solver suites green; `wasm-pack build --target web` 0;
  `pnpm --filter web exec tsc --noEmit` 0; `test:unit` 211 green;
  `pnpm --filter web build` 0. The full `cargo test --workspace` run is
  re-launched at packaging time (disk-bound in this sandbox — target
  cleaned; CI remains the authoritative runner for the desktop crate).

**Perf witnesses recorded:** 10 k selection ≤ 20 ms, 1 000-row paste
≤ 200 ms, hover 10 k ≤ 16 ms, edit 10 k ≤ 16 ms (all asserted in the
lib tests), E2E hall benchmark spec committed.
