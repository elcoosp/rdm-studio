import { ed25519 } from "@noble/curves/ed25519.js";
import { create } from "zustand";
import { persist } from "zustand/middleware";

import {
  GRACE_PERIOD_DAYS,
  SECONDS_PER_DAY,
  parseFeatureId,
  parsePlanTierId,
  type FeatureId,
  type PlanTierId,
} from "@/entitlements/feature";

/**
 * The canonical `RDM-LIC2` licence key (the sole supported format — the
 * legacy `RDM-PRO|…` pipe key and the `RDM-LIC1` file format were removed).
 *
 * The wire shape is exactly the Rust `rdm-desktop-core::license` layout:
 * `RDM-LIC2` magic (8 bytes) + 64-byte Ed25519 signature + the JSON payload
 * bytes. The licence key a user pastes is the **base64** of those bytes so it
 * is a single copyable string; `verifyLicenseKey` decodes it back to the
 * binary layout and runs the same checks the desktop verifier does.
 */
export const LICENCE_MAGIC = "RDM-LIC2";
const MAGIC_BYTES = new TextEncoder().encode(LICENCE_MAGIC);
const ED25519_SIG_BYTES = 64;
const ED25519_RAW_BYTES = 32;

export type LicenseTier = PlanTierId;

/** The verified claims carried by a canonical `RDM-LIC2` licence key. */
export interface LicenseClaims {
  /** Granted plan tier (resolves to the capability matrix). */
  plan: PlanTierId;
  /** Additive feature wire ids on top of the plan matrix. */
  extraFeatures: readonly FeatureId[];
  /** Issuance time (UNIX epoch seconds). */
  issuedAt: number;
  /** Expiry time (UNIX epoch seconds). paid entitlements lapse after
   * `expiresAt + gracePeriodDays`. */
  expiresAt: number;
  /** Seat count (informational in the local-first model). */
  seats: number;
  /** Firm display name (pre-fills the note title block when set). */
  firmName: string;
  /** Offline grace window in days (defaults to the canonical 7). */
  gracePeriodDays: number;
  /** Optional machine binding (SHA-256 of the host fingerprint). */
  machineHash: string | null;
}

export interface LicenseState {
  tier: LicenseTier;
  licenseKey: string | null;
  claims: LicenseClaims | null;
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

/** Embedded vendor public keys accepted by shipped builds. Rotation-safe:
 * a new signing key can be issued while previously signed licences keep
 * verifying against the older key. Overridable per-activation for tests. */
const DEFAULT_LICENSE_PUBLIC_KEYS_B64 = [
  "MCowBQYDK2VwAyEAkU5eSaBMPMxrl05VM2zNf9IJQ2BGnyVhNoeyp00J/fY=",
  "MCowBQYDK2VwAyEAavRfMSfQhzMd/waD7Bv1o+/tSZV71iF8pWO5AM5OAn8=",
] as const;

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

/** The JSON payload shape carried by a canonical `RDM-LIC2` key. */
interface LicenseKeyPayload {
  plan: string;
  extra_features?: unknown;
  issued_at: number;
  expires_at: number;
  seats?: number;
  firm_name?: string | null;
  grace_period_days?: number;
  machine_hash?: string | null;
}

/** Parses + validates the canonical RDM-LIC2 payload (after signature
 * verification) into the typed {@link LicenseClaims}. Returns `null` when the
 * payload does not carry known plan/feature ids (mirrors the Rust verifier's
 * `BadPayload` rejection of unknown wire ids). */
function claimsFromPayload(payload: LicenseKeyPayload): LicenseClaims | null {
  const plan = parsePlanTierId(payload.plan);
  if (!plan) return null;
  const extraFeatures: FeatureId[] = [];
  if (Array.isArray(payload.extra_features)) {
    for (const id of payload.extra_features) {
      if (typeof id !== "string") return null;
      const feature = parseFeatureId(id);
      if (!feature) return null;
      extraFeatures.push(feature);
    }
  }
  if (
    !Number.isFinite(payload.issued_at) ||
    !Number.isFinite(payload.expires_at) ||
    payload.expires_at <= payload.issued_at
  ) {
    return null;
  }
  const seats = typeof payload.seats === "number" && payload.seats > 0 ? payload.seats : 1;
  const gracePeriodDays =
    typeof payload.grace_period_days === "number" && payload.grace_period_days >= 0
      ? payload.grace_period_days
      : GRACE_PERIOD_DAYS;
  const firmName = typeof payload.firm_name === "string" ? payload.firm_name : "";
  const machineHash = typeof payload.machine_hash === "string" ? payload.machine_hash : null;
  return {
    plan,
    extraFeatures,
    issuedAt: payload.issued_at,
    expiresAt: payload.expires_at,
    seats,
    firmName,
    gracePeriodDays,
    machineHash,
  };
}

export interface VerifyResult {
  ok: true;
  claims: LicenseClaims;
}
export interface VerifyError {
  ok: false;
  error: string;
}

/**
 * Verifies a canonical `RDM-LIC2` licence key against the embedded Ed25519
 * public key. The verification enforces, in order:
 *
 * 1. **Structure** — the key is the base64 of `RDM-LIC2` magic + 64-byte
 *    signature + JSON payload (mirrors `rdm-desktop-core::license`);
 * 2. **Ed25519 signature** over the payload bytes (foreign/tampered keys
 *    rejected);
 * 3. **Plan + feature wire ids** parse to known variants (an unknown id is
 *    a hard rejection, not a silent drop — mirrors the Rust verifier);
 * 4. **Clock-rollback guard** — `nowSeconds` must be `>= issued_at`.
 *
 * Expiry + grace are resolved by the caller via {@link licenseGraceState}; this
 * function only checks structure, signature, plan/feature ids and the clock
 * guard (matching the Rust verifier's split responsibility).
 */
export function verifyLicenseKey(
  key: string,
  overridePublicKeyB64?: string,
  nowSeconds: number = Math.floor(Date.now() / 1000),
): VerifyResult | VerifyError {
  const trimmed = key.trim();
  let bytes: Uint8Array;
  try {
    bytes = base64ToBytes(trimmed);
  } catch {
    return { ok: false, error: "invalid-format" };
  }
  const magicLen = MAGIC_BYTES.length;
  if (bytes.length < magicLen + ED25519_SIG_BYTES) {
    return { ok: false, error: "invalid-format" };
  }
  for (let i = 0; i < magicLen; i += 1) {
    if (bytes[i] !== MAGIC_BYTES[i]) return { ok: false, error: "invalid-magic" };
  }
  const signature = bytes.slice(magicLen, magicLen + ED25519_SIG_BYTES);
  if (signature.length !== ED25519_SIG_BYTES) {
    return { ok: false, error: "invalid-signature" };
  }
  const payloadBytes = bytes.slice(magicLen + ED25519_SIG_BYTES);
  const envKey = import.meta.env?.VITE_LICENSE_PUBLIC_KEY_B64;
  let candidateKeysB64: readonly string[];
  if (overridePublicKeyB64 !== undefined) {
    candidateKeysB64 = [overridePublicKeyB64];
  } else if (typeof envKey === "string") {
    candidateKeysB64 = [envKey];
  } else {
    candidateKeysB64 = DEFAULT_LICENSE_PUBLIC_KEYS_B64;
  }
  let recognizedKey = false;
  let valid = false;
  for (const candidateB64 of candidateKeysB64) {
    const pubBytes = extractRawEd25519PublicKey(candidateB64);
    if (!pubBytes) continue;
    recognizedKey = true;
    try {
      if (ed25519.verify(signature, payloadBytes, pubBytes)) {
        valid = true;
        break;
      }
    } catch {
      // Try the next trusted vendor key.
    }
  }
  if (!recognizedKey) return { ok: false, error: "invalid-public-key" };
  if (!valid) return { ok: false, error: "invalid-signature" };
  let payloadJson: LicenseKeyPayload;
  try {
    payloadJson = JSON.parse(new TextDecoder().decode(payloadBytes)) as LicenseKeyPayload;
  } catch {
    return { ok: false, error: "invalid-payload" };
  }
  const claims = claimsFromPayload(payloadJson);
  if (!claims) return { ok: false, error: "invalid-claims" };
  // Clock-rollback guard: `now` must not be earlier than issuance.
  if (nowSeconds < claims.issuedAt) return { ok: false, error: "clock-rollback" };
  return { ok: true, claims };
}

export interface LicenseGraceState {
  active: boolean;
  isGracePeriod: boolean;
  daysRemaining: number;
}

export function licenseGraceState(
  claims: LicenseClaims | null,
  nowSeconds: number = Math.floor(Date.now() / 1000),
): LicenseGraceState {
  if (!claims) {
    return { active: true, isGracePeriod: false, daysRemaining: Number.POSITIVE_INFINITY };
  }
  const graceDays = claims.gracePeriodDays > 0 ? claims.gracePeriodDays : GRACE_PERIOD_DAYS;
  const graceEnd = claims.expiresAt + graceDays * SECONDS_PER_DAY;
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
      firmName: "",
      engineerName: "",
      checkerName: "",
      firmLogoDataUrl: null,
      activateKey: async (key, overridePublicKeyB64, nowSeconds) => {
        const res = verifyLicenseKey(key, overridePublicKeyB64, nowSeconds);
        if (!res.ok) return { ok: false, error: res.error };
        const { claims } = res;
        // A lapsed key (past its grace window) collapses to Community; the
        // store still keeps the key + claims so the UI can surface the
        // expiry. The entitlements hook recomputes `active` from the grace
        // state on every render.
        const grace = licenseGraceState(claims, nowSeconds);
        const tier = grace.active ? claims.plan : "community";
        set({
          tier,
          licenseKey: key.trim(),
          claims,
          firmName: claims.firmName,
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
        }),
    }),
    { name: "rdm-license" },
  ),
);
