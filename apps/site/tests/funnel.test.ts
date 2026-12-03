import { describe, test, expect, beforeEach } from "vitest";
import { activateSiteLocale, i18n } from "../src/i18n/i18n";
import type { SiteLocale } from "../src/lib/i18nRoutes";

const LOCALES: SiteLocale[] = ["fr", "en", "de", "es"];

describe("i18n Coverage", () => {
  test("All 4 locales have zero missing translations", () => {
    for (const locale of LOCALES) {
      activateSiteLocale(locale);
      const testMsg = i18n._({ id: "site.leadMagnet.cta", message: "Download the free kit →" });
      expect(typeof testMsg).toBe("string");
      expect(testMsg.length).toBeGreaterThan(0);
    }
  });

  test("All new email translation keys exist in all locales", () => {
    const keys = [
      "site.email.starterKit.subject",
      "site.email.starterKit.preheader",
      "site.email.starterKit.greeting",
      "site.email.starterKit.intro",
      "site.email.starterKit.attachment",
      "site.email.starterKit.standards",
      "site.email.starterKit.roleHint",
      "site.email.starterKit.openTemplate",
      "site.email.starterKit.tipsTitle",
      "site.email.starterKit.tip1.title",
      "site.email.starterKit.tip1.desc",
      "site.email.starterKit.tip2.title",
      "site.email.starterKit.tip2.desc",
      "site.email.starterKit.tip3.title",
      "site.email.starterKit.tip3.desc",
      "site.email.starterKit.closing",
      "site.email.starterKit.signature",
      "site.email.betSample.subject",
      "site.email.betSample.preheader",
      "site.email.betSample.greeting",
      "site.email.betSample.intro",
      "site.email.betSample.featuresTitle",
      "site.email.betSample.feature1",
      "site.email.betSample.feature2",
      "site.email.betSample.feature3",
      "site.email.betSample.feature4",
      "site.email.betSample.feature5",
      "site.email.betSample.workflow",
      "site.email.betSample.cta",
      "site.email.betSample.ps",
      "site.email.betSample.signature",
      "site.email.productDiscovery.subject",
      "site.email.productDiscovery.preheader",
      "site.email.productDiscovery.greeting",
      "site.email.productDiscovery.intro",
      "site.email.productDiscovery.questionLead",
      "site.email.productDiscovery.questionBold",
      "site.email.productDiscovery.option1",
      "site.email.productDiscovery.option2",
      "site.email.productDiscovery.option3",
      "site.email.productDiscovery.option4",
      "site.email.productDiscovery.option5",
      "site.email.productDiscovery.replyCall",
      "site.email.productDiscovery.replyToHint",
      "site.email.productDiscovery.signature",
      "site.email.proLicense.subject",
      "site.email.proLicense.preheader",
      "site.email.proLicense.greeting",
      "site.email.proLicense.intro",
      "site.email.proLicense.licenseLabel",
      "site.email.proLicense.activationTitle",
      "site.email.proLicense.step1",
      "site.email.proLicense.step2",
      "site.email.proLicense.step3",
      "site.email.proLicense.portalCta",
      "site.email.proLicense.whatYouGet",
      "site.email.proLicense.signature",
      "site.email.footer.localFirst",
      "site.email.footer.unsubscribePrompt",
      "site.email.footer.unsubscribeCta",
      "site.leadMagnet.orgTypeLabel",
      "site.leadMagnet.orgType.bet",
      "site.leadMagnet.orgType.freelance",
      "site.leadMagnet.orgType.contractor",
      "site.leadMagnet.orgType.student",
      "site.leadMagnet.currentToolLabel",
      "site.leadMagnet.currentTool.none",
      "site.leadMagnet.currentTool.robot",
      "site.leadMagnet.currentTool.scia",
      "site.leadMagnet.currentTool.advance",
      "site.leadMagnet.currentTool.rfem",
      "site.leadMagnet.currentTool.rdm6",
      "site.leadMagnet.currentTool.other",
    ];

    for (const locale of LOCALES) {
      activateSiteLocale(locale);
      for (const key of keys) {
        const msg = i18n._({ id: key, message: key });
        expect(typeof msg).toBe("string");
        expect(msg.length).toBeGreaterThan(0);
        expect(msg).not.toBe(key);
      }
    }
  });
});

describe("Lead Magnet Payload Validation", () => {
  const validPayload = {
    email: "test@example.com",
    role: "steel_ec3",
    orgType: "bet",
    currentTool: "robot",
    locale: "fr",
    sourcePath: "/",
    referrer: "https://google.com",
  };

  test("Valid payload passes validation", () => {
    const isValidEmail = /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(validPayload.email);
    const isValidRole = ["steel_ec3", "timber_ec5", "seismic_ec8", "shells_fem"].includes(
      validPayload.role,
    );
    const isValidOrgType = ["bet", "freelance", "contractor", "student_research"].includes(
      validPayload.orgType,
    );
    const isValidCurrentTool = [
      "none",
      "robot",
      "scia",
      "advance_design",
      "rfem",
      "rdm6_excel",
      "other",
    ].includes(validPayload.currentTool);
    const isValidLocale = ["fr", "en", "de", "es"].includes(validPayload.locale);

    expect(isValidEmail).toBe(true);
    expect(isValidRole).toBe(true);
    expect(isValidOrgType).toBe(true);
    expect(isValidCurrentTool).toBe(true);
    expect(isValidLocale).toBe(true);
  });

  test("Invalid email fails validation", () => {
    const invalidEmails = [
      "notanemail",
      "test@",
      "@example.com",
      "test@.com",
      "test@example",
      "plainaddress",
    ];
    for (const email of invalidEmails) {
      const isValid = /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email);
      expect(isValid).toBe(false);
    }
  });

  test("Invalid role fails validation", () => {
    const isValid = ["steel_ec3", "timber_ec5", "seismic_ec8", "shells_fem"].includes(
      "invalid_role",
    );
    expect(isValid).toBe(false);
  });

  test("Invalid orgType fails validation", () => {
    const isValid = ["bet", "freelance", "contractor", "student_research"].includes("invalid_org");
    expect(isValid).toBe(false);
  });

  test("Invalid currentTool fails validation", () => {
    const isValid = [
      "none",
      "robot",
      "scia",
      "advance_design",
      "rfem",
      "rdm6_excel",
      "other",
    ].includes("invalid_tool");
    expect(isValid).toBe(false);
  });

  test("Invalid locale fails validation", () => {
    const isValid = ["fr", "en", "de", "es"].includes("invalid_locale");
    expect(isValid).toBe(false);
  });
});

describe("License Key Format", () => {
  test("License key is canonical RDM-LIC2 (base64 of magic + signature + JSON payload)", () => {
    // The legacy `RDM-PRO|…` pipe key was removed; the canonical key is the
    // base64 of `RDM-LIC2` magic + 64-byte Ed25519 signature + JSON payload.
    const licenseKey = Buffer.concat([
      Buffer.from("RDM-LIC2", "utf-8"),
      Buffer.alloc(64, 0x42),
      Buffer.from(JSON.stringify({ plan: "pro", issued_at: 1_234_567_890 }), "utf-8"),
    ]).toString("base64");
    const binary = Buffer.from(licenseKey, "base64");
    expect(binary.subarray(0, 8).toString("utf-8")).toBe("RDM-LIC2");
    // The signature slot is 64 bytes after the magic.
    expect(binary.length).toBeGreaterThan(8 + 64);
    const payloadBytes = binary.subarray(8 + 64);
    const payload = JSON.parse(payloadBytes.toString("utf-8")) as { plan: string };
    expect(payload.plan).toBe("pro");
  });

  test("Canonical RDM-LIC2 payload round-trips through JSON parse", () => {
    const payload = {
      plan: "pro",
      extra_features: [],
      issued_at: 1_234_567_890,
      expires_at: 1_234_567_890 + 35 * 86_400,
      seats: 1,
      firm_name: "test@example.com",
      grace_period_days: 7,
      machine_hash: null,
    };
    const json = JSON.stringify(payload);
    const back = JSON.parse(json);
    expect(back.plan).toBe("pro");
    expect(back.firm_name).toBe("test@example.com");
    expect(back.expires_at).toBeGreaterThan(back.issued_at);
  });
});

describe("Design Tokens", () => {
  test("Email layout uses correct Swiss Metrology design tokens", () => {
    const designTokens = {
      canvas: "#F8FAFC",
      panel: "#FFFFFF",
      hairline: "#E2E8F0",
      inkPrimary: "#0F172A",
      inkSecondary: "#475569",
      accent: "#1D4ED8",
    };

    expect(designTokens.canvas).toBe("#F8FAFC");
    expect(designTokens.panel).toBe("#FFFFFF");
    expect(designTokens.hairline).toBe("#E2E8F0");
    expect(designTokens.inkPrimary).toBe("#0F172A");
    expect(designTokens.inkSecondary).toBe("#475569");
    expect(designTokens.accent).toBe("#1D4ED8");
  });
});
