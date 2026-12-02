/**
 * `/es` — server module (the LIVE meta channel).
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
  activateSiteLocale("es");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "RDM Studio — Cálculo de estructuras 3D y Eurocódigos en su equipo (Rust/WASM)",
    description: "Estudio local-first de cálculo estructural 3D: motor Timoshenko Rust/WASM, CAD interactivo, comprobaciones EN 1990 → 1999, 49 benchmarks analíticos. Cero nube.",
    canonicalPath: "/es",
    ogType: "website",
    ogTitle: "RDM Studio — Cálculo de estructuras 3D y Eurocódigos en su equipo (Rust/WASM)",
    ogDescription: "Estudio local-first de cálculo estructural 3D: motor Timoshenko Rust/WASM, CAD interactivo, comprobaciones EN 1990 → 1999, 49 benchmarks analíticos. Cero nube.",
    locale: "es",
    keywords: homeKeywords("es"),
    jsonLd: homeJsonLd("es", { canonicalPath: "/es", description: "Estudio local-first de cálculo estructural 3D: motor Timoshenko Rust/WASM, CAD interactivo, comprobaciones EN 1990 → 1999, 49 benchmarks analíticos. Cero nube." }),
  }),
);
