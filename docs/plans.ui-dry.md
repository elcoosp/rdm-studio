Now we have the complete, 100%-measured map across all 177 UI files ()! Look at the exact metrics from the full codebase scan:

Complete UI DRY & Homogenization Backlog (Ranked by Impact)


1. Eliminate Duplicated Local Wrappers (@/components/ui/*) → Direct @rdm-studio/ui/primitives

• Finding: 26 files in apps/web/src/ still import from @/components/ui/{button,dialog,input,select,number-field,combobox,checkbox,switch,popover,label,textarea,table,data-table,kbd,progress,resizable,context-menu,dropdown-menu}.
• Root fix: Audit apps/web/src/components/ui/ — any thin re-export wrapper (dialog.tsx, button.tsx, input.tsx, select.tsx, checkbox.tsx, switch.tsx, popover.tsx, label.tsx, textarea.tsx, kbd.tsx, progress.tsx, resizable.tsx, context-menu.tsx, dropdown-menu.tsx, number-field.tsx, combobox.tsx, table.tsx, data-table.tsx) should either re-export directly from @rdm-studio/ui/primitives or be replaced across apps/web/src/ so there is one primitive implementation (packages/ui/src/primitives/*).

2. Deduplicate SpectralLogoCube & HeroViewport3D Between apps/site and @rdm-studio/ui

• apps/site/src/islands/spectral-logo-cube.tsx (517 lines): Exact duplicate of packages/ui/src/viewport/SpectralLogoCube.tsx — replace with a 20-line wrapper importing SpectralLogoCube (mode="hero") from @rdm-studio/ui/viewport.
• apps/site/src/components/HeroViewport3D.tsx (576 lines) vs apps/web/src/components/HeroViewport3D.tsx (502 lines): Near-identical 3D hero viewport scene (~500 lines duplicated) — extract a shared <HeroViewport3D> into @rdm-studio/ui/viewport and consume it in both apps/site and apps/web.

3. Replace Raw <input type="number"> & <select> with @rdm-studio/ui/primitives

• FootingStudioModal.tsx (15 raw <input>s) & DynamicsLensModal.tsx (5 raw <input>s): Migrate numeric inputs (B, L, h, d, c_nom, f_ck, f_yk, gamma_c, gamma_s, q_Rd, ag, seed, nModes, zeta) to @rdm-studio/ui/primitives (NumberFieldRoot / NumberFieldInput) so tabular numerals (font-data), stepper buttons, and Swiss Metrology focus rings are 100 % uniform.
• apps/web/src/routes/_studio/geometry.tsx (1 raw <select> + 3 raw <input>s): Migrate to @rdm-studio/ui/primitives (Select / NumberField / Input).

4. Replace Hardcoded Hex Colors in DOM/SVG UI with Semantic CSS Tokens (@rdm-studio/ui/tokens.css)

• Note: Three.js WebGL materials (BeamMeshes.tsx, ForceVectors3D.tsx, SupportMarkers.tsx, HeroViewport3D.tsx) legitimately use numeric/hex colors (@rdm-studio/ui/viewport palette.ts can centralize them).
• DOM / SVG components with hardcoded hexes to replace with var(--color-*) tokens:
	• CompositeSectionStudio.tsx (10 hexes: #E2E8F0, #1D4ED8, #EFF6FF, #475569, #0F172A, #FFFFFF, #94A3B8, #DC2626)
	• FootingStudioModal.tsx (9 hexes) & ConnectionStudioModal.tsx (8 hexes)
	• MovingLoadPanel.tsx (7 hexes) & Fem2dStudioModal.tsx (6 hexes)
	• routes/_studio/results.tsx (14 hexes) & routes/_studio/report.tsx (5 hexes) & routes/_studio/geometry.tsx (4 hexes)
	• apps/docs/src/components/TryInStudio.astro (#1D4ED8, #1538a8 → var(--color-accent) / var(--color-accent-hover)).

5. Migrate Raw data-testid="..." Literals to TEST_IDS (@rdm-studio/ui/testIds) + Add e2e/ to tsconfig.json

• 415 canonical IDs are now generated in packages/ui/src/testIds.ts.
• Replace raw data-testid="..." string literals in apps/web/src/ and getByTestId("...") in apps/web/e2e/ with TEST_IDS.*, and add "e2e" to apps/web/tsconfig.json "include" so any test ID typo fails tsc --noEmit immediately.
Once your local agent finishes the last 3 E2E tests (v160.spec.ts), which refactor batch would you like to run first:
• Batch A (Largest DRY win — ~1,000 lines removed): Deduplicate SpectralLogoCube and HeroViewport3D into @rdm-studio/ui/viewport across apps/site + apps/web, and consolidate apps/web/src/components/ui/* wrappers
• Batch B (Forms & Tokens): Migrate FootingStudioModal (15 inputs) + DynamicsLensModal (5 inputs) to @rdm-studio/ui NumberField and replace hardcoded SVG/DOM hex colors with var(--color-*) tokens
• Batch C (Static TEST_IDS + e2e Typecheck): Wire TEST_IDS across apps/web/src & apps/web/e2e and enable tsc --noEmit over e2e/
