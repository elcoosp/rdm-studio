/**
 * `/en/portal-frame-eurocode-3` — server module (the LIVE meta channel).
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
    title: "Portal frame calculation to Eurocode 3 (buckling, interaction 6.61, P-Δ) — RDM Studio",
    description: "HEA 200 portal column in compression and bending per EN 1993-1-1: Ncr, λ̄y, χy, Nb,Rd, interaction 6.61 and P-Δ sensitivity αcr — full worked example to recalculate in the workshop.",
    canonicalPath: "/en/portal-frame-eurocode-3",
    ogType: "article",
    ogTitle: "Portal frame calculation to Eurocode 3 — buckling and interaction 6.61",
    ogDescription: "The complete check of an HEA 200 column in compression and bending: χy, Nb,Rd, equation 6.61, P-Δ — with a worked example.",
    locale: "en",
    keywords: guideKeywords("portal"),
    jsonLd: guideJsonLd("en", "portal", { canonicalPath: "/en/portal-frame-eurocode-3" }),
  }),
);
