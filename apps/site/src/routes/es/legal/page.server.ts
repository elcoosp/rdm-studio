/**
 * `/es/legal` — server module (the LIVE meta channel).
 *
 * v3.1.0 — the route's locale is activated in `load` so every Lingui `i18n._`
 * call inside the JSON-LD builders resolves in the right language before
 * `meta` runs. Multi-schema JSON-LD (WebPage + BreadcrumbList)
 * is emitted via the shared `lib/schema` builders, and a localized
 * `keywords` string feeds AI-search / GEO discovery. The title / description
 * / Open Graph values below are the route's hand-crafted originals.
 */
import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";
import { activateSiteLocale } from "../../../i18n/i18n";
import { legalJsonLd, legalKeywords } from "../../../lib/schema";

export const load = defineLoad(() => {
  activateSiteLocale("es");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Información legal y privacidad RGPD — RDM Studio",
    description: "Marco legal de la edición Open Source (0 €) y la opción Branding de Estudio (29 €/mes), privacidad RGPD (0 bytes en la nube) y cláusula técnica.",
    canonicalPath: "/es/legal",
    ogType: "website",
    ogTitle: "Información legal y privacidad RGPD — RDM Studio",
    ogDescription: "Marco legal de la edición Open Source (0 €) y la opción Branding de Estudio (29 €/mes), privacidad RGPD (0 bytes en la nube) y cláusula técnica.",
    locale: "es",
    keywords: legalKeywords("es"),
    jsonLd: legalJsonLd("es", { canonicalPath: "/es/legal", title: "Información legal y privacidad RGPD — RDM Studio", description: "Marco legal de la edición Open Source (0 €) y la opción Branding de Estudio (29 €/mes), privacidad RGPD (0 bytes en la nube) y cláusula técnica." }),
  }),
);
