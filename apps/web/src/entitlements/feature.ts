/**
 * Entitlements capability matrix — TypeScript mirror of
 * `crates/rdm-entitlements/src/lib.rs` (the canonical single source of truth).
 *
 * Wire ids are stable snake_case and stay in lock-step with the Rust enum; the
 * web app, the Stripe webhook and the v2 licence key payload all share them.
 * Never rename an id, only add one (and mirror it in Rust).
 */

export type FeatureId =
  | "note_signable_export"
  | "custom_firm_branding"
  | "bim_interop_pro"
  | "connections_ec3"
  | "second_order_p_delta"
  | "dynamics_seismic_ec8"
  | "fire_design_ec3"
  | "geotech_foundations_ec7"
  | "section_optimizer"
  | "shared_firm_libraries";

/** Every feature in catalog order (drives the upsell registry + tests). */
export const FEATURE_IDS: readonly FeatureId[] = [
  "note_signable_export",
  "custom_firm_branding",
  "bim_interop_pro",
  "connections_ec3",
  "second_order_p_delta",
  "dynamics_seismic_ec8",
  "fire_design_ec3",
  "geotech_foundations_ec7",
  "section_optimizer",
  "shared_firm_libraries",
];

export type PlanTierId = "community" | "pro" | "team" | "enterprise_api";

export const PLAN_TIER_IDS: readonly PlanTierId[] = ["community", "pro", "team", "enterprise_api"];

function isFeatureId(value: string): value is FeatureId {
  return FEATURE_IDS.includes(value as FeatureId);
}

/** Parses a wire id (`null` for an unknown id — never throws). */
export function parseFeatureId(value: string): FeatureId | null {
  return isFeatureId(value) ? value : null;
}

function isPlanTierId(value: string): value is PlanTierId {
  return PLAN_TIER_IDS.includes(value as PlanTierId);
}

/** Parses a plan wire id (`null` for an unknown id — never throws). */
export function parsePlanTierId(value: string): PlanTierId | null {
  return isPlanTierId(value) ? value : null;
}

/**
 * The capability matrix: features granted by each plan (mirror of
 * `PlanTier::features`). `community` is the open-core floor (zero paid
 * features); `team` and `enterprise_api` are supersets of `pro`.
 */
export const PLAN_FEATURES: Readonly<Record<PlanTierId, readonly FeatureId[]>> = {
  community: [],
  pro: [
    "note_signable_export",
    "custom_firm_branding",
    "bim_interop_pro",
    "connections_ec3",
    "second_order_p_delta",
    "dynamics_seismic_ec8",
    "fire_design_ec3",
    "geotech_foundations_ec7",
    "section_optimizer",
  ],
  team: [
    "note_signable_export",
    "custom_firm_branding",
    "bim_interop_pro",
    "connections_ec3",
    "second_order_p_delta",
    "dynamics_seismic_ec8",
    "fire_design_ec3",
    "geotech_foundations_ec7",
    "section_optimizer",
    "shared_firm_libraries",
  ],
  enterprise_api: [
    "note_signable_export",
    "custom_firm_branding",
    "bim_interop_pro",
    "connections_ec3",
    "second_order_p_delta",
    "dynamics_seismic_ec8",
    "fire_design_ec3",
    "geotech_foundations_ec7",
    "section_optimizer",
    "shared_firm_libraries",
  ],
};

/** Whether `plan` grants `feature` from its own matrix. */
export function planIncludesFeature(plan: PlanTierId, feature: FeatureId): boolean {
  return PLAN_FEATURES[plan].includes(feature);
}

/** The lowest plan that grants `feature` (the upgrade target the UI surfaces). */
export function minRequiredPlan(feature: FeatureId): PlanTierId {
  return feature === "shared_firm_libraries" ? "team" : "pro";
}

/** Canonical pricing (mirror of `PlanTier::monthly_price_eur` / `annual_price_eur`). */
export interface PlanPricing {
  /** Monthly price in whole euros (`null` = custom Enterprise). */
  readonly monthlyEur: number | null;
  /** Annual price in whole euros (`null` = not offered / custom). */
  readonly annualEur: number | null;
}

export const PLAN_PRICING: Readonly<Record<PlanTierId, PlanPricing>> = {
  community: { monthlyEur: 0, annualEur: 0 },
  // Pro annual = 10x monthly (2 months free).
  pro: { monthlyEur: 79, annualEur: 790 },
  team: { monthlyEur: 249, annualEur: null },
  enterprise_api: { monthlyEur: null, annualEur: null },
};

/** Offline grace window in days (mirror of `GRACE_PERIOD_DAYS`). */
export const GRACE_PERIOD_DAYS = 7;
/** Seconds in a day — named so grace arithmetic reads as days. */
export const SECONDS_PER_DAY = 86_400;
