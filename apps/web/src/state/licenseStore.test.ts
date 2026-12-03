import { generateKeyPairSync, sign, type KeyObject } from "node:crypto";
import { beforeEach, describe, expect, it } from "vitest";
import { useLicenseStore, verifyLicenseKey, LICENCE_MAGIC } from "./licenseStore";

const MAGIC_BYTES = new TextEncoder().encode(LICENCE_MAGIC);

/**
 * Mints a canonical RDM-LIC2 licence key as the base64 of the binary layout
 * (`RDM-LIC2` magic + 64-byte Ed25519 signature over the JSON payload), mirring
 * `rdm-desktop-core::license::sign_licence`. The same key the desktop verifier
 * accepts is the same key the web verifier accepts.
 */
function makeSignedKey(
  privateKey: KeyObject,
  payload: {
    plan: string;
    extra_features?: string[];
    issued_at: number;
    expires_at: number;
    seats?: number;
    firm_name?: string | null;
    grace_period_days?: number;
    machine_hash?: string | null;
  },
): string {
  const payloadJson = JSON.stringify(payload);
  const payloadBytes = Buffer.from(payloadJson, "utf8");
  const signature = sign(null, payloadBytes, privateKey);
  const binary = Buffer.concat([MAGIC_BYTES, signature, payloadBytes]);
  return binary.toString("base64");
}

describe("canonical RDM-LIC2 licence chain", () => {
  beforeEach(() => {
    useLicenseStore.getState().resetToFree();
  });

  it("accepts a valid RDM-LIC2 Ed25519 key and activates the granted plan", async () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const key = makeSignedKey(privateKey, {
      plan: "pro",
      issued_at: now - 60,
      expires_at: now + 35 * 86_400,
      seats: 1,
      firm_name: "BET Structure SA",
      grace_period_days: 7,
    });
    const res = await useLicenseStore.getState().activateKey(key, pubSpkiB64, now);
    expect(res).toEqual({ ok: true });
    expect(useLicenseStore.getState().tier).toBe("pro");
    expect(useLicenseStore.getState().claims?.plan).toBe("pro");
    expect(useLicenseStore.getState().claims?.firmName).toBe("BET Structure SA");
    expect(useLicenseStore.getState().firmName).toBe("BET Structure SA");
  });

  it("activates the Team plan and carries additive extra features", async () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const key = makeSignedKey(privateKey, {
      plan: "team",
      extra_features: ["fire_design_ec3"],
      issued_at: now - 60,
      expires_at: now + 35 * 86_400,
      seats: 3,
    });
    const res = await useLicenseStore.getState().activateKey(key, pubSpkiB64, now);
    expect(res).toEqual({ ok: true });
    expect(useLicenseStore.getState().tier).toBe("team");
    expect(useLicenseStore.getState().claims?.extraFeatures).toEqual(["fire_design_ec3"]);
    expect(useLicenseStore.getState().claims?.seats).toBe(3);
  });

  it("rejects expired keys (past the grace window) and collapses to community", async () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    // Expired 40 days ago (well past the 7-day grace window).
    const key = makeSignedKey(privateKey, {
      plan: "pro",
      issued_at: now - 40 * 86_400,
      expires_at: now - 10 * 86_400,
    });
    const res = await useLicenseStore.getState().activateKey(key, pubSpkiB64, now);
    // Signature + structure verify; the store accepts the key but collapses
    // the tier to community because the grace window has elapsed.
    expect(res.ok).toBe(true);
    expect(useLicenseStore.getState().tier).toBe("community");
    expect(useLicenseStore.getState().claims?.plan).toBe("pro");
  });

  it("rejects a tampered payload (signature failure)", () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const valid = makeSignedKey(privateKey, {
      plan: "pro",
      issued_at: now - 60,
      expires_at: now + 3600,
    });
    // Flip one byte in the base64 payload region (after magic + signature).
    const decoded = Buffer.from(valid, "base64");
    const last = decoded.length - 1;
    decoded.writeUInt8(decoded.readUInt8(last) ^ 0x01, last);
    const tampered = decoded.toString("base64");
    expect(verifyLicenseKey(tampered, pubSpkiB64, now).ok).toBe(false);
  });

  it("rejects an unknown plan wire id", () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const key = makeSignedKey(privateKey, {
      plan: "platinum",
      issued_at: now - 60,
      expires_at: now + 3600,
    });
    const res = verifyLicenseKey(key, pubSpkiB64, now);
    expect(res.ok).toBe(false);
  });

  it("rejects an unknown feature wire id", () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const key = makeSignedKey(privateKey, {
      plan: "community",
      extra_features: ["nonexistent_feature"],
      issued_at: now - 60,
      expires_at: now + 3600,
    });
    const res = verifyLicenseKey(key, pubSpkiB64, now);
    expect(res.ok).toBe(false);
  });

  it("refuses a clock-rollback before issuance", () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const issued = 1_770_000_000;
    const key = makeSignedKey(privateKey, {
      plan: "pro",
      issued_at: issued,
      expires_at: issued + 3600,
    });
    // now < issued_at → clock-rollback guard fires.
    const res = verifyLicenseKey(key, pubSpkiB64, issued - 1);
    expect(res).toEqual({ ok: false, error: "clock-rollback" });
    // Boundary: now == issued_at is accepted.
    expect(verifyLicenseKey(key, pubSpkiB64, issued).ok).toBe(true);
  });

  it("rejects a key with the wrong (legacy) magic", () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const payload = JSON.stringify({ plan: "pro", issued_at: now - 60, expires_at: now + 3600 });
    const sig = sign(null, Buffer.from(payload, "utf8"), privateKey);
    // Legacy RDM-LIC1 magic — no longer supported.
    const binary = Buffer.concat([Buffer.from("RDM-LIC1"), sig, Buffer.from(payload, "utf8")]);
    const res = verifyLicenseKey(binary.toString("base64"), pubSpkiB64, now);
    expect(res.ok).toBe(false);
  });

  it("rejects a plain RDM-PRO| pipe key (legacy, removed)", () => {
    const { publicKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const res = verifyLicenseKey("RDM-PRO|a@b.fr|cus_|sub_|1|2.sig", pubSpkiB64, 1_770_000_000);
    expect(res.ok).toBe(false);
  });
});
