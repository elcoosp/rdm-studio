import { generateKeyPairSync, sign, type KeyObject } from "node:crypto";
import { beforeEach, describe, expect, it } from "vitest";
import { useLicenseStore, verifyCanonicalLicenseKey } from "./licenseStore";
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
describe("canonical Ed25519 license chain", () => {
  beforeEach(() => {
    useLicenseStore.getState().resetToFree();
  });
  it("accepts a valid Stripe-webhook-format Ed25519 key and activates Pro Branding", async () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const key = makeSignedKey(privateKey, "ing@bet-structure.fr", now - 60, now + 35 * 86400);
    const res = await useLicenseStore.getState().activateKey(key, pubSpkiB64, now);
    expect(res).toEqual({ ok: true });
    expect(useLicenseStore.getState().tier).toBe("pro");
    expect(useLicenseStore.getState().claims?.email).toBe("ing@bet-structure.fr");
  });
  it("rejects expired, tampered, and wrong-prefix keys", () => {
    const { publicKey, privateKey } = generateKeyPairSync("ed25519");
    const pubSpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
    const now = 1_770_000_000;
    const expired = makeSignedKey(privateKey, "ing@bet.fr", now - 40 * 86400, now - 10);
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
});
