import { useLingui } from "@lingui/react";
import { t } from "@lingui/core/macro";
import { Button } from "@rdm-studio/ui/primitives";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { cn } from "@rdm-studio/ui";
import { featureDeliverable, featureRoi } from "./copy";
import { ProBadge } from "./ProBadge";
import { useEntitlement } from "./useEntitlement";
import type { FeatureId } from "./feature";

export type FeatureGateMode = "interactive-preview" | "deliverable-lock";

/**
 * Try-before-buy gate. Two modes:
 *
 * - `interactive-preview` — the advanced panel (`children`) renders fully so
 *   an engineer can inspect live results/charts in Community mode; a subtle
 *   `ProBadge` + an "unlock the deliverable" hint mark the gated deliverable.
 *   The deliverable button itself is gated separately via `useGatedAction`.
 * - `deliverable-lock` — the children ARE the deliverable (an export button, a
 *   signable-PDF action); when not entitled, a locked placeholder shows the
 *   exact deliverable + ROI and an upgrade CTA. When entitled, children render.
 */
export function FeatureGate({
  feature,
  mode,
  metricValue = 0,
  className,
  children,
}: {
  feature: FeatureId;
  mode: FeatureGateMode;
  metricValue?: number;
  className?: string;
  children?: React.ReactNode;
}): React.ReactElement | null {
  useLingui();
  const ent = useEntitlement(feature);
  if (ent.allowed) {
    return <>{children}</>;
  }
  if (mode === "interactive-preview") {
    return (
      <div
        data-testid={TEST_IDS.featureGate}
        className={cn(
          "overflow-hidden rounded-md border border-hairline bg-panel-subtle/60",
          className,
        )}
      >
        <div className="flex items-center justify-between gap-2 border-b border-hairline bg-panel-subtle px-2.5 py-1.5">
          <ProBadge feature={feature} />
          <Button
            type="button"
            variant="outline"
            size="xs"
            onClick={() => ent.openUpgrade(metricValue)}
            data-testid={TEST_IDS.featureGateUnlock}
          >
            {t`Déverrouiller`}
          </Button>
        </div>
        {children}
      </div>
    );
  }
  // deliverable-lock: show the deliverable summary + ROI + upgrade CTA.
  return (
    <div
      data-testid={TEST_IDS.featureGateLocked}
      className={cn(
        "flex flex-col gap-2 rounded-sm border border-hairline bg-panel-subtle p-3",
        className,
      )}
    >
      <div className="flex items-center gap-2">
        <ProBadge feature={feature} />
        <p className="text-[13px] font-medium text-ink-primary">{featureDeliverable(feature)}</p>
      </div>
      <p className="text-[12px] text-ink-secondary">{featureRoi(feature)}</p>
      <Button
        type="button"
        variant="outline"
        size="sm"
        onClick={() => ent.openUpgrade(metricValue)}
        data-testid={TEST_IDS.featureGateUnlock}
        className="self-start"
      >
        {t`Unlock this deliverable`}
      </Button>
    </div>
  );
}
