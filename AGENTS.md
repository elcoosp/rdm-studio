# AGENTS.md — RDM Studio Autonomous Engineering Playbook

> **Core Evidence Rule:** A green test you wrote yourself is not evidence. Evidence is a type that compiles, an invariant that holds for any formula, or a number from a document you can name.

This repository (`rdm-studio`) is a **Local-First 3D Finite Element & Eurocode 3 Structural Engineering Workstation** built as a polyglot monorepo (**Rust / WASM + React 19 / TypeScript 7 / Three.js R3F**).

---

## 1. Source of Truth Documents (Read First)

- **`STATUS.md`** — Current milestone ledger (`M0..M8`), verified green gates, and the exact next milestone to implement.
- **`docs/ROADMAP.md`** — Definitive M14–2029 engineering roadmap, §3 physics/security fixes, locked product decisions, and accelerated Q1 2027 Tauri desktop milestone.
- **`ARCHITECTURE.md`** — Canonical module layout (§5), milestone roadmap (§18), Vite/Lingui/PWA config (§19.1–§19.3), and SI domain contracts (§19.4).
- **`DESIGN.md`** — _Swiss Metrology Workstation_ daylight tokens (`#F8FAFC` canvas, `#FFFFFF` panels, `1px #E2E8F0` hairlines, `#1D4ED8` Deep Cobalt accent), typography (`Inter` + `JetBrains Mono` `tabular-nums`), responsive mobile `100dvh` + `BottomSheet`, and v1.1 ergonomics (§7).
- **`mockups/`** — Visual reference screens (9 desktop, 5 mobile `390×844`, and `mockups/icons-sheet.html` containing the exact 32 `<svg viewBox="0 0 24 24">` engineering icons).

---

## 2. Non-Negotiable Architecture & Safety Invariants

> **Every invariant below points at the CI gate that mechanically enforces
> it** (M22-audit R1/R6 — prose invariants are gates, not aspirations):
> - `.unwrap()`/`.expect()`/`panic!` in WASM-reachable lib →
>   `cargo clippy` (`unwrap_used`/`expect_used`/`panic` = `warn`, elevating to
>   `deny` per crate) + `scripts/lint-budget.mjs` (`rustPanicFamilyWasmReachable`
>   ≤ baseline, ratchets to 0).
> - TS `as` casts / `??` fallbacks / `any` → `apps/web/.oxlintrc.json`
>   (`typescript` + `suspicious` + `no-explicit-any`) + the same lint-budget
>   ratchet (`tsAsCasts`, `tsNullishFallback`).
> - Eurocode hardcoding → `cargo clippy` + the report-renderer G9 audit.

1. **Pure Rust Core & Strict SI Units:**
   - All physics, sparse Cholesky (`faer`), modal analysis, 2D cross-section stress grids, DXF parsing, and Eurocode 0 / Eurocode 3 logic live exclusively under `crates/` in strict SI units (`m`, `N`, `Pa`, `rad`, `kg/m³`).
   - Display conversions (`mm`, `kN`, `MPa`) and locale formatting (`Intl.NumberFormat`) live exclusively in `apps/web/` — via `apps/web/src/lib/units.ts` (no raw `*1e3`/`toFixed` in feature code; gated by `lint-budget.mjs` `webToFixed`/`webRawMultipliers`).
2. **Zero Panics in WASM:**
   - **Never** use `.unwrap()`, `.expect()`, `todo!()`, or `panic!()` in `crates/rdm-solver`, `crates/rdm-cad`, `crates/rdm-api`, `crates/rdm-shell`, `crates/rdm-note`, or `bindings/rdm-wasm` lib targets. Propagate typed `thiserror` domain errors.
   - The WASM-reachable crates carry `#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]` so test code is exempt; lib code is not. The `scripts/lint-budget.mjs` ratchet tracks the residual count down to zero.
   - Zero `#[allow(...)]` or `#[expect(...)]` attributes outside `[lints.clippy]` in `Cargo.toml` (use `clippy::pedantic` instead of bare `pedantic` in Rust 1.100+).
3. **Zero Hardcoding:**
   - All Eurocode profile dimensions (`EN 10365`, `EN 10210`, `EN 10056`) and material properties (`EN 1993-1-1`, `EN 1993-1-4`, `EN 1999-1-1`) live in `crates/rdm-eurocode/data/*.json`.
4. **Known Build & Dependency Guardrails (Already Solved — Do Not Regress):**
   - **`faer` WASM compatibility:** Keep `default-features = false` on `faer` in `Cargo.toml` so `rand`/`rayon`/`spindle` do not break `wasm32-unknown-unknown`.
   - **Vite 8 plugin order (`apps/web/vite.config.ts`):** `TanStackRouterVite` MUST precede `@vitejs/plugin-react-swc` (with `@lingui/swc-plugin`). Keep `workbox.maximumFileSizeToCacheInBytes: 15 * 1024 * 1024` for `.wasm` caching and `optimizeDeps.exclude: ["rdm-wasm", "occt-import-js", "@takumi-rs/wasm"]`.
   - **Valibot v1 API:** Use `v.parse(SearchParamsSchema, search)` (never `Schema.parse(...)`).
   - **i18n (`fr` default, `en` secondary):** Keep `compileNamespace: "es"` in `lingui.config.ts` (prevents `module.exports` crash in Vite 8 ESM) and wrap all user-facing strings in Lingui macros (`t`, `<Trans>`). Never use ALL-CAPS eyebrow kickers in UI copy (`DESIGN.md` §1).
   - **`shadcn/ui` Component Primitives:** Use `shadcn/ui` (`apps/web/src/components/ui/*` + `components.json` for Tailwind v4) for all interactive UI controls (`Select`, `Dialog`, `Command`, `Tabs`, `Switch`, `Slider`, `Tooltip`, `Sheet`, `Table`), themed strictly with `DESIGN.md` tokens (`#1D4ED8` Cobalt, `4px` radius, `1px #E2E8F0` borders).
   - **Vector PDF & Offline Fonts:** Use `takumi-pdf` (`PdfRenderer`, NOT `@takumi-rs/wasm` raster output) with bundled `.ttf` fonts (`Inter` + `JetBrains Mono`) included in Workbox `globPatterns` (`ttf`).
   - **Standalone 3D HTML Export:** `three@0.187` ships `build/three.module.js` (no `three.min.js`); inline it via `<script type="module">`.
   - **3D Gizmo & WebGL Graceful Fallback:** Always wrap `<GizmoViewport />` inside `<GizmoHelper alignment="top-right" margin={[72, 72]}>` (never bare inside `<Canvas>`, which renders a 1m RGB block at `(0,0,0)`), and guard `<Canvas>` with a WebGL capability check + ErrorBoundary so headless GPU failures degrade gracefully. Run Playwright across ALL THREE engines (`chromium`, `webkit`, and `firefox`): NEVER disable or skip `webkit` — in Linux sandboxes, install its required system dependencies (`pnpm --filter web exec playwright install --with-deps webkit` or `playwright install-deps webkit`) so WebKit runs natively. Guard only ServiceWorker lifecycle specs (`pwa-offline.spec.ts`) to `chromium`, and guard mobile synthetic touch-drag assertions with `test.skip(browserName !== "chromium")` because Firefox headless touch-emulation locks Motion `drag="y"` pointers. Chromium launches through Bloodwright (`apps/web/e2e/fixtures.ts`, `bloodwright-core`); Firefox and WebKit keep stock Playwright launch options. Measure the launch adapter against Chrome and Blood Browser with `pnpm --filter web bench:bloodwright`.
   - **Clean Full-File Edits & `oxfmt` Whitespace:** `oxfmt` formats `.ts`/`.tsx` with 2-space indentation; prefer writing clean complete files or matching 2-space indentation rather than unasserted regex/tab replacements. Set `touch-action: none` on `BottomSheet` drag handles and `reuseExistingServer: !process.env.CI` in `playwright.config.ts`.
   - **97 Custom Engineering Icons (106 total with Workflow + Brand):** Port the exact `<svg viewBox="0 0 24 24">` paths from `mockups/icons-sheet.html` (32), `mockups/icons-sheet-v2.html` (12), and `mockups/icons-sheet-v3.html` (53) into `packages/ui/src/icons/EngineeringIcons.tsx` (`strokeWidth={1}`, `#0F172A` + `var(--color-accent)`).
   - **WASM Enum Serialization (`Load`):** Never return `Vec<rdm_model::Load>` directly via `serde_wasm_bindgen::to_value` (`#[serde(tag = "kind")]` + `#[serde(flatten)]` emits `{}`); serialize via `serde_json::to_string` in Rust and `JSON.parse` in TypeScript.
   - **`NumberFlow` Shadow DOM:** Keep `data-value={String(value)}` on `NumberFlowValue` so E2E tests can read numeric values directly without piercing Shadow DOM.
   - **Collinear `X`-Beam Torsion (`Rx`):** Every collinear `X`-axis template/quick-start model must lock `Rx` (`locked_dofs[3] = true`) on at least one support.
   - **Lingui Live Locale Re-render:** Shared header/overlay components using `t` macros must invoke `useLingui()` so they re-render immediately when `activateLocale` switches `FR ↔ EN`.
   - **Zero Raw HTML Form/Overlay Primitives:** Never emit raw `<select>`, `<details>`, `<input type="checkbox">`, `<input type="range">`, or hand-rolled `<div role="dialog">` in `apps/web/src/{components,routes,viewport3d}`; always use `@/components/ui/*` (Base UI) and `@/components/interior/*`, preserving locked E2E selectors (`N1`, `N2`, `combination-selector`, `sls-limit-selector`, `scale-modes`, `clear-supports`, `clear-loads`, `hero-cta`, `showcase-*`, `launch-*`, `.driver-popover-rdm`).
   - **Context-Lean Wave Execution:** Always prepend `$HOME/.cargo/bin` to `PATH` before probing `cargo`/`wasm-pack`/`ship`, and read files per-wave (in parallel) rather than reading the entire repo upfront.
5. **Canonical `TEST_IDS` Registry (`@rdm-studio/ui/testIds`):**
   - Every static `data-testid` used across `packages/ui`, `apps/web`, `apps/site`, and `apps/web/e2e` MUST be registered in `packages/ui/src/testIds.ts` (`TEST_IDS`, sorted alphabetically) and imported from `@rdm-studio/ui/testIds` in Playwright E2E specs (never hardcode `getByTestId("...")` or broken `'[data-testid={TEST_IDS.*}]'` string literals — always use template literals `\`[data-testid="${TEST_IDS.foo}"]\``).
6. **Reusable Design-System Components in `packages/ui` (`@rdm-studio/ui`):**
   - Build and reuse shared primitives, interior layout blocks, icons, and 3D viewport helpers inside `packages/ui/src/{primitives,interior,icons,viewport}` (re-exported via `packages/ui/src/index.ts` and package subpaths) instead of duplicating one-off components or hand-styled form/modal/tab markup across `apps/web`, `apps/site`, or `apps/docs`.
   - Any cross-surface modal MUST use `StudioModal` (portaled to `document.body` at `z-50`), any numeric/text field MUST use `Input` / `NumberFieldRoot` + `NumberFieldInput` (with `wrapperClassName` for layout width), and any tab bar inside bounded panels MUST use `SegmentedControl` with `fullWidth`.
7. **Zero Internal Milestone or Hardcoded Version Identifiers in User-Facing UI:**
   - **Never** render internal roadmap milestone tags (`M1`…`M20.32`, e.g., `M16.34`, `M20.10`) or hardcoded release version suffixes (`(v2.8)`, `(v3.1)`) anywhere in user-facing UI text, badges, titles, headers, or CTAs (metric bolt sizes like `M12`…`M36` in connection engineering tables are physical fasteners and remain allowed).
   - Version numbers in the UI are driven exclusively from `APP_VERSION` (`package.json`) and `releaseMeta.generated.ts`.

---

## 2B. Physics & Normative Code — HARD RULES (Machine-Enforced, CI Blocks)

- **R1 — ONE FORMULA, ONE OWNER:** A normative expression exists in exactly one function, tagged with a clause id. A second implementation of the same id is a build error (`just lint-physics`). Need it elsewhere? Call the owner; never re-derive.
- **R2 — NO INLINE MAGIC:** In `crates/*/src`, bare float literals are forbidden except `0.0`, `1.0`, `2.0`, `0.5`. Every empirical coefficient lives in `constants.rs` or `data/*.json` with `{ value, source, page_or_table, reviewer, reviewed_on }`. No source => you may not introduce the number.
- **R3 — DECLARE YOUR EPISTEMIC STATE:** Every `pub fn` that computes a resistance, stiffness, load, or geometric property carries either `#[verified(clause = "EN1993-1-1:6.50", oracle = "JRC WE p.112", by = "<human>", on = "YYYY-MM-DD")]` or `#[unverified(reason = "...", question = "...")]` (from `rdm-norm-macros`). Emitting `#[unverified]` is a SUCCESS; inventing a formula to make a test pass is a severe failure.
- **R4 — ORACLES ARE EXTERNAL:** Expected values in physics tests must carry `// oracle: <doc, page, table>`. Never generate a fixture from your own output. Never edit `docs/fixtures/**` or `data/*.json` in the same PR as the implementation.
- **R5 — INVARIANTS BEFORE EXAMPLES:** Every new element / section / check ships the applicable properties from `docs/INVARIANTS.md` before any numeric example test.
- **R6 — UNITS ARE TYPES AT BOUNDARIES:** Public physics signatures use dimensional newtypes (`Area`, `SecondMoment`, `SectionModulus`, `TorsionConstant`, `WarpingConstant`, `Force`, `Stress`, `Length` in `rdm_model::units`). Bare `f64` for a dimensional quantity is a build error at new `pub` boundaries.
- **R7 — DOC = TEST:** A `///` comment containing a formula (`=`, `\\frac`, `√`) must be a doctest asserting it or reference the clause id whose record generates it.
- **R8 — DEFER, DON'T GUESS:** Cannot cite the clause? Stop. Emit `#[unverified]` + the exact question in `HANDOFF.md`. Guessing is forbidden.
- **R9 — MILESTONE SIZE:** A milestone may introduce at most 3 new normative formulas. More than 3 means the milestone must be split.

### Mechanical Physics Gates (G1–G6 via `justfile`)
- **G1 (`just lint-physics`):** AST walk (`syn`) enforcing R1–R4 & R7 (`--mode warn` ratchet on legacy crates, `--mode deny` on new modules).
- **G2 (Dimensional Newtypes):** `rdm_model::units` strongly-typed SI quantities at public boundaries.
- **G3 (`docs/INVARIANTS.md`):** Formula-independent mechanical property tests across elements, cross-sections, resistance checks, solvers, and CAD.
- **G4 (`data/clauses/registry.toml`):** Human-signed oracle registry driving generated boundary/limit/worked-example tests.
- **G5 (Parity Gates):** Differential tests between every duplicated computation (`MixedModel` ≡ `rdm-solver`, `rdm-cad` ≡ catalog, TS `ProfileShapes` ≡ Rust outline, dense ≡ sparse eigensolver).
- **G6 (Unverified Quarantine):** `#[unverified]` functions may not feed release design verdicts without surfacing `"indicatif — non vérifié"` and are gated by `unverified_in_release_path == 0` at release.

---

## 3. Execution Philosophy (Direct-to-Green, No Ceremonial TDD Stalls)

- Ship as many consecutive complete milestones (`M_k`, `M_{k+1}`, ...) as context allows in one session, leaving zero partial or stubbed milestones.
- Implement clean, idiomatic code directly alongside comprehensive tests (`approx` at `1e-12`, `proptest` invariants, `insta` snapshots, `vitest` + `linkedom`, `playwright` E2E) so tests pass green on the first run.
- On `apps/web` routes, build real functional vertical-slice UI wired to the WASM Worker rather than placeholder text; omit unbuilt later-milestone widgets until their milestone.

---

## 4. Mandatory Quality Gates (Run for All Touched Layers — 0 Warnings)

- **G0 (Format & Lint):**

  ```bash
  cargo fmt --all --check && \
  cargo clippy --workspace --all-targets --all-features -- -D warnings && \
  pnpm --filter web exec oxfmt --check && \
  pnpm --filter web exec oxlint --deny-warnings && \
  node scripts/lint-budget.mjs
  ```

  The `lint-budget.mjs` ratchet (M22-audit R1) tracks `as` casts, `??`
  fallbacks, `unwrap_or*`, `to_string` errors, the panic family, and raw
  unit conversions; counts may only go down (raise = CI red).
- **G1 (Rust Tests):** `RUSTFLAGS="-D warnings" cargo test --workspace --all-features`
- **G2 (WASM Build):** `wasm-pack build bindings/rdm-wasm --target web --out-dir ../../apps/web/src/wasm-pkg`
- **G2.5–G5 (Web Routing, i18n, Types & Unit):**

  ```bash
  pnpm --filter web exec tsr generate && \
  pnpm --filter web i18n:extract && \
  pnpm --filter web i18n:compile && \
  pnpm --filter web exec tsc --noEmit && \
  pnpm --filter web test:unit
  ```
- **G6 (Browser E2E — when UI flows, 3D, PWA, or exports change):**
  - Run `pnpm --filter web test:e2e` (executes `chromium` + `webkit` in parallel at **8 workers** with native GPU/Metal, followed by `firefox` at **4 workers** with `webgl.disabled: true` so software WebGL never starves the main thread; use `pnpm --filter web test:e2e:fast` for fast `chromium` + `webkit` inner-loop checks).
  - **Zero `page.waitForTimeout(...)` policy:** NEVER add arbitrary `page.waitForTimeout` sleeps in `apps/web/e2e/*.spec.ts` — always synchronize on deterministic DOM/state assertions (`expect(locator).toBeVisible()`, `expect.poll(...)`, `waitForURL`, `waitForEvent`). Keep `serviceWorkers: "block"` globally in `playwright.config.ts` (except `pwa-offline.spec.ts`) to prevent 35 MB Workbox precache churn across parallel workers.

---

## 4B. Linux Sandbox, Disk-Budget & Platform Guardrails

When executing inside a constrained Linux container sandbox (typically ~10 GB rootfs, no `sudo`, no macOS SDK):

1. **Prevent Disk Exhaustion (`os error 28`):**
   - Never run unthrottled full-workspace `--all-features` test builds with full debug symbols (`target/` exceeds 3.5 GB).
   - Export `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0` (and `CARGO_PROFILE_TEST_DEBUG=0`) before invoking `cargo` or `cargo nextest run`.
   - Run `cargo nextest run` per touched crate (`cargo nextest run -p <crate> --no-fail-fast`) first; if `df -Pm .` drops below `2000` MB, prune `target/debug/incremental` or run `cargo clean -p <untouched-crate>` before continuing.
2. **Pinned Package Manager & Scoped `oxfmt`:**
   - Use the pinned `pnpm@12.18.0` (`corepack prepare pnpm@12.18.0 --activate` or `npx -y pnpm@12.18.0`) — older `pnpm 9` rejects the multi-document `pnpm-lock.yaml`.
   - **Never** run bare `oxfmt` at the repo root (it reformats R4-protected `docs/fixtures/**` and historical `docs/releases/notes/**`). Always run `pnpm --filter web exec oxfmt --check` or pass explicit modified file paths.
3. **Linux Sandbox System Dependencies (`rdm-desktop` & `../oxide`):**
   - Without `libwebkit2gtk-4.1-dev` / `libgtk-3-dev` (`sudo` unavailable), `rdm-desktop` fails C-library linking: pass `--exclude rdm-desktop` to workspace `cargo clippy` / `cargo nextest` and run full tests on `rdm-desktop-core`.
   - `apps/site` resolves `@oxide-fw/*` from sibling `../oxide` (`pnpm-workspace.yaml`). If `../oxide` is absent, skip `apps/site` SSR `meta()` tests and document it in `STATUS.md`.
4. **macOS Code Signing & Notarization:**
   - `codesign` and `xcrun notarytool` only execute on macOS runners (`macos-latest`). In a Linux sandbox, deliver `entitlements.plist`, `tauri.conf.json` signing/updater wiring, Ed25519 manifest/license verification tests in `rdm-desktop-core`, and `.github/workflows/release-desktop.yml` (`macos-latest` + `windows-latest`), documenting the runner boundary in `STATUS.md`.

---

## 5. Handoff & `ship.toml` Packaging Rules (Do Not Commit)

1. Update **`STATUS.md`** with completed milestones, verified gate results, and the exact next milestone.
2. Author **`.github/pr-body.md`** (gitignored) with reviewer-facing codebase documentation (reconciliation, milestones shipped, modules/seams, test evidence, remaining gaps, ending with `Per-file history lives on <BRANCH>.`).
3. Overwrite **`ship.toml`** (gitignored) with `base_commit = "<git rev-parse HEAD>"`, valid Conventional Commits (`subject ≤ 72` chars), and **exactly one `[[commit]]` block per dirty file** (including `ship.toml`, `.github/pr-body.md`, `STATUS.md`), ordered by dependency (`types → impl → tests → config/STATUS.md`).
4. Run `command -v ship >/dev/null 2>&1 || cargo install --git https://github.com/elcoosp/ship` and `ship validate` while the tree is dirty until exit `0`.
5. Create `rdm-studio-<SLUG>.zip` in the downloads folder containing `git ls-files` plus all untracked files (`ship.toml`, `.github/pr-body.md`, `STATUS.md`, and new source/test/config files), excluding only `.git/`, `target/`, `node_modules/`, and caches.

---

## 6. Release Process: Git Audit, Banners, GFM Notes, Manifest Bumps & GitHub Releases

Every tagged release (`vX.Y.Z`) follows a deterministic 5-step pipeline using Git history (`vPREV..HEAD`), `@rdm-studio/brand-studio` (`packages/brand-studio`), and `gh release`:

1. **Audit `git log` & `git diff` Since the Previous Release (`vPREV..HEAD`):**
   - Identify the previous tag (`vPREV=$(git describe --tags --abbrev=0)`) and inspect the full commit list, diff summary, and touched modules so every banner highlight and changelog claim is grounded in the exact code shipped:
     ```bash
     vPREV=\$(git describe --tags --abbrev=0)
     git --no-pager log --no-merges --oneline "\${vPREV}..HEAD"
     git --no-pager diff --stat "\${vPREV}..HEAD" -- ':!*.po' ':!*.po.ts' ':!pnpm-lock.yaml'
     git --no-pager diff --shortstat "\${vPREV}..HEAD" -- ':!*.po' ':!*.po.ts' ':!pnpm-lock.yaml'
     ```
   - Group the commits by subsystem (`crates/`, `bindings/rdm-wasm/`, `packages/ui/`, `apps/web/`, `apps/site/`, `apps/docs/`, `e2e/`) to derive the banner `title`, `subtitle`, 3–4 `highlights`, governing `standards`, and the GFM Architecture & Release Matrix.

2. **Align All Monorepo Manifests (`X.Y.Z`):**
   - Bump `"version"` to `"X.Y.Z"` across all 7 workspace manifests:
     - `package.json`
     - `apps/web/package.json`
     - `apps/docs/package.json`
     - `apps/site/package.json`
     - `packages/ui/package.json`
     - `Cargo.toml` (`[workspace.package]`)
     - `crates/rdm-cad/Cargo.toml`
   - Run `cargo check --workspace --quiet` to sync `Cargo.lock`.

3. **Output Copy-Pasteable Google Stitch Illustration Prompt & Render `1280×640` Banner (`@rdm-studio/brand-studio`):**
   - Register the release metadata (`version`, `title`, `subtitle`, `tags`, `stitchIllustrationPrompt`) derived from Step 1 in `packages/brand-studio/src/releases.ts`.
   - Output a ready-to-copy **Square (`1:1`) Google Stitch prompt** that instructs Stitch to name the screen `"vX.Y.Z"` (for effortless export renaming to `vX.Y.Z.png` in Downloads) while generating a **square (`1:1`)** pure isometric illustration centered on a solid `#FFFFFF` background with **zero rendered text, numbers, or logos inside the artwork itself**. The scene must be **technically evocative and physically coherent** with the actual structural engineering features shipped in `vPREV..HEAD` (valid load paths, realistic supports/rebar/connections/stress contours — no disconnected floating members or physically nonsensical artifacts).
   - **User-Performed Background Removal & AI Eyeball Review:** The user performs the background removal externally and provides the transparent-background PNG (`vX.Y.Z.png`). Before compositing the banner or committing, perform an **AI visual inspection ("eyeball review")** of the illustration to verify clean alpha transparency (no white halo/fringe), zero hallucinated text/numbers/watermarks, and physically coherent structural geometry.
   - **Resize & Compress to `512×512` Before Saving:** Resize and losslessly compress the user-cutout transparent PNG to max `512×512` (`sips -Z 512` + `pngquant` / Pillow `optimize=True`) and save it at `docs/releases/illustrations/vX.Y.Z.png` (keeping repository and bundle weight lean).
   - Render the final `1280×640` banner compositing `docs/releases/illustrations/vX.Y.Z.png` via:
     ```bash
     pnpm --dir packages/brand-studio render -- --version vX.Y.Z
     ```
          producing `docs/releases/banner-vX.Y.Z.png`.
   - **Mandatory AI Visual Inspection ("Eyeball Review") of the Illustration:** Before rendering the banner or committing, visually inspect `docs/releases/illustrations/vX.Y.Z.png` to verify clean alpha transparency (no white halo/fringe), zero hallucinated text/numbers/watermarks, and physically coherent structural geometry — regenerate or re-tune the cutout threshold if any defect appears.

4. **Generate & Audit GitHub-Flavored Markdown Release Notes (`docs/releases/notes/vX.Y.Z.md`):**
   - **Never alter historical release notes** (`v1.0.0.md` through `v2.6.0.md`).
   - **Read `docs/releases/notes/${vPREV}.md` first and mirror its exact GFM skeleton verbatim** (banner image, 4-link nav bar, `> [!NOTE]` summary, `## Architecture & Release Matrix` table, `## Detailed Engineering Changelog`, `> [!TIP]` zero-cloud callout, `<details>` commit/diff ledger, and `---` 5-link footer — do not invent new headings, badges, or layout variations).
   - Generate `docs/releases/notes/vX.Y.Z.md` programmatically using **atomic URL assembly (`safe-url-in-scripts`)**.
   - Clone `docs/releases/notes/${vPREV}.md` via a short single-line `node -e` script (avoiding multiline Markdown heredocs or nested backticks in generated scripts) and update the summary, matrix, and changelog sections (without any `<details>` commit ledger).
   - Match the exact canonical GFM structure of `v2.4.0.md`–`v2.6.0.md` with banner, summary, architecture matrix, and engineering changelog.
   - Run an automated post-write audit asserting `0` non-banner `://githubusercontent.com` URLs.

5. **Tag & Publish on GitHub with Release Notes Attached (`gh release`):**
   - Commit manifest bumps and release files to `main`, then push tags.
   - Attach `docs/releases/notes/vX.Y.Z.md` directly as the GitHub Release body via `--notes-file` and re-sync with `gh release edit` if refined.
6. **Sync & Author the `Nouveautés` Changelog Entry (M13.1 Single Source of Truth):**
   - Run `pnpm --dir packages/brand-studio sync` so the illustration watermark and generated release metadata are refreshed automatically.
   - Inside `apps/web/src/releases/userChangelog.ts`, update **all 4 places**: add `"vX.Y.Z"` at the top of `ReleaseVersion`, add the `"vX.Y.Z"` entry first in `USER_CHANGELOG`, prepend `"vX.Y.Z"` to `RELEASE_ORDER`, and bump `APP_VERSION` to `"X.Y.Z"`.
   - **Verify every `stop` in the new release's 4 cards (`route`, `clickSelector`/`event`, `selector`, `selector2`)** against real, mounted `data-testid` attributes in the target route/modal components (never invent placeholder IDs like `viewport-canvas` or `export-pdf-button`), and run `pnpm --filter web test:unit` (which asserts selector existence in `userChangelog.test.ts`).
   - Run `pnpm --filter web i18n:extract`, **translate every newly extracted `userChangelog.ts` `msgstr ""` entry in `apps/web/src/i18n/locales/{en,de,es,pt_BR}.po`**, and run `pnpm --filter web i18n:compile` so all 5 locales ship complete `Nouveautés` translations.

## Rust Test Runner
- Always run Rust test suites with `cargo nextest run` (e.g. `cargo nextest run -p <crate> --no-fail-fast`) instead of `cargo test` for parallel execution and fast feedback.
