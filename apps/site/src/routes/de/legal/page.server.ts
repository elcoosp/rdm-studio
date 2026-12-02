/**
 * `/de/legal` — server module (the LIVE meta channel).
 *
 * v3.1.0 — the route's locale is activated in `load` so every Lingui `i18n._`
 * call inside the JSON-LD builders resolves in the right language before
 * `meta` runs. Multi-schema JSON-LD (WebPage + BreadcrumbList)
 * is emitted via the shared `lib/schema` builders, and a localized
 * `keywords` string feeds AI-search / GEO discovery. The title / description
 * / Open Graph values below are the route's hand-crafted originals.
 */
import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";
import { activateSiteLocale } from "../../../i18n/i18n";
import { legalJsonLd, legalKeywords } from "../../../lib/schema";

export const load = defineLoad(() => {
  activateSiteLocale("de");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Rechtliche Hinweise & DSGVO-Datenschutz — RDM Studio",
    description: "Rechtlicher Rahmen der Open-Source-Edition (0 €) und der Kanzlei-Branding-Option (29 €/Monat), DSGVO-Datenschutz (0 Byte Cloud) und Haftungsklausel.",
    canonicalPath: "/de/legal",
    ogType: "website",
    ogTitle: "Rechtliche Hinweise & DSGVO-Datenschutz — RDM Studio",
    ogDescription: "Rechtlicher Rahmen der Open-Source-Edition (0 €) und der Kanzlei-Branding-Option (29 €/Monat), DSGVO-Datenschutz (0 Byte Cloud) und Haftungsklausel.",
    locale: "de",
    keywords: legalKeywords("de"),
    jsonLd: legalJsonLd("de", { canonicalPath: "/de/legal", title: "Rechtliche Hinweise & DSGVO-Datenschutz — RDM Studio", description: "Rechtlicher Rahmen der Open-Source-Edition (0 €) und der Kanzlei-Branding-Option (29 €/Monat), DSGVO-Datenschutz (0 Byte Cloud) und Haftungsklausel." }),
  }),
);
