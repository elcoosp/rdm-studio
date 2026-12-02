/**
 * `/en` — server module (the LIVE meta channel).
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
  activateSiteLocale("en");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "RDM Studio — 3D structural analysis to the Eurocodes, on your machine",
    description: "Local-first 3D structural analysis workshop: Timoshenko Rust/WASM solver, interactive CAD, EN 1990 → 1999 checks, 49 analytical benchmarks, vector calculation note. Zero cloud.",
    canonicalPath: "/en",
    ogType: "website",
    ogTitle: "RDM Studio — 3D structural analysis to the Eurocodes, 100% local",
    ogDescription: "Timoshenko Rust/WASM solver, 3D CAD, EN 1990 → 1999 checks and 49 analytical benchmarks — your projects never leave your machine.",
    locale: "en",
    keywords: homeKeywords("en"),
    jsonLd: homeJsonLd("en", { canonicalPath: "/en", description: "Local-first 3D structural analysis workshop: Timoshenko Rust/WASM solver, interactive CAD, EN 1990 → 1999 checks, 49 analytical benchmarks, vector calculation note. Zero cloud." }),
  }),
);
