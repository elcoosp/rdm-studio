/**
 * `/legal` — server module (the LIVE meta channel).
 *
 * v3.1.0 — the route's locale is activated in `load` so every Lingui `i18n._`
 * call inside the JSON-LD builders resolves in the right language before
 * `meta` runs. Multi-schema JSON-LD (WebPage + BreadcrumbList)
 * is emitted via the shared `lib/schema` builders, and a localized
 * `keywords` string feeds AI-search / GEO discovery. The title / description
 * / Open Graph values below are the route's hand-crafted originals.
 */
import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../lib/meta";
import { activateSiteLocale } from "../../i18n/i18n";
import { legalJsonLd, legalKeywords } from "../../lib/schema";

export const load = defineLoad(() => {
  activateSiteLocale("fr");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Informations légales & confidentialité — RDM Studio",
    description: "Mentions légales (LCEN), CGU/CGV, politique de confidentialité RGPD (100 % local — aucune donnée envoyée sur un serveur) et clause de responsabilité technique de l'ingénieur.",
    canonicalPath: "/legal",
    ogType: "article",
    ogTitle: "Informations légales & confidentialité — RDM Studio",
    ogDescription: "LCEN, CGU/CGV, RGPD 100 % local et clause de responsabilité de l'ingénieur — le cadre juridique de l'atelier de calcul local-first.",
    locale: "fr",
    keywords: legalKeywords("fr"),
    jsonLd: legalJsonLd("fr", { canonicalPath: "/legal", title: "Informations légales & confidentialité — RDM Studio", description: "Mentions légales (LCEN), CGU/CGV, politique de confidentialité RGPD (100 % local — aucune donnée envoyée sur un serveur) et clause de responsabilité technique de l'ingénieur." }),
  }),
);
