#!/usr/bin/env node
/**
 * Mints a canonical `RDM-LIC2` licence key — the sole supported format (the
 * legacy `RDM-PRO|…` pipe key was removed). The wire layout is exactly
 * `rdm-desktop-core::license::sign_licence`:
 *
 *   `RDM-LIC2` magic (8 bytes) + 64-byte Ed25519 signature + JSON payload bytes
 *
 * The emitted key is the base64 of that binary blob so it is a single
 * pasteable string (the same key the web `verifyLicenseKey` and the desktop
 * `verify_licence_key` accept). The signature is over the exact JSON payload
 * bytes, so the payload must be canonical UTF-8 JSON.
 */
import { createPrivateKey, createPublicKey, generateKeyPairSync, sign } from "node:crypto";

const DEFAULT_TTL_DAYS = 35;
const MAGIC = Buffer.from("RDM-LIC2", "utf8");
const GRACE_PERIOD_DAYS = 7;

function loadOrCreateKeys() {
  const existingPriv = process.env.LICENSE_PRIVATE_KEY_B64?.trim();
  if (existingPriv) {
    const decoded = Buffer.from(existingPriv, "base64").toString("utf8").trim();
    const privateKey = decoded.startsWith("-----BEGIN")
      ? createPrivateKey({ key: decoded, format: "pem" })
      : createPrivateKey({
          key: Buffer.from(existingPriv, "base64"),
          format: "der",
          type: "pkcs8",
        });
    return { privateKey, publicKey: createPublicKey(privateKey) };
  }
  return generateKeyPairSync("ed25519");
}

/**
 * @typedef {Object} MintOptions
 * @property {string} plan - Plan tier wire id (`pro` | `team` | `enterprise_api` | `community`).
 * @property {string[]} [extraFeatures] - Additive feature wire ids on top of the plan matrix.
 * @property {number} [seats] - Seat count (informational; default 1).
 * @property {string|null} [firmName] - Firm display name (pre-fills the note title block).
 * @property {number} [gracePeriodDays] - Offline grace window in days (default 7).
 * @property {string|null} [machineHash] - Optional machine binding (SHA-256 of the host fingerprint).
 * @property {number} [ttlDays] - Licence validity in days (default 35).
 * @property {number} [issuedAtSeconds] - Issuance time (default now).
 */

/**
 * Mints a canonical RDM-LIC2 licence key.
 * @param {MintOptions} opts
 */
export function mintLicense(opts) {
  const plan = opts.plan;
  if (!plan) throw new Error("mintLicense: `plan` is required (pro | team | enterprise_api | community)");
  const { privateKey, publicKey } = loadOrCreateKeys();
  const issuedAt = opts.issuedAtSeconds ?? Math.floor(Date.now() / 1000);
  const ttlDays = opts.ttlDays ?? DEFAULT_TTL_DAYS;
  const expiresAt = issuedAt + Math.round(ttlDays * 86_400);
  const payload = {
    plan,
    extra_features: opts.extraFeatures ?? [],
    issued_at: issuedAt,
    expires_at: expiresAt,
    seats: opts.seats ?? 1,
    firm_name: opts.firmName ?? null,
    grace_period_days: opts.gracePeriodDays ?? GRACE_PERIOD_DAYS,
    machine_hash: opts.machineHash ?? null,
  };
  const payloadBytes = Buffer.from(JSON.stringify(payload), "utf8");
  const signature = sign(null, payloadBytes, privateKey);
  const binary = Buffer.concat([MAGIC, signature, payloadBytes]);
  const publicKeySpkiB64 = publicKey
    .export({ type: "spki", format: "der" })
    .toString("base64");
  const privateKeyPkcs8B64 = privateKey
    .export({ type: "pkcs8", format: "der" })
    .toString("base64");
  return {
    licenseKey: binary.toString("base64"),
    publicKeySpkiB64,
    privateKeyPkcs8B64,
    issuedAt,
    expiresAt,
  };
}

if (import.meta.url === "file://" + process.argv[1]) {
  const [, , planArg, emailArg, customerIdArg, subscriptionIdArg, daysArg] = process.argv;
  const plan = planArg || "pro";
  if (!["community", "pro", "team", "enterprise_api"].includes(plan)) {
    console.error("Usage: node scripts/mint-license.mjs [plan] [firmName] [seats] [ttlDays]");
    console.error("  plan: pro | team | enterprise_api | community (default pro)");
    process.exit(1);
  }
  const seats = customerIdArg ? Number(customerIdArg) : 1;
  const ttlDays = daysArg ? Number(daysArg) : DEFAULT_TTL_DAYS;
  const minted = mintLicense({
    plan,
    firmName: emailArg || null,
    seats: Number.isFinite(seats) ? seats : 1,
    ttlDays,
  });
  console.log(minted.licenseKey);
  console.error("VITE_LICENSE_PUBLIC_KEY_B64=" + minted.publicKeySpkiB64);
}
