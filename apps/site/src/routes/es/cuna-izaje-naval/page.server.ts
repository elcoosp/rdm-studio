/**
 * `/es/cuna-izaje-naval` — server module (the LIVE meta channel).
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
    title: "Cálculo de cuna de izaje naval — aceleraciones 3D (ax, ay, az) × g y S355",
    description: "Dimensionamiento de una cuna de transporte/izaje de 12 t según EN 1990 + EN 1993-1-1 y DNV-ST-N001 con campos de aceleración 3D.",
    canonicalPath: "/es/cuna-izaje-naval",
    ogType: "article",
    ogTitle: "Cálculo de cuna de izaje naval — aceleraciones 3D (ax, ay, az) × g y S355",
    ogDescription: "Dimensionamiento de una cuna de transporte/izaje de 12 t según EN 1990 + EN 1993-1-1 y DNV-ST-N001 con campos de aceleración 3D.",
    locale: "es",
    keywords: guideKeywords("naval"),
    jsonLd: guideJsonLd("es", "naval", { canonicalPath: "/es/cuna-izaje-naval" }),
  }),
);
