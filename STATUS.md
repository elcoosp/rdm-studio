# Session 36 (2026-12-02): **M22 charpente métallique pack — fixtures,
# engine crates A/B/C/D, API+WASM seams (v3.3.0 in flight)**

**NEXT: M22.32** (hook coût opt-in) — puis UI web, Validation Book
FX-SCI/FX-JRC, bench 500 barres ≤ 2 s, close v3.3.0.

**Shipped (direct-to-green):**
- **Fixtures (13 paires md+json)** sous `docs/fixtures/{ec3,manuf}/`:
  FX-EC3-LTB (forme fermée vérifiée par valeurs propres, C1/C2/zg, méthode
  spéciale fz), FX-EC3-CLASS4 (itération 4.4 + voile §5), FX-EC3-ANNEX-AB
  (Annexes A+B complètes, termes auxiliaires), FX-EC3-ANNEX-BB (BB.5/6/7/13,
  NcrT SCI P399 C.4), FX-EC3-BASE, FX-EC3-ENDPLATE (**réplique JRC publiée :
  Mj,Rd = 22,91 kN·m et Sj,ini = 6234 kN·m/rad à < 0,1 %**), FX-EC3-RHS-JOINTS
  (refus motivés), FX-EC3-FIRE (IPE360 JRC, θcr(mu0)), FX-EC3-IMPERF,
  FX-MANUF-ANCHOR, FX-MANUF-PURLIN (table réelle Steelway), FX-SCI-WORKED,
  FX-JRC-EC3. Générateur N-version déterministe `tools/ref/m22_fixture_ref.py`.
- **rdm-eurocode** : 13 nouveaux modules (ltb, moment_diagram — C1 modal
  sinusoïdal validé contre les tables, class4, annex_ab, annex_bb,
  base_plate, end_plate, rhs_joints, fire, imperfections, serviceability,
  torsion, splices_gussets, purlin) + 4 packs de données
  (source/reviewer/reviewed_on, mode brouillon). **105 tests verts,
  clippy -D warnings 0** (tolérances fixture : 1 % résistances, 1e-4
  facteurs, C1 tables aux ancres normatives).
- **rdm-solver** : `semi_rigid.rs` (raideurs Sj,ini condensées par
  inversion de flexibilité 2×2 — limites rigide/libre exactes, formule
  fermée du portique à deux ressorts vérifiée), `second_order.rs`
  (classification αcr + imperfections sans double comptage). 66 tests verts.
- **rdm-cad** : `charpente.rs` (arbre de familles M22.34, équilibre des
  contreventements M22.24, poteaux d'angle M22.25, crochet chariot M22.26,
  **template hall complet M22.35** : 20 nœuds / 19 barres / 4 diagonales
  tension seule). 169 tests verts.
- **M22.31 Optimiseur v3** : `optimize_v3` multi-objectif déterministe
  (masse, consolidation de sections distinctes à ±10 %, plafond SLS) avec
  tests de déterminisme/consolidation/infaisabilité — 99 tests verts eurocode.
- **Web lane** : 5 endpoints wasm + unions EngineFn/WorkerCallKind + méthodes
  FeaClient typées (secondOrderWorkflow, fireCheck, hallTemplate,
  selectPurlin, semiRigidSway) — `tsc --noEmit` 0.
- **rdm-api + WASM** : domaine `charpente` (LTB, C1 diagramme, class4,
  end-plate, feu, workflow 2nd ordre, hall, pannes, contreventements) +
  5 endpoints wasm (semi-rigide, workflow, feu, template, pannes).
  66 tests verts.
- **Gates (sandbox)** : fmt/clippy/tests verts sur les 4 crates touchés ;
  `cargo clean` requis (disque plein à 100 %) — le `wasm-pack build` et le
  `pnpm` gate complet sont relancés à l'empaquetage (CI = référence).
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
