// oxide.config.ts — rdm-studio marketing site.
//
// The v2.1.2 landing (`apps/web/src/routes/_marketing/*`) ported verbatim to
// the Oxide static adapter: every route is prerendered to plain HTML/CSS/JS,
// deployable to any static host (rdm-studio-site.vercel.app). The single
// WebGL surface — the 3D hero — ships as a client-only `<Island>` with the
// architectural SVG fallback prerendered during SSR.
//
// Cross-app URLs come from env vars with the beta `.vercel.app` defaults so
// swapping to custom domains later is a one-env-var change:
//   PUBLIC_SITE_URL (this site), PUBLIC_APP_URL (studio), PUBLIC_DOCS_URL.
import react from "@oxide-fw/react";
import { tailwind } from "@oxide-fw/tailwind";
import brand from "../brand.config.json";
import brand from "../brand.config.json";
import brand from "../brand.config.json";
import { defineConfig } from "@oxide-fw/core";

// §16.3: origin used by the emitted sitemap.xml and robots.txt. The CLI's
// static config extractor reads this string literal directly, so the beta
// `.vercel.app` default stays inline; page/link URLs resolve through
// `src/lib/env.ts` (PUBLIC_SITE_URL / PUBLIC_APP_URL / PUBLIC_DOCS_URL).
export default defineConfig({
  siteUrl: "https://rdm-studio-site.vercel.app",
  // §6.6 / D5: Tailwind v4 native plugin — compiles src/styles/app.css
  // (the DESIGN.md Swiss Metrology daylight tokens) with Tailwind's own
  // Rust scanner over src/.
  plugins: [tailwind()],

  framework: react({
    ssr: "real",
    // §10.3 islands registry: `<Island component="Hero3D" …>` on the landing
    // page resolves through this map. Hero3D owns the interactive hero panel
    // (model switcher + lazy WebGL stage + load slider + readouts);
    // ShowcaseTabs and FaqAccordion own the remaining client interactions.
    // The islands map is consumed by the CLI's static extractor
    // (crates/config/src/extract.rs); the published AdapterOptions type
    // lags behind this runtime surface, hence the cast.
    islands: {
      Hero3D: "src/islands/hero-3d.tsx",
      SpectralLogoCube: "src/islands/spectral-logo-cube.tsx",
      ShowcaseTabs: "src/islands/showcase-tabs.tsx",
      FaqAccordion: "src/islands/faq-accordion.tsx",
      LeadMagnet: "src/islands/lead-magnet.tsx",
      ProCheckout: "src/islands/pro-checkout.tsx",
      LocaleSelect: "src/islands/locale-select.tsx",
    },
  } as unknown as Parameters<typeof react>[0]),

  routes: { dir: "src/routes" },

  render: { default: "auto" },

  // §3.3 dev prebundle: none — the prebundle list is auto-derived by the
  // oxide dev server from the bare imports of src/ (collect_auto_prebundle
  // in crates/cli/src/esm_dev.rs) plus the framework defaults. No manual
  // list: a new dependency only needs an `import`. The explicit
  // `dev.prebundle` remains available as an override/extra if ever needed.
  // (The former manual list lived in oxide.config.development.ts, removed
  // 2026-11-27 once the generic mechanism was verified; the dormant copy
  // of it that used to sit here was removed at the same time so it can
  // never silently become operative if upstream BUG-11 is ever fixed.)

  build: { target: "baseline-widely-available", sourcemap: "hidden" },

  // Static export: dist/ is pure HTML + hashed assets (Vercel static deploy).
  adapter: "static",

  modules: [],

  // S-09: Static OG image generation at build time with Takumi + BLAKE3 cache.
  // Custom JSX component with full Lingui localization for all 24 routes (6 × 4 locales).
  og: {
    enabled: true,
    staticPrerender: true,
    brandName: brand.name,
    accentColor: "#1D4ED8",
    background: "#F8FAFC",
    foreground: "#0F172A",
    fontPaths: [
      "public/fonts/inter-latin-400-normal.woff2",
      "public/fonts/inter-latin-600-normal.woff2",
      "public/fonts/inter-latin-700-normal.woff2",
      "public/fonts/jetbrains-mono-latin-400-normal.woff2",
      "public/fonts/jetbrains-mono-latin-600-normal.woff2",
    ],
    // Custom JSX component for beautiful localized OG cards
    useJsx: true,
    jsxComponent: "src/og-card.tsx",
    // Additional fonts for JSX component (all weights for Takumi text shaping)
    jsxFontPaths: [
      "public/fonts/inter-latin-400-normal.ttf",
      "public/fonts/inter-latin-600-normal.ttf",
      "public/fonts/inter-latin-700-normal.ttf",
      "public/fonts/jetbrains-mono-latin-400-normal.ttf",
      "public/fonts/jetbrains-mono-latin-600-normal.ttf",
      "public/fonts/jetbrains-mono-latin-700-normal.ttf",
    ],
    width: 1200,
    height: 630,
    format: "png",
  },
});
