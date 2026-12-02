/**
 * `/de/holzbalken-eurocode-5` — server module (the LIVE meta channel).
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
    title: "Brettschichtholzträger Berechnung nach Eurocode 5 — GL24h, kmod & Kriechen kdef",
    description: "Tragfähigkeits- und Gebrauchstauglichkeitsnachweis eines BSH-Trägers GL24h nach EN 1995-1-1 inklusive Anfangs- und Enddurchbiegung.",
    canonicalPath: "/de/holzbalken-eurocode-5",
    ogType: "article",
    ogTitle: "Brettschichtholzträger Berechnung nach Eurocode 5 — GL24h, kmod & Kriechen kdef",
    ogDescription: "Tragfähigkeits- und Gebrauchstauglichkeitsnachweis eines BSH-Trägers GL24h nach EN 1995-1-1 inklusive Anfangs- und Enddurchbiegung.",
    locale: "de",
    keywords: guideKeywords("timber"),
    jsonLd: guideJsonLd("de", "timber", { canonicalPath: "/de/holzbalken-eurocode-5" }),
  }),
);
