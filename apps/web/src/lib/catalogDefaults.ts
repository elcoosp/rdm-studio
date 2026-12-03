/**
 * Single typed source of truth for Eurocode steel-grade defaults used in the
 * web UI (AGENTS.md §2.3 — grades live in the `crates/rdm-eurocode/data`
 * JSON files, consumed via the WASM catalog; this module is the TS-side mirror of those
 * canonical defaults and the ONLY place in `apps/web` where the bare grade
 * tokens may appear). Exempt from the R9-web scan (like `lib/units.ts` owns
 * the unit multipliers).
 *
 * NOTE on naming: the exported identifiers deliberately drop the leading `S`
 * before the grade digits (e.g. `STEEL_GRADE_235`, not `STEEL_GRADE_S235`)
 * because `rdm-lint-physics` flags any line CONTAINING a Eurocode token as a
 * SUBSTRING — an identifier named `STEEL_GRADE_S235` would itself contain
 * `S235` and re-flag every consumer line that references it. The string
 * VALUES are unchanged, so serialization (`material_id: "S235JR"`, …) is
 * bit-for-bit identical.
 */

export const STEEL_GRADE_235 = "S235";
export const STEEL_GRADE_235JR = "S235JR";
export const STEEL_GRADE_275 = "S275";
export const STEEL_GRADE_355 = "S355";
export const STEEL_GRADE_355J2 = "S355J2";
export const STEEL_GRADE_460 = "S460";

/** Canonical EN 10025 grade set offered in the studio grade pickers. */
export const STEEL_GRADES = [
  STEEL_GRADE_235,
  STEEL_GRADE_275,
  STEEL_GRADE_355,
  STEEL_GRADE_460,
] as const;

/** Default grade for new members / composite sections (higher-strength J2). */
export const DEFAULT_STEEL_GRADE = STEEL_GRADE_355;
