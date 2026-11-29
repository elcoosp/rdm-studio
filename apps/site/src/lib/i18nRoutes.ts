import { SITE_LOCALES, type SiteLocale } from "@rdm-studio/ui/deeplinks";
export { SITE_LOCALES, type SiteLocale };

export interface LocaleRouteSet {
  fr: string;
  en: string;
  de: string;
  es: string;
}

export const LOCALE_ROUTE_PAIRS: ReadonlyArray<LocaleRouteSet> = [
  { fr: "/", en: "/en", de: "/de", es: "/es" },
  { fr: "/legal", en: "/en/legal", de: "/de/legal", es: "/es/legal" },
  {
    fr: "/calcul-poutre-ipe",
    en: "/en/ipe-beam-calculator",
    de: "/de/ipe-traeger-berechnung",
    es: "/es/calculo-viga-ipe",
  },
  {
    fr: "/calcul-portique-eurocode-3",
    en: "/en/portal-frame-eurocode-3",
    de: "/de/rahmen-eurocode-3",
    es: "/es/portico-eurocode-3",
  },
  {
    fr: "/calcul-berceau-levage-naval",
    en: "/en/naval-lifting-cradle",
    de: "/de/hebetraverse-schiffbau",
    es: "/es/cuna-izaje-naval",
  },
  {
    fr: "/calcul-poutre-bois-eurocode-5",
    en: "/en/timber-beam-eurocode-5",
    de: "/de/holzbalken-eurocode-5",
    es: "/es/viga-madera-eurocode-5",
  },
];

export function normalizeRoutePath(path: string | undefined | null): string {
  if (!path) return "/";
  let p = path;
  if (p.startsWith("routes/")) p = p.slice("routes/".length);
  p = p.split(/[?#]/)[0] ?? "";
  if (p === "index") return "/";
  return p.startsWith("/") ? p : `/${p}`;
}

export function localeFromPath(path: string | undefined | null): SiteLocale {
  const norm = normalizeRoutePath(path);
  if (norm === "/en" || norm.startsWith("/en/")) return "en";
  if (norm === "/de" || norm.startsWith("/de/")) return "de";
  if (norm === "/es" || norm.startsWith("/es/")) return "es";
  return "fr";
}

export function pairedRoute(path: string, locale: SiteLocale): string {
  const norm = normalizeRoutePath(path);
  for (const pair of LOCALE_ROUTE_PAIRS) {
    if (pair.fr === norm || pair.en === norm || pair.de === norm || pair.es === norm) {
      return pair[locale];
    }
  }
  const stripped = norm.replace(/^\/(en|de|es)(?=\/|$)/, "") || "/";
  return locale === "fr" ? stripped : `/${locale}${stripped === "/" ? "" : stripped}`;
}

export function ogLocale(locale: SiteLocale): string {
  if (locale === "en") return "en_US";
  if (locale === "de") return "de_DE";
  if (locale === "es") return "es_ES";
  return "fr_FR";
}

export function hreflangLinks(
  frPath: string,
  enPath: string,
  siteUrl: string,
): Array<Record<string, string>> {
  const pair = LOCALE_ROUTE_PAIRS.find((r) => r.fr === frPath || r.en === enPath);
  const dePath = pair?.de ?? `/de${frPath === "/" ? "" : frPath}`;
  const esPath = pair?.es ?? `/es${frPath === "/" ? "" : frPath}`;
  return [
    { rel: "alternate", hreflang: "fr", href: `${siteUrl}${frPath}` },
    { rel: "alternate", hreflang: "en", href: `${siteUrl}${enPath}` },
    { rel: "alternate", hreflang: "de", href: `${siteUrl}${dePath}` },
    { rel: "alternate", hreflang: "es", href: `${siteUrl}${esPath}` },
    { rel: "alternate", hreflang: "x-default", href: `${siteUrl}${frPath}` },
  ];
}
