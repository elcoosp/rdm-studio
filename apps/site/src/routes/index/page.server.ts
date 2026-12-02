/**
 * `/` — server module (the LIVE meta channel).
 *
 * v3.1.0 — the route's locale is activated in `load` so every Lingui `i18n._`
 * call inside the JSON-LD builders resolves in the right language before
 * `meta` runs. Multi-schema JSON-LD (SoftwareApplication + WebSite + Organization + FAQPage)
 * is emitted via the shared `lib/schema` builders, and a localized
 * `keywords` string feeds AI-search / GEO discovery. The title / description
 * / Open Graph values below are the route's hand-crafted originals.
 */
import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../lib/meta";
import { activateSiteLocale } from "../../i18n/i18n";
import { homeJsonLd, homeKeywords } from "../../lib/schema";

export const load = defineLoad(() => {
  activateSiteLocale("fr");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "RDM Studio — Le calcul de structures 3D aux Eurocodes, sur votre poste",
    description: "Atelier local-first de calcul de structures 3D : solveur Timoshenko Rust/WASM, CAO interactive, vérifications EN 1990 → 1999, 49 benchmarks analytiques, note de calcul vectorielle. Zéro cloud.",
    canonicalPath: "/",
    ogType: "website",
    ogTitle: "RDM Studio — calcul de structures 3D aux Eurocodes, 100 % local",
    ogDescription: "Solveur Timoshenko Rust/WASM, CAO 3D, vérifications EN 1990 → 1999 et 49 benchmarks analytiques — vos projets ne quittent jamais votre poste.",
    locale: "fr",
    keywords: homeKeywords("fr"),
    jsonLd: homeJsonLd("fr", { canonicalPath: "/", description: "Atelier local-first de calcul de structures 3D : solveur Timoshenko Rust/WASM, CAO interactive, vérifications EN 1990 → 1999, 49 benchmarks analytiques, note de calcul vectorielle. Zéro cloud." }),
  }),
);
