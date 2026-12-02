/**
 * `/en/legal` — server module (the LIVE meta channel).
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
  activateSiteLocale("en");
  return {};
});

export const meta = defineMeta(() =>
  buildHeadTags({
    title: "Legal information & privacy — RDM Studio",
    description: "Legal notice (LCEN), Terms of Use & Sale, GDPR privacy policy (100% local — no data sent to any server) and the engineer's technical responsibility clause.",
    canonicalPath: "/en/legal",
    ogType: "article",
    ogTitle: "Legal information & privacy — RDM Studio",
    ogDescription: "LCEN, Terms of Use & Sale, 100% local GDPR and the engineer's responsibility clause — the legal framework of the local-first analysis workshop.",
    locale: "en",
    keywords: legalKeywords("en"),
    jsonLd: legalJsonLd("en", { canonicalPath: "/en/legal", title: "Legal information & privacy — RDM Studio", description: "Legal notice (LCEN), Terms of Use & Sale, GDPR privacy policy (100% local — no data sent to any server) and the engineer's technical responsibility clause." }),
  }),
);
