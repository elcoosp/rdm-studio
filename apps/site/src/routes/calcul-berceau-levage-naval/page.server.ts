/**
 * `/calcul-berceau-levage-naval` — server module (the LIVE meta channel).
 *
 * v3.1.0 — the route's locale is activated in `load` so every Lingui `i18n._`
 * call inside the JSON-LD builders resolves in the right language before
 * `meta` runs. Multi-schema JSON-LD (TechArticle + HowTo + FAQPage + BreadcrumbList)
 * is emitted via the shared `lib/schema` builders, and a localized
 * `keywords` string feeds AI-search / GEO discovery. The title / description
 * / Open Graph values below are the route's hand-crafted originals.
 */
import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../lib/meta";
import { activateSiteLocale } from "../../i18n/i18n";
import { guideJsonLd, guideKeywords } from "../../lib/schema";

export const load = defineLoad(() => {
  activateSiteLocale("fr");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Calcul de berceau de levage naval ((ax, ay, az) × g, S355) — RDM Studio",
    description: "Méthode EN 1990/EN 1993 pour un berceau de transport naval : transformation des accélérations (ax, ay, az) × g en ELU, vérification des transverses IPE 200 S355 — exemple 12 t à az = 1,3 g.",
    canonicalPath: "/calcul-berceau-levage-naval",
    ogType: "article",
    ogTitle: "Calcul de berceau de levage naval — accélérations et S355",
    ogDescription: "De (ax, ay, az) × g aux combinaisons ELU, vérification des transverses de berceau en S355 ou alu 6082-T6 — exemple chiffré 12 t.",
    locale: "fr",
    keywords: guideKeywords("naval"),
    jsonLd: guideJsonLd("fr", "naval", { canonicalPath: "/calcul-berceau-levage-naval" }),
  }),
);
