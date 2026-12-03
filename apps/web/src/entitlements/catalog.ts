/**
 * Central upsell metadata registry — maps each {@link FeatureId} to its
 * required plan, Eurocode clause coverage and the live-model metric key the
 * contextual upgrade drawer pre-populates.
 *
 * This module holds the **language-neutral** structured linkage (plan, clause,
 * metric key). The translatable deliverable summary + ROI framing live in
 * `copy.tsx` as Lingui `t` literals (Lingui's extractor only harvests static
 * string literals at `t` call sites, so the human-facing copy is split out;
 * the structured registry stays here as the single source of truth).
 */

import type { FeatureId, PlanTierId } from "./feature";
import { minRequiredPlan } from "./feature";

/** Live-model metric the drawer surfaces for this feature (language-neutral key). */
export type FeatureMetricKey =
  | "pdf_pages"
  | "members"
  | "joints"
  | "footings"
  | "modes"
  | "sections"
  | "none";

export interface FeatureCatalogEntry {
  /** The feature id (mirror of the Rust enum). */
  readonly id: FeatureId;
  /** Lowest plan that grants this feature (upgrade target). */
  readonly requiredPlan: PlanTierId;
  /** Eurocode / standard clause coverage (language-neutral reference). */
  readonly clause: string;
  /** Live-model metric the drawer pre-populates (e.g. "14-member frame"). */
  readonly metricKey: FeatureMetricKey;
}

/**
 * The registry — one entry per feature, in catalog order. `requiredPlan` is
 * derived from the capability matrix so the registry cannot drift from it.
 */
export const FEATURE_CATALOG: readonly FeatureCatalogEntry[] = [
  {
    id: "note_signable_export",
    requiredPlan: minRequiredPlan("note_signable_export"),
    clause: "Takumi vector PDF A4 + Word .docx + SHA-256 stamp",
    metricKey: "pdf_pages",
  },
  {
    id: "custom_firm_branding",
    requiredPlan: minRequiredPlan("custom_firm_branding"),
    clause: "Firm logo + title block + engineer stamp",
    metricKey: "none",
  },
  {
    id: "bim_interop_pro",
    requiredPlan: minRequiredPlan("bim_interop_pro"),
    clause: "IFC4 + SAF structural export",
    metricKey: "members",
  },
  {
    id: "connections_ec3",
    requiredPlan: minRequiredPlan("connections_ec3"),
    clause: "EN 1993-1-8 (bolted joints, end-plates, base-plates, gussets)",
    metricKey: "joints",
  },
  {
    id: "second_order_p_delta",
    requiredPlan: minRequiredPlan("second_order_p_delta"),
    clause: "EN 1993-1-1 geometric nonlinear P-Δ + pushover",
    metricKey: "members",
  },
  {
    id: "dynamics_seismic_ec8",
    requiredPlan: minRequiredPlan("dynamics_seismic_ec8"),
    clause: "EN 1998 (modal CQC/SRSS + Newmark time-history)",
    metricKey: "modes",
  },
  {
    id: "fire_design_ec3",
    requiredPlan: minRequiredPlan("fire_design_ec3"),
    clause: "EN 1993-1-2 (R30–R120)",
    metricKey: "members",
  },
  {
    id: "geotech_foundations_ec7",
    requiredPlan: minRequiredPlan("geotech_foundations_ec7"),
    clause: "EN 1997-1 / EC2 (bearing, sliding, settlement)",
    metricKey: "footings",
  },
  {
    id: "section_optimizer",
    requiredPlan: minRequiredPlan("section_optimizer"),
    clause: "Multi-criteria automated section optimization",
    metricKey: "sections",
  },
  {
    id: "shared_firm_libraries",
    requiredPlan: minRequiredPlan("shared_firm_libraries"),
    clause: "Locked company material/section/anchor packs + sign-off",
    metricKey: "none",
  },
];

/** Catalog entry for a feature (`undefined` if the id is unknown). */
export function catalogEntry(id: FeatureId): FeatureCatalogEntry | undefined {
  return FEATURE_CATALOG.find((entry) => entry.id === id);
}

/** Plans offered in the upgrade drawer, in marketing order. */
export const UPSELL_PLAN_ORDER: readonly PlanTierId[] = ["community", "pro", "team"];

/** Seat pricing for the Team plan (3 seats included, then per-seat). */
export const TEAM_SEATS_INCLUDED = 3;
export const TEAM_SEAT_PRICE_EUR = 59;

/** Enterprise custom-pricing band (whole euros per month). */
export const ENTERPRISE_PRICE_BAND_EUR: readonly [number, number] = [990, 2500];
