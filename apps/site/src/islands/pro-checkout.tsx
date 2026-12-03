import { useEffect, useState } from "react";
import { I18nProvider, Trans } from "@lingui/react";
import { CheckCircle2, Loader2 } from "lucide-react";
import { SegmentedControl } from "@rdm-studio/ui/interior";
import { activateSiteLocale, i18n } from "../i18n/i18n";
import { appendUtmsToUrl, captureUtmParams, getStoredUtms } from "../lib/utm";
import { trackSiteEvent } from "../lib/productTelemetry";
import type { SiteLocale } from "../lib/i18nRoutes";

type Plan = "pro" | "team";
type Cycle = "monthly" | "annual";

export default function ProCheckoutIsland({
  locale,
  fallbackHref,
}: {
  locale: SiteLocale;
  fallbackHref: string;
}) {
  activateSiteLocale(locale);
  // Annual is the default (2 months free) per the Open-Core pricing matrix.
  const [plan, setPlan] = useState<Plan>("pro");
  const [cycle, setCycle] = useState<Cycle>("annual");
  const [loading, setLoading] = useState(false);
  const [checkoutSuccess, setCheckoutSuccess] = useState(false);

  useEffect(() => {
    captureUtmParams();
    try {
      const params = new URLSearchParams(window.location.search);
      if (params.get("checkout") === "success") {
        setCheckoutSuccess(true);
      }
    } catch {
      /* ignore */
    }
  }, []);

  const handleCheckout = async (e: React.MouseEvent<HTMLAnchorElement>) => {
    e.preventDefault();
    if (loading) return;
    setLoading(true);
    const utm = getStoredUtms();
    void trackSiteEvent("pro_checkout_started", {
      locale,
      plan,
      cycle,
      utm_source: utm.utm_source ?? "direct",
    });

    try {
      const res = await fetch("/api/create-checkout", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ locale, plan, cycle, utm }),
      });
      const data = (await res.json()) as { url?: string | null; fallback?: boolean };
      if (data.url) {
        window.location.assign(data.url);
        return;
      }
    } catch {
      /* fall through to fallbackHref */
    }
    setLoading(false);
    window.location.assign(appendUtmsToUrl(fallbackHref));
  };

  return (
    <I18nProvider i18n={i18n}>
      <div className="mt-5 space-y-2.5">
        {checkoutSuccess ? (
          <div
            data-testid="checkout-success-banner"
            className="flex items-start gap-2 rounded-md border border-[var(--color-pass-border)] bg-[var(--color-pass-bg)] p-3 text-[12px] text-[var(--color-pass-text)]"
          >
            <CheckCircle2 size={16} className="mt-0.5 shrink-0 text-[var(--color-pass-text)]" aria-hidden />
            <span>
              <Trans
                id="site.landing.branding.checkoutSuccess"
                message="Abonnement confirmé ! Votre clé de licence Ed25519 vient d'être envoyée par e-mail."
              />
            </span>
          </div>
        ) : null}
        <div className="flex flex-col gap-2">
          <SegmentedControl
            fullWidth
            size="sm"
            value={plan}
            onValueChange={(v) => setPlan(v === "team" ? "team" : "pro")}
            options={[
              {
                value: "pro",
                label: <Trans id="site.checkout.plan.pro" message="Pro — 79 €/mo" />,
                testId: "checkout-plan-pro",
              },
              {
                value: "team",
                label: <Trans id="site.checkout.plan.team" message="Team — 249 €/mo" />,
                testId: "checkout-plan-team",
              },
            ]}
          />
          {plan === "pro" ? (
            <SegmentedControl
              fullWidth
              size="sm"
              value={cycle}
              onValueChange={(v) => setCycle(v === "annual" ? "annual" : "monthly")}
              options={[
                {
                  value: "monthly",
                  label: <Trans id="site.checkout.cycle.monthly" message="Mensuel" />,
                  testId: "checkout-cycle-monthly",
                },
                {
                  value: "annual",
                  label: <Trans id="site.checkout.cycle.annual" message="Annuel — 2 mois offerts" />,
                  testId: "checkout-cycle-annual",
                },
              ]}
            />
          ) : null}
        </div>
        <a
          href={fallbackHref}
          onClick={handleCheckout}
          data-testid="pricing-branding-cta"
          aria-busy={loading}
          className="flex items-center justify-center gap-2 rounded-sm border border-accent bg-accent-tint/50 px-4 py-2 text-[13px] font-semibold text-accent transition-colors hover:bg-accent hover:text-white"
        >
          {loading ? <Loader2 size={14} className="animate-spin" aria-hidden /> : null}
          <Trans id="site.landing.branding.cta" message="Personnaliser mes livrables →" />
        </a>
      </div>
    </I18nProvider>
  );
}
