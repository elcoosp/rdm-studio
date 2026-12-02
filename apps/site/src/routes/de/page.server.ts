/**
 * `/de` — server module (the LIVE meta channel).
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
  activateSiteLocale("de");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "RDM Studio — 3D-Statik & Eurocode-Bemessung lokal im Browser (Rust/WASM)",
    description: "Lokale 3D-Tragwerksplanung: Timoshenko-Rust/WASM-Löser, interaktives CAD, EN 1990 → 1999 Nachweise, 49 analytische Benchmarks, Vektor-Statikbericht. Null Cloud.",
    canonicalPath: "/de",
    ogType: "website",
    ogTitle: "RDM Studio — 3D-Statik & Eurocode-Bemessung lokal im Browser (Rust/WASM)",
    ogDescription: "Lokale 3D-Tragwerksplanung: Timoshenko-Rust/WASM-Löser, interaktives CAD, EN 1990 → 1999 Nachweise, 49 analytische Benchmarks, Vektor-Statikbericht. Null Cloud.",
    locale: "de",
    keywords: homeKeywords("de"),
    jsonLd: homeJsonLd("de", { canonicalPath: "/de", description: "Lokale 3D-Tragwerksplanung: Timoshenko-Rust/WASM-Löser, interaktives CAD, EN 1990 → 1999 Nachweise, 49 analytische Benchmarks, Vektor-Statikbericht. Null Cloud." }),
  }),
);
