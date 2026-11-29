import type { ReactNode } from "react";
import { ArrowRight, BookOpen } from "lucide-react";
import { Trans } from "@lingui/react";
import { i18n } from "@lingui/core";
import { docsHref, studioHref } from "../lib/env";
import { currentSiteLocale } from "../i18n/i18n";
import { trackSiteEvent } from "../lib/productTelemetry";

/**
 * Shared building blocks for the 16 programmatic Eurocode SEO landing pages
 * (4 topics × 4 locales). All user-facing strings are Lingui runtime calls.
 */

export function SeoCta({ template, label }: { template?: string; label?: string }) {
  const href = studioHref(template !== undefined ? `/geometry?template=${template}` : "/geometry");
  return (
    <div className="my-8 flex flex-wrap items-center gap-4 rounded-[8px] border border-accent bg-accent-tint p-4">
      <p className="min-w-0 flex-1 text-[13px] leading-5 text-ink-primary">
        {label ??
          i18n._({
            id: "site.seo.cta.defaultLabel",
            message:
              "Reproduisez ce modèle dans l'atelier : profilés EN 10365, combinaisons EN 1990 et vérification EC3 6.61/6.62 prêts à calculer, 100 % sur votre poste.",
          })}
      </p>
      <a
        href={href}
        data-testid="seo-cta"
        className="flex shrink-0 items-center gap-1.5 rounded-[4px] bg-accent px-4 py-2 text-[13px] font-semibold text-white transition-colors hover:bg-accent-strong"
        onClick={() => void trackSiteEvent("seo_page_cta_clicked", { template: template ?? "default" })}
      >
        <Trans id="site.seo.cta.open" message="Ouvrir dans l'atelier 3D" />
        <ArrowRight size={14} strokeWidth={1.5} aria-hidden />
      </a>
    </div>
  );
}

/** A normative formula line — JetBrains Mono, left cobalt rule. */
export function Formula({ children }: { children: ReactNode }) {
  return (
    <p className="font-data my-2.5 rounded-[4px] border border-hairline border-l-2 border-l-accent bg-canvas px-3 py-2 text-[12.5px] leading-5 text-ink-primary">
      {children}
    </p>
  );
}

export function FaqList({ items }: { items: { q: string; a: string }[] }) {
  return (
    <dl className="mt-4 divide-y divide-hairline overflow-hidden rounded-[8px] border border-hairline bg-canvas">
      {items.map((item, idx) => {
        const num = String(idx + 1).padStart(2, "0");
        return (
          <div key={item.q} className="p-4">
            <dt className="flex items-start gap-2.5 text-[14px] font-semibold text-ink-primary">
              <span className="font-data mt-0.5 shrink-0 rounded-[2px] border border-hairline bg-panel px-1.5 py-0.5 text-[10px] font-medium text-accent">
                {num}
              </span>
              <span>{item.q}</span>
            </dt>
            <dd className="mt-1.5 pl-8 text-[13px] leading-6 text-ink-secondary">{item.a}</dd>
          </div>
        );
      })}
    </dl>
  );
}

export function Breadcrumb({ page }: { page: string }) {
  const locale = currentSiteLocale();
  const home = locale === "fr" ? "/" : `/${locale}`;
  return (
    <nav
      aria-label={i18n._({ id: "site.seo.breadcrumb.aria", message: "fil d'ariane" })}
      className="font-data mb-4 text-[11px] text-ink-muted"
    >
      <a href={home} onClick={(e) => { e.preventDefault(); e.stopPropagation(); window.location.assign(home); }} className="hover:text-accent">
        <Trans id="site.seo.breadcrumb.home" message="Accueil" />
      </a>
      <span aria-hidden> / </span>
      <span className="text-ink-secondary">{page}</span>
    </nav>
  );
}

export function DocsHandoff({ path }: { path: string }) {
  return (
    <div className="mt-8 flex flex-wrap items-center justify-between gap-3 rounded-[8px] border border-hairline bg-canvas p-4">
      <div className="flex items-start gap-2.5 text-[13px] text-ink-secondary">
        <BookOpen size={16} className="mt-0.5 shrink-0 text-accent" aria-hidden />
        <span>
          <Trans
            id="site.seo.docsHandoff.text"
            message="Méthode complète, hypothèses et limites normatives dans la documentation :"
          />
        </span>
      </div>
      <a
        href={docsHref(path)}
        target="_blank"
        rel="noreferrer"
        className="font-data shrink-0 rounded-[4px] border border-hairline bg-panel px-3 py-1.5 text-[12px] font-medium text-accent transition-colors hover:border-accent hover:bg-accent-tint"
      >
        RDM Studio Docs <span aria-hidden>↗</span>
      </a>
    </div>
  );
}
