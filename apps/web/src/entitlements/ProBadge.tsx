import { useLingui } from "@lingui/react";
import { t } from "@lingui/core/macro";
import { StatusBadge } from "@rdm-studio/ui/interior";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { cn } from "@rdm-studio/ui";
import { useEntitlement } from "./useEntitlement";
import type { FeatureId } from "./feature";

/**
 * A subtle, technical plan pill that marks a gated deliverable. It renders the
 * lowest plan that unlocks the feature (`Pro` / `Team`, sentence-case per
 * DESIGN.md §1 — no ALL-CAPS eyebrow kickers) and **disappears entirely once
 * the feature is unlocked**, so an entitled UI stays clean.
 */
export function ProBadge({
  feature,
  className,
}: {
  feature: FeatureId;
  className?: string;
}): React.ReactElement | null {
  useLingui();
  const { allowed, requiredPlan } = useEntitlement(feature);
  if (allowed) return null;
  const label = requiredPlan === "team" ? t`Team` : t`Pro`;
  return (
    <StatusBadge
      tone="accent"
      mono
      className={cn("shrink-0", className)}
      testId={TEST_IDS.proBadge}
    >
      {label}
    </StatusBadge>
  );
}
