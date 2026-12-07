import { useEffect, useState } from "react";
import { useLingui } from "@lingui/react";
import { t } from "@lingui/core/macro";
import { toast } from "sonner";
import { ArrowUpRight, CheckCircle2, KeyRound, Lock, ShieldAlert, ShieldCheck } from "lucide-react";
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
import { featureClause, featureDeliverable, featureRoi, metricLabel, planLabel } from "./copy";
import { DeliverablePreviewSvg } from "./DeliverablePreviewSvg";
import { useUpgradeDrawer } from "./upgradeDrawerStore";
import { licenseGraceState, useLicenseStore } from "@/state/licenseStore";
import {
  desktopActivateLicense,
  desktopMachineFingerprint,
  isDesktopLicenseRuntime,
} from "./desktopLicenseBridge";
const SITE_PRICING_URL = `${BRAND.siteUrl}/#pricing`;
const UPSELL_PLANS: readonly PlanTierId[] = ["community", "pro", "team"];
type BillingCycle = "monthly" | "annual";
function priceLabel(plan: PlanTierId, cycle: BillingCycle): string {
  if (plan === "enterprise_api") return t`Sur devis`;
  const pricing = PLAN_PRICING[plan];
  const amount = cycle === "annual" ? pricing.annualEur : pricing.monthlyEur;
  if (amount === null) return t`Sur devis`;
  if (amount === 0) return t`0 €`;
  if (cycle === "annual") return t`${amount} €/an`;
  return t`${amount} €/mois`;
}
function planTagline(plan: PlanTierId): string {
  switch (plan) {
    case "community":
      return t`Solveur 3D Timoshenko, Eurocodes EN 1990–1999 & 15 modèles`;
    case "pro":
      return t`Notes signables PDF/A, BIM IFC4/SAF, EC3-1-8, P-Δ, Sismique & Fondations`;
    case "team":
      return t`${TEAM_SEATS_INCLUDED} sièges inclus (+${TEAM_SEAT_PRICE_EUR} €/siège) + bibliothèques cabinet verrouillées`;
    case "enterprise_api":
      return t`Déploiement sur site & intégration API dédiée`;
  }
}
export function EntitlementDrawer(): React.ReactElement | null {
  useLingui();
  const { open, context, close } = useUpgradeDrawer();
  const activateKey = useLicenseStore((s) => s.activateKey);
  const claims = useLicenseStore((s) => s.claims);
  const [cycle, setCycle] = useState<BillingCycle>("annual");
  const [tab, setTab] = useState<"upgrade" | "activate">("upgrade");
  const [keyInput, setKeyInput] = useState("");
  const [desktopFingerprint, setDesktopFingerprint] = useState<string | null>(null);
  const nowSeconds = Math.floor(Date.now() / 1000);
  const grace = licenseGraceState(claims, nowSeconds);
  const inDesktop = isDesktopLicenseRuntime();
  useEffect(() => {
    if (!inDesktop || !open) {
      setDesktopFingerprint(null);
      return;
    }
    let cancelled = false;
    void desktopMachineFingerprint()
      .then((fp) => {
        if (!cancelled) setDesktopFingerprint(fp);
      })
      .catch(() => {
        if (!cancelled) setDesktopFingerprint(null);
      });
    return () => {
      cancelled = true;
    };
  }, [inDesktop, open]);
  if (!open || !context) return null;
  const feature: FeatureId = context.feature;
  const entry = catalogEntry(feature);
  const metric = entry ? metricLabel(entry.metricKey, context.metricValue) : t`Modèle actif prêt`;
  const targetPlan: PlanTierId = feature === "shared_firm_libraries" ? "team" : "pro";
  const handleActivate = async () => {
    if (inDesktop) {
      try {
        await desktopActivateLicense(keyInput, nowSeconds);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        toast.error(t`Clé de licence invalide`, { description: message });
        return;
      }
    }
    const res = await activateKey(keyInput, undefined, nowSeconds);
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
      subtitle={featureClause(feature)}
      size="lg"
      testId={TEST_IDS.entitlementDrawer}
    >
      <div className="space-y-4">
        <section
          data-testid={TEST_IDS.entitlementDrawerDeliverable}
          className="flex flex-col gap-3.5 rounded-lg border border-hairline bg-panel p-3.5 sm:flex-row sm:items-stretch"
        >
          <DeliverablePreviewSvg feature={feature} />
          <div className="flex min-w-0 flex-1 flex-col justify-between gap-2">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-1.5">
                <StatusBadge tone="accent" mono>
                  {planLabel(targetPlan)}
                </StatusBadge>
                {true ? (
                  <span className="font-data rounded-sm border border-hairline bg-panel-subtle px-1.5 py-0.5 text-[10.5px] text-ink-secondary">
                    {featureClause(feature)}
                  </span>
                ) : null}
              </div>
              <span
                className="font-data text-[11px] font-medium text-accent"
                data-testid={TEST_IDS.entitlementDrawerMetric}
              >
                {metric}
              </span>
            </div>
            <p className="text-[13.5px] font-semibold leading-snug text-ink-primary">
              {featureDeliverable(feature)}
            </p>
            <p className="text-[12px] leading-relaxed text-ink-secondary">{featureRoi(feature)}</p>
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-hairline pt-2 text-[11px] text-ink-muted">
              <span className="inline-flex items-center gap-1">
                <ShieldCheck size={12} className="text-pass-text" aria-hidden />
                {t`100 % local-first · vérification Ed25519 hors-ligne`}
              </span>
              <span>{t`Aucun cloud · vos modèles restent sur votre poste`}</span>
            </div>
          </div>
        </section>
        {grace.isGracePeriod ? (
          <div
            data-testid={TEST_IDS.entitlementGraceBanner}
            className="flex items-start gap-2 rounded-md border border-warn-border bg-warn-bg px-3 py-2 text-[11.5px] text-warn-text"
          >
            <ShieldAlert size={14} className="mt-0.5 shrink-0" aria-hidden />
            <span>
              {t`Votre abonnement est dans la fenêtre de grâce de ${GRACE_PERIOD_DAYS} jours — ${grace.daysRemaining} jours restants. Renouvelez pour conserver vos livrables.`}
            </span>
          </div>
        ) : null}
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
        {tab === "upgrade" ? (
          <div className="space-y-3">
            <div className="flex flex-wrap items-center justify-between gap-2 text-[12px]">
              <span className="font-medium text-ink-secondary">{t`Facturation`}</span>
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
            <ul className="space-y-2" data-testid={TEST_IDS.entitlementDrawerPlanList}>
              {UPSELL_PLANS.map((plan) => {
                const includes = planIncludesFeature(plan, feature);
                const isRecommended = plan === targetPlan;
                return (
                  <li
                    key={plan}
                    className={cn(
                      "flex items-center justify-between gap-3 rounded-lg border px-3.5 py-2.5 text-[12px] transition-colors",
                      isRecommended ? "border-accent bg-accent/[0.04]" : "border-hairline bg-panel",
                    )}
                  >
                    <div className="min-w-0 flex-1 space-y-0.5">
                      <div className="flex flex-wrap items-center gap-2">
                        {includes ? (
                          <CheckCircle2 size={15} className="shrink-0 text-accent" aria-hidden />
                        ) : (
                          <Lock size={14} className="shrink-0 text-ink-muted" aria-hidden />
                        )}
                        <span className="text-[13px] font-semibold text-ink-primary">
                          {planLabel(plan)}
                        </span>
                        {isRecommended ? (
                          <span className="rounded-full bg-accent px-2 py-0.5 text-[10px] font-semibold text-white">
                            {t`Recommandé`}
                          </span>
                        ) : null}
                      </div>
                      <p className="pl-5.5 text-[11px] leading-snug text-ink-secondary">
                        {planTagline(plan)}
                      </p>
                    </div>
                    <div className="shrink-0 text-right">
                      <div className="font-data text-[13.5px] font-semibold text-ink-primary">
                        {priceLabel(plan, cycle)}
                      </div>
                      {plan === "pro" && cycle === "annual" ? (
                        <div className="font-data text-[10px] text-pass-text">
                          {t`soit 65,80 €/mois`}
                        </div>
                      ) : null}
                    </div>
                  </li>
                );
              })}
            </ul>
            <div className="flex flex-col-reverse items-center justify-between gap-2 pt-1 sm:flex-row">
              <button
                type="button"
                onClick={() => setTab("activate")}
                className="inline-flex items-center gap-1 text-[12px] font-medium text-ink-secondary hover:text-accent"
              >
                <KeyRound size={12} aria-hidden />
                {t`Vous avez déjà une clé ? Activez-la hors ligne`}
              </button>
              <Button
                type="button"
                variant="primary"
                size="md"
                onClick={() => window.open(SITE_PRICING_URL, "_blank", "noopener,noreferrer")}
                data-testid={TEST_IDS.entitlementDrawerCheckoutCta}
                className="w-full gap-1.5 sm:w-auto"
              >
                {t`S'abonner avec Stripe`}
                <ArrowUpRight size={14} aria-hidden />
              </Button>
            </div>
          </div>
        ) : (
          <div className="space-y-3 rounded-lg border border-hairline bg-panel p-3.5">
            <p className="text-[12px] leading-relaxed text-ink-secondary">
              {t`Collez votre clé de licence Ed25519 (RDM-LIC2 — base64). La vérification est 100 % hors ligne — aucun aller-retour cloud.`}
            </p>
            {inDesktop && desktopFingerprint !== null ? (
              <div
                className="flex items-center justify-between gap-2 rounded-sm border border-hairline bg-canvas px-2.5 py-1.5 font-data text-[11px] text-ink-secondary"
                data-testid="entitlement-drawer-machine-fingerprint"
              >
                <span className="truncate" title={desktopFingerprint}>
                  {desktopFingerprint}
                </span>
                <button
                  type="button"
                  className="shrink-0 text-accent hover:text-accent-hover"
                  onClick={() => {
                    void navigator.clipboard
                      .writeText(desktopFingerprint)
                      .then(() => toast.success(t`Empreinte copiée`))
                      .catch(() => undefined);
                  }}
                >
                  {t`Copier`}
                </button>
              </div>
            ) : null}
            <Input
              value={keyInput}
              onChange={(e) => setKeyInput(e.target.value)}
              placeholder="UkRNLUxJQzI…"
              data-testid={TEST_IDS.entitlementDrawerActivateInput}
              className="font-data h-9 text-[12px]"
            />
            <Button
              type="button"
              variant="primary"
              size="md"
              onClick={() => void handleActivate()}
              data-testid={TEST_IDS.entitlementDrawerActivateBtn}
              leadingIcon={<KeyRound size={13} />}
            >
              {t`Activer la clé`}
            </Button>
            <p className="text-[11px] text-ink-muted">
              {t`Clé de démo : demandez une clé d'évaluation à votre chargé de compte.`}
            </p>
          </div>
        )}
      </div>
    </StudioModal>
  );
}
