/**
 * `/en/timber-beam-eurocode-5` — server module (the LIVE meta channel).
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
    title: "Timber beam calculation to Eurocode 5 (GL24h, kmod, deflection) — RDM Studio",
    description: "EN 1995-1-1 method for a glulam beam: fm,d = kmod·fm,k/γM, shear, instantaneous and final deflection with creep kdef — worked example, 160×320 mm beam over 6 m.",
    canonicalPath: "/en/timber-beam-eurocode-5",
    ogType: "article",
    ogTitle: "Timber beam calculation to Eurocode 5 — GL24h, kmod and deflections",
    ogDescription: "The complete check of a GL24h 160×320 beam: fm,d, fv,d, winst ≤ L/300 and creep kdef — with a worked example.",
    locale: "en",
    keywords: guideKeywords("timber"),
    jsonLd: guideJsonLd("en", "timber", { canonicalPath: "/en/timber-beam-eurocode-5" }),
  }),
);
