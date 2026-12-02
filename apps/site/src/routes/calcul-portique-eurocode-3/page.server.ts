/**
 * `/calcul-portique-eurocode-3` — server module (the LIVE meta channel).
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
    title: "Calcul de portique Eurocode 3 (flambement, interaction 6.61, P-Δ) — RDM Studio",
    description: "Poteau HEA 200 en flexion-compression selon EN 1993-1-1 : Ncr, λ̄y, χy, Nb,Rd, interaction 6.61 et sensibilité P-Δ αcr — exemple chiffré complet à recalculer dans l'atelier.",
    canonicalPath: "/calcul-portique-eurocode-3",
    ogType: "article",
    ogTitle: "Calcul de portique Eurocode 3 — flambement et interaction 6.61",
    ogDescription: "La vérification complète d'un poteau HEA 200 en flexion-compression : χy, Nb,Rd, équation 6.61, P-Δ — avec exemple chiffré.",
    locale: "fr",
    keywords: guideKeywords("portal"),
    jsonLd: guideJsonLd("fr", "portal", { canonicalPath: "/calcul-portique-eurocode-3" }),
  }),
);
