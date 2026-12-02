#!/usr/bin/env node
import { createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";
const DEFAULT_TTL_DAYS = 35;
function loadOrCreateKeys() {
  const existingPriv = process.env.LICENSE_PRIVATE_KEY_B64?.trim();
  if (existingPriv) {
    const decoded = Buffer.from(existingPriv, "base64").toString("utf8").trim();
    const privateKey = decoded.startsWith("-----BEGIN") ? createPrivateKey({ key: decoded, format: "pem" }) : createPrivateKey({ key: Buffer.from(existingPriv, "base64"), format: "der", type: "pkcs8" });
    return { privateKey, publicKey: createPublicKey(privateKey) };
  }
  return generateKeyPairSync("ed25519");
}
export function mintCanonicalLicense({ email, customerId, subscriptionId, ttlDays = DEFAULT_TTL_DAYS, issuedAtSeconds = Math.floor(Date.now() / 1000) }) {
  const { privateKey, publicKey } = loadOrCreateKeys();
  const expiresAt = issuedAtSeconds + Math.round(ttlDays * 86400);
  const payload = ["RDM-PRO", email, customerId, subscriptionId, issuedAtSeconds, expiresAt].join("|");
  const signatureB64 = sign(null, Buffer.from(payload, "utf8"), privateKey).toString("base64");
  const publicKeySpkiB64 = publicKey.export({ type: "spki", format: "der" }).toString("base64");
  const privateKeyPkcs8B64 = privateKey.export({ type: "pkcs8", format: "der" }).toString("base64");
  return { licenseKey: payload + "." + signatureB64, publicKeySpkiB64, privateKeyPkcs8B64, issuedAt: issuedAtSeconds, expiresAt };
}
if (import.meta.url === "file://" + process.argv[1]) {
  const [, , email, customerId = "cus_manual", subscriptionId = "sub_manual", daysArg] = process.argv;
  if (!email) { console.error("Usage: node scripts/mint-license.mjs <email> [customerId] [subscriptionId] [ttlDays]"); process.exit(1); }
  const minted = mintCanonicalLicense({ email, customerId, subscriptionId, ttlDays: daysArg ? Number(daysArg) : DEFAULT_TTL_DAYS });
  console.log(minted.licenseKey);
  console.error("VITE_LICENSE_PUBLIC_KEY_B64=" + minted.publicKeySpkiB64);
}