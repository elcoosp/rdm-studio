/**
 * `/es/calculo-viga-ipe` — server module (the LIVE meta channel).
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
    title: "Cálculo de viga IPE según Eurocódigo 3 — flexión, cortante y flecha",
    description: "Comprobación completa de una viga metálica IPE 300 según EN 1993-1-1: resistencia plástica Mc,Rd, cortante Vpl,Rd y flecha ELS w ≤ L/500.",
    canonicalPath: "/es/calculo-viga-ipe",
    ogType: "article",
    ogTitle: "Cálculo de viga IPE según Eurocódigo 3 — flexión, cortante y flecha",
    ogDescription: "Comprobación completa de una viga metálica IPE 300 según EN 1993-1-1: resistencia plástica Mc,Rd, cortante Vpl,Rd y flecha ELS w ≤ L/500.",
    locale: "es",
    keywords: guideKeywords("ipe"),
    jsonLd: guideJsonLd("es", "ipe", { canonicalPath: "/es/calculo-viga-ipe" }),
  }),
);
