/**
 * Desktop licence + auto-updater IPC bridge — the typed seam the
 * `EntitlementDrawer` + `UpdatePrompt` consult when running inside the Tauri
 * desktop shell. On the plain web build every call is a no-op (the web
 * verifier runs client-side).
 *
 * The bridge speaks the same `__TAURI_INTERNALS__.invoke(cmd, args)` structural
 * seam as `wasmBridge/engineTransport.ts` so the web bundle never imports the
 * desktop SDK — the shell exposes `desktop_machine_fingerprint` /
 * `desktop_activate_license` / `desktop_license_status` /
 * `desktop_verify_update_manifest` (apps/desktop/src-tauri/src/main.rs), wired
 * directly to `rdm_desktop_core::license` + `rdm_desktop_core::updates`, never
 * bypassing signature, platform-target or SemVer downgrade checks.
 */
import { isTauriRuntime, tauriInternals, type TauriInternals } from "@/wasmBridge/engineTransport";

/** The verified licence status returned by `desktop_license_status` /
 * `desktop_activate_license` (mirrors the Rust `LicenseStatusDto`). */
export interface DesktopLicenseStatus {
  plan: string;
  extra_features: readonly string[];
  issued_at: number;
  expires_at: number;
  seats: number;
  firm_name: string | null;
  grace_period_days: number;
  machine_hash: string | null;
  active: boolean;
  is_grace_period: boolean;
  days_remaining: number;
}

/** The verified update manifest returned by `desktop_verify_update_manifest`
 * (mirrors the Rust `VerifiedManifestDto`). */
export interface DesktopVerifiedManifest {
  version: string;
  notes: string;
  artifact_name: string;
  artifact_sha256: string;
  artifact_platform: string;
}

/** The fault shape the desktop commands reject with (mirrors `FaultDto`). */
export interface DesktopFault {
  kind: string;
  message: string;
}

function isFaultDto(value: unknown): value is DesktopFault {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { kind?: unknown }).kind === "string" &&
    typeof (value as { message?: unknown }).message === "string"
  );
}

async function invokeDesktop<T>(cmd: string, args: Record<string, unknown>): Promise<T> {
  const internals = tauriInternals();
  if (internals === null) {
    throw new Error(`desktop command ${cmd} called outside the Tauri runtime`);
  }
  try {
    return (await internals.invoke(cmd, args)) as T;
  } catch (raw) {
    if (isFaultDto(raw)) {
      const err = new Error(raw.message) as Error & { kind: string };
      err.kind = raw.kind;
      throw err;
    }
    throw raw instanceof Error ? raw : new Error(String(raw));
  }
}

/** Whether the desktop IPC bridge is available (Tauri webview only). */
export function isDesktopLicenseRuntime(): boolean {
  return isTauriRuntime();
}

/** Returns the running host's machine fingerprint (SHA-256 hex) so the
 * EntitlementDrawer can show a copyable binding id. Rejects outside Tauri. */
export async function desktopMachineFingerprint(): Promise<string> {
  const res = await invokeDesktop<{ fingerprint: string }>("desktop_machine_fingerprint", {});
  return res.fingerprint;
}

/**
 * Activates a canonical `RDM-LIC2` licence key (base64 of magic + signature +
 * JSON payload) through the desktop IPC — the signature, plan/feature id,
 * clock-rollback and machine-binding checks run in Rust (never bypassed).
 * Returns the verified status + grace snapshot. Rejects outside Tauri or on a
 * verification fault (the `Error.kind` carries the typed fault category).
 */
export async function desktopActivateLicense(
  licenceKeyB64: string,
  nowEpoch?: number,
): Promise<DesktopLicenseStatus> {
  const args: Record<string, unknown> = { licenceKeyB64 };
  if (nowEpoch !== undefined) args.nowEpoch = nowEpoch;
  return invokeDesktop<DesktopLicenseStatus>("desktop_activate_license", args);
}

/** Re-derives the licence status from an already-activated key (re-verifies on
 * every launch so a revoked-then-re-issued key is caught by the clock-rollback
 * guard). Rejects outside Tauri or on a verification fault. */
export async function desktopLicenseStatus(
  licenceKeyB64: string,
  nowEpoch?: number,
): Promise<DesktopLicenseStatus> {
  const args: Record<string, unknown> = { licenceKeyB64 };
  if (nowEpoch !== undefined) args.nowEpoch = nowEpoch;
  return invokeDesktop<DesktopLicenseStatus>("desktop_license_status", args);
}

/**
 * Verifies a signed update manifest through the desktop IPC **and** applies
 * the platform-target + SemVer downgrade gates against the running host before
 * the auto-updater stages anything. Returns the verified metadata on success;
 * rejects with a typed `Error.kind` (`update`) on a signature / downgrade /
 * wrong-platform / no-platform-artifact fault so the UI surfaces it cleanly.
 */
export async function desktopVerifyUpdateManifest(
  signedManifestB64: string,
  currentVersion: string,
): Promise<DesktopVerifiedManifest> {
  return invokeDesktop<DesktopVerifiedManifest>("desktop_verify_update_manifest", {
    signedManifestB64,
    currentVersion,
  });
}

/** Persisted local desktop settings returned by `desktop_get_settings` /
 * `desktop_set_updates_enabled` (mirrors Rust `DesktopSettings`). */
export interface DesktopLocalSettings {
  thread_count: number | null;
  memory_cap_mib: number | null;
  language: string;
  national_annex: string;
  firm_branding: {
    name: string;
    address: string;
    logo_file: string | null;
  } | null;
  updates_enabled: boolean;
}

/** Reads persisted local desktop settings (updates default OFF per M18.24). */
export async function desktopGetSettings(): Promise<DesktopLocalSettings> {
  return invokeDesktop<DesktopLocalSettings>("desktop_get_settings", {});
}

/** Toggles `DesktopSettings.updates_enabled` atomically on disk (M18.24 opt-in). */
export async function desktopSetUpdatesEnabled(enabled: boolean): Promise<DesktopLocalSettings> {
  return invokeDesktop<DesktopLocalSettings>("desktop_set_updates_enabled", { enabled });
}

/**
 * Checks for a staged signed update manifest under `<app_data_dir>/updates/latest.manifest`.
 * Returns `null` when updates are disabled (M18.24 default) or when no manifest is staged;
 * verifies Ed25519 signature + platform + SemVer in Rust before returning metadata.
 */
export async function desktopCheckUpdateManifest(
  currentVersion: string,
): Promise<DesktopVerifiedManifest | null> {
  return invokeDesktop<DesktopVerifiedManifest | null>("desktop_check_update_manifest", {
    currentVersion,
  });
}

/**
 * Imports a user-picked signed manifest file from Documents / Downloads / app-data,
 * verifies its Ed25519 signature + platform + SemVer before staging, and saves it
 * atomically under `<app_data_dir>/updates/latest.manifest`.
 */
export async function desktopStageUpdateManifestFile(
  path: string,
  currentVersion: string,
): Promise<DesktopVerifiedManifest> {
  return invokeDesktop<DesktopVerifiedManifest>("desktop_stage_update_manifest_file", {
    path,
    currentVersion,
  });
}

/** Re-export the structural Tauri internals type so callers don't reach into
 * the engine transport module directly. */
export type { TauriInternals };
