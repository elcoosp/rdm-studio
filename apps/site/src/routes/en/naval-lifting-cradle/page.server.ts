/**
 * `/en/naval-lifting-cradle` — server module (the LIVE meta channel).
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
  activateSiteLocale("en");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Naval lifting cradle calculation ((ax, ay, az) × g, S355) — RDM Studio",
    description: "EN 1990/EN 1993 method for a naval transport cradle: turning accelerations (ax, ay, az) × g into ULS loads, checking IPE 200 S355 cross members — 12 t example at az = 1.3 g.",
    canonicalPath: "/en/naval-lifting-cradle",
    ogType: "article",
    ogTitle: "Naval lifting cradle calculation — accelerations and S355",
    ogDescription: "From (ax, ay, az) × g to ULS combinations, checking cradle cross members in S355 or 6082-T6 aluminium — worked 12 t example.",
    locale: "en",
    keywords: guideKeywords("naval"),
    jsonLd: guideJsonLd("en", "naval", { canonicalPath: "/en/naval-lifting-cradle" }),
  }),
);
