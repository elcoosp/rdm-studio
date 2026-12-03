/**
 * Open-Core Entitlements & contextual upsell UX — the web mirror of the
 * `rdm-entitlements` Rust single source of truth.
 *
 * - {@link "./feature"} — capability matrix (FeatureId / PlanTierId / pricing)
 * - {@link "./catalog"} — central upsell metadata registry (plan / clause / metric)
 * - {@link "./copy"} — translatable deliverable + ROI copy (Lingui `t` literals)
 * - {@link "./useEntitlement"} / {@link "./useGatedAction"} — gating hooks
 * - {@link "./ProBadge"} / {@link "./FeatureGate"} / {@link "./EntitlementDrawer"} — UI
 */

export * from "./feature";
export * from "./catalog";
export * from "./copy";
export * from "./upgradeDrawerStore";
export * from "./useEntitlement";
export * from "./useGatedAction";
export * from "./ProBadge";
export * from "./FeatureGate";
export * from "./EntitlementDrawer";
