/**
 * Structured-data (JSON-LD) + keyword builders (v3.1.0) — the single source
 * of truth for the multi-schema emission on every marketing-site route:
 *
 *   - Homes (×4 locales)        → SoftwareApplication + WebSite + Organization + FAQPage
 *   - Guides (×16, 4 topics ×4) → TechArticle  + HowTo + FAQPage + BreadcrumbList
 *   - Legal (×4 locales)        → WebPage       + BreadcrumbList
 *
 * The guide headline / description / HowTo steps / FAQ come from
 * `buildGuideSchemaData` (`lib/guideContent.ts`), which reuses the existing
 * guide `page.tsx` msgids verbatim — so the structured data is localized for
 * free by the compiled Lingui catalogs, with zero new translation entries
 * for the guide bodies. The home FAQ comes from `buildFaq` (`lib/content.ts`),
 * likewise already translated.
 *
 * Each builder returns a plain array of schema.org objects; `page.server.ts`
 * passes them to `buildHeadTags({ jsonLd })` and the framework stringifies
 * one `<script type="application/ld+json">` per entry.
 */
import { i18n } from "@lingui/core";
import { SITE_URL, APP_URL, CONTACT_URL, SITE_VERSION } from "./env";
import { buildFaq } from "./content";
import { buildGuideSchemaData, guidePath, type GuideKey } from "./guideContent";
import { type SiteLocale } from "./i18nRoutes";
import { BRAND } from "@rdm-studio/ui/brand";

/** JSON-LD softwareVersion (driven by root package.json via SITE_VERSION). */
const SOFTWARE_VERSION = SITE_VERSION;
const DATE_PUBLISHED = "2026-11-01";
const ORG_LOGO = `${SITE_URL}${BRAND.logoPath}`;

function langCode(locale: SiteLocale): string {
  return locale;
}

/** Localized feature list for `SoftwareApplication.featureList` (home routes). */
function featureList(): string[] {
  return [
    i18n._({
      id: "site.schema.feature.solver",
      message: "Solveur poutres 3D Timoshenko 12 DDL (Rust/WASM, Cholesky creuse faer)",
    }),
    i18n._({
      id: "site.schema.feature.eurocodes",
      message: "Eurocodes EN 1990 → 1999 (acier, inox, alu, bois, béton, feu)",
    }),
    i18n._({
      id: "site.schema.feature.cad",
      message:
        "CAO 3D AutoCAD-style (@x,y,z, L<θ), accrochage 12 modes v2, 8 générateurs paramétriques",
    }),
    i18n._({
      id: "site.schema.feature.benchmarks",
      message: "41 benchmarks analytiques embarqués + Model Doctor (15 défauts)",
    }),
    i18n._({
      id: "site.schema.feature.exports",
      message:
        "DXF v2 ($INSUNITS→m), IFC4, SAF, OpenSees, glTF, note PDF/A vectorielle, .docx, Ed25519 + SHA-256",
    }),
  ];
}

function offerName(): string {
  return i18n._({ id: "site.schema.offer.opensource", message: "Édition Open Source" });
}

function orgDescription(): string {
  return i18n._({
    id: "site.schema.org.description",
    message:
      "Éditeur open source de {brandName}, l'atelier de calcul de structures 3D aux Eurocodes local-first (Rust/WASM, zéro cloud).",
    values: { brandName: BRAND.name },
  });
}

const organizationLd = (): Record<string, unknown> => ({
  "@context": "https://schema.org",
  "@type": "Organization",
  name: BRAND.name,
  url: SITE_URL,
  logo: {
    "@type": "ImageObject",
    url: ORG_LOGO,
    width: { "@type": "QuantitativeValue", value: 512 },
    height: { "@type": "QuantitativeValue", value: 512 },
  },
  description: orgDescription(),
  sameAs: [CONTACT_URL, APP_URL],
});

// ─── Home routes: SoftwareApplication + WebSite + Organization + FAQPage ─────

export function homeJsonLd(
  locale: SiteLocale,
  input: { canonicalPath: string; description: string },
): Array<Record<string, unknown>> {
  const url = `${SITE_URL}${input.canonicalPath}`;
  const faq = buildFaq();
  const softwareApplication = {
    "@context": "https://schema.org",
    "@type": "SoftwareApplication",
    name: BRAND.name,
    applicationCategory: "EngineeringApplication",
    operatingSystem: "Web (PWA, local-first)",
    url,
    softwareVersion: SOFTWARE_VERSION,
    inLanguage: langCode(locale),
    description: input.description,
    offers: [
      {
        "@type": "Offer",
        name: offerName(),
        price: "0",
        priceCurrency: "EUR",
        availability: "https://schema.org/InStock",
      },
    ],
    featureList: featureList(),
  };
  const webSite = {
    "@context": "https://schema.org",
    "@type": "WebSite",
    name: BRAND.name,
    url: SITE_URL,
    inLanguage: langCode(locale),
    publisher: { "@type": "Organization", name: BRAND.name },
  };
  const faqPage = {
    "@context": "https://schema.org",
    "@type": "FAQPage",
    inLanguage: langCode(locale),
    mainEntity: faq.map((item) => ({
      "@type": "Question",
      name: item.q,
      acceptedAnswer: { "@type": "Answer", text: item.a },
    })),
  };
  return [softwareApplication, webSite, organizationLd(), faqPage];
}

// ─── Guide routes: TechArticle + HowTo + FAQPage + BreadcrumbList ────────────

export function guideJsonLd(
  locale: SiteLocale,
  key: GuideKey,
  input: { canonicalPath: string },
): Array<Record<string, unknown>> {
  const data = buildGuideSchemaData(key);
  const url = `${SITE_URL}${input.canonicalPath}`;
  const techArticle = {
    "@context": "https://schema.org",
    "@type": "TechArticle",
    headline: data.headline,
    description: data.description,
    author: { "@type": "Organization", name: BRAND.name },
    publisher: {
      "@type": "Organization",
      name: BRAND.name,
      logo: { "@type": "ImageObject", url: ORG_LOGO },
    },
    datePublished: data.datePublished,
    dateModified: data.datePublished,
    inLanguage: langCode(locale),
    mainEntityOfPage: { "@type": "WebPage", "@id": url },
    proficiencyLevel: "Professional",
    about: ["Eurocode 3", "Eurocode 5", "EN 1990", "EN 1993-1-1"],
  };
  const howTo = {
    "@context": "https://schema.org",
    "@type": "HowTo",
    name: data.headline,
    inLanguage: langCode(locale),
    totalTime: "PT20M",
    tool: `${BRAND.name} (solveur Rust/WASM, atelier local-first)`,
    step: data.howToSteps.map((step, idx) => ({
      "@type": "HowToStep",
      position: idx + 1,
      name: step.name,
      text: step.text,
    })),
  };
  const faqPage = {
    "@context": "https://schema.org",
    "@type": "FAQPage",
    inLanguage: langCode(locale),
    mainEntity: data.faq.map((item) => ({
      "@type": "Question",
      name: item.q,
      acceptedAnswer: { "@type": "Answer", text: item.a },
    })),
  };
  return [techArticle, howTo, faqPage, guideBreadcrumbLd(locale, key)];
}

function guideBreadcrumbLd(locale: SiteLocale, key: GuideKey): Record<string, unknown> {
  const homePath = locale === "fr" ? "/" : `/${locale}`;
  const guidesLabel = i18n._({ id: "site.footer.col.guides", message: "Guides de calcul" });
  const homeLabel = i18n._({ id: "site.seo.breadcrumb.home", message: "Accueil" });
  const guideLabelMap: Record<GuideKey, string> = {
    ipe: i18n._({ id: "site.calc.ipe.breadcrumb", message: "Calcul de poutre IPE" }),
    portal: i18n._({ id: "site.calc.portal.breadcrumb", message: "Calcul de portique Eurocode 3" }),
    naval: i18n._({
      id: "site.calc.naval.breadcrumb",
      message: "Calcul de berceau de levage naval",
    }),
    timber: i18n._({
      id: "site.calc.timber.breadcrumb",
      message: "Calcul de poutre bois Eurocode 5",
    }),
  };
  return {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: [
      { "@type": "ListItem", position: 1, name: homeLabel, item: `${SITE_URL}${homePath}` },
      {
        "@type": "ListItem",
        position: 2,
        name: guidesLabel,
        item: `${SITE_URL}${homePath}#modeles`,
      },
      {
        "@type": "ListItem",
        position: 3,
        name: guideLabelMap[key],
        item: `${SITE_URL}${guidePath(key, locale)}`,
      },
    ],
  };
}

// ─── Legal routes: WebPage + BreadcrumbList ──────────────────────────────────

export function legalJsonLd(
  locale: SiteLocale,
  input: { canonicalPath: string; title: string; description: string },
): Array<Record<string, unknown>> {
  const url = `${SITE_URL}${input.canonicalPath}`;
  const homePath = locale === "fr" ? "/" : `/${locale}`;
  const homeLabel = i18n._({ id: "site.seo.breadcrumb.home", message: "Accueil" });
  const legalLabel = i18n._({
    id: "site.footer.legal.notices",
    message: "Mentions légales (LCEN)",
  });
  const webPage = {
    "@context": "https://schema.org",
    "@type": "WebPage",
    name: input.title,
    description: input.description,
    url,
    inLanguage: langCode(locale),
    isPartOf: { "@type": "WebSite", name: BRAND.name, url: SITE_URL },
    publisher: organizationLd(),
  };
  const breadcrumb = {
    "@context": "https://schema.org",
    "@type": "BreadcrumbList",
    itemListElement: [
      { "@type": "ListItem", position: 1, name: homeLabel, item: `${SITE_URL}${homePath}` },
      { "@type": "ListItem", position: 2, name: legalLabel, item: url },
    ],
  };
  return [webPage, breadcrumb];
}

// ─── Localized keywords (AI-search / GEO) ────────────────────────────────────
// One concise comma-separated keyword string per route context + locale. These
// are read by LLM crawlers alongside `llms.txt` and the JSON-LD `about` fields.

export function homeKeywords(locale: SiteLocale): string {
  return i18n._({
    id: "site.keywords.home",
    message:
      "calcul de structures 3D, Eurocodes, poutre Timoshenko, éléments finis 2D, IPE HEA, portique acier, note de calcul, local-first, Rust WASM, IFC4, DXF, PDF/A",
  });
}

export function legalKeywords(locale: SiteLocale): string {
  return i18n._({
    id: "site.keywords.legal",
    message:
      "mentions légales LCEN, CGU CGV, RGPD, confidentialité, local-first, responsabilité ingénieur, Eurocodes",
  });
}

export function guideKeywords(key: GuideKey): string {
  switch (key) {
    case "ipe":
      return i18n._({
        id: "site.keywords.guide.ipe",
        message:
          "calcul poutre IPE, Eurocode 3, EN 1993-1-1, Mc,Rd, Vpl,Rd, flèche ELS, déversement χLT, S235",
      });
    case "portal":
      return i18n._({
        id: "site.keywords.guide.portal",
        message:
          "calcul portique acier, Eurocode 3, HEA 200, flambement χy, interaction 6.61 6.62, P-Δ, αcr",
      });
    case "naval":
      return i18n._({
        id: "site.keywords.guide.naval",
        message:
          "berceau levage naval, accélération ax ay az, S355, EN 1990, DNV-ST-N001, aluminium 6061-T6",
      });
    case "timber":
      return i18n._({
        id: "site.keywords.guide.timber",
        message:
          "calcul poutre bois, Eurocode 5, GL24h, kmod, γM, flèche winst ufin, fluage kdef, EN 1995-1-1",
      });
  }
}
