/**
 * `/de/hebetraverse-schiffbau` — server module (the LIVE meta channel).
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
    title: "Schiffbau-Transportgestell & Hebetraverse — 3D-Beschleunigungen (ax, ay, az) × g",
    description: "Bemessung eines 12-t-Transportgestells nach EN 1990 + EN 1993-1-1 und DNV-ST-N001 unter 3D-Beschleunigungsfeldern.",
    canonicalPath: "/de/hebetraverse-schiffbau",
    ogType: "article",
    ogTitle: "Schiffbau-Transportgestell & Hebetraverse — 3D-Beschleunigungen (ax, ay, az) × g",
    ogDescription: "Bemessung eines 12-t-Transportgestells nach EN 1990 + EN 1993-1-1 und DNV-ST-N001 unter 3D-Beschleunigungsfeldern.",
    locale: "de",
    keywords: guideKeywords("naval"),
    jsonLd: guideJsonLd("de", "naval", { canonicalPath: "/de/hebetraverse-schiffbau" }),
  }),
);
