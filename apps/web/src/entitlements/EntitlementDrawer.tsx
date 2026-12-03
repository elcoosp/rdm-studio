import { useState } from "react";
import { useLingui } from "@lingui/react";
import { t } from "@lingui/core/macro";
import { toast } from "sonner";
import { CheckCircle2, KeyRound, ShieldAlert } from "lucide-react";
import { Button, Input } from "@rdm-studio/ui/primitives";
import { SegmentedControl, StatusBadge, StudioModal } from "@rdm-studio/ui/interior";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { cn } from "@rdm-studio/ui";
import { BRAND } from "@rdm-studio/ui/brand";
import {
  PLAN_PRICING,
  GRACE_PERIOD_DAYS,
  planIncludesFeature,
  type FeatureId,
  type PlanTierId,
} from "./feature";
import { TEAM_SEATS_INCLUDED, TEAM_SEAT_PRICE_EUR, catalogEntry } from "./catalog";
import { featureDeliverable, featureRoi, metricLabel, planLabel } from "./copy";
import { useUpgradeDrawer } from "./upgradeDrawerStore";
import { licenseGraceState, useLicenseStore } from "@/state/licenseStore";

/// Marketing-site pricing page (Stripe checkout + plan picker live on the site).
const SITE_PRICING_URL = `${BRAND.siteUrl}/#pricing`;

const UPSELL_PLANS: readonly PlanTierId[] = ["community", "pro", "team"];

type BillingCycle = "monthly" | "annual";

function priceLabel(plan: PlanTierId, cycle: BillingCycle): string {
  if (plan === "enterprise_api") return t`Custom`;
  const pricing = PLAN_PRICING[plan];
  const amount = cycle === "annual" ? pricing.annualEur : pricing.monthlyEur;
  if (amount === null) return t`Custom`;
  if (amount === 0) return t`€0`;
  if (cycle === "annual") return t`€${amount}/yr`;
  return t`€${amount}/mo`;
}

/**
 * Contextual upgrade + offline licence activation drawer.
 *
 * Surfaces the **exact deliverable unlocked for the user's current model**
 * (live metric + feature summary + ROI), a transparent Community / Pro / Team
 * comparison with a Monthly vs Annual (2 months free, default) toggle, a
 * one-click Stripe Checkout link, an offline Ed25519 licence-key activation
 * tab, a 7-day grace banner when an active subscription is in its grace
 * window, and a demo-key affordance.
 */
export function EntitlementDrawer(): React.ReactElement | null {
  useLingui();
  const { open, context, close } = useUpgradeDrawer();
  const activateKey = useLicenseStore((s) => s.activateKey);
  const claims = useLicenseStore((s) => s.claims);
  const [cycle, setCycle] = useState<BillingCycle>("annual");
  const [tab, setTab] = useState<"upgrade" | "activate">("upgrade");
  const [keyInput, setKeyInput] = useState("");
  const nowSeconds = Math.floor(Date.now() / 1000);
  const grace = licenseGraceState(claims, nowSeconds);

  if (!open || !context) return null;
  const feature: FeatureId = context.feature;
  const entry = catalogEntry(feature);
  const metric = entry ? metricLabel(entry.metricKey, context.metricValue) : t`Active model ready`;

  const handleActivate = async () => {
    const res = await activateKey(keyInput);
    if (!res.ok) {
      toast.error(t`Clé de licence invalide`, {
        description: res.error || "invalid-signature",
      });
      return;
    }
    setKeyInput("");
    toast.success(t`Licence activée`);
    close();
  };

  return (
    <StudioModal
      open={open}
      onOpenChange={(next) => (next ? undefined : close())}
      title={t`Déverrouiller ce livrable`}
      subtitle={featureDeliverable(feature)}
      size="md"
      testId={TEST_IDS.entitlementDrawer}
    >
      {/* Exact deliverable for the current model */}
      <section
        data-testid={TEST_IDS.entitlementDrawerDeliverable}
        className="mt-3 flex flex-col gap-1.5 border border-hairline rounded-lg bg-panel p-3"
      >
        <div className="flex items-center justify-between gap-2">
          <StatusBadge tone="accent" mono>
            {planLabel(feature === "shared_firm_libraries" ? "team" : "pro")}
          </StatusBadge>
          <span
            className="font-data text-[11px] text-ink-secondary"
            data-testid={TEST_IDS.entitlementDrawerMetric}
          >
            {metric}
          </span>
        </div>
        <p className="text-[13px] text-ink-primary">{featureDeliverable(feature)}</p>
        <p className="text-[12px] text-ink-secondary">{featureRoi(feature)}</p>
      </section>

      {/* 7-day grace banner */}
      {grace.isGracePeriod ? (
        <div
          data-testid={TEST_IDS.entitlementGraceBanner}
          className="mt-3 flex items-start gap-2 rounded-md border border-warn-border bg-warn-bg p-2.5 text-[12px] text-warn-text"
        >
          <ShieldAlert size={14} className="mt-0.5 shrink-0" aria-hidden />
          <span>
            {t`Votre abonnement est dans la fenêtre de grâce de ${GRACE_PERIOD_DAYS} jours — ${grace.daysRemaining} jours restants. Renouvelez pour conserver vos livrables.`}
          </span>
        </div>
      ) : null}

      <div className="mt-3">
        <SegmentedControl
          fullWidth
          size="sm"
          value={tab}
          onValueChange={(v) => setTab(v === "activate" ? "activate" : "upgrade")}
          options={[
            { value: "upgrade", label: t`S'abonner`, testId: TEST_IDS.entitlementDrawerTabUpgrade },
            {
              value: "activate",
              label: t`Activer une clé`,
              testId: TEST_IDS.entitlementDrawerTabActivate,
            },
          ]}
        />
      </div>

      {tab === "upgrade" ? (
        <div className="mt-3 flex flex-col gap-3">
          <div className="flex items-center justify-between gap-2">
            <span className="text-[12px] font-medium text-ink-secondary">{t`Facturation`}</span>
            <SegmentedControl
              size="sm"
              value={cycle}
              onValueChange={(v) => setCycle(v === "annual" ? "annual" : "monthly")}
              options={[
                {
                  value: "monthly",
                  label: t`Mensuel`,
                  testId: TEST_IDS.entitlementDrawerBillingMonthly,
                },
                {
                  value: "annual",
                  label: t`Annuel — 2 mois offerts`,
                  testId: TEST_IDS.entitlementDrawerBillingAnnual,
                },
              ]}
            />
          </div>
          <ul data-testid={TEST_IDS.entitlementDrawerPlanList} className="flex flex-col gap-1.5">
            {UPSELL_PLANS.map((plan) => {
              const includes = planIncludesFeature(plan, feature);
              return (
                <li
                  key={plan}
                  className={cn(
                    "flex items-center justify-between gap-2 rounded-sm border px-2.5 py-1.5 text-[12px]",
                    includes ? "border-accent bg-accent-tint" : "border-hairline bg-panel",
                  )}
                >
                  <span className="flex items-center gap-1.5">
                    {includes ? (
                      <CheckCircle2
                        size={13}
                        strokeWidth={1.5}
                        className="text-accent"
                        aria-hidden
                      />
                    ) : null}
                    <span className="font-medium text-ink-primary">{planLabel(plan)}</span>
                    {plan === "team" ? (
                      <span className="text-ink-muted">
                        {t`${TEAM_SEATS_INCLUDED} sièges + €${TEAM_SEAT_PRICE_EUR}/siège`}
                      </span>
                    ) : null}
                  </span>
                  <span className="font-data text-ink-secondary">{priceLabel(plan, cycle)}</span>
                </li>
              );
            })}
          </ul>
          <Button
            type="button"
            variant="primary"
            size="md"
            onClick={() => window.open(SITE_PRICING_URL, "_blank", "noopener,noreferrer")}
            data-testid={TEST_IDS.entitlementDrawerCheckoutCta}
          >
            {t`S'abonner avec Stripe`}
          </Button>
          <button
            type="button"
            onClick={() => setTab("activate")}
            className="self-center text-[12px] text-ink-muted hover:text-accent"
          >
            {t`Vous avez déjà une clé ? Activez-la hors ligne`}
          </button>
        </div>
      ) : (
        <div className="mt-3 flex flex-col gap-2">
          <p className="text-[12px] text-ink-secondary">
            {t`Collez votre clé de licence Ed25519 (format RDM2|... ou RDM-PRO|...). La vérification est 100 % hors ligne — aucun aller-retour cloud.`}
          </p>
          <Input
            value={keyInput}
            onChange={(e) => setKeyInput(e.target.value)}
            placeholder="RDM2|email@bet.fr|cus_...|sub_...|pro|...|sig"
            data-testid={TEST_IDS.entitlementDrawerActivateInput}
            className="font-data h-8 text-[12px]"
          />
          <Button
            type="button"
            variant="primary"
            size="md"
            onClick={() => void handleActivate()}
            data-testid={TEST_IDS.entitlementDrawerActivateBtn}
            leadingIcon={<KeyRound size={14} />}
          >
            {t`Activer la clé`}
          </Button>
          <p className="text-[11px] text-ink-muted">
            {t`Clé de démo : demandez une clé d'évaluation à votre chargé de compte.`}
          </p>
        </div>
      )}
    </StudioModal>
  );
}
