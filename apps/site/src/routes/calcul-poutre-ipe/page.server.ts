/**
 * `/calcul-poutre-ipe` — server module (the LIVE meta channel).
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
    title: "Calcul de poutre IPE Eurocode 3 (Mc,Rd, Vpl,Rd, flèche) — RDM Studio",
    description: "Méthode EN 1993-1-1 pour une poutre IPE : résistance plastique Mc,Rd = Wpl,y·fy/γM0, cisaillement Vpl,Rd, flèche L/500, exemple chiffré IPE 300 S235 de 6 m — vérifiez-le gratuitement dans l'atelier local-first.",
    canonicalPath: "/calcul-poutre-ipe",
    ogType: "article",
    ogTitle: "Calcul de poutre IPE Eurocode 3 — méthode et exemple chiffré",
    ogDescription: "Flexion Mc,Rd, cisaillement Vpl,Rd, flèche ELS : la vérification complète d'un IPE 300 S235 de 6 m pas à pas selon EN 1993-1-1.",
    locale: "fr",
    keywords: guideKeywords("ipe"),
    jsonLd: guideJsonLd("fr", "ipe", { canonicalPath: "/calcul-poutre-ipe" }),
  }),
);
