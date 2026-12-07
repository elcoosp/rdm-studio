import { formatNumber } from "@rdm-studio/ui";
/**
 * Display unit conversions (SI -> engineering display units).
 *
 * The entire Rust/WASM core is strict SI (m, N, Pa); conversions live
 * EXCLUSIVELY in this module per ARCHITECTURE.md section 2 pillar rules.
 *
 * M22-audit R4 (Part 4): the canonical engineering display contract is a
 * deterministic dot decimal (`-3.27 mm`, not a locale comma) — the same
 * shape the prior `toFixed` produced and that CSV / export / golden-string
 * consumers depend on. `formatNumber` is therefore pinned to `"en-US"`;
 * locale-aware rendering for the FR UI is applied at the component layer via
 * `formatFrNumber` / the default-locale `formatNumber`, not here.
 */

export const MM_PER_M = 1000;
export const KN_PER_N = 1 / 1000;
export const MPA_PER_PA = 1e-6;

export function mToMm(m: number): number {
  return m * MM_PER_M;
}

export function nToKn(n: number): number {
  return n * KN_PER_N;
}

export function paToMpa(pa: number): number {
  return pa * MPA_PER_PA;
}

/** Formats a displacement (m) as millimetres with a fixed precision. */
export function formatMm(m: number, digits = 2): string {
  return `${formatNumber(mToMm(m), digits, "en-US")} mm`;
}

/** Formats a force (N) as kilonewtons. */
export function formatKn(n: number, digits = 1): string {
  return `${formatNumber(nToKn(n), digits, "en-US")} kN`;
}

/** Formats a bending moment (N.m) as kilonewton-metres. */
export function formatKnm(nm: number, digits = 1): string {
  return `${formatNumber(nToKn(nm), digits, "en-US")} kN·m`;
}

/** Formats a stress (Pa) as megapascals. */
export function formatMpa(pa: number, digits = 1): string {
  return `${formatNumber(paToMpa(pa), digits, "en-US")} MPa`;
}

/** Formats a dimensionless utilisation ratio. */
export function formatRatio(ratio: number): string {
  return formatNumber(ratio, 2, "en-US");
}

/** Generic fixed-point formatting for non-SI display values (SVG coords,
 *  aspect ratios, timing, mesh-quality metrics, cache keys). Routes raw
 *  fixed-point formatting through the shared `formatNumber` so all numeric
 *  formatting in `apps/web` is owned by `lib/units.ts` (AGENTS.md §2.1;
 *  M22-audit R4 deterministic dot decimal). Returns `—` for non-finite
 *  values (NaN / ±Infinity / null / undefined), matching the prior
 *  finite-guard contract. */
export function formatFixed(value: number, digits = 2): string {
  const normalized = Object.is(value, -0) || value === 0 ? 0 : value;
  return formatNumber(normalized, digits, "en-US");
}
