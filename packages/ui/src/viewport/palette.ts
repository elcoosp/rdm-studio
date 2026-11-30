/**
 * M19 design sync — the shared Three.js / SVG palette of the 3D viewport
 * components (`BeamMeshes`, `ForceDiagrams3D`, `HeroViewport3D`) and the
 * engineering catalog. Single source of truth: every hex lives here (the
 * CSS side reads the same values through the `--svg-*` tokens of
 * `@rdm-studio/ui/tokens.css`).
 */

/** Accent (Deep Cobalt, DESIGN.md §1). */
export const SVG_ACCENT = "#1D4ED8";
/** Soft accent (hover / highlight tints). */
export const SVG_ACCENT_SOFT = "#93C5FD";
/** Danger / failure (> 1.0 utilization, yield, buckling). */
export const SVG_DANGER = "#DC2626";
/** Ok / elastic band. */
export const SVG_OK = "#10B981";
/** Warning / plastic-limit approach. */
export const SVG_WARN = "#F59E0B";
/** Low band (cyan) of the FEA spectrum. */
export const SVG_LOW = "#06B6D4";
/** Canvas hairlines (grid, axes). */
export const SVG_GRID = "#E2E8F0";
/** Ink (primary structural ink). */
export const SVG_INK = "#0F172A";
/** Muted ink (annotations). */
export const SVG_INK_MUTED = "#526071";
/** Canvas surface. */
export const SVG_SURFACE = "#F8FAFC";
