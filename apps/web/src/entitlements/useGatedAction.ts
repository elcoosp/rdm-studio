import { useCallback } from "react";
import type { FeatureId } from "./feature";
import { useEntitlement, type EntitlementResult } from "./useEntitlement";

export interface GatedAction extends EntitlementResult {
  /**
   * Runs `action` immediately when the caller is entitled; otherwise opens the
   * contextual upgrade drawer pre-populated with the live model metric the
   * `contextBuilder` returns (member count, joint count, estimated PDF pages).
   */
  run: () => void;
}

/**
 * Try-before-buy gate: the caller wires `run` to the deliverable button (sign
 * the note, export IFC4, apply the title block). Entitled users get the
 * deliverable in one click; Community users get the contextual upgrade drawer
 * with the exact metric for their model.
 *
 * The `contextBuilder` reads the live model (e.g. `() => beams.length`) so the
 * drawer copy stays in sync with what the engineer is looking at.
 */
export function useGatedAction(
  feature: FeatureId,
  action: () => void,
  contextBuilder?: () => number,
): GatedAction {
  const ent = useEntitlement(feature);
  const run = useCallback(() => {
    if (ent.allowed) {
      action();
      return;
    }
    const metricValue = contextBuilder ? contextBuilder() : 0;
    ent.openUpgrade(metricValue);
  }, [ent, action, contextBuilder]);
  return { ...ent, run };
}
