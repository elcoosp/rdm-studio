import { ed25519 } from "@noble/curves/ed25519.js";
import { create } from "zustand";
import { persist } from "zustand/middleware";

import {
  GRACE_PERIOD_DAYS,
  SECONDS_PER_DAY,
  type FeatureId,
  type PlanTierId,
} from "@/entitlements/feature";

export type LicenseTier = PlanTierId;

export interface ParsedLicenseClaims {
  email: string;
  customerId: string;
  subscriptionId: string;
  issuedAt: number;
  expiresAt: number;
}

export interface LicenseState {
  tier: LicenseTier;
  licenseKey: string | null;
  claims: ParsedLicenseClaims | null;
  extraFeatures: readonly FeatureId[];
  firmName: string;
  engineerName: string;
  checkerName: string;
  firmLogoDataUrl: string | null;
  activateKey: (
    key: string,
    overridePublicKeyB64?: string,
    nowSeconds?: number,
  ) => Promise<{ ok: boolean; error?: string }>;
  resetToFree: () => void;
}

const DEFAULT_LICENSE_PUBLIC_KEY_B64 =
  "MCowBQYDK2VwAyEAkU5eSaBMPMxrl05VM2zNf9IJQ2BGnyVhNoeyp00J/fY=";
const LICENSE_PREFIX = "RDM-PRO|";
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

export function parseCanonicalLicensePayload(payload: string): ParsedLicenseClaims | null {
  if (!payload.startsWith(LICENSE_PREFIX)) return null;
  const parts = payload.split("|");
  if (parts.length !== 6) return null;
  const [, email, customerId, subscriptionId, issuedStr, expiresStr] = parts as [
    string,
    string,
    string,
    string,
    string,
    string,
  ];
  const issuedAt = Number(issuedStr);
  const expiresAt = Number(expiresStr);
  if (!email || !customerId || !subscriptionId) return null;
  if (!Number.isFinite(issuedAt) || !Number.isFinite(expiresAt) || expiresAt <= issuedAt)
    return null;
  return { email, customerId, subscriptionId, issuedAt, expiresAt };
}

export function verifyCanonicalLicenseKey(
  key: string,
  overridePublicKeyB64?: string,
  nowSeconds: number = Math.floor(Date.now() / 1000),
): { ok: true; claims: ParsedLicenseClaims } | { ok: false; error: string } {
  const trimmed = key.trim();
  const dotIdx = trimmed.lastIndexOf(".");
  if (dotIdx <= 0 || dotIdx === trimmed.length - 1) return { ok: false, error: "invalid-format" };
  const payload = trimmed.slice(0, dotIdx);
  const signatureB64 = trimmed.slice(dotIdx + 1);
  if (!payload.startsWith(LICENSE_PREFIX)) return { ok: false, error: "invalid-prefix" };
  const claims = parseCanonicalLicensePayload(payload);
  if (!claims) return { ok: false, error: "invalid-claims" };
  if (claims.expiresAt <= nowSeconds) return { ok: false, error: "license-expired" };
  const envKey = import.meta.env?.VITE_LICENSE_PUBLIC_KEY_B64;
  const configuredB64 =
    overridePublicKeyB64 ?? (typeof envKey === "string" ? envKey : DEFAULT_LICENSE_PUBLIC_KEY_B64);
  const pubBytes = extractRawEd25519PublicKey(configuredB64);
  if (!pubBytes) return { ok: false, error: "invalid-public-key" };
  try {
    const sigBytes = base64ToBytes(signatureB64);
    if (sigBytes.length !== ED25519_SIG_BYTES) return { ok: false, error: "invalid-signature" };
    const valid = ed25519.verify(sigBytes, new TextEncoder().encode(payload), pubBytes);
    return valid ? { ok: true, claims } : { ok: false, error: "invalid-signature" };
  } catch {
    return { ok: false, error: "invalid-signature" };
  }
}

export interface LicenseGraceState {
  active: boolean;
  isGracePeriod: boolean;
  daysRemaining: number;
}

export function licenseGraceState(
  claims: ParsedLicenseClaims | null,
  nowSeconds: number = Math.floor(Date.now() / 1000),
): LicenseGraceState {
  if (!claims) {
    return { active: true, isGracePeriod: false, daysRemaining: Number.POSITIVE_INFINITY };
  }
  const graceEnd = claims.expiresAt + GRACE_PERIOD_DAYS * SECONDS_PER_DAY;
  if (nowSeconds <= claims.expiresAt) {
    const daysRemaining = Math.max(0, Math.ceil((graceEnd - nowSeconds) / SECONDS_PER_DAY));
    return { active: true, isGracePeriod: false, daysRemaining };
  }
  if (nowSeconds <= graceEnd) {
    const daysRemaining = Math.max(1, Math.ceil((graceEnd - nowSeconds) / SECONDS_PER_DAY));
    return { active: true, isGracePeriod: true, daysRemaining };
  }
  return { active: false, isGracePeriod: false, daysRemaining: 0 };
}

export const useLicenseStore = create<LicenseState>()(
  persist(
    (set) => ({
      tier: "community",
      licenseKey: null,
      claims: null,
      extraFeatures: [],
      firmName: "",
      engineerName: "",
      checkerName: "",
      firmLogoDataUrl: null,
      activateKey: async (key, overridePublicKeyB64, nowSeconds) => {
        const res = verifyCanonicalLicenseKey(key, overridePublicKeyB64, nowSeconds);
        if (!res.ok) return { ok: false, error: res.error };
        set({ tier: "pro", licenseKey: key.trim(), claims: res.claims });
        return { ok: true };
      },
      resetToFree: () =>
        set({
          tier: "community",
          licenseKey: null,
          claims: null,
          extraFeatures: [],
          firmName: "",
          engineerName: "",
          checkerName: "",
          firmLogoDataUrl: null,
        }),
    }),
    { name: "rdm-license" },
  ),
);
