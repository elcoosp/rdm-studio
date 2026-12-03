import { useLingui } from "@lingui/react";
import { useLicenseStore } from "@/state/licenseStore";
import { cn } from "@rdm-studio/ui";
import { planLabel } from "@/entitlements";

/** Global edition badge: shows the active plan and opens the license modal. */
export function LicenseBadge(): React.ReactElement {
  useLingui();
  const tier = useLicenseStore((s) => s.tier);
  const isPaid = tier !== "community";
  return (
    <button
      type="button"
      data-testid="license-badge"
      onClick={() => window.dispatchEvent(new Event("rdm-open-license"))}
      className={cn(
        "font-data hidden shrink-0 rounded-xs border px-1.5 py-0.5 text-[11px] 2xl:inline",
        isPaid
          ? "border-accent bg-accent-tint text-accent"
          : "border-hairline bg-panel-subtle text-ink-secondary",
      )}
      aria-label={planLabel(tier)}
    >
      {planLabel(tier)}
    </button>
  );
}
