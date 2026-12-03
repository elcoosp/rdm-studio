import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";
import { generateKeyPairSync } from "node:crypto";
import { renderToStaticMarkup } from "react-dom/server";
import { createElement } from "react";
import Stripe from "stripe";
import { APP_URL, DOCS_URL, SITE_URL } from "../src/lib/env";
import { BRAND } from "@rdm-studio/ui/brand";

// ─── 1. Ed25519 License Signing & Verification ──────────────────────────────
describe("Ed25519 License Signing & Verification", () => {
  const { publicKey, privateKey } = generateKeyPairSync("ed25519");
  const privPemB64 = Buffer.from(
    privateKey.export({ type: "pkcs8", format: "pem" }).toString(),
    "utf-8",
  ).toString("base64");
  const pubPemB64 = Buffer.from(
    publicKey.export({ type: "spki", format: "pem" }).toString(),
    "utf-8",
  ).toString("base64");
  const privDerB64 = (privateKey.export({ type: "pkcs8", format: "der" }) as Buffer).toString(
    "base64",
  );
  const pubDerB64 = (publicKey.export({ type: "spki", format: "der" }) as Buffer).toString(
    "base64",
  );

  afterEach(() => {
    delete process.env.LICENSE_PRIVATE_KEY_B64;
    vi.resetModules();
  });

  test("signs and verifies real Ed25519 PEM keys end-to-end (canonical RDM-LIC2)", async () => {
    process.env.LICENSE_PRIVATE_KEY_B64 = privPemB64;
    const { generateLicenseKey, verifyLicense } = await import("../api/stripe-webhook");
    const key = generateLicenseKey("bet@structure.fr", "cus_123", "sub_456");
    // The canonical RDM-LIC2 key is the base64 of `RDM-LIC2` magic + 64-byte
    // Ed25519 signature + JSON payload. Decode it to assert the layout.
    const binary = Buffer.from(key, "base64");
    expect(binary.subarray(0, 8).toString("utf-8")).toBe("RDM-LIC2");
    const payloadBytes = binary.subarray(8 + 64);
    const payload = JSON.parse(payloadBytes.toString("utf-8"));
    expect(payload.plan).toBe("pro");
    expect(payload.firm_name).toBe("bet@structure.fr");
    expect(typeof payload.issued_at).toBe("number");
    expect(payload.expires_at).toBeGreaterThan(payload.issued_at);
    // The signature verifies against the canonical payload bytes.
    const sig = binary.subarray(8, 8 + 64).toString("base64");
    expect(verifyLicense(payloadBytes.toString("utf-8"), sig, pubPemB64)).toBe(true);
    expect(verifyLicense(payloadBytes.toString("utf-8") + "tampered", sig, pubPemB64)).toBe(false);
    expect(verifyLicense(payloadBytes.toString("utf-8"), "invalid_sig", pubPemB64)).toBe(false);
  });

  test("supports raw DER base64 keys as well as PEM base64 keys", async () => {
    process.env.LICENSE_PRIVATE_KEY_B64 = privDerB64;
    const { signLicense, verifyLicense } = await import("../api/stripe-webhook");
    // signLicense/verifyLicense are raw Ed25519 sign/verify primitives over a
    // payload string (used by the portal token + the canonical RDM-LIC2 path).
    const payload = "RDM-LIC2-portal-token-payload";
    const sig = signLicense(payload);
    expect(verifyLicense(payload, sig, pubDerB64)).toBe(true);
    expect(verifyLicense(payload, sig, pubPemB64)).toBe(true);
  });
});

// ─── 2. UTM Attribution & URL Forwarding ────────────────────────────────────
describe("UTM Attribution & Session Persistence", () => {
  beforeEach(() => {
    window.sessionStorage.clear();
  });

  test("captures UTM params from window.location.search and preserves first-touch landing_path", async () => {
    const { captureUtmParams, getStoredUtms, appendUtmsToUrl } = await import("../src/lib/utm");
    window.history.replaceState(
      {},
      "",
      "/calcul-portique-eurocode-3?utm_source=linkedin&utm_medium=cpc&utm_campaign=ec3_launch&utm_content=post_1&ref=newsletter",
    );

    const captured = captureUtmParams();
    expect(captured).toEqual({
      utm_source: "linkedin",
      utm_medium: "cpc",
      utm_campaign: "ec3_launch",
      utm_content: "post_1",
      ref: "newsletter",
      landing_path: "/calcul-portique-eurocode-3",
    });

    window.history.replaceState({}, "", "/");
    expect(getStoredUtms().utm_source).toBe("linkedin");
    expect(getStoredUtms().landing_path).toBe("/calcul-portique-eurocode-3");

    const target = appendUtmsToUrl(`${APP_URL}/geometry?template=portal-frame&lang=fr`);
    const parsed = new URL(target);
    expect(parsed.searchParams.get("template")).toBe("portal-frame");
    expect(parsed.searchParams.get("lang")).toBe("fr");
    expect(parsed.searchParams.get("utm_source")).toBe("linkedin");
    expect(parsed.searchParams.get("utm_campaign")).toBe("ec3_launch");
    expect(parsed.searchParams.get("ref")).toBe("newsletter");
  });

  test("sanitizes overly long UTM values", async () => {
    const { captureUtmParams } = await import("../src/lib/utm");
    const huge = "a".repeat(300);
    window.history.replaceState({}, "", `/?utm_source=${huge}`);
    const captured = captureUtmParams();
    expect(captured.utm_source?.length).toBe(120);
  });
});

// ─── 3. Routing, Hreflang, Deep Links & OG Card Rendering ───────────────────
describe("i18n Routing, Hreflang & OG Card Localization", () => {
  test("all 6 route pairs map bidirectionally across fr, en, de, es", async () => {
    const { LOCALE_ROUTE_PAIRS, localeFromPath, pairedRoute, hreflangLinks, SITE_LOCALES } =
      await import("../src/lib/i18nRoutes");

    expect(LOCALE_ROUTE_PAIRS).toHaveLength(6);
    for (const pair of LOCALE_ROUTE_PAIRS) {
      for (const srcLoc of SITE_LOCALES) {
        const srcPath = pair[srcLoc];
        expect(localeFromPath(srcPath)).toBe(srcLoc);
        for (const dstLoc of SITE_LOCALES) {
          expect(pairedRoute(srcPath, dstLoc)).toBe(pair[dstLoc]);
        }
      }
      const links = hreflangLinks(pair.fr, SITE_URL);
      expect(links).toHaveLength(5);
      expect(links.find((l) => l.hreflang === "x-default")?.href).toBe(`${SITE_URL}${pair.fr}`);
    }
  });

  test("studioHref & docsHref preserve locale and canonical template slugs", async () => {
    const { studioHref, docsHref } = await import("../src/lib/env");
    expect(studioHref("/geometry?template=portal-frame", "fr")).toContain("template=portal-frame");
    expect(studioHref("/geometry?template=portal-frame", "fr")).toContain("lang=fr");
    expect(studioHref("/geometry", "de")).toContain("lang=de");
    expect(docsHref("/guides/ec3-check-and-optimizer/", "fr")).toBe(
      `${DOCS_URL}/fr/guides/ec3-check-and-optimizer/`,
    );
    expect(docsHref("/guides/ec3-check-and-optimizer/", "en")).toBe(
      `${DOCS_URL}/guides/ec3-check-and-optimizer/`,
    );
  });

  test("OgCard decodes HTML entities, normalizes P-Δ/em-dashes, and localizes per route", async () => {
    const { default: OgCard } = await import("../src/og-card");

    const frHtml = renderToStaticMarkup(
      createElement(OgCard, {
        title: "Mentions légales &amp; confidentialité — P-Δ",
        description: "Calcul 100% local &amp; zéro cloud — EN 1993",
        locale: "en",
        path: "/legal",
      }),
    );
    expect(frHtml).toContain("Mentions légales &amp; confidentialité · P-Delta");
    expect(frHtml).not.toContain("&amp;amp;");
    expect(frHtml).not.toContain("P-Δ");
    expect(frHtml).toContain("ATELIER DE CALCUL DE STRUCTURES 3D");
    expect(frHtml).toContain("EN 1990 - EN 1999");

    const deHtml = renderToStaticMarkup(
      createElement(OgCard, {
        title: "IPE-Träger Berechnung",
        locale: "de",
        path: "/de/ipe-traeger-berechnung",
      }),
    );
    expect(deHtml).toContain("3D-TRAGWERKSPLANUNG &amp; EUROCODES");
    expect(deHtml).toContain("DE · /de/ipe-traeger-berechnung");
  });
});

// ─── 4. API Routes: create-checkout, billing-portal, lead-magnet, webhook ───
describe("API Endpoints: Checkout, Billing Portal, Lead Magnet & Webhook", () => {
  afterEach(() => {
    delete process.env.STRIPE_SECRET_KEY;
    delete process.env.STRIPE_PRICE_ID_BET_PRO;
    delete process.env.STRIPE_WEBHOOK_SECRET;
    delete process.env.LICENSE_PRIVATE_KEY_B64;
    delete process.env.RESEND_API_KEY;
    vi.restoreAllMocks();
    vi.resetModules();
  });

  test("POST /api/create-checkout returns fallback:true when Stripe env vars are absent", async () => {
    const { POST } = await import("../api/create-checkout");
    const req = new Request(`${SITE_URL}/api/create-checkout`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ locale: "fr", utm: { utm_source: "google" } }),
    });
    const res = await POST({ request: req } as never);
    expect(res.status).toBe(200);
    expect(await res.json()).toEqual({ url: null, fallback: true });
  });

  test("POST /api/create-checkout forwards locale & sanitized UTMs to Stripe session and subscription metadata", async () => {
    process.env.STRIPE_SECRET_KEY = "sk_test_mock_key";
    process.env.LICENSE_SIGNING_SECRET = "test_signing_secret";
    process.env.STRIPE_PRICE_ID_BET_PRO = "price_test_bet_pro";

    const mockCheckoutUrl = `${SITE_URL}/mock-stripe-session`;
    const createSpy = vi.fn().mockResolvedValue({ url: mockCheckoutUrl });
    vi.doMock("stripe", () => ({
      default: class extends Stripe {
        override checkout = { sessions: { create: createSpy } } as unknown as Stripe["checkout"];
      },
    }));

    const { POST } = await import("../api/create-checkout");
    const req = new Request(`${SITE_URL}/api/create-checkout`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        locale: "en",
        utm: {
          utm_source: "linkedin",
          utm_medium: "paid",
          utm_campaign: "bet_q4",
          evil_injected_key: "should_be_dropped",
        },
      }),
    });

    const res = await POST({ request: req } as never);
    const json = await res.json();
    expect(json.url).toBe(mockCheckoutUrl);
    expect(createSpy).toHaveBeenCalledTimes(1);

    const params = createSpy.mock.calls[0]?.[0] as Record<string, unknown>;
    expect(params.success_url).toBe(
      `${SITE_URL}/en/?checkout=success&session_id={CHECKOUT_SESSION_ID}`,
    );
    expect(params.cancel_url).toBe(`${SITE_URL}/en/#tarifs`);
    expect(params.metadata).toEqual({
      locale: "en",
      utm_source: "linkedin",
      utm_medium: "paid",
      utm_campaign: "bet_q4",
    });
    expect(params.subscription_data).toEqual({
      metadata: {
        locale: "en",
        utm_source: "linkedin",
        utm_medium: "paid",
        utm_campaign: "bet_q4",
      },
    });
  });

  test("billing-portal redirects safely on missing/invalid customer and creates portal session for valid cus_", async () => {
    process.env.STRIPE_SECRET_KEY = "sk_test_mock_key";
    const mockPortalUrl = `${SITE_URL}/mock-billing-portal`;
    const portalSpy = vi.fn().mockResolvedValue({ url: mockPortalUrl });
    vi.doMock("stripe", () => ({
      default: class extends Stripe {
        override billingPortal = {
          sessions: { create: portalSpy },
        } as unknown as Stripe["billingPortal"];
      },
    }));
    const { default: handler } = await import("../api/billing-portal");
    const { createHmac } = await import("node:crypto");
    const signPortalToken = (customer: string) => {
      const payload = Buffer.from(
        JSON.stringify({ customer, exp: Math.floor(Date.now() / 1000) + 3600 }),
      ).toString("base64url");
      const sig = createHmac(
        "sha256",
        process.env.STRIPE_WEBHOOK_SECRET || process.env.LICENSE_SIGNING_SECRET || "test-secret",
      )
        .update(payload)
        .digest("hex");
      return `${payload}.${sig}`;
    };
    const headers1: Record<string, string> = {};
    let status1 = 0;
    await handler(
      { query: { customer: "invalid_id" } },
      {
        status(c) {
          status1 = c;
          return this;
        },
        setHeader(k, v) {
          headers1[k] = v;
          return this;
        },
        json() {},
        end() {},
      },
    );
    expect(status1).toBe(401);
    expect(portalSpy).not.toHaveBeenCalled();
    const headers2: Record<string, string> = {};
    let status2 = 0;
    await handler(
      { query: { token: signPortalToken("cus_valid_123") } },
      {
        status(c) {
          status2 = c;
          return this;
        },
        setHeader(k, v) {
          headers2[k] = v;
          return this;
        },
        json() {},
        end() {},
      },
    );
    expect(status2).toBe(303);
    expect(headers2.Location).toBe(mockPortalUrl);
    expect(portalSpy).toHaveBeenCalledWith({
      customer: "cus_valid_123",
      return_url: `https://${BRAND.domain}`,
    });
  });
  test("POST /api/lead-magnet rejects invalid payloads with 400 and succeeds in dry-run without RESEND_API_KEY", async () => {
    const { POST } = await import("../api/lead-magnet");
    const badReq = new Request(`${SITE_URL}/api/lead-magnet`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        email: "not-an-email",
        role: "steel_ec3",
        orgType: "bet",
        currentTool: "robot",
        locale: "fr",
      }),
    });
    const badRes = await POST({ request: badReq } as never);
    expect(badRes.status).toBe(400);
    const okReq = new Request(`${SITE_URL}/api/lead-magnet`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({
        email: "inge@bet-paris.fr",
        role: "steel_ec3",
        orgType: "bet",
        currentTool: "robot",
        locale: "fr",
        sourcePath: "/calcul-portique-eurocode-3",
        utm: { utm_source: "linkedin" },
      }),
    });
    const okRes = await POST({ request: okReq } as never);
    expect(okRes.status).toBe(200);
    expect(await okRes.json()).toEqual({ ok: true, mode: "dry-run" });
  });
  test("POST /api/stripe-webhook verifies signature, generates Ed25519 key, and emails customer with valid portal URL", async () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    process.env.STRIPE_SECRET_KEY = "sk_test_mock_key";
    process.env.STRIPE_WEBHOOK_SECRET = "whsec_test_secret";
    process.env.LICENSE_PRIVATE_KEY_B64 = Buffer.from(
      privateKey.export({ type: "pkcs8", format: "pem" }).toString(),
      "utf-8",
    ).toString("base64");
    process.env.RESEND_API_KEY = "re_test_mock_key";
    const pubPemB64 = Buffer.from(
      publicKey.export({ type: "spki", format: "pem" }).toString(),
      "utf-8",
    ).toString("base64");
    vi.doMock("stripe", () => ({
      default: class extends Stripe {
        override subscriptions = {
          retrieve: vi.fn().mockResolvedValue({ id: "sub_live_777" }),
        } as unknown as Stripe["subscriptions"];
        override customers = {
          retrieve: vi.fn().mockResolvedValue({
            id: "cus_live_888",
            email: "directeur@cabinet-structure.fr",
            deleted: false,
          }),
        } as unknown as Stripe["customers"];
      },
    }));
    const sentEmails: Array<Record<string, unknown>> = [];
    vi.doMock("resend", () => ({
      Resend: class {
        emails = {
          send: async (payload: Record<string, unknown>) => {
            sentEmails.push(payload);
            return { id: "email_1" };
          },
        };
      },
    }));
    const stripe = new Stripe("sk_test_mock_key");
    const eventPayload = JSON.stringify({
      id: "evt_test_1",
      object: "event",
      type: "checkout.session.completed",
      data: {
        object: {
          id: "cs_live_1",
          mode: "subscription",
          subscription: "sub_live_777",
          customer: "cus_live_888",
          metadata: { locale: "fr", utm_source: "linkedin" },
        },
      },
    });
    const sigHeader = stripe.webhooks.generateTestHeaderString({
      payload: eventPayload,
      secret: "whsec_test_secret",
    });
    const { POST, verifyLicense } = await import("../api/stripe-webhook");
    const req = new Request(`${SITE_URL}/api/stripe-webhook`, {
      method: "POST",
      headers: { "stripe-signature": sigHeader },
      body: eventPayload,
    });
    const res = await POST({ request: req } as never);
    expect(res.status).toBe(200);
    expect(sentEmails).toHaveLength(1);
    expect(sentEmails[0]?.to).toBe("directeur@cabinet-structure.fr");
    const html = String(sentEmails[0]?.html ?? "");
    expect(html).toContain("/api/billing-portal?token=");
    // The canonical RDM-LIC2 licence key is a base64 blob embedded in the
    // email (magic + Ed25519 signature + JSON payload). Match a long
    // base64 run; the legacy `RDM-PRO|…` pipe key was removed.
    const unescapedHtml = html
      .replace(/&#x27;|&apos;/g, "'")
      .replace(/&#x2B;/gi, "+")
      .replace(/&#x2F;/gi, "/")
      .replace(/&#x3D;/gi, "=");
    const match = unescapedHtml.match(/UkRNLUxJQz[IJKL][A-Za-z0-9+/]{100,}={0,2}/);
    expect(match).not.toBeNull();
    const fullKey = match![0];
    // Decode + assert the canonical RDM-LIC2 layout the verifier accepts.
    const binary = Buffer.from(fullKey, "base64");
    expect(binary.subarray(0, 8).toString("utf-8")).toBe("RDM-LIC2");
    const payloadBytes = binary.subarray(8 + 64);
    const payload = JSON.parse(payloadBytes.toString("utf-8"));
    expect(payload.plan).toBe("pro");
    expect(payload.firm_name).toBe("directeur@cabinet-structure.fr");
    const sig = binary.subarray(8, 8 + 64).toString("base64");
    expect(verifyLicense(payloadBytes.toString("utf-8"), sig, pubPemB64)).toBe(true);
  });
});
// ─── 5. Privacy-Safe Telemetry Allowlist & Opt-Out ───────────────────────────
describe("Product Telemetry Sanitization & Opt-Out", () => {
  beforeEach(() => {
    window.localStorage.clear();
    document.body.innerHTML = "";
  });
  test("enforces allowlist, truncates paths, and honors rdm-telemetry-optout", async () => {
    const script = document.createElement("script");
    script.setAttribute("data-website-id", "test-umami-id");
    document.body.appendChild(script);
    const tracked: Array<{ event: string; data?: Record<string, unknown> }> = [];
    window.umami = {
      track: (event, data) => tracked.push({ event, data }),
    };
    const { trackSiteEvent } = await import("../src/lib/productTelemetry");
    trackSiteEvent("pro_checkout_started", {
      locale: "fr",
      utm_source: "linkedin",
      secret_email: "must_be_stripped@example.com",
    });
    expect(tracked).toHaveLength(1);
    expect(tracked[0]).toEqual({
      event: "pro_checkout_started",
      data: { locale: "fr", utm_source: "linkedin" },
    });
    window.localStorage.setItem("rdm-telemetry-optout", "1");
    trackSiteEvent("pro_checkout_started", { locale: "fr" });
    expect(tracked).toHaveLength(1);
  });
});
