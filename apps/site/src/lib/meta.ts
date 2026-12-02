/**
 * Per-page head model (Oxide §16.3 `HeadTags`) shared by every
 * `page.server.ts` — one conversion from the site's rich meta model
 * (title / description / canonical / Open Graph / JSON-LD) to the neutral
 * head the framework merges and emits (`<title>`, `<meta>`, `<link
 * rel="canonical|alternate">`, `<script type="application/ld+json">`).
 *
 * v3.1.0 — Technical SEO / GEO enrichment:
 *   - `og:image:width` (1200), `og:image:height` (630), `og:image:type`
 *     (image/png) and a localized `og:image:alt` so social cards preview at
 *     the exact rendered OG dimensions (the `og:image` URL itself is still
 *     injected by the framework's static OG prerenderer at `/_oxide/og/`).
 *   - `og:locale:alternate` entries for the 3 sibling locales so social
 *     crawlers surface the right localized card per visitor region.
 *   - an optional localized `keywords` string per route for AI-search / GEO
 *     discoverability (LLM crawlers read `meta[name=keywords]` and `llms.txt`).
 *
 * `titleTemplate: "%s"` is deliberate: the framework's data-derived head
 * would otherwise append its `%s · Atlas` conformance template to every
 * page title (see `packages/react/src/render.ts` `head()`). The site's
 * titles already carry their own suffix (`— RDM Studio`).
 */
import { SITE_URL } from "./env";
import { hreflangLinks, ogLocale, SITE_LOCALES, type SiteLocale } from "./i18nRoutes";

export type PageMetaInput = {
  /** Full `<title>` (already suffixed with `— RDM Studio`). */
  title: string;
  description: string;
  /** Path of this page, e.g. `/calcul-poutre-ipe` or `/en/ipe-beam-calculator`. */
  canonicalPath: string;
  ogType?: "website" | "article";
  ogTitle?: string;
  ogDescription?: string;
  /** Localized alt text for the OG card image (defaults to the page title). */
  ogImageAlt?: string;
  locale: SiteLocale;
  /** Optional localized comma-separated keywords for AI-search / GEO. */
  keywords?: string;
  /** JSON-LD entries (objects, stringified on emit). */
  jsonLd?: Array<Record<string, unknown>>;
};

/** OG dimensions emitted by the oxide static OG prerenderer (`oxide.config.ts`). */
const OG_IMAGE_WIDTH = "1200";
const OG_IMAGE_HEIGHT = "630";

export function buildHeadTags(input: PageMetaInput): Record<string, unknown> {
  const canonical = `${SITE_URL}${input.canonicalPath}`;
  const imageAlt = input.ogImageAlt ?? input.ogTitle ?? input.title;
  // og:locale:alternate — the 3 sibling locales (excluding the active one) so
  // crawlers surface the correct localized card per visitor region.
  const alternateLocales = SITE_LOCALES.filter((loc) => loc !== input.locale).map((loc) =>
    ogLocale(loc),
  );
  const meta: Array<Record<string, string>> = [
    { name: "description", content: input.description },
    ...(input.keywords !== undefined && input.keywords.length > 0
      ? [{ name: "keywords", content: input.keywords }]
      : []),
    { property: "og:title", content: input.ogTitle ?? input.title },
    { property: "og:description", content: input.ogDescription ?? input.description },
    { property: "og:url", content: canonical },
    { property: "og:type", content: input.ogType ?? "article" },
    { property: "og:site_name", content: "RDM Studio" },
    { property: "og:locale", content: ogLocale(input.locale) },
    ...alternateLocales.map((loc) => ({ property: "og:locale:alternate", content: loc })),
    // OG image geometry — the `og:image` URL itself is injected by the
    // framework's static OG prerenderer; these dimensions describe it so
    // social platforms render the card at the exact 1200×630 ratio.
    { property: "og:image:width", content: OG_IMAGE_WIDTH },
    { property: "og:image:height", content: OG_IMAGE_HEIGHT },
    { property: "og:image:type", content: "image/png" },
    { property: "og:image:alt", content: imageAlt },
    { name: "twitter:card", content: "summary_large_image" },
    { name: "twitter:title", content: input.ogTitle ?? input.title },
    { name: "twitter:description", content: input.ogDescription ?? input.description },
    { name: "robots", content: "index, follow, max-image-preview:large" },
  ];
  const link: Array<Record<string, string>> = [
    { rel: "canonical", href: canonical },
    { rel: "preload", as: "font", type: "font/woff2", href: "/fonts/inter-latin-400-normal.woff2", crossorigin: "anonymous" },
    { rel: "preload", as: "font", type: "font/woff2", href: "/fonts/inter-latin-600-normal.woff2", crossorigin: "anonymous" },
    { rel: "preload", as: "font", type: "font/woff2", href: "/fonts/inter-latin-700-normal.woff2", crossorigin: "anonymous" },
    { rel: "preload", as: "font", type: "font/woff2", href: "/fonts/jetbrains-mono-400-normal.woff2", crossorigin: "anonymous" },
    { rel: "preload", as: "font", type: "font/woff2", href: "/fonts/jetbrains-mono-600-normal.woff2", crossorigin: "anonymous" },
    ...hreflangLinks(input.canonicalPath, SITE_URL),
  ];
  return {
    title: input.title,
    titleTemplate: "%s",
    meta,
    link,
    style: [],
    script: [],
    jsonLd: input.jsonLd ?? [],
  };
}
