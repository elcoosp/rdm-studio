import { describe, expect, test } from "vitest";
import { renderToStaticMarkup } from "react-dom/server";
import { createElement } from "react";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { SITE_URL } from "../src/lib/env";
import { activateSiteLocale, i18n } from "../src/i18n/i18n";
import { sectionHash } from "../src/lib/i18nRoutes";
import type { GuideKey } from "../src/lib/guideContent";
import { BRAND } from "@rdm-studio/ui/brand";

/**
 * Comprehensive SSR / SEO / i18n test suite for the 24 localized marketing
 * routes. For every route it:
 *   - executes `page.server.ts` `load()` + `meta()` (the live head channel) and
 *     asserts a valid canonical + exactly 5 hreflang links, OG image geometry,
 *     localized keywords, and the expected multi-schema JSON-LD `@type`s;
 *   - renders `page.tsx` inside `RootLayout` via `renderToStaticMarkup` and
 *     asserts zero SSR crashes, zero `&amp;amp;` double-encoding, exactly one
 *     `<h1>`, an SSR `<svg>` schematic on the 16 guides, and matching legal
 *     `#hash` anchors.
 * It also asserts `llms.txt` / `llms-full.txt` / `robots.txt` are present and
 * valid for AI-search / crawler discovery.
 */

type RouteType = "home" | "guide" | "legal";

interface RouteSpec {
  path: string;
  locale: "fr" | "en" | "de" | "es";
  type: RouteType;
  /** server module path relative to apps/site (no extension). */
  server: string;
  /** page module path relative to apps/site (no extension). */
  page: string;
  guideKey?: GuideKey;
  schematic?: "ipe-beam" | "portal-frame" | "naval-cradle" | "timber-beam";
}

const R: string = "../src/routes/";

const ROUTES: RouteSpec[] = [
  {
    path: "/",
    locale: "fr",
    type: "home",
    server: `${R}index/page.server`,
    page: `${R}index/page`,
  },
  { path: "/en", locale: "en", type: "home", server: `${R}en/page.server`, page: `${R}en/page` },
  { path: "/de", locale: "de", type: "home", server: `${R}de/page.server`, page: `${R}de/page` },
  { path: "/es", locale: "es", type: "home", server: `${R}es/page.server`, page: `${R}es/page` },
  {
    path: "/legal",
    locale: "fr",
    type: "legal",
    server: `${R}legal/page.server`,
    page: `${R}legal/page`,
  },
  {
    path: "/en/legal",
    locale: "en",
    type: "legal",
    server: `${R}en/legal/page.server`,
    page: `${R}en/legal/page`,
  },
  {
    path: "/de/legal",
    locale: "de",
    type: "legal",
    server: `${R}de/legal/page.server`,
    page: `${R}de/legal/page`,
  },
  {
    path: "/es/legal",
    locale: "es",
    type: "legal",
    server: `${R}es/legal/page.server`,
    page: `${R}es/legal/page`,
  },
  {
    path: "/calcul-poutre-ipe",
    locale: "fr",
    type: "guide",
    server: `${R}calcul-poutre-ipe/page.server`,
    page: `${R}calcul-poutre-ipe/page`,
    guideKey: "ipe",
    schematic: "ipe-beam",
  },
  {
    path: "/en/ipe-beam-calculator",
    locale: "en",
    type: "guide",
    server: `${R}en/ipe-beam-calculator/page.server`,
    page: `${R}en/ipe-beam-calculator/page`,
    guideKey: "ipe",
    schematic: "ipe-beam",
  },
  {
    path: "/de/ipe-traeger-berechnung",
    locale: "de",
    type: "guide",
    server: `${R}de/ipe-traeger-berechnung/page.server`,
    page: `${R}de/ipe-traeger-berechnung/page`,
    guideKey: "ipe",
    schematic: "ipe-beam",
  },
  {
    path: "/es/calculo-viga-ipe",
    locale: "es",
    type: "guide",
    server: `${R}es/calculo-viga-ipe/page.server`,
    page: `${R}es/calculo-viga-ipe/page`,
    guideKey: "ipe",
    schematic: "ipe-beam",
  },
  {
    path: "/calcul-portique-eurocode-3",
    locale: "fr",
    type: "guide",
    server: `${R}calcul-portique-eurocode-3/page.server`,
    page: `${R}calcul-portique-eurocode-3/page`,
    guideKey: "portal",
    schematic: "portal-frame",
  },
  {
    path: "/en/portal-frame-eurocode-3",
    locale: "en",
    type: "guide",
    server: `${R}en/portal-frame-eurocode-3/page.server`,
    page: `${R}en/portal-frame-eurocode-3/page`,
    guideKey: "portal",
    schematic: "portal-frame",
  },
  {
    path: "/de/rahmen-eurocode-3",
    locale: "de",
    type: "guide",
    server: `${R}de/rahmen-eurocode-3/page.server`,
    page: `${R}de/rahmen-eurocode-3/page`,
    guideKey: "portal",
    schematic: "portal-frame",
  },
  {
    path: "/es/portico-eurocode-3",
    locale: "es",
    type: "guide",
    server: `${R}es/portico-eurocode-3/page.server`,
    page: `${R}es/portico-eurocode-3/page`,
    guideKey: "portal",
    schematic: "portal-frame",
  },
  {
    path: "/calcul-berceau-levage-naval",
    locale: "fr",
    type: "guide",
    server: `${R}calcul-berceau-levage-naval/page.server`,
    page: `${R}calcul-berceau-levage-naval/page`,
    guideKey: "naval",
    schematic: "naval-cradle",
  },
  {
    path: "/en/naval-lifting-cradle",
    locale: "en",
    type: "guide",
    server: `${R}en/naval-lifting-cradle/page.server`,
    page: `${R}en/naval-lifting-cradle/page`,
    guideKey: "naval",
    schematic: "naval-cradle",
  },
  {
    path: "/de/hebetraverse-schiffbau",
    locale: "de",
    type: "guide",
    server: `${R}de/hebetraverse-schiffbau/page.server`,
    page: `${R}de/hebetraverse-schiffbau/page`,
    guideKey: "naval",
    schematic: "naval-cradle",
  },
  {
    path: "/es/cuna-izaje-naval",
    locale: "es",
    type: "guide",
    server: `${R}es/cuna-izaje-naval/page.server`,
    page: `${R}es/cuna-izaje-naval/page`,
    guideKey: "naval",
    schematic: "naval-cradle",
  },
  {
    path: "/calcul-poutre-bois-eurocode-5",
    locale: "fr",
    type: "guide",
    server: `${R}calcul-poutre-bois-eurocode-5/page.server`,
    page: `${R}calcul-poutre-bois-eurocode-5/page`,
    guideKey: "timber",
    schematic: "timber-beam",
  },
  {
    path: "/en/timber-beam-eurocode-5",
    locale: "en",
    type: "guide",
    server: `${R}en/timber-beam-eurocode-5/page.server`,
    page: `${R}en/timber-beam-eurocode-5/page`,
    guideKey: "timber",
    schematic: "timber-beam",
  },
  {
    path: "/de/holzbalken-eurocode-5",
    locale: "de",
    type: "guide",
    server: `${R}de/holzbalken-eurocode-5/page.server`,
    page: `${R}de/holzbalken-eurocode-5/page`,
    guideKey: "timber",
    schematic: "timber-beam",
  },
  {
    path: "/es/viga-madera-eurocode-5",
    locale: "es",
    type: "guide",
    server: `${R}es/viga-madera-eurocode-5/page.server`,
    page: `${R}es/viga-madera-eurocode-5/page`,
    guideKey: "timber",
    schematic: "timber-beam",
  },
];

const EXPECTED_SCHEMA: Record<RouteType, string[]> = {
  home: ["SoftwareApplication", "WebSite", "Organization", "FAQPage"],
  guide: ["TechArticle", "HowTo", "FAQPage", "BreadcrumbList"],
  legal: ["WebPage", "BreadcrumbList"],
};

function headTagsOf(head: Record<string, unknown>) {
  const meta = (head.meta as Array<Record<string, string>>) ?? [];
  const link = (head.link as Array<Record<string, string>>) ?? [];
  const jsonLd = (head.jsonLd as Array<Record<string, unknown>>) ?? [];
  return { meta, link, jsonLd };
}

describe("apps/site — 24-route SSR, SEO & i18n", () => {
  test.each(ROUTES)(
    "meta($path): canonical + 5 hreflang + OG geometry + keywords + JSON-LD",
    async (spec) => {
      const mod = (await import(spec.server)) as {
        load?: unknown;
        meta?: (ctx: unknown) => Record<string, unknown>;
      };
      // `load` activates the route locale on the i18n singleton before meta runs.
      if (typeof mod.load === "function") {
        await (mod.load as (e: unknown) => unknown)({} as never);
      } else {
        activateSiteLocale(spec.locale);
      }
      expect(typeof mod.meta).toBe("function");
      const head = mod.meta!({} as never);
      const { meta, link, jsonLd } = headTagsOf(head);

      // Canonical.
      const canonical = link.find((l) => l.rel === "canonical");
      expect(canonical?.href, `canonical on ${spec.path}`).toBe(`${SITE_URL}${spec.path}`);

      // Exactly 5 hreflang alternates (fr, en, de, es, x-default).
      const alternates = link.filter((l) => l.rel === "alternate");
      expect(alternates.length, `hreflang count on ${spec.path}`).toBe(5);
      expect(alternates.some((l) => l.hreflang === "x-default")).toBe(true);
      for (const loc of ["fr", "en", "de", "es"]) {
        expect(
          alternates.some((l) => l.hreflang === loc),
          `hreflang ${loc} on ${spec.path}`,
        ).toBe(true);
      }

      // OG image geometry.
      expect(meta.find((m) => m.property === "og:image:width")?.content).toBe("1200");
      expect(meta.find((m) => m.property === "og:image:height")?.content).toBe("630");
      expect(meta.find((m) => m.property === "og:image:type")?.content).toBe("image/png");
      expect(meta.find((m) => m.property === "og:image:alt")?.content?.length ?? 0).toBeGreaterThan(
        0,
      );
      // og:locale + at least one og:locale:alternate.
      expect(meta.find((m) => m.property === "og:locale")?.content).toBeTruthy();
      expect(
        meta.filter((m) => m.property === "og:locale:alternate").length,
      ).toBeGreaterThanOrEqual(1);
      // Localized keywords present.
      expect(meta.find((m) => m.name === "keywords")?.content?.length ?? 0).toBeGreaterThan(0);

      // Multi-schema JSON-LD: every expected @type present.
      const types = jsonLd.map((j) => String(j["@type"]));
      for (const t of EXPECTED_SCHEMA[spec.type]) {
        expect(types, `JSON-LD ${t} on ${spec.path} (got ${types.join(",")})`).toContain(t);
      }
    },
  );

  test.each(ROUTES)(
    "SSR($path): renders in RootLayout, single <h1>, no &amp;amp;, schema SVG on guides",
    async (spec) => {
      activateSiteLocale(spec.locale);
      const { default: Page } = (await import(spec.page)) as {
        default: (props?: unknown) => React.ReactElement;
      };
      const { default: RootLayout } = (await import(`${R}layout`)) as {
        default: (props: {
          children?: React.ReactNode;
          route?: string;
          url?: string;
        }) => React.ReactElement;
      };
      // Render the page inside the root layout — must not throw.
      const html = renderToStaticMarkup(
        createElement(RootLayout, { route: spec.path }, createElement(Page)),
      );
      expect(html.length, `SSR output length on ${spec.path}`).toBeGreaterThan(200);

      // Zero &amp;amp; double-encoding.
      expect(html.includes("&amp;amp;"), `double-encoded &amp;amp; on ${spec.path}`).toBe(false);

      // Exactly one <h1>.
      const h1Count = (html.match(/<h1[\s>]/g) ?? []).length;
      expect(h1Count, `<h1> count on ${spec.path}`).toBe(1);

      // Guides render their native SSR schematic SVG.
      if (spec.type === "guide" && spec.schematic) {
        expect(html, `schematic on ${spec.path}`).toContain(
          `data-testid="schematic-${spec.schematic}"`,
        );
        expect(html, `<svg> on guide ${spec.path}`).toContain("<svg");
      }
    },
  );

  test.each(ROUTES.filter((r) => r.type === "legal"))(
    "legal anchors($path): the 4 sectionHash ids are present in SSR markup",
    async (spec) => {
      activateSiteLocale(spec.locale);
      const { default: Page } = (await import(spec.page)) as { default: () => React.ReactElement };
      const html = renderToStaticMarkup(createElement(Page));
      const keys = ["notices", "terms", "privacy", "liability"] as const;
      for (const key of keys) {
        const id = sectionHash(key);
        expect(html, `legal anchor #${id} on ${spec.path}`).toContain(`id="${id}"`);
      }
    },
  );

  test("locale catalogs: 4 locales loaded, FR source non-empty", () => {
    // The i18n singleton must carry all 4 catalogs (i18n/i18n.ts loads them).
    for (const loc of ["fr", "en", "de", "es"]) {
      activateSiteLocale(loc as "fr" | "en" | "de" | "es");
      // A known shared string resolves to a non-empty value in every locale.
      const v = i18n._({ id: "site.footer.col.guides", message: "Guides de calcul" });
      expect(v.length, `site.footer.col.guides in ${loc}`).toBeGreaterThan(0);
    }
  });
});

describe("apps/site — AI-search / crawler discovery files", () => {
  const PUB = resolve(__dirname, "..", "public");
  test("robots.txt exists, allows crawlers, references the sitemap", () => {
    const txt = readFileSync(resolve(PUB, "robots.txt"), "utf8");
    expect(txt).toContain("User-agent: *");
    expect(txt).toMatch(/Allow:\s*\//);
    expect(txt).toContain("Sitemap:");
    // AI crawlers explicitly welcomed.
    expect(txt).toMatch(/GPTBot|ClaudeBot|PerplexityBot/);
  });
  test(`llms.txt exists and names ${BRAND.name} + the 4 locales`, () => {
    const txt = readFileSync(resolve(PUB, "llms.txt"), "utf8");
    expect(txt).toContain(`# ${BRAND.name}`);
    expect(txt).toContain("/en");
    expect(txt).toContain("/de");
    expect(txt).toContain("/es");
    expect(txt).toMatch(/local-first|Eurocode/i);
  });
  test("llms-full.txt exists and lists the 24-route map + multi-schema", () => {
    const txt = readFileSync(resolve(PUB, "llms-full.txt"), "utf8");
    expect(txt).toContain("SoftwareApplication");
    expect(txt).toContain("TechArticle");
    expect(txt).toContain("hreflang");
    expect(txt).toContain("/calcul-poutre-ipe");
    expect(txt).toContain("/es/viga-madera-eurocode-5");
  });
});
