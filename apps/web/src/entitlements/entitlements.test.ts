import { beforeAll, describe, expect, it } from "vitest";
import { i18n } from "@lingui/core";
import {
  FEATURE_IDS,
  GRACE_PERIOD_DAYS,
  PLAN_FEATURES,
  PLAN_PRICING,
  PLAN_TIER_IDS,
  SECONDS_PER_DAY,
  minRequiredPlan,
  parseFeatureId,
  parsePlanTierId,
  planIncludesFeature,
} from "./feature";
import { FEATURE_CATALOG, TEAM_SEATS_INCLUDED, TEAM_SEAT_PRICE_EUR, catalogEntry } from "./catalog";
import { featureDeliverable, featureRoi, metricLabel, planLabel } from "./copy";

describe("entitlements capability matrix", () => {
  it("mirrors the 10 features and 4 plans", () => {
    expect(FEATURE_IDS).toHaveLength(10);
    expect(PLAN_TIER_IDS).toHaveLength(4);
    expect(GRACE_PERIOD_DAYS).toBe(7);
    expect(SECONDS_PER_DAY).toBe(86_400);
  });

  it("team and enterprise are supersets of pro; community grants nothing", () => {
    for (const feature of PLAN_FEATURES.pro) {
      expect(planIncludesFeature("team", feature)).toBe(true);
      expect(planIncludesFeature("enterprise_api", feature)).toBe(true);
      expect(planIncludesFeature("community", feature)).toBe(false);
    }
    expect(PLAN_FEATURES.community).toHaveLength(0);
    // SharedFirmLibraries is Team/Enterprise only.
    expect(planIncludesFeature("pro", "shared_firm_libraries")).toBe(false);
    expect(planIncludesFeature("team", "shared_firm_libraries")).toBe(true);
  });

  it("minRequiredPlan points at the lowest granting plan", () => {
    expect(minRequiredPlan("shared_firm_libraries")).toBe("team");
    for (const feature of FEATURE_IDS) {
      if (feature === "shared_firm_libraries") continue;
      expect(minRequiredPlan(feature)).toBe("pro");
    }
  });

  it("wire ids round-trip through the parsers", () => {
    for (const feature of FEATURE_IDS) {
      expect(parseFeatureId(feature)).toBe(feature);
    }
    for (const plan of PLAN_TIER_IDS) {
      expect(parsePlanTierId(plan)).toBe(plan);
    }
    expect(parseFeatureId("no_such_feature")).toBeNull();
    expect(parsePlanTierId("no_such_plan")).toBeNull();
  });

  it("canonical pricing is the single source", () => {
    expect(PLAN_PRICING.community.monthlyEur).toBe(0);
    expect(PLAN_PRICING.pro.monthlyEur).toBe(79);
    expect(PLAN_PRICING.pro.annualEur).toBe(790);
    expect(PLAN_PRICING.team.monthlyEur).toBe(249);
    expect(PLAN_PRICING.enterprise_api.monthlyEur).toBeNull();
    // Pro annual = 10x monthly (2 months free).
    expect(PLAN_PRICING.pro.annualEur).toBe((PLAN_PRICING.pro.monthlyEur ?? 0) * 10);
    expect(TEAM_SEATS_INCLUDED).toBe(3);
    expect(TEAM_SEAT_PRICE_EUR).toBe(59);
  });
});

describe("upsell catalog registry", () => {
  it("has one entry per feature with a matching required plan", () => {
    expect(FEATURE_CATALOG).toHaveLength(10);
    for (const entry of FEATURE_CATALOG) {
      expect(catalogEntry(entry.id)?.requiredPlan).toBe(minRequiredPlan(entry.id));
      expect(entry.clause.length).toBeGreaterThan(0);
    }
  });
});

describe("entitlements copy", () => {
  beforeAll(() => {
    i18n.load({ en: {} });
    i18n.activate("en");
  });
  it("returns a non-empty deliverable, roi, metric and plan label per feature", () => {
    for (const feature of FEATURE_IDS) {
      expect(featureDeliverable(feature).length).toBeGreaterThan(0);
      expect(featureRoi(feature).length).toBeGreaterThan(0);
    }
    expect(metricLabel("pdf_pages", 12).length).toBeGreaterThan(0);
    expect(metricLabel("none", 0).length).toBeGreaterThan(0);
    for (const plan of PLAN_TIER_IDS) {
      expect(planLabel(plan).length).toBeGreaterThan(0);
    }
  });
});
