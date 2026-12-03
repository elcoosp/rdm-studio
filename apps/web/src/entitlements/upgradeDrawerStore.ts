import { create } from "zustand";
import type { FeatureMetricKey } from "./catalog";
import type { FeatureId } from "./feature";

/** The live-model context the upgrade drawer pre-populates for a feature. */
export interface UpgradeContext {
  readonly feature: FeatureId;
  readonly metricKey: FeatureMetricKey;
  readonly metricValue: number;
}

export interface UpgradeDrawerState {
  open: boolean;
  context: UpgradeContext | null;
  openUpgrade: (context: UpgradeContext) => void;
  close: () => void;
}

/**
 * Contextual upgrade drawer state (non-persistent). `useGatedAction` opens it
 * with the live model metric; `useEntitlement.openUpgrade` opens it with a
 * default zero metric. The drawer reads `context` to render the exact
 * deliverable unlocked for the user's current model.
 */
export const useUpgradeDrawer = create<UpgradeDrawerState>((set) => ({
  open: false,
  context: null,
  openUpgrade: (context) => set({ open: true, context }),
  close: () => set({ open: false }),
}));
