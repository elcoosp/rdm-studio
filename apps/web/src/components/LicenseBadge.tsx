import { t } from "@lingui/core/macro";
import { useLicenseStore } from "@/state/licenseStore";
export function LicenseBadge(): React.ReactElement {
  const isPro = useLicenseStore((s) => s.tier) === "pro";
  return (
    <button
      type="button"
      data-testid="license-badge"
      onClick={() => window.dispatchEvent(new Event("rdm-open-license"))}
      className="font-data hidden shrink-0 rounded-xs border border-accent bg-accent-tint px-1.5 py-0.5 text-[11px] text-accent 2xl:inline"
      aria-label={isPro ? t`Pro Branding` : t`Open Source`}
    >
      {isPro ? "Pro" : "Open Source"}
    </button>
  );
}
