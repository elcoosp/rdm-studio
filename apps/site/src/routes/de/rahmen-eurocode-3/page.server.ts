/**
 * `/de/rahmen-eurocode-3` — server module (the LIVE meta channel).
 *
 * v3.1.0 — the route's locale is activated in `load` so every Lingui `i18n._`
 * call inside the JSON-LD builders resolves in the right language before
 * `meta` runs. Multi-schema JSON-LD (TechArticle + HowTo + FAQPage + BreadcrumbList)
 * is emitted via the shared `lib/schema` builders, and a localized
 * `keywords` string feeds AI-search / GEO discovery. The title / description
 * / Open Graph values below are the route's hand-crafted originals.
 */
import { defineLoad, defineMeta } from "@oxide-fw/core/shared";
import { buildHeadTags } from "../../../lib/meta";
import { activateSiteLocale } from "../../../i18n/i18n";
import { guideJsonLd, guideKeywords } from "../../../lib/schema";

export const load = defineLoad(() => {
  activateSiteLocale("de");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Hallenrahmen Berechnung nach Eurocode 3 — Knicken & Theorie II. Ordnung (P-Δ)",
    description: "Bemessung einer Rahmenstütze HEA 200 nach EN 1993-1-1: Biegeknicken χy (§6.3.1), Interaktion 6.61 und Verzweigungslastfaktor αcr (P-Δ).",
    canonicalPath: "/de/rahmen-eurocode-3",
    ogType: "article",
    ogTitle: "Hallenrahmen Berechnung nach Eurocode 3 — Knicken & Theorie II. Ordnung (P-Δ)",
    ogDescription: "Bemessung einer Rahmenstütze HEA 200 nach EN 1993-1-1: Biegeknicken χy (§6.3.1), Interaktion 6.61 und Verzweigungslastfaktor αcr (P-Δ).",
    locale: "de",
    keywords: guideKeywords("portal"),
    jsonLd: guideJsonLd("de", "portal", { canonicalPath: "/de/rahmen-eurocode-3" }),
  }),
);
