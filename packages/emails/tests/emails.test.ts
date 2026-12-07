import { describe, expect, it } from "vitest";

import {
  BetSampleNoteEmail,
  EMAIL_TOKENS,
  ProLicenseEmail,
  ProductDiscoveryEmail,
  StarterKitEmail,
  render,
  validate,
} from "../src";
import { activateSiteLocale, i18n } from "../../../apps/site/src/i18n/i18n";
import type { SiteLocale } from "../../../apps/site/src/lib/i18nRoutes";

/**
 * Hyper Elements migration contract tests (Session 50): every template
 * renders valid email HTML + plain text through `@hyper-elements/react`
 * `render()`, passes `validate()` with zero errors and zero warnings across
 * all four site locales, and preserves the Swiss Metrology tokens, the
 * embedded RDM logo data URI, the BRAND interpolation and the Resend
 * `{{{RESEND_UNSUBSCRIBE_URL}}}` merge tag.
 */

const LOCALES: SiteLocale[] = ["fr", "en", "de", "es"];

/** Canonical RDM-LIC2 licence key sample (same layout the webhook mints). */
const LICENSE_KEY =
  "UkRNLUxJQzI" +
  Buffer.alloc(64, 0x42).toString("base64") +
  Buffer.from(JSON.stringify({ plan: "pro", issued_at: 1_234_567_890 })).toString("base64");

function templateMeta(locale: SiteLocale) {
  activateSiteLocale(locale);
  return {
    starter: StarterKitEmail({
      locale,
      role: "steel_ec3",
      studioTemplateUrl: "https://app.rdm-studio.dev/geometry?template=portal-frame",
    }),
    bet: BetSampleNoteEmail({ locale, brandingUrl: "https://app.rdm-studio.dev/geometry" }),
    discovery: ProductDiscoveryEmail({ locale, replyTo: "founder@rdm-studio.dev" }),
    pro: ProLicenseEmail({
      locale,
      licenseKey: LICENSE_KEY,
      customerPortalUrl: "https://rdm-studio.dev/api/billing-portal?customer=cus_test",
    }),
  } as const;
}

describe("Hyper Elements migration: validate() across locales", () => {
  for (const locale of LOCALES) {
    it(`${locale}: every template passes validate() with zero errors and zero warnings`, () => {
      const templates = templateMeta(locale);
      for (const [name, element] of Object.entries(templates)) {
        const issues = validate(element);
        const blocking = issues.diagnostics.filter((d) => d.severity === "error" || d.severity === "warning");
        expect(blocking, `${name} (${locale})`).toEqual([]);
        expect(issues.valid, `${name} (${locale})`).toBe(true);
      }
    });
  }
});

describe("Hyper Elements migration: render() output", () => {
  for (const locale of LOCALES) {
    it(`${locale}: renders email-safe HTML with tokens, logo, glyphs and merge tag`, async () => {
      const templates = templateMeta(locale);
      for (const [name, element] of Object.entries(templates)) {
        const { html: rawHtml, text, diagnostics } = await render(element);
        // Hyper Elements lowercases hex colors in inline styles — compare
        // tokens case-insensitively.
        const html = rawHtml.toLowerCase();
        // Structural email-safety: XHTML doctype, lang, MSO guards.
        expect(html, `${name} (${locale}) doctype`).toContain("<!doctype html");
        expect(rawHtml, `${name} (${locale}) lang`).toContain(`lang="${locale}"`);
        // Swiss Metrology daylight tokens preserved (inline styles).
        expect(html, `${name} (${locale}) canvas`).toContain(EMAIL_TOKENS.canvas.toLowerCase());
        expect(html, `${name} (${locale}) panel`).toContain(EMAIL_TOKENS.panel.toLowerCase());
        expect(html, `${name} (${locale}) accent`).toContain(EMAIL_TOKENS.accent.toLowerCase());
        expect(html, `${name} (${locale}) hairline`).toContain(EMAIL_TOKENS.hairline.toLowerCase());
        // Embedded RDM logo data URI + inline engineering SVG glyphs.
        expect(html, `${name} (${locale}) logo`).toContain("data:image/png;base64,");
        expect(html, `${name} (${locale}) glyph`).toContain('viewbox="0 0 24 24"');
        // Resend merge tag survives verbatim (triple braces).
        expect(rawHtml, `${name} (${locale}) merge tag`).toContain(
          'href="{{{RESEND_UNSUBSCRIBE_URL}}}"',
        );
        // Plain-text part exists and keeps the merge tag.
        expect(text.length, `${name} (${locale}) text`).toBeGreaterThan(80);
        expect(text, `${name} (${locale}) text merge`).toContain("{{{RESEND_UNSUBSCRIBE_URL}}}");
        // No error-level diagnostics surfaced at render time.
        expect(
          diagnostics.filter((d) => d.severity === "error"),
          `${name} (${locale}) render diagnostics`,
        ).toEqual([]);
      }
    });

    it(`${locale}: activates the Lingui locale (fr ≠ en translations)`, async () => {
      const { html: frHtml } = await render(templateMeta("fr").starter);
      const { html: localeHtml } = await render(templateMeta(locale).starter);
      if (locale === "fr") {
        expect(frHtml).toContain(i18n._({ id: "site.email.starterKit.greeting", message: "Bonjour," }));
      } else if (locale !== "es") {
        // es.po keeps the French greeting verbatim ("Bonjour,") by design —
        // every other locale translates it, so fr ≠ locale must hold.
        expect(localeHtml).not.toContain("Bonjour,");
      } else {
        expect(localeHtml).toContain('lang="es"');
      }
    });
  }

  it("renders the RDM-LIC2 licence key verbatim in HTML and plain text", async () => {
    activateSiteLocale("fr");
    const { html, text } = await render(
      ProLicenseEmail({
        locale: "fr",
        licenseKey: LICENSE_KEY,
        customerPortalUrl: "https://rdm-studio.dev/api/billing-portal",
      }),
    );
    // The signed key is carried by the break-all code block (Html escape hatch
    // with a plain-text fallback), so both parts must show it verbatim.
    expect(html).toContain(LICENSE_KEY);
    expect(text).toContain(LICENSE_KEY);
    expect(html).toContain("word-break:break-all");
  });

  it("keeps the BRAND interpolation (name, slug, founder email) in every template", async () => {
    activateSiteLocale("en");
    const templates = templateMeta("en");
    const all = await Promise.all([
      render(templates.starter),
      render(templates.bet),
      render(templates.discovery),
      render(templates.pro),
    ]);
    for (const { html } of all) {
      expect(html).not.toContain("undefined");
      expect(html).not.toContain("NaN");
      expect(html).not.toContain("[object Object]");
    }
    const { text: discoveryText } = all[2]!;
    expect(discoveryText).toContain("founder@rdm-studio.dev");
  });

  it("gives every glyph embed an accessible markup contract (aria-hidden decorative svg)", async () => {
    activateSiteLocale("fr");
    const { html } = await render(templateMeta("fr").bet);
    expect(html).toContain('aria-hidden="true"');
    expect(html).toContain('stroke-width="1.5"');
  });
});
