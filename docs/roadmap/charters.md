# Chartered epics, M37 and beyond (≈ 3 860 sessions)

**Rule.** A charter is **not executable**. Before the first session of an epic, run planning sessions `P-<epic>-01…` that (1) expand the charter into session lines in the format of `M14.md`, (2) write the milestone header (Goal, Fixtures, Milestone DoD), (3) list needed `FX-` fixtures in `fixtures-needed.md`, (4) get owner sign-off. Budgets below are in sessions (1 hour each). Order is priority order for the four trades; the owner may re-rank at any milestone boundary.

**Invariants for every epic.** `0 bytes cloud` stays true by default; every new check emits a calculation graph; coefficients come from reviewed packs; each epic ends with a hardening block of ≥ 15 % of its sessions and a Validation Book increment; the Tauri build gets parity tests.

| Rank | Epic | Sessions | Trade focus |
|---|---|---|---|
| 1 | **E-S Drawing and CAO** | 260 | all |
| 2 | **E-T Steel detailing handoff** | 180 | charpente |
| 3 | **E-V Lifting advanced** | 160 | levage |
| 4 | **E-U Naval and offshore advanced** | 220 | naval |
| 5 | **E-A Advanced nonlinear dynamics** | 220 | all |
| 6 | **E-C Bridges and heavy civil** | 260 | génie civil |
| 7 | **E-F Foundations advanced** | 200 | génie civil |
| 8 | **E-G Composite steel–concrete (EN 1994)** | 140 | charpente, civil |
| 9 | **E-I Cold-formed and stainless steel** | 120 | charpente |
| 10 | **E-D Fire engineering advanced** | 120 | all |
| 11 | **E-E Fatigue complete** | 100 | levage, naval |
| 12 | **E-H Timber and aluminium deep** | 160 | charpente |
| 13 | **E-B Prestressed concrete and time-dependent** | 180 | civil |
| 14 | **E-K National standards packs** | 240 | all |
| 15 | **E-L Solver scale** | 180 | all |
| 16 | **E-M Collaboration (opt-in, self-hosted)** | 160 | all |
| 17 | **E-N Parametric editor and plugins** | 200 | all |
| 18 | **E-O Local AI assistants** | 160 | all |
| 19 | **E-P Education suite** | 140 | schools |
| 20 | **E-Q Certification and QA programme** | 140 | all |
| 21 | **E-R Field and tablet** | 120 | all |
| 22 | **E-J Glass, masonry, precast** | 100 | civil |
| 23 | **E-W Docs, community, business operations** | 100 | all |

## E-S Drawing and CAO (260)
**Goal.** From model to drawing set in the BET's own conventions. **Scope.** Generated plans, elevations, sections and details with associative dimensions and tags; sheet management (A4–A0, scales, revisions); title blocks; layers and line types to French office standards; hatching and symbol libraries; DXF/PDF export with exact scale; steel member marks and numbering; schedules on sheets; revision clouds; print/plot profiles; drawing diff between indices. **Quality bar.** Dimensions are computed, never drawn by hand; round-trip to DXF is lossless for supported entities; plot at 1:50 measures within 0.1 mm. **Fixtures.** FX-DRAWING-CONVENTIONS (the firm's CAD standards).

## E-T Steel detailing handoff (180)
**Goal.** Hand clean data to detailing tools. **Scope.** Connection library with parametric joints (end plate, fin plate, cleat, splice, base) holding checks and geometry; IFC4 coordination models; DSTV/NC1 for simple parts only where a fabrication standard is supplied; Tekla/Advance Steel file-based workflows; bolt and weld lists; EXC-driven notes. **Quality bar.** Every library joint has geometry and checks that agree (same bolt count, same plates). **Fixtures.** FX-DSTV-SPEC, FX-DETAIL-LIBRARY.

## E-V Lifting advanced (160)
**Scope.** Full EN 13001 limit-state suite for crane structures (static, fatigue, stability), wind on cranes, rope and hoist selection data, mobile crane outrigger loads and ground pressure, tandem lifts, lifting-plan generator with checklists, load charts as data, jacking and skidding systems, temporary works (towers, propping). **Quality bar.** Every lifting output states the standard family; mixed-family checks refuse.

## E-U Naval and offshore advanced (220)
**Scope.** Stokes and irregular wave models, spectral analysis for fatigue (frequency domain), floating-body hydrostatics and intact stability, mooring statics, splash-zone and slamming loads, jacket installation, pile driving checks, topside lift and load-out, tubular joint fatigue with parametric SCFs and shell hot-spot cross-checks, stiffened-panel ultimate strength, collision/dropped-object screening. **Quality bar.** Each method names its governing rule set; all marked "aide au calcul, hors approbation de classe".

## E-A Advanced nonlinear dynamics (220)
**Scope.** Nonlinear time-history (fibre and hinge elements, P-Δ), soil nonlinearity springs, blast and impact (explicit central-difference option), base isolation devices (bilinear, friction pendulum as data), dampers, incremental dynamic analysis, fragility curves, response-history record selection and scaling. **Quality bar.** Energy balance and step-size convergence tests on every element type.

## E-C Bridges and heavy civil (260)
**Scope.** EN 1991-2 traffic models LM1–LM4, influence surfaces on shell decks, thermal actions, composite and RC/PT decks, bearings and expansion joints, cable-stayed and suspension statics via nonlinear core, construction stages, fatigue of steel bridges, assessment of existing structures. **Fixtures.** FX-EN1991-2, FX-EN1993-2, FX-EN1994-2, FX-EN1992-2.

## E-F Foundations advanced (200)
**Scope.** Piled rafts, pile groups with p-y curves as data, laterally loaded piles, sheet piles and anchored walls, basement walls, excavation stages, slope stability (limit equilibrium: Bishop/Janbu), settlement with layered soils and consolidation, NF P 94 series profiles (French practice) alongside EC7. **Fixtures.** FX-NFP94-*.

## E-G Composite steel–concrete (140)
**Scope.** EN 1994-1-1 composite beams (sagging/hogging, partial shear connection, studs), composite slabs with profiled decking, composite columns, construction-stage checks, serviceability with creep and cracking, vibration.

## E-I Cold-formed and stainless steel (120)
**Scope.** EN 1993-1-3 effective sections with interaction of local/distortional buckling, purlin and rail design from first principles (replacing supplier-table lookups), EN 1993-1-4 stainless rules, screw and rivet connections, sheeting diaphragm action.

## E-D Fire engineering advanced (120)
**Scope.** Parametric and natural fire curves (EN 1991-1-2), thermal analysis of sections by 2D FE (reusing `rdm-mesh`), temperature-dependent material laws, member fire checks for steel, RC and timber, global structural fire response using the nonlinear core.

## E-E Fatigue complete (100)
**Scope.** EN 1993-1-9 detail catalogue, EN 13001 and EN 1993-6 spectra, DNV hot-spot and effective-notch methods, crack-growth screening, fatigue-driven optimisation, damage maps on the 3D model.

## E-H Timber and aluminium deep (160)
**Scope.** CLT design (gamma and shear-analogy methods), timber-concrete composite, nail-plate trusses from supplier data, timber connections with long screws, EN 1999 plate buckling, extrusions with custom shapes via the section editor and FE torsion.

## E-B Prestressed concrete and time-dependent (180)
**Scope.** Post-tensioned and pretensioned members, losses (friction, anchorage slip, relaxation, creep, shrinkage), staged tensioning, crack control, anchorage zones by strut-and-tie, long-term deflections with step-by-step creep.

## E-K National standards packs (240)
**Scope.** Pack tooling and authoring guide; national annexes and national standards for DE, BE, NL, IT (NTC), ES (CTE), PL, UK (BS EN + UK NA), CH (SIA), and selected non-EU codes only where the owner commissions fixtures. **Rule.** Each pack ships "brouillon" until a licensed local engineer signs it.

## E-L Solver scale (180)
**Scope.** Multi-level substructuring, AMG preconditioners, out-of-core factorisation for desktop, GPU kernels if the M32 ADR supports it, distributed parametric sweeps on a local network of desktops (explicitly opt-in, LAN only), result compression.

## E-M Collaboration, opt-in and self-hosted (160)
**Rule.** Default builds contain no network code path. This epic adds an **optional, separately built** self-hosted relay for firms: end-to-end encrypted (server sees ciphertext only), organisation workspaces, real-time review, SSO for the relay only, audit export. The standard studio and desktop builds remain egress-free and the zero-egress tests keep running on them.

## E-N Parametric editor and plugins (200)
**Scope.** Node-based parametric modelling with deterministic evaluation and caching, library of node packs per trade, plugin marketplace on signed local bundles (no auto-download), plugin test harness, backward-compatible API policy.

## E-O Local AI assistants (160)
**Rule.** AI never produces a design-check number. **Scope.** On-device (or user-supplied endpoint, off by default) assistants for natural-language modelling that outputs a model for the engine to check, trace explanations in plain French/English, model-doctor suggestions, note proofreading for consistency (names, units, references) against the calculation graph, search across the user's own project library. **Quality bar.** Every AI-produced model is displayed as a diff the user approves; evaluation set of 300 prompts with expected models; no network by default.

## E-P Education suite (140)
**Scope.** Classroom mode (assignments with hidden reference solutions, automatic marking by trace comparison), step-by-step solution viewer (RDM6 heritage topics: beams, trusses, frames, sections), exercise libraries with randomised parameters, teacher dashboard computed locally from submitted files, school licences offline.

## E-Q Certification and QA programme (140)
**Scope.** Ongoing independent reviews, erratum handling, regression archives of customer-reported models (with permission), release qualification procedure, supplier/dependency review, documentation suitable for quality-system audits.

## E-R Field and tablet (120)
**Scope.** Tablet-first layouts, pencil sketch to model, photo and note capture attached to members, AR overlay of the model from glTF where the device supports it, offline sync via files, rugged-device performance targets.

## E-J Glass, masonry, precast (100)
**Scope.** Glass panel checks (data-driven national rules), masonry walls EN 1996 basics, precast element design and connections from supplier data.

## E-W Docs, community, business operations (100)
**Scope.** Theory manual, video-free interactive tutorials, template exchange, support tooling that stays local, pricing/licence operations, public roadmap page, contribution guide for standards packs.
