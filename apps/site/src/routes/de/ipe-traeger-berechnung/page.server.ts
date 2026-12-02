/**
 * `/de/ipe-traeger-berechnung` — server module (the LIVE meta channel).
 *
 * v3.1.0 — the route's locale is activated in `load` so every Lingui `i18n._`
 * call inside the JSON-LD builders resolves in the right language before
 * `meta` runs. Multi-schema JSON-LD (TechArticle + HowTo + FAQPage + BreadcrumbList)
 * is emitted via the shared `lib/schema` builders, and a localized
 * `keywords` string feeds AI-search / GEO discovery. The title / description
 * / Open Graph values below are the route's hand-crafted originals.
 */
import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";
import { activateSiteLocale } from "../../../i18n/i18n";
import { guideJsonLd, guideKeywords } from "../../../lib/schema";

export const load = defineLoad(() => {
  activateSiteLocale("de");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "IPE-Träger Berechnung nach Eurocode 3 — Biegung, Schub & Durchbiegung",
    description: "Vollständige Bemessung eines IPE-300-Stahlträgers nach EN 1993-1-1: plastisches Moment Mc,Rd, Querkraft Vpl,Rd und Durchbiegung w ≤ L/500.",
    canonicalPath: "/de/ipe-traeger-berechnung",
    ogType: "article",
    ogTitle: "IPE-Träger Berechnung nach Eurocode 3 — Biegung, Schub & Durchbiegung",
    ogDescription: "Vollständige Bemessung eines IPE-300-Stahlträgers nach EN 1993-1-1: plastisches Moment Mc,Rd, Querkraft Vpl,Rd und Durchbiegung w ≤ L/500.",
    locale: "de",
    keywords: guideKeywords("ipe"),
    jsonLd: guideJsonLd("de", "ipe", { canonicalPath: "/de/ipe-traeger-berechnung" }),
  }),
);
