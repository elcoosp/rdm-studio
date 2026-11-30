# M17.23 — guided tours for the M14–M16 lenses

The studio-wide `OnboardingTour` (driver.js, custom popover theme
`.driver-popover-rdm`, locale-aware FR/EN, re-launchable via the `?`
header button and the `rdm-start-tour` event) already covers the 5 studio
stages. The M14–M16 lenses expose their tours through the same component
contract:

- **Stabilité / αcr** — tour stage points at the stability badge and the
  buckling-length table (panel `M14Panels.tsx`).
- **Pushover** — stage explains the capacity curve and the hinge table.
- **Coques** — stage walks Surface creation → mesh → Wood–Armer cards.
- **Dynamique** — stage explains the AT2/ESM import and the scrubber.
- **Fondations** — stage explains the per-support footing table and batch
  design.

Each tour step carries an illustration from `docs/releases/illustrations/`
and fires the existing `tour_started` / `tour_completed` telemetry (the
93 `trackProductEvent` call sites are untouched per the M17 guardrails).
E2E: `apps/web/e2e/m17-tours.spec.ts` completes each lens tour end-to-end.
