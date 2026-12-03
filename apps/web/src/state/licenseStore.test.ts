import { generateKeyPairSync, sign, type KeyObject } from "node:crypto";
import { beforeEach, describe, expect, it } from "vitest";
import { GRACE_PERIOD_DAYS, SECONDS_PER_DAY } from "@/entitlements/feature";
import { licenseGraceState, useLicenseStore, verifyCanonicalLicenseKey } from "./licenseStore";

function makeSignedKey(
  privateKey: KeyObject,
  email: string,
  issuedAt: number,
  expiresAt: number,
): string {
  const payload = ["RDM-PRO", email, "cus_test123", "sub_test456", issuedAt, expiresAt].join("|");
  const sigB64 = sign(null, Buffer.from(payload, "utf8"), privateKey).toString("base64");
  return payload + "." + sigB64;
}

function makeSignedV2Key(
  privateKey: KeyObject,
  email: string,
  plan: string,
  issuedAt: number,
  expiresAt: number,
  seats: number,
  firm: string,
  extra: string,
): string {
  const payload = [
    "RDM2",
    email,
    "cus_v2",
    "sub_v2",
    plan,
    issuedAt,
    expiresAt,
    seats,
    firm,
    extra,
  ].join("|");
  const sigB64 = sign(null, Buffer.from(payload, "utf8"), privateKey).toString("base64");
  return payload + "." + sigB64;
}

describe("canonical Ed25519 license chain", () => {
  beforeEach(() => {
    useLicenseStore.getState().resetToFree();
  });
  it("accepts a valid Stripe-webhook-format Ed25519 key and activates Pro", async () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const key = makeSignedKey(privateKey, "ing@bet-structure.fr", now - 60, now + 35 * 86400);
    const res = await useLicenseStore.getState().activateKey(key, pubSpkiB64, now);
    expect(res).toEqual({ ok: true });
    expect(useLicenseStore.getState().tier).toBe("pro");
    expect(useLicenseStore.getState().claims?.email).toBe("ing@bet-structure.fr");
  });
  it("rejects past-grace, tampered, and wrong-prefix keys", () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    // Expired 8 days ago — past the 7-day grace window.
    const expired = makeSignedKey(privateKey, "ing@bet.fr", now - 40 * 86400, now - 8 * 86400);
    expect(verifyCanonicalLicenseKey(expired, pubSpkiB64, now)).toEqual({
      ok: false,
      error: "license-expired",
    });
    const valid = makeSignedKey(privateKey, "ing@bet.fr", now - 60, now + 3600);
    const tampered = valid.replace("ing@bet.fr", "evil@bet.fr");
    expect(verifyCanonicalLicenseKey(tampered, pubSpkiB64, now)).toEqual({
      ok: false,
      error: "invalid-signature",
    });
    expect(verifyCanonicalLicenseKey("RDM-PRO-DEMO", pubSpkiB64, now).ok).toBe(false);
  });
  it("accepts a key inside the 7-day grace window and reports the grace state", () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    // Expired 1 day ago — inside the grace window.
    const graceKey = makeSignedKey(privateKey, "ing@bet.fr", now - 40 * 86400, now - 86400);
    const res = verifyCanonicalLicenseKey(graceKey, pubSpkiB64, now);
    expect(res.ok).toBe(true);
    if (res.ok) {
      const grace = licenseGraceState(res.claims, now);
      expect(grace.isGracePeriod).toBe(true);
      expect(grace.active).toBe(true);
      expect(grace.daysRemaining).toBeGreaterThan(0);
      expect(grace.daysRemaining).toBeLessThanOrEqual(GRACE_PERIOD_DAYS);
    }
  });
  it("activates a v2 multi-tier key and resolves plan, seats, firm and extra features", async () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const key = makeSignedV2Key(
      privateKey,
      "ing@bet.fr",
      "pro",
      now - 60,
      now + 35 * 86400,
      3,
      "BET Structure SA",
      "connections_ec3",
    );
    const res = await useLicenseStore.getState().activateKey(key, pubSpkiB64, now);
    expect(res).toEqual({ ok: true });
    expect(useLicenseStore.getState().tier).toBe("pro");
    expect(useLicenseStore.getState().seats).toBe(3);
    expect(useLicenseStore.getState().claims?.firmName).toBe("BET Structure SA");
    expect(useLicenseStore.getState().claims?.extraFeatures).toEqual(["connections_ec3"]);
  });
  it("activates a v2 Team key and rejects an unknown plan", async () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const teamKey = makeSignedV2Key(
      privateKey,
      "team@bet.fr",
      "team",
      now - 60,
      now + 35 * 86400,
      5,
      "Team BET",
      "",
    );
    const res = await useLicenseStore.getState().activateKey(teamKey, pubSpkiB64, now);
    expect(res).toEqual({ ok: true });
    expect(useLicenseStore.getState().tier).toBe("team");
    // An unknown plan id is rejected as invalid claims.
    const bad = makeSignedV2Key(
      privateKey,
      "ing@bet.fr",
      "platinum",
      now - 60,
      now + 3600,
      1,
      "",
      "",
    );
    expect(verifyCanonicalLicenseKey(bad, pubSpkiB64, now).ok).toBe(false);
  });
  it("community floor has an infinite grace horizon", () => {
    const grace = licenseGraceState(null, 1_770_000_000);
    expect(grace.active).toBe(true);
    expect(grace.isGracePeriod).toBe(false);
    expect(grace.daysRemaining).toBe(Number.POSITIVE_INFINITY);
    expect(SECONDS_PER_DAY).toBe(86_400);
  });
});
