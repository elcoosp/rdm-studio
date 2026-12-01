# Session 33 (2026-12-01): **M20 close (v3.1.0) — calculation graph,
# BET-grade Note de calcul, "Why?" explorer, Ed25519 visa & G9 gate**

**Shipped (direct-to-green):**
- **Web wiring (M20.10, M20.13–M20.30, Part A/B/C):** all 12 note/trace
  endpoints (`trace_graph_json`, `trace_member_graph`, `trace_why_chain`,
  `note_layout_json`, `note_generate_docx`, `note_generate_pdf`,
  `note_visa_keypair`, `note_visa_sign_bytes`, `note_visa_verify_bytes`,
  `note_verify_bytes`, `note_revision_diff`, `note_g9_audit`) ride the
  `ENGINE_CALL` lane in `fea.worker.ts` + typed `FeaClient` methods
  (DTOs mirror the serde shapes) + the desktop `rdm-desktop-core`
  command registry 1:1 — the UI is transport-blind; the multi-hundred-kB
  .docx/PDF bytes ride a dedicated `NOTE_COMMAND` worker lane whose
  Uint8Array buffer TRANSFERS (zero structured-clone copy).
- **"Why?" explorer (M20.10/M20.11):** `components/trace/WhyDrawer.tsx`
  (StudioModal) — click/keyboard (Tab+Enter, Escape) on every check
  ratio of the Results EC3 rail and the Report EC3/ELU tables renders
  the full transitive chain (check → formula KaTeX/MathML → substituted
  values → inputs → clause → source pack with draft badge), resolved by
  `trace_why_chain` over `trace_member_graph` (per-beam graphs; 12th
  wasm export added for the wiring gap).
- **BET note studio (M20.12–M20.30):** `components/note/` —
  `BetNoteStudio` (cartouche M20.13 prefilled from the license store),
  `NoteChapters` (engine registry via `note_layout_json`, 4 trade
  presets M20.21, drag reorder M20.12, engine format chips M20.28,
  standards-first badge M20.22, annex summary/full M20.23, free-text
  blocks M20.29), `NoteRevisionsPanel` (indice freeze A/B/C… with
  frozen SHA-256 M20.14, engine diff « tableau des évolutions »
  M20.15), `NoteExportPanel` (client G9 gate M20.09 — export blocked on
  violations, .docx/PDF/A exports, Ed25519 visa sign M20.16, drag-drop
  Verify Note M20.30 with « visa invalide » detection),
  `noteRequest.ts` (pure assembly — engine multipliers, catalog areas,
  graph-derived packs; zero Eurocode math in TS).
- **Engine extensions:** `note_document_from_request` accepts
  `annex_full` (M20.23 full chain annex — A3 landscape) + `figures`
  (M20.19 3D snapshot with alt text) and registers the solver-output
  trace nodes (reactions `N{id}/{combo}/{comp}`, `inputs/mass`,
  `conclusions/eta-max`) so the rendered note audits G9-GREEN end-to-end
  (`request_note_graph` shared by render + audit; regression test pins
  the empty-violations contract).
- **Desktop parity:** `commands.rs` ENDPOINTS + dispatch arms for all
  12 endpoints (notes ride `CallOutput::Binary` → `engine_call_binary`),
  4 new registry tests (graph/why-chain, binary-lane docx/pdf,
  visa sign/verify/tamper, revision diff).
- **i18n (M20.26):** 96 new EN translations (0 missing in `en`),
  catalogs re-extracted + compiled; FR = source locale.
- **Docs (M20.32):** bilingual Starlight guides
  `guides/calculation-graph-and-bet-note.mdx` (EN + FR) — graph model,
  Why explorer, BET studio, revisions, visa verification.
- **E2E (M20.31):** `e2e/m20-note-trace.spec.ts` — Why drawer
  (results + report, keyboard path, Escape), .docx PK/OOXML bytes,
  PDF magic bytes, visa sign → intact verify → tampered « Échec de
  vérification », engine chapter registry + naval preset.

**Gates (this sandbox, rustc 1.100.1):** cargo fmt --check ✓; clippy
workspace `-D warnings` ✓ (2 pre-existing 1.100 lints fixed:
`map_unwrap_or` ×2, `cloned_ref_to_slice_refs`); `cargo test
--workspace` green (golden `seismic_cqc` snap regenerated — 10th-digit
codegen jitter under 1.100, physics within the 1e-9 band, M19
precedent); wasm-pack web build ✓; tsc --noEmit ✓; oxlint
(CI flags) 0 errors ✓; oxfmt clean on all touched files (48 pre-existing
HEAD files fail the locally-built oxfmt 0.78.0 — environmental drift,
left untouched for the parallel modal migration); vitest 23 files /
211 tests ✓ (incl. new noteRequest + noteStore suites); i18n
extract/compile ✓ (EN 0 missing).

**Open / follow-up:** full Playwright sweep on firefox (chromium is the
sandbox-backed project), de/es/pt_BR catalogs still carry 366
pre-existing missing translations (out of the M20 FR/EN scope),
`ship validate` + archive packaging in flight.

**Carryover:** none blocking — v3.1.0 ready for the release sweep.
