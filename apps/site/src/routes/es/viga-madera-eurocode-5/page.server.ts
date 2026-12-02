/**
 * `/es/viga-madera-eurocode-5` — server module (the LIVE meta channel).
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
    title: "Cálculo de viga de madera laminada según Eurocódigo 5 — GL24h, kmod y fluencia",
    description: "Comprobación de viga de madera laminada encolada GL24h según EN 1995-1-1: flexión fm,d, cortante fv,d y flechas con fluencia kdef.",
    canonicalPath: "/es/viga-madera-eurocode-5",
    ogType: "article",
    ogTitle: "Cálculo de viga de madera laminada según Eurocódigo 5 — GL24h, kmod y fluencia",
    ogDescription: "Comprobación de viga de madera laminada encolada GL24h según EN 1995-1-1: flexión fm,d, cortante fv,d y flechas con fluencia kdef.",
    locale: "es",
    keywords: guideKeywords("timber"),
    jsonLd: guideJsonLd("es", "timber", { canonicalPath: "/es/viga-madera-eurocode-5" }),
  }),
);
