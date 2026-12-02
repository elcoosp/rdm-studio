/**
 * `/es/portico-eurocode-3` — server module (the LIVE meta channel).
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
  activateSiteLocale("es");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Cálculo de pórtico según Eurocódigo 3 — pandeo e interacción 6.61 (P-Δ)",
    description: "Comprobación de pilar de pórtico HEA 200 según EN 1993-1-1: pandeo χy (§6.3.1), interacción 6.61 y sensibilidad de segundo orden αcr (P-Δ).",
    canonicalPath: "/es/portico-eurocode-3",
    ogType: "article",
    ogTitle: "Cálculo de pórtico según Eurocódigo 3 — pandeo e interacción 6.61 (P-Δ)",
    ogDescription: "Comprobación de pilar de pórtico HEA 200 según EN 1993-1-1: pandeo χy (§6.3.1), interacción 6.61 y sensibilidad de segundo orden αcr (P-Δ).",
    locale: "es",
    keywords: guideKeywords("portal"),
    jsonLd: guideJsonLd("es", "portal", { canonicalPath: "/es/portico-eurocode-3" }),
  }),
);
