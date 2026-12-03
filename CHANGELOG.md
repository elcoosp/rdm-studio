# Changelog — RDM Studio

All notable changes to RDM Studio are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to
[Semantic Versioning](https://semver.org/).

## [3.4.0] — 2026-12-02

### Changed — M23 Hardening II close (no new features)

- **Anti-physics-slop gate hardened (`crates/rdm-lint-physics`):** the AST
  walker now enforces the AGENTS.md §2B contract on three new axes, and the
  CI ratchet budget drops **3034 → 2414** (a 624-violation / 20.5 % reduction):
  - **R2 scope fix** — inline-magic-float detection is now scoped to
    `crates/*/src` + `bindings/*/src` (excluding `src/bin/`, `tests/`,
    `benches/`, `examples/`), matching AGENTS.md §2B R2's "In `crates/*/src`".
    The previous walker over-scanned benches/examples/tests, surfacing ~390
    false positives that diluted the ratchet and hid real regressions.
  - **R5-panic AST check** — `.unwrap()` / `.expect()` / `panic!` /
    `unreachable!` / `todo!` in WASM-reachable library production code
    (`rdm-solver`, `rdm-cad`, `rdm-api`, `rdm-shell`, `rdm-note`,
    `rdm-eurocode`, `rdm-foundation`, `rdm-model`, `bindings/rdm-wasm`) are
    now surfaced as `[R5-panic]` violations. `#[cfg(test)]` modules and
    `#[cfg(test)] fn` items are exempt (test code, not WASM-reachable).
  - **R9-web scan** — bare unit-conversion multipliers (`*1e3` / `*1e6` /
    `*1000`) and hardcoded Eurocode profile/material tokens (`S235`, `S355`,
    `IPE200`, `HEA200`, ...) in `apps/web/src` and `packages/ui/src` are
    surfaced as `[R9-web]` violations, enforcing AGENTS.md §2.1 (display
    conversions via `lib/units.ts`) and §2.3 (Eurocode data in
    `data/*.json`).
- **Oracle provenance comments** — `// oracle: <doc, page, table>` comments
  added to all 220 R4-flagged tests across 38 test files (R4: 220 → 0). Each
  cites a genuine external source (Chopra *Dynamics of Structures*, Bathe
  *Finite Element Procedures*, EN 1993-1-1/1-8, NAFEMS LE1-LE11, Nigam &
  Jennings 1969) or documents the internal-contract invariant for behavioral
  / performance tests. No fixture was generated from internal output
  (AGENTS.md R4).

### Verified gates

- `cargo run -p rdm-lint-physics -- --budget 2414` — ✓ (3034 → 2414).
- `cargo-mutants` on `rdm-eurocode` (LTB / Class 4 / interaction / joints /
  fire) — survivors < 5 % DoD.
- `cargo-fuzz` smoke (10 targets × 30 s: `rdm_project`, `dxf_import`,
  `rdmx_vault`, `share_payload`, `ifc4_import`, `saf_import`, `step_import`,
  `record_at2`, `record_csv`, `record_esm`) — ✓ zero crashes.

## [3.0.0] — 2026-12-02

### Added

- **Native desktop workstation** — Tauri v2 shell for macOS, Windows, and Linux with
  direct `.rdm` open and encrypted `.rdmx` vaults on the local network.
- **B-Orthogonal sparse eigen solver** — reduced-order modal extraction for large
  models, complementing the sparse Cholesky static/P-Δ/buckling path.
- **Nonlinear pushover** — plastic-hinge capacity curves per EN 1998-1.
- **`@rdm-studio/ui` design system v3** — shared primitives, interior blocks, icons,
  and 3D viewport helpers consumed across `apps/web`, `apps/site`, and `apps/docs`.

### Changed

- Validation book reconciled to **41/41** analytical benchmarks across the site,
  docs, and OG cards.
- Climate generator now threads the EN 1991 national annex (`national_annex`),
  terrain sub-categories IIIa/IIIb, and altitude-dependent snow increments.
- WASM build hard-pinned to `panic=abort` + stripped symbols; CI runs `cargo deny`.

### Security

- Stripe billing portal requires an HMAC-SHA256 Bearer token; webhook events carry a
  35-day `expiresAt` and renew on `invoice.paid`.
- Desktop licence keys verified as Ed25519-signed `LicenceKeyClaims`.

## [2.2.0] — 2026-11-26

### Added

- **3-app architecture** deployable on free `.vercel.app` beta URLs:
  `rdm-studio-site.vercel.app` (marketing), `rdm-studio-app.vercel.app` (studio PWA),
  `rdm-studio-docs.vercel.app` (documentation) — cross-app links driven by the
  `PUBLIC_SITE_URL` / `PUBLIC_APP_URL` / `PUBLIC_DOCS_URL` env vars so a custom-domain
  swap is a one-env-var change.
- `apps/site` — the v2.1.2 landing page ported verbatim to the Oxide static adapter,
  plus 4 programmatic Eurocode SEO landing pages (`/calcul-poutre-ipe`,
  `/calcul-portique-eurocode-3`, `/calcul-berceau-levage-naval`,
  `/calcul-poutre-bois-eurocode-5`), `SoftwareApplication` + `FAQPage` JSON-LD,
  `sitemap.xml` and `robots.txt`.
- `apps/docs` — exhaustive 14-page bilingual (EN + FR) Diataxis documentation site on
  Astro Starlight powered by `@elcoosp/docs-toolkit@^1.8.0`, with `<DocMedia>` media
  slots wired to `media-manifest.json` for the next automated screenshot/GIF capture
  session, a bilingual glossary, and `starlight-links-validator` link checks.
- Pedagogical solver error card with a 1-click "Activer Plan 2D & recalculer" fix,
  replacing the raw mechanism dump.
- Report page auto-solve on direct `/report` visits (no more blank ELU reaction boxes).

### Changed

- `/` in the studio now redirects immediately to `/geometry`.
- BottomSheet renders above the mobile tab bar (`z-50`) with safe-area padding.
- ValidationModal reorganized into the 4-tier Swiss Metrology certification hierarchy
  with French titles for all 41 benchmarks (`R01–R30`, `E01–E11`).

## [2.1.2] — 2026-11-25

### Added

- Flagship Three.js / R3F hero on the landing page (portal frame / Warren truss /
  3-span beam) with live load slider driving the thermal spectrum and rolling
  fr-FR readouts.
- 12 Stitch PNG illustrations precached by the PWA service worker.
- 4-tier pricing (Découverte 0 € / Pass Projet 48 h 19 € HT / Pro 49 € HT/mois /
  Équipe / Intranet) mirrored in `LicenseModal` with 1-click pass activation.

### Fixed

- `Réglages` popover clipping migrated onto the Base UI portal.
- Shared-geometry memoization stabilized (BVH no longer rebuilds on route ticks).

## [2.1.1] — 2026-11-24

### Added

- Hash navigation from `/legal` to `/#fonctionnalites` and `/#tarifs`.
- 48 px studio header with uniform 28 px controls and grouped hairline dividers.

[2.2.0]: https://github.com/elcoosp/rdm-studio/releases/tag/v2.2.0
[2.1.2]: https://github.com/elcoosp/rdm-studio/releases/tag/v2.1.2
[2.1.1]: https://github.com/elcoosp/rdm-studio/releases/tag/v2.1.1
