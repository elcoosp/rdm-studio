import { sectionHash, type SectionHashKey } from "../lib/i18nRoutes";
import type { ReactNode } from "react";
import { ArrowRight, Menu } from "lucide-react";
import { I18nProvider, Trans } from "@lingui/react";
import { Island } from "@oxide-fw/react";
import LocaleSelectIsland from "../islands/locale-select";
import { BrandMark } from "@rdm-studio/ui/primitives";
import { docsHref, studioHref, UMAMI_SCRIPT_URL, UMAMI_WEBSITE_ID } from "../lib/env";
import { activateSiteLocale, currentSiteLocale, i18n } from "../i18n/i18n";
import { trackSiteEvent } from "../lib/productTelemetry";
import {
  localeFromPath,
  normalizeRoutePath,
  type SiteLocale,
} from "../lib/i18nRoutes";
import "../styles/app.css";

/**
 * Root layout (v2.3.0) — the v2.1.2 `_marketing` pathless layout ported
 * verbatim: the editorial _Swiss Metrology_ header with the single docs
 * hand-off to the Starlight documentation host (NOT bundled here), the
 * shared footer, and pure document scrolling. TanStack `Link`s became
 * plain anchors (a static export needs no client router) and every
 * cross-app URL resolves through `lib/env.ts` (`PUBLIC_APP_URL` /
 * `PUBLIC_DOCS_URL`, beta `.vercel.app` defaults).
 *
 * i18n (v2.3.0): `RootLayout` activates the route's locale on the Lingui
 * singleton BEFORE any string is read — SSR and client hydration both
 * render this component first — and wraps the tree in `<I18nProvider>`.
 * The header carries a FR | EN `<SegmentedControl>` that navigates to the
 * paired localized route (`LOCALE_ROUTE_PAIRS`). All header/footer links
 * are locale-prefixed (`/en/...` on EN pages); `studioHref`/`docsHref`
 * forward the active locale (`&lang=` / `/fr/...`).
 */

interface Props {
  children?: ReactNode;
  route?: string;
  url?: string;
}

export const meta = {
  meta: [{ name: "theme-color", content: "#F8FAFC" }],
  link: [
    { rel: "icon", type: "image/png", href: "/logo-rdm-studio.png" },
    { rel: "preload", as: "font", type: "font/woff2", href: "/fonts/inter-latin-400-normal.woff2", crossOrigin: "anonymous" },
    { rel: "preload", as: "font", type: "font/woff2", href: "/fonts/inter-latin-600-normal.woff2", crossOrigin: "anonymous" },
    { rel: "preload", as: "font", type: "font/woff2", href: "/fonts/jetbrains-mono-latin-400-normal.woff2", crossOrigin: "anonymous" },
    { rel: "preload", as: "font", type: "font/woff2", href: "/fonts/jetbrains-mono-latin-600-normal.woff2", crossOrigin: "anonymous" },
  ],
};

/** Prefix a site path with the EN locale segment (FR is the root). */
function locPath(locale: SiteLocale, path: string): string {
  return locale === "fr" ? path : `/${locale}${path}`;
}

function sectionAnchor(locale: SiteLocale, currentPath: string | undefined, key: SectionHashKey): string {
  const hash = sectionHash(key);
  const home = locPath(locale, "/");
  const isHome = currentPath === (locale === "fr" ? "/" : `/${locale}`);
  return isHome ? `#${hash}` : `${home}#${hash}`;
}

function handleSectionClick(
  e: React.MouseEvent<HTMLAnchorElement>,
  locale: SiteLocale,
  currentPath: string | undefined,
  key: SectionHashKey,
): void {
  const hash = sectionHash(key);
  const isHome = currentPath === (locale === "fr" ? "/" : `/${locale}`);
  e.preventDefault();
  e.stopPropagation();
  if (isHome) {
    window.history.replaceState(null, "", `#${hash}`);
    document.getElementById(hash)?.scrollIntoView({ behavior: "smooth" });
  } else {
    window.location.assign(`${locPath(locale, "/")}#${hash}`);
  }
}

function handleRouteClick(e: React.MouseEvent<HTMLAnchorElement>, href: string): void {
  e.preventDefault();
  e.stopPropagation();
  window.location.assign(href);
}

function MarketingHeader({ locale, currentPath }: { locale: SiteLocale; currentPath: string }) {
  const home = locPath(locale, "/");
  return (
    <header className="sticky top-0 z-40 border-b border-hairline bg-panel/95 backdrop-blur">
      <div className="mx-auto flex h-14 max-w-6xl items-center justify-between gap-3 px-4 sm:px-6">
        <a href={home} onClick={(e) => handleRouteClick(e, home)} className="flex shrink-0 items-center gap-2 text-accent">
          <BrandMark size="sm" />
        </a>
        <nav
          className="hidden items-center gap-5 text-[13px] text-ink-secondary md:flex"
          aria-label={i18n._({ id: "site.header.nav.aria", message: "principale" })}
        >
          <a
            href={sectionAnchor(locale, currentPath, "features")} onClick={(e) => handleSectionClick(e, locale, currentPath, "features")}
            className="rounded px-2 py-1 hover:text-ink-primary hover:bg-accent-tint"
          >
            <Trans id="site.header.nav.features" message="Fonctionnalités" />
          </a>
          <a
            href={sectionAnchor(locale, currentPath, "models")} onClick={(e) => handleSectionClick(e, locale, currentPath, "models")}
            className="rounded px-2 py-1 hover:text-ink-primary hover:bg-accent-tint"
          >
            <Trans id="site.header.nav.models" message="Modèles" />
          </a>
          <a
            href={sectionAnchor(locale, currentPath, "openSource")} onClick={(e) => handleSectionClick(e, locale, currentPath, "openSource")}
            className="rounded px-2 py-1 hover:text-ink-primary hover:bg-accent-tint"
          >
            <Trans id="site.header.nav.openSource" message="Open Source" />
          </a>
          <a
            href={locPath(locale, "/legal")} onClick={(e) => handleRouteClick(e, locPath(locale, "/legal"))}
            className="rounded px-2 py-1 hover:text-ink-primary hover:bg-accent-tint"
          >
            <Trans id="site.header.nav.legal" message="Légal" />
          </a>
          <a
            href={docsHref("/")}
            target="_blank"
            rel="noreferrer"
            className="hover:text-ink-primary"
            data-testid="docs-link"
          >
            <Trans id="site.header.nav.docs" message="Documentation" /> <span aria-hidden>↗</span>
          </a>
        </nav>
        {/* Responsive mobile navigation — progressive-enhancement <details>
            disclosure (no client JS, no new island, no forbidden primitives). */}
        <details className="group relative md:hidden" data-testid="mobile-nav">
          <summary
            className="flex h-9 w-9 cursor-pointer list-none items-center justify-center rounded-sm border border-hairline bg-canvas text-ink-secondary hover:border-accent hover:text-accent [&::-webkit-details-marker]:hidden"
            aria-label={i18n._({ id: "site.header.nav.menu", message: "Menu" })}
          >
            <Menu size={18} strokeWidth={1.5} aria-hidden />
          </summary>
          <div className="absolute right-0 top-12 z-50 w-64 rounded-lg border border-hairline bg-panel p-2 shadow-[0_8px_24px_rgba(15,23,42,0.08)]">
            <a
              href={sectionAnchor(locale, currentPath, "features")} onClick={(e) => handleSectionClick(e, locale, currentPath, "features")}
              className="block rounded px-3 py-2 text-[13px] text-ink-secondary hover:bg-accent-tint hover:text-accent"
            >
              <Trans id="site.header.nav.features" message="Fonctionnalités" />
            </a>
            <a
              href={sectionAnchor(locale, currentPath, "models")} onClick={(e) => handleSectionClick(e, locale, currentPath, "models")}
              className="block rounded px-3 py-2 text-[13px] text-ink-secondary hover:bg-accent-tint hover:text-accent"
            >
              <Trans id="site.header.nav.models" message="Modèles" />
            </a>
            <a
              href={sectionAnchor(locale, currentPath, "openSource")} onClick={(e) => handleSectionClick(e, locale, currentPath, "openSource")}
              className="block rounded px-3 py-2 text-[13px] text-ink-secondary hover:bg-accent-tint hover:text-accent"
            >
              <Trans id="site.header.nav.openSource" message="Open Source" />
            </a>
            <a
              href={locPath(locale, "/legal")} onClick={(e) => handleRouteClick(e, locPath(locale, "/legal"))}
              className="block rounded px-3 py-2 text-[13px] text-ink-secondary hover:bg-accent-tint hover:text-accent"
            >
              <Trans id="site.header.nav.legal" message="Légal" />
            </a>
            <a
              href={docsHref("/")}
              target="_blank"
              rel="noreferrer"
              className="block rounded px-3 py-2 text-[13px] text-ink-secondary hover:bg-accent-tint hover:text-accent"
            >
              <Trans id="site.header.nav.docs" message="Documentation" /> <span aria-hidden>↗</span>
            </a>
            <a
              href={studioHref("/geometry")}
              data-testid="cta-open-studio-mobile"
              className="mt-1 flex items-center justify-center gap-1.5 rounded bg-accent px-3 py-2 text-[13px] font-semibold text-white hover:bg-accent-strong"
              onClick={() => void trackSiteEvent("seo_page_cta_clicked", { template: "home" })}
            >
              <Trans id="site.header.cta.openStudio" message="Ouvrir l'atelier 3D" />
              <ArrowRight size={14} strokeWidth={1.5} aria-hidden />
            </a>
          </div>
        </details>
        <div className="flex shrink-0 items-center gap-2">
          <Island
            component="LocaleSelect"
            chunk="LocaleSelect"
            strategy="load"
            props={{
              locale,
              currentPath,
              ariaLabel: i18n._({ id: "site.header.language.label", message: "Langue" }),
            }}
          >
            <LocaleSelectIsland
              locale={locale}
              currentPath={currentPath}
              ariaLabel={i18n._({ id: "site.header.language.label", message: "Langue" })}
            />
          </Island>
          <a
            href={studioHref("/geometry")}
            data-testid="cta-open-studio"
            className="hidden h-8 items-center gap-1 rounded bg-accent px-3 text-[13px] font-semibold text-white hover:bg-accent-strong sm:flex"
            onClick={() => void trackSiteEvent("seo_page_cta_clicked", { template: "home" })}
          >
            <Trans id="site.header.cta.openStudio" message="Ouvrir l'atelier 3D" />
            <ArrowRight size={14} strokeWidth={1.5} aria-hidden />
          </a>
        </div>
      </div>
    </header>
  );
}

const CALC_GUIDE_ROUTES: Record<
  SiteLocale,
  { portal: string; beam: string; cradle: string; timber: string }
> = {
  fr: {
    portal: "/calcul-portique-eurocode-3",
    beam: "/calcul-poutre-ipe",
    cradle: "/calcul-berceau-levage-naval",
    timber: "/calcul-poutre-bois-eurocode-5",
  },
  en: {
    portal: "/en/portal-frame-eurocode-3",
    beam: "/en/ipe-beam-calculator",
    cradle: "/en/naval-lifting-cradle",
    timber: "/en/timber-beam-eurocode-5",
  },
  de: {
    portal: "/de/rahmen-eurocode-3",
    beam: "/de/ipe-traeger-berechnung",
    cradle: "/de/hebetraverse-schiffbau",
    timber: "/de/holzbalken-eurocode-5",
  },
  es: {
    portal: "/es/portico-eurocode-3",
    beam: "/es/calculo-viga-ipe",
    cradle: "/es/cuna-izaje-naval",
    timber: "/es/viga-madera-eurocode-5",
  },
};

function MarketingFooter({ locale, currentPath }: { locale: SiteLocale; currentPath?: string }) {
  const home = locPath(locale, "/");
  const legal = locPath(locale, "/legal");
  const guides = CALC_GUIDE_ROUTES[locale];
  return (
    <footer className="border-t border-hairline bg-panel">
      <div className="mx-auto grid max-w-6xl gap-6 px-4 py-10 sm:px-6 sm:grid-cols-2 lg:grid-cols-[1fr_auto_auto_auto_auto]">
        <div className="flex flex-col items-start gap-2">
          <BrandMark size="md" />
          <p className="mt-1 max-w-xs text-[12px] leading-4 text-ink-secondary">
            <Trans
              id="site.footer.tagline"
              message="Atelier de calcul de structures 3D local-first — solveur Rust/WASM, Eurocodes EN 1990 → 1999, zéro cloud."
            />
          </p>
        </div>
        <nav
          className="text-[12px]"
          aria-label={i18n._({ id: "site.footer.col.product", message: "Produit" })}
        >
          <p className="font-data mb-1.5 text-[11px] text-ink-secondary">
            <Trans id="site.footer.col.product" message="Produit" />
          </p>
          <a
            href={sectionAnchor(locale, currentPath, "features")} onClick={(e) => handleSectionClick(e, locale, currentPath, "features")}
            className="block py-1.5 text-ink-secondary hover:text-ink-primary"
          >
            <Trans id="site.header.nav.features" message="Fonctionnalités" />
          </a>
          <a
            href={sectionAnchor(locale, currentPath, "models")} onClick={(e) => handleSectionClick(e, locale, currentPath, "models")}
            className="block py-1.5 text-ink-secondary hover:text-ink-primary"
          >
            <Trans id="site.header.nav.models" message="Modèles" />
          </a>
          <a
            href={sectionAnchor(locale, currentPath, "openSource")} onClick={(e) => handleSectionClick(e, locale, currentPath, "openSource")}
            className="block py-1.5 text-ink-secondary hover:text-ink-primary"
          >
            <Trans id="site.header.nav.openSource" message="Open Source" />
          </a>
          <a
            href={studioHref("/geometry")}
            className="block py-1.5 text-ink-secondary hover:text-ink-primary"
            onClick={() => void trackSiteEvent("seo_page_cta_clicked", { template: "home" })}
          >
            <Trans id="site.header.cta.openStudio" message="Ouvrir l'atelier 3D" />
          </a>
        </nav>
        <nav
          className="text-[12px]"
          aria-label={i18n._({ id: "site.footer.col.guides", message: "Guides de calcul" })}
        >
          <p className="font-data mb-1.5 text-[11px] text-ink-secondary">
            <Trans id="site.footer.col.guides" message="Guides de calcul" />
          </p>
          <a href={guides.portal} onClick={(e) => handleRouteClick(e, guides.portal)} className="block py-1.5 text-ink-secondary hover:text-ink-primary">
            <Trans id="site.footer.guides.portal" message="Portique acier EC3" />
          </a>
          <a href={guides.beam} onClick={(e) => handleRouteClick(e, guides.beam)} className="block py-1.5 text-ink-secondary hover:text-ink-primary">
            <Trans id="site.footer.guides.beam" message="Poutre IPE fléchie" />
          </a>
          <a href={guides.cradle} onClick={(e) => handleRouteClick(e, guides.cradle)} className="block py-1.5 text-ink-secondary hover:text-ink-primary">
            <Trans id="site.footer.guides.cradle" message="Berceau levage naval" />
          </a>
          <a href={guides.timber} onClick={(e) => handleRouteClick(e, guides.timber)} className="block py-1.5 text-ink-secondary hover:text-ink-primary">
            <Trans id="site.footer.guides.timber" message="Poutre bois EC5" />
          </a>
        </nav>
        <nav
          className="text-[12px]"
          aria-label={i18n._({ id: "site.footer.col.docs", message: "Documentation" })}
        >
          <p className="font-data mb-1.5 text-[11px] text-ink-secondary">
            <Trans id="site.footer.col.docs" message="Documentation" />
          </p>
          <a
            href={docsHref("/")}
            target="_blank"
            rel="noreferrer"
            className="block py-1.5 text-ink-secondary hover:text-ink-primary"
          >
            <Trans id="site.footer.docs.guides" message="Guides & tutoriels" />{" "}
            <span aria-hidden>↗</span>
          </a>
          <a
            href={docsHref("/reference/validation-benchmarks/")}
            target="_blank"
            rel="noreferrer"
            className="block py-1.5 text-ink-secondary hover:text-ink-primary"
          >
            <Trans id="site.footer.docs.api" message="API & validation" /> <span aria-hidden>↗</span>
          </a>
        </nav>
        <nav
          className="text-[12px]"
          aria-label={i18n._({ id: "site.footer.col.legal", message: "Légal" })}
        >
          <p className="font-data mb-1.5 text-[11px] text-ink-secondary">
            <Trans id="site.footer.col.legal" message="Légal" />
          </p>
          <a href={legal} className="block py-1.5 text-ink-secondary hover:text-ink-primary">
            <Trans id="site.footer.legal.notices" message="Mentions légales (LCEN)" />
          </a>
          <a
            href={`${legal}#${sectionHash("privacy")}`}
            className="block py-1.5 text-ink-secondary hover:text-ink-primary"
          >
            <Trans id="site.footer.legal.privacy" message="Confidentialité RGPD" />
          </a>
          <a
            href={`${legal}#${sectionHash("liability")}`}
            className="block py-1.5 text-ink-secondary hover:text-ink-primary"
          >
            <Trans
              id="site.footer.legal.liability"
              message="Responsabilité de l'ingénieur"
            />
          </a>
        </nav>
      </div>
      <div className="border-t border-hairline">
        <p className="font-data mx-auto max-w-6xl px-4 py-3 text-[11px] text-ink-secondary sm:px-6">
          <Trans
            id="site.footer.copyright"
            message="© {year} RDM Studio — fonctionne entièrement sur votre poste."
            values={{ year: new Date().getFullYear() }}
          />
        </p>
      </div>
    </footer>
  );
}

export default function RootLayout({ children, route, url }: Props) {
  // Locale first: every string below (header, footer, page, islands)
  // reads the singleton, so the route's locale must be active before the
  // first render — SSR and client hydration both enter through here.
  const rawPath = route ?? url ?? (typeof window !== "undefined" ? window.location.pathname : "/");
  const currentPath = normalizeRoutePath(rawPath);
  const locale = localeFromPath(rawPath);
  activateSiteLocale(locale);
  return (
    <I18nProvider i18n={i18n}>
      <link rel="preload" as="image" href="/logo-rdm-studio.png" fetchPriority="high" />
      <div className="flex min-h-[100dvh] flex-col bg-canvas">
        <MarketingHeader locale={locale} currentPath={currentPath} />
        <main className="flex-1">{children}</main>
        <MarketingFooter locale={locale} currentPath={currentPath} />
        {UMAMI_WEBSITE_ID ? (
          <script defer src={UMAMI_SCRIPT_URL} data-website-id={UMAMI_WEBSITE_ID} />
        ) : null}
      </div>
    </I18nProvider>
  );
}
