import { useEffect, useState } from "react";
import { I18nProvider, Trans } from "@lingui/react";
import { CheckCircle2, Loader2 } from "lucide-react";
import { activateSiteLocale, i18n } from "../i18n/i18n";
import { appendUtmsToUrl, captureUtmParams, getStoredUtms } from "../lib/utm";
import { trackSiteEvent } from "../lib/productTelemetry";
import type { SiteLocale } from "../lib/i18nRoutes";

export default function ProCheckoutIsland({
  locale,
  fallbackHref,
}: {
  locale: SiteLocale;
  fallbackHref: string;
}) {
  activateSiteLocale(locale);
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
    void trackSiteEvent("pro_checkout_started", { locale, utm_source: utm.utm_source ?? "direct" });

    try {
      const res = await fetch("/api/create-checkout", {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ locale, utm }),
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
            className="flex items-start gap-2 rounded-[6px] border border-emerald-600/30 bg-emerald-50/80 p-3 text-[12px] text-emerald-900"
          >
            <CheckCircle2 size={16} className="mt-0.5 shrink-0 text-emerald-700" aria-hidden />
            <span>
              <Trans
                id="site.landing.branding.checkoutSuccess"
                message="Abonnement Pro confirmé ! Votre clé de licence Ed25519 vient d'être envoyée par e-mail."
              />
            </span>
          </div>
        ) : null}
        <a
          href={fallbackHref}
          onClick={handleCheckout}
          data-testid="pricing-branding-cta"
          aria-busy={loading}
          className="flex items-center justify-center gap-2 rounded-[4px] border border-accent bg-accent-tint/50 px-4 py-2 text-[13px] font-semibold text-accent transition-colors hover:bg-accent hover:text-white"
        >
          {loading ? <Loader2 size={14} className="animate-spin" aria-hidden /> : null}
          <Trans id="site.landing.branding.cta" message="Personnaliser mes livrables →" />
        </a>
      </div>
    </I18nProvider>
  );
}
