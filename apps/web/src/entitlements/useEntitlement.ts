import { useCallback } from "react";
import { catalogEntry } from "./catalog";
import { minRequiredPlan, planIncludesFeature, type FeatureId, type PlanTierId } from "./feature";
import { licenseGraceState, useLicenseStore } from "@/state/licenseStore";
import { useUpgradeDrawer } from "./upgradeDrawerStore";

export interface EntitlementResult {
  /** Whether `feature` is granted by the active plan or an additive grant. */
  allowed: boolean;
  /** The active plan tier (`community` once a paid licence has lapsed past grace). */
  plan: PlanTierId;
  /** The lowest plan that grants `feature` (the upgrade target). */
  requiredPlan: PlanTierId;
  /** `true` while inside the 7-day offline grace window. */
  isGracePeriod: boolean;
  /** Whole days until paid entitlements lapse (0 once lapsed; ∞ for Community). */
  daysRemaining: number;
  /** Opens the contextual upgrade drawer for `feature` (optionally with a live metric). */
  openUpgrade: (metricValue?: number) => void;
}

/**
 * The entitlement read model a gated component consults. Re-renders whenever
 * the licence store changes (tier / claims / extra features); the grace state
 * is recomputed each render from the current wall clock.
 */
export function useEntitlement(feature: FeatureId): EntitlementResult {
  const tier = useLicenseStore((s) => s.tier);
  const claims = useLicenseStore((s) => s.claims);
  const nowSeconds = Math.floor(Date.now() / 1000);
  const grace = licenseGraceState(claims, nowSeconds);
  const extraFeatures = claims ? claims.extraFeatures : [];
  const allowed =
    grace.active && (planIncludesFeature(tier, feature) || extraFeatures.includes(feature));
  const requiredPlan = minRequiredPlan(feature);
  const openUpgrade = useCallback(
    (metricValue = 0) => {
      const entry = catalogEntry(feature);
      useUpgradeDrawer.getState().openUpgrade({
        feature,
        metricKey: entry ? entry.metricKey : "none",
        metricValue,
      });
    },
    [feature],
  );
  return {
    allowed,
    plan: tier,
    requiredPlan,
    isGracePeriod: grace.isGracePeriod,
    daysRemaining: grace.daysRemaining,
    openUpgrade,
  };
}

/**
 * Imperative entitlement snapshot for non-React callers (e.g. `noteRequest`,
 * which reads the store via `getState()` inside an async builder). Mirrors
 * [`useEntitlement`] without the React subscriptions.
 */
export function entitlementsFor(
  feature: FeatureId,
  nowSeconds: number = Math.floor(Date.now() / 1000),
): EntitlementResult {
  const state = useLicenseStore.getState();
  const grace = licenseGraceState(state.claims, nowSeconds);
  const extraFeatures = state.claims ? state.claims.extraFeatures : [];
  const allowed =
    grace.active && (planIncludesFeature(state.tier, feature) || extraFeatures.includes(feature));
  const entry = catalogEntry(feature);
  return {
    allowed,
    plan: state.tier,
    requiredPlan: minRequiredPlan(feature),
    isGracePeriod: grace.isGracePeriod,
    daysRemaining: grace.daysRemaining,
    openUpgrade: (metricValue = 0) =>
      useUpgradeDrawer.getState().openUpgrade({
        feature,
        metricKey: entry ? entry.metricKey : "none",
        metricValue,
      }),
  };
}

/** Convenience: whether `feature` is granted right now (imperative). */
export function canUse(feature: FeatureId): boolean {
  return entitlementsFor(feature).allowed;
}
