import { ed25519 } from "@noble/curves/ed25519.js";
import { create } from "zustand";
import { persist } from "zustand/middleware";
import type { FeatureId, PlanTierId } from "@/entitlements/feature";
import {
  GRACE_PERIOD_DAYS,
  SECONDS_PER_DAY,
  parseFeatureId,
  parsePlanTierId,
} from "@/entitlements/feature";

/**
 * The active plan tier. `community` is the open-core floor (full RDM 7 engine
 * parity, zero crippleware); the paid tiers unlock the `FeatureId` matrix.
 *
 * `LicenseTier` is kept as an alias so existing consumers compile unchanged.
 */
export type PlanTier = PlanTierId;
export type LicenseTier = PlanTierId;

/** Claims carried by a verified licence key (v1 `RDM-PRO` or v2 `RDM2`). */
export interface ParsedLicenseClaims {
  email: string;
  customerId: string;
  subscriptionId: string;
  issuedAt: number;
  expiresAt: number;
  /** Granted plan (v1 keys map to `pro`). */
  plan: PlanTierId;
  /** Seat count (informational in the local-first model). */
  seats: number;
  /** Firm display name (`null` for v1 / unbranded licences). */
  firmName: string | null;
  /** Additive features on top of `plan` (a-la-carte grants). */
  extraFeatures: FeatureId[];
}

export interface LicenseState {
  tier: LicenseTier;
  licenseKey: string | null;
  claims: ParsedLicenseClaims | null;
  firmName: string;
  engineerName: string;
  checkerName: string;
  firmLogoDataUrl: string | null;
  seats: number;
  extraFeatures: FeatureId[];
  activateKey: (
    key: string,
    overridePublicKeyB64?: string,
    nowSeconds?: number,
  ) => Promise<{ ok: boolean; error?: string }>;
  resetToFree: () => void;
}

const DEFAULT_LICENSE_PUBLIC_KEY_B64 =
  "MCowBQYDK2VwAyEAkU5eSaBMPMxrl05VM2zNf9IJQ2BGnyVhNoeyp00J/fY=";
const V1_PREFIX = "RDM-PRO";
const V2_PREFIX = "RDM2";
const ED25519_RAW_BYTES = 32;
const ED25519_SIG_BYTES = 64;

function base64ToBytes(b64: string): Uint8Array {
  const normalized = b64.trim().replace(/-/g, "+").replace(/_/g, "/");
  const padded = normalized.padEnd(Math.ceil(normalized.length / 4) * 4, "=");
  const binary = atob(padded);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i !== binary.length; i += 1) out[i] = binary.charCodeAt(i);
  return out;
}

function extractRawEd25519PublicKey(keyB64: string): Uint8Array | null {
  try {
    const decoded = base64ToBytes(keyB64);
    if (decoded.length === ED25519_RAW_BYTES) return decoded;
    if (decoded.length === 44) return decoded.slice(12);
    return null;
  } catch {
    return null;
  }
}

/** Parses the comma-separated `extra_features` field of a v2 key (`null` on an unknown id). */
function parseExtraFeatures(csv: string): FeatureId[] | null {
  if (csv.length === 0) return [];
  const out: FeatureId[] = [];
  for (const raw of csv.split(",")) {
    const id = parseFeatureId(raw.trim());
    if (!id) return null;
    out.push(id);
  }
  return out;
}

/** Parses a v1 `RDM-PRO|email|customer|sub|issuedAt|expiresAt` payload (6 fields → `pro`). */
export function parseCanonicalLicensePayload(payload: string): ParsedLicenseClaims | null {
  const parts = payload.split("|");
  if (parts.length !== 6) return null;
  if (parts[0] !== V1_PREFIX) return null;
  const email = parts[1];
  const customerId = parts[2];
  const subscriptionId = parts[3];
  if (!email || !customerId || !subscriptionId) return null;
  const issuedAt = Number(parts[4]);
  const expiresAt = Number(parts[5]);
  if (!Number.isFinite(issuedAt) || !Number.isFinite(expiresAt) || expiresAt <= issuedAt) {
    return null;
  }
  return {
    email,
    customerId,
    subscriptionId,
    issuedAt,
    expiresAt,
    plan: "pro",
    seats: 1,
    firmName: null,
    extraFeatures: [],
  };
}

/** Parses a v2 `RDM2|email|customer|sub|plan|issuedAt|expiresAt|seats|firmName|extra` payload. */
function parseV2Claims(payload: string): ParsedLicenseClaims | null {
  const parts = payload.split("|");
  if (parts.length !== 10) return null;
  if (parts[0] !== V2_PREFIX) return null;
  const email = parts[1];
  const customerId = parts[2];
  const subscriptionId = parts[3];
  if (!email || !customerId || !subscriptionId) return null;
  const plan = parsePlanTierId(parts[4] || "");
  if (!plan) return null;
  const issuedAt = Number(parts[5]);
  const expiresAt = Number(parts[6]);
  if (!Number.isFinite(issuedAt) || !Number.isFinite(expiresAt) || expiresAt <= issuedAt) {
    return null;
  }
  const seatsRaw = Number(parts[7]);
  const seats = Number.isFinite(seatsRaw) && seatsRaw > 0 ? Math.floor(seatsRaw) : 1;
  const extraFeatures = parseExtraFeatures(parts[9] || "");
  if (!extraFeatures) return null;
  const firmRaw = parts[8] || "";
  return {
    email,
    customerId,
    subscriptionId,
    issuedAt,
    expiresAt,
    plan,
    seats,
    firmName: firmRaw.length > 0 ? firmRaw : null,
    extraFeatures,
  };
}

export type LicenseVerifyResult =
  | { ok: true; claims: ParsedLicenseClaims }
  | { ok: false; error: string };

/**
 * Verifies a v1 `RDM-PRO` or v2 `RDM2` licence key against the embedded
 * Ed25519 public key (base64 signature over the exact payload bytes before the
 * `.` separator — the canonical encoding the Stripe webhook mints).
 *
 * Expiry is soft: a key inside its 7-day offline grace window still verifies
 * (the caller resolves grace via {@link licenseGraceState}); a key past the
 * grace window is rejected as `license-expired`. Tampered or foreign-signed
 * keys are rejected outright.
 */
export function verifyCanonicalLicenseKey(
  key: string,
  overridePublicKeyB64?: string,
  nowSeconds: number = Math.floor(Date.now() / 1000),
): LicenseVerifyResult {
  const trimmed = key.trim();
  const dotIdx = trimmed.lastIndexOf(".");
  if (dotIdx <= 0 || dotIdx === trimmed.length - 1) {
    return { ok: false, error: "invalid-format" };
  }
  const payload = trimmed.slice(0, dotIdx);
  const signatureB64 = trimmed.slice(dotIdx + 1);
  const isV2 = payload.startsWith(V2_PREFIX);
  const isV1 = payload.startsWith(V1_PREFIX);
  if (!isV1 && !isV2) return { ok: false, error: "invalid-prefix" };
  const claims = isV2 ? parseV2Claims(payload) : parseCanonicalLicensePayload(payload);
  if (!claims) return { ok: false, error: "invalid-claims" };
  // 7-day offline grace: reject only once the grace window has elapsed.
  const graceEnd = claims.expiresAt + GRACE_PERIOD_DAYS * SECONDS_PER_DAY;
  if (nowSeconds > graceEnd) return { ok: false, error: "license-expired" };
  const configuredB64 =
    overridePublicKeyB64 ??
    (import.meta.env?.VITE_LICENSE_PUBLIC_KEY_B64 as string | undefined) ??
    DEFAULT_LICENSE_PUBLIC_KEY_B64;
  const pubBytes = extractRawEd25519PublicKey(configuredB64);
  if (!pubBytes) return { ok: false, error: "invalid-public-key" };
  try {
    const sigBytes = base64ToBytes(signatureB64);
    if (sigBytes.length !== ED25519_SIG_BYTES) {
      return { ok: false, error: "invalid-signature" };
    }
    const valid = ed25519.verify(sigBytes, new TextEncoder().encode(payload), pubBytes);
    return valid ? { ok: true, claims } : { ok: false, error: "invalid-signature" };
  } catch {
    return { ok: false, error: "invalid-signature" };
  }
}

/**
 * Resolves the grace state of a licence at `nowSeconds` — the read model the
 * `useEntitlement` hook consults. `null` claims yield the never-expiring
 * Community floor.
 */
export function licenseGraceState(
  claims: ParsedLicenseClaims | null,
  nowSeconds: number,
): { isGracePeriod: boolean; daysRemaining: number; active: boolean } {
  if (!claims) {
    return { isGracePeriod: false, daysRemaining: Number.POSITIVE_INFINITY, active: true };
  }
  const graceEnd = claims.expiresAt + GRACE_PERIOD_DAYS * SECONDS_PER_DAY;
  if (nowSeconds > graceEnd) {
    return { isGracePeriod: false, daysRemaining: 0, active: false };
  }
  if (nowSeconds > claims.expiresAt) {
    const days = Math.ceil((graceEnd - nowSeconds) / SECONDS_PER_DAY);
    return { isGracePeriod: true, daysRemaining: days > 0 ? days : 0, active: true };
  }
  const days = Math.ceil((claims.expiresAt - nowSeconds) / SECONDS_PER_DAY);
  return { isGracePeriod: false, daysRemaining: days > 0 ? days : 0, active: true };
}

export const useLicenseStore = create<LicenseState>()(
  persist(
    (set) => ({
      tier: "community",
      licenseKey: null,
      claims: null,
      firmName: "",
      engineerName: "",
      checkerName: "",
      firmLogoDataUrl: null,
      seats: 1,
      extraFeatures: [],
      activateKey: async (key, overridePublicKeyB64, nowSeconds) => {
        const res = verifyCanonicalLicenseKey(key, overridePublicKeyB64, nowSeconds);
        if (!res.ok) return { ok: false, error: res.error };
        const claims = res.claims;
        set({
          tier: claims.plan,
          licenseKey: key.trim(),
          claims,
          seats: claims.seats,
          extraFeatures: claims.extraFeatures,
        });
        return { ok: true };
      },
      resetToFree: () =>
        set({
          tier: "community",
          licenseKey: null,
          claims: null,
          firmName: "",
          engineerName: "",
          checkerName: "",
          firmLogoDataUrl: null,
          seats: 1,
          extraFeatures: [],
        }),
    }),
    { name: "rdm-license" },
  ),
);
