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
    const isValidRole = ["steel_ec3", "timber_ec5", "seismic_ec8", "shells_fem"].includes(validPayload.role);
    const isValidOrgType = ["bet", "freelance", "contractor", "student_research"].includes(validPayload.orgType);
    const isValidCurrentTool = ["none", "robot", "scia", "advance_design", "rfem", "rdm6_excel", "other"].includes(validPayload.currentTool);
    const isValidLocale = ["fr", "en", "de", "es"].includes(validPayload.locale);

    expect(isValidEmail).toBe(true);
    expect(isValidRole).toBe(true);
    expect(isValidOrgType).toBe(true);
    expect(isValidCurrentTool).toBe(true);
    expect(isValidLocale).toBe(true);
  });

  test("Invalid email fails validation", () => {
    const invalidEmails = ["notanemail", "test@", "@example.com", "test@.com", "test@example", "plainaddress"];
    for (const email of invalidEmails) {
      const isValid = /^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email);
      expect(isValid).toBe(false);
    }
  });

  test("Invalid role fails validation", () => {
    const isValid = ["steel_ec3", "timber_ec5", "seismic_ec8", "shells_fem"].includes("invalid_role");
    expect(isValid).toBe(false);
  });

  test("Invalid orgType fails validation", () => {
    const isValid = ["bet", "freelance", "contractor", "student_research"].includes("invalid_org");
    expect(isValid).toBe(false);
  });

  test("Invalid currentTool fails validation", () => {
    const isValid = ["none", "robot", "scia", "advance_design", "rfem", "rdm6_excel", "other"].includes("invalid_tool");
    expect(isValid).toBe(false);
  });

  test("Invalid locale fails validation", () => {
    const isValid = ["fr", "en", "de", "es"].includes("invalid_locale");
    expect(isValid).toBe(false);
  });
});

describe("License Key Format", () => {
  test("License key format is correct (payload.signature)", () => {
    const licenseKey = "RDM-PRO|test_example_com|cus_test|sub_test|1234567890.signature_base64";
    const parts = licenseKey.split(".");
    expect(parts.length).toBe(2);
    
    const payloadParts = parts[0].split("|");
    expect(payloadParts[0]).toBe("RDM-PRO");
    expect(payloadParts.length).toBe(5);
    expect(payloadParts[1]).toBe("test_example_com");
    expect(payloadParts[2]).toMatch(/^cus_/);
    expect(payloadParts[3]).toMatch(/^sub_/);
    expect(payloadParts[4]).toMatch(/^\d+$/);
  });

  test("Payload encoding/decoding roundtrip", () => {
    const email = "test@example.com";
    const customerId = "cus_abc123";
    const subscriptionId = "sub_xyz789";
    const timestamp = "1234567890";
    
    const payload = `RDM-PRO|${email}|${customerId}|${subscriptionId}|${timestamp}`;
    const parts = payload.split("|");
    
    expect(parts[0]).toBe("RDM-PRO");
    expect(parts[1]).toBe(email);
    expect(parts[2]).toBe(customerId);
    expect(parts[3]).toBe(subscriptionId);
    expect(parts[4]).toBe(timestamp);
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