/**
 * `/en/ipe-beam-calculator` — server module (the LIVE meta channel).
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
    title: "IPE beam calculation to Eurocode 3 (Mc,Rd, Vpl,Rd, deflection) — RDM Studio",
    description: "EN 1993-1-1 method for an IPE beam: plastic resistance Mc,Rd = Wpl,y·fy/γM0, shear Vpl,Rd, L/500 deflection, worked example for a 6 m IPE 300 S235 — check it free in the local-first workshop.",
    canonicalPath: "/en/ipe-beam-calculator",
    ogType: "article",
    ogTitle: "IPE beam calculation to Eurocode 3 — method and worked example",
    ogDescription: "Bending Mc,Rd, shear Vpl,Rd, SLS deflection: the complete check of a 6 m IPE 300 S235 step by step per EN 1993-1-1.",
    locale: "en",
    keywords: guideKeywords("ipe"),
    jsonLd: guideJsonLd("en", "ipe", { canonicalPath: "/en/ipe-beam-calculator" }),
  }),
);
