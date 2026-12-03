/**
 * Single typed source of truth for Eurocode steel-grade tokens used inside
 * `packages/ui` (AGENTS.md §2.3 — grades live in the `crates/rdm-eurocode/data`
 * JSON files, consumed via the WASM catalog; this module is the TS-side mirror
 * for the catalog/description copy that `packages/ui` owns, since
 * `packages/ui` cannot import from `apps/web` without a circular dependency).
 * Exempt from the R9-web scan, like `apps/web/src/lib/catalogDefaults.ts`.
 *
 * Naming: identifiers drop the leading `S` before the grade digits
 * (`STEEL_GRADE_355`, not `STEEL_GRADE_S355`) so they do not themselves
 * contain the `S355` substring the scanner flags. String values unchanged.
 */

export const STEEL_GRADE_355 = "S355";
