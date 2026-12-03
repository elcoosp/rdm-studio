import { t } from "@lingui/core/macro";
import { useLicenseStore } from "@/state/licenseStore";
import { licenseGraceState } from "@/state/licenseStore";

/** The tier pill shown in the marketing header — sentence-case (DESIGN.md
 * §1 — no ALL-CAPS eyebrow kickers). A paid, active licence shows the plan
 * tier; an unlicensed or lapsed install shows "Open Source". */
export function LicenseBadge(): React.ReactElement {
  const tier = useLicenseStore((s) => s.tier);
  const claims = useLicenseStore((s) => s.claims);
  const nowSeconds = Math.floor(Date.now() / 1000);
  const grace = licenseGraceState(claims, nowSeconds);
  const activePaid = grace.active && tier !== "community";
  const label = activePaid ? planPillLabel(tier) : t`Open Source`;
  return (
    <button
      type="button"
      data-testid="license-badge"
      onClick={() => window.dispatchEvent(new Event("rdm-open-license"))}
      className="font-data hidden shrink-0 rounded-xs border border-accent bg-accent-tint px-1.5 py-0.5 text-[11px] text-accent 2xl:inline"
      aria-label={label}
    >
      {label}
    </button>
  );
}

function planPillLabel(tier: string): string {
  switch (tier) {
    case "pro":
      return t`Pro`;
    case "team":
      return t`Team`;
    case "enterprise_api":
      return t`Enterprise API`;
    default:
      return t`Open Source`;
  }
}
