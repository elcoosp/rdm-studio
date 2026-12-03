import { SITE_URL } from "./env";
import { hreflangLinks, ogLocale, SITE_LOCALES, type SiteLocale } from "./i18nRoutes";
import {
  guideJsonLd,
  guideKeywords,
  homeJsonLd,
  homeKeywords,
  legalJsonLd,
  legalKeywords,
} from "./schema";
import type { GuideKey } from "./guideContent";
import { BRAND } from "@rdm-studio/ui/brand";

export type PageMetaInput = {
  title: string;
  description: string;
  canonicalPath: string;
  ogType?: "website" | "article";
  ogTitle?: string;
  ogDescription?: string;
  locale: SiteLocale;
  jsonLd?: Array<Record<string, unknown>>;
};

function classifyRoute(
  canonicalPath: string,
): { kind: "home" | "legal" } | { kind: "guide"; key: GuideKey } {
  if (
    canonicalPath === "/" ||
    canonicalPath === "/en" ||
    canonicalPath === "/de" ||
    canonicalPath === "/es"
  ) {
    return { kind: "home" };
  }
  if (canonicalPath.endsWith("/legal")) return { kind: "legal" };
  if (canonicalPath.includes("ipe")) return { kind: "guide", key: "ipe" };
  if (
    canonicalPath.includes("portique") ||
    canonicalPath.includes("portal") ||
    canonicalPath.includes("rahmen") ||
    canonicalPath.includes("portico")
  ) {
    return { kind: "guide", key: "portal" };
  }
  if (canonicalPath.includes("naval") || canonicalPath.includes("hebetraverse")) {
    return { kind: "guide", key: "naval" };
  }
  return { kind: "guide", key: "timber" };
}

export function buildHeadTags(input: PageMetaInput): Record<string, unknown> {
  const canonical = `${SITE_URL}${input.canonicalPath}`;
  const ogTitle = input.ogTitle ?? input.title;
  const ogDescription = input.ogDescription ?? input.description;
  const ogSlug =
    input.canonicalPath === "/"
      ? "index"
      : input.canonicalPath.replace(/^\//, "").replace(/\//g, "-");
  const ogImageUrl = `${SITE_URL}/_oxide/og/${ogSlug}.png`;
  const routeKind = classifyRoute(input.canonicalPath);

  const keywords =
    routeKind.kind === "guide"
      ? guideKeywords(routeKind.key)
      : routeKind.kind === "home"
        ? homeKeywords(input.locale)
        : legalKeywords(input.locale);

  const resolvedJsonLd =
    routeKind.kind === "guide"
      ? guideJsonLd(input.locale, routeKind.key, { canonicalPath: input.canonicalPath })
      : routeKind.kind === "home"
        ? homeJsonLd(input.locale, {
            canonicalPath: input.canonicalPath,
            description: input.description,
          })
        : legalJsonLd(input.locale, {
            canonicalPath: input.canonicalPath,
            title: input.title,
            description: input.description,
          });

  return {
    title: input.title,
    titleTemplate: "%s",
    meta: [
      { name: "description", content: input.description },
      { name: "keywords", content: keywords },
      { property: "og:title", content: ogTitle },
      { property: "og:description", content: ogDescription },
      { property: "og:url", content: canonical },
      { property: "og:type", content: input.ogType ?? "article" },
      { property: "og:site_name", content: BRAND.name },
      { property: "og:locale", content: ogLocale(input.locale) },
      ...SITE_LOCALES.filter((l) => l !== input.locale).map((l) => ({
        property: "og:locale:alternate",
        content: ogLocale(l),
      })),
      { property: "og:image", content: ogImageUrl },
      { property: "og:image:width", content: "1200" },
      { property: "og:image:height", content: "630" },
      { property: "og:image:type", content: "image/png" },
      { property: "og:image:alt", content: ogTitle },
      { name: "twitter:card", content: "summary_large_image" },
      { name: "twitter:title", content: ogTitle },
      { name: "twitter:description", content: ogDescription },
      { name: "twitter:image", content: ogImageUrl },
      { name: "robots", content: "index, follow, max-image-preview:large" },
    ],
    link: [
      { rel: "canonical", href: canonical },
      {
        rel: "preload",
        as: "font",
        type: "font/woff2",
        href: "/fonts/inter-latin-400-normal.woff2",
        crossorigin: "anonymous",
      },
      {
        rel: "preload",
        as: "font",
        type: "font/woff2",
        href: "/fonts/inter-latin-600-normal.woff2",
        crossorigin: "anonymous",
      },
      {
        rel: "preload",
        as: "font",
        type: "font/woff2",
        href: "/fonts/inter-latin-700-normal.woff2",
        crossorigin: "anonymous",
      },
      {
        rel: "preload",
        as: "font",
        type: "font/woff2",
        href: "/fonts/jetbrains-mono-latin-400-normal.woff2",
        crossorigin: "anonymous",
      },
      {
        rel: "preload",
        as: "font",
        type: "font/woff2",
        href: "/fonts/jetbrains-mono-latin-600-normal.woff2",
        crossorigin: "anonymous",
      },
      ...hreflangLinks(input.canonicalPath, SITE_URL),
    ],
    style: [],
    script: [],
    jsonLd: resolvedJsonLd,
  };
}
