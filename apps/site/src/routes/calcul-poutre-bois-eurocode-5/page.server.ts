/**
 * `/calcul-poutre-bois-eurocode-5` — server module (the LIVE meta channel).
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
    title: "Calcul de poutre bois Eurocode 5 (GL24h, kmod, flèche) — RDM Studio",
    description: "Méthode EN 1995-1-1 pour une poutre lamellé-collé : fm,d = kmod·fm,k/γM, cisaillement, flèche instantanée et finale avec fluage kdef — exemple chiffré 160×320 mm de 6 m.",
    canonicalPath: "/calcul-poutre-bois-eurocode-5",
    ogType: "article",
    ogTitle: "Calcul de poutre bois Eurocode 5 — GL24h, kmod et flèches",
    ogDescription: "La vérification complète d'une poutre GL24h 160×320 : fm,d, fv,d, winst ≤ L/300 et fluage kdef — avec exemple chiffré.",
    locale: "fr",
    keywords: guideKeywords("timber"),
    jsonLd: guideJsonLd("fr", "timber", { canonicalPath: "/calcul-poutre-bois-eurocode-5" }),
  }),
);
