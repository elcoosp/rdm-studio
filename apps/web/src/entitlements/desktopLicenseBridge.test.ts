import { afterEach, beforeEach, describe, expect, it } from "vitest";
import {
  desktopActivateLicense,
  desktopLicenseStatus,
  desktopMachineFingerprint,
  desktopCheckUpdateManifest,
  desktopGetSettings,
  desktopSetUpdatesEnabled,
  desktopStageUpdateManifestFile,
  desktopVerifyUpdateManifest,
  isDesktopLicenseRuntime,
} from "./desktopLicenseBridge";

/** Scriptable fake of `window.__TAURI_INTERNALS__` (mirrors the engine
 * transport test harness). */
function fakeInternals(responder: (cmd: string, args: Record<string, unknown>) => unknown): {
  invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
} {
  return {
    invoke: (cmd: string, args?: Record<string, unknown>) => {
      const outcome = responder(cmd, args ?? {});
      if (outcome instanceof Error) return Promise.reject(outcome);
      // A `{kind, message}` object models the Tauri error lane (the command
      // rejected with a serialized FaultDto); the bridge maps it to a typed
      // Error. Anything else is the success lane.
      if (
        typeof outcome === "object" &&
        outcome !== null &&
        typeof (outcome as { kind?: unknown }).kind === "string" &&
        typeof (outcome as { message?: unknown }).message === "string"
      ) {
        return Promise.reject(outcome);
      }
      return Promise.resolve(outcome);
    },
  };
}

function setInternals(internals: unknown): void {
  (globalThis as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ = internals;
}

function clearInternals(): void {
  delete (globalThis as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
}

describe("desktop licence + update IPC bridge", () => {
  beforeEach(() => {
    clearInternals();
  });
  afterEach(() => {
    clearInternals();
  });

  it("isDesktopLicenseRuntime reflects the Tauri internals presence", () => {
    expect(isDesktopLicenseRuntime()).toBe(false);
    setInternals(fakeInternals(() => null));
    expect(isDesktopLicenseRuntime()).toBe(true);
  });

  it("rejects when called outside the Tauri runtime", async () => {
    await expect(desktopMachineFingerprint()).rejects.toThrow(
      /desktop command .* called outside the Tauri runtime/,
    );
  });

  it("returns the host fingerprint from desktop_machine_fingerprint", async () => {
    setInternals(
      fakeInternals((cmd) => {
        expect(cmd).toBe("desktop_machine_fingerprint");
        return { fingerprint: "deadbeef".repeat(8) };
      }),
    );
    const fp = await desktopMachineFingerprint();
    expect(fp).toBe("deadbeef".repeat(8));
  });

  it("activates a licence through desktop_activate_license and returns the status", async () => {
    setInternals(
      fakeInternals((cmd, args) => {
        expect(cmd).toBe("desktop_activate_license");
        expect(args).toMatchObject({ licenceKeyB64: "UkRNLUxJQzI=", nowEpoch: 1_700_000_001 });
        return {
          plan: "pro",
          extra_features: ["fire_design_ec3"],
          issued_at: 1_700_000_000,
          expires_at: 1_700_000_000 + 35 * 86_400,
          seats: 1,
          firm_name: "BET SA",
          grace_period_days: 7,
          machine_hash: null,
          active: true,
          is_grace_period: false,
          days_remaining: 35,
        };
      }),
    );
    const status = await desktopActivateLicense("UkRNLUxJQzI=", 1_700_000_001);
    expect(status.plan).toBe("pro");
    expect(status.extra_features).toEqual(["fire_design_ec3"]);
    expect(status.active).toBe(true);
  });

  it("maps a desktop fault rejection to a typed Error with .kind", async () => {
    setInternals(fakeInternals(() => ({ kind: "license", message: "clock rollback refused" })));
    await expect(desktopActivateLicense("UkRNLUxJQzI=", 1_700_000_001)).rejects.toThrow(
      /clock rollback refused/,
    );
    try {
      await desktopActivateLicense("UkRNLUxJQzI=", 1_700_000_001);
    } catch (err) {
      expect((err as Error & { kind?: string }).kind).toBe("license");
    }
  });

  it("re-verifies an activated key through desktop_license_status", async () => {
    setInternals(
      fakeInternals((cmd) => {
        expect(cmd).toBe("desktop_license_status");
        return {
          plan: "team",
          extra_features: [],
          issued_at: 1,
          expires_at: 2,
          seats: 3,
          firm_name: null,
          grace_period_days: 7,
          machine_hash: null,
          active: true,
          is_grace_period: false,
          days_remaining: 1,
        };
      }),
    );
    const status = await desktopLicenseStatus("UkRNLUxJQzI=");
    expect(status.plan).toBe("team");
    expect(status.seats).toBe(3);
  });

  it("verifies an update manifest through desktop_verify_update_manifest", async () => {
    setInternals(
      fakeInternals((cmd, args) => {
        expect(cmd).toBe("desktop_verify_update_manifest");
        expect(args).toMatchObject({ signedManifestB64: "UkRNLVVQRDE=", currentVersion: "3.0.0" });
        return {
          version: "3.1.0",
          notes: "Release",
          artifact_name: "rdm-studio_3.1.0_amd64.AppImage",
          artifact_sha256: "abc123",
          artifact_platform: "linux-x86_64",
        };
      }),
    );
    const manifest = await desktopVerifyUpdateManifest("UkRNLVVQRDE=", "3.0.0");
    expect(manifest.version).toBe("3.1.0");
    expect(manifest.artifact_platform).toBe("linux-x86_64");
  });

  it("surfaces a downgrade fault cleanly", async () => {
    setInternals(
      fakeInternals(() => ({
        kind: "update",
        message: "update version 2.0.0 is not greater than the running version 3.0.0",
      })),
    );
    await expect(desktopVerifyUpdateManifest("UkRNLVVQRDE=", "3.0.0")).rejects.toThrow(
      /downgrade refused|not greater than the running version/,
    );
    try {
      await desktopVerifyUpdateManifest("UkRNLVVQRDE=", "3.0.0");
    } catch (err) {
      expect((err as Error & { kind?: string }).kind).toBe("update");
    }
  });

  it("surfaces a wrong-platform fault cleanly", async () => {
    setInternals(
      fakeInternals(() => ({
        kind: "update",
        message:
          "artifact x targets platform windows-x86_64 but the running host is linux-x86_64 — refusing cross-platform install",
      })),
    );
    await expect(desktopVerifyUpdateManifest("UkRNLVVQRDE=", "3.0.0")).rejects.toThrow(
      /cross-platform install/,
    );
  });

  it("surfaces a signature fault cleanly", async () => {
    setInternals(
      fakeInternals(() => ({
        kind: "update",
        message: "update manifest signature verification failed (tampered or foreign bundle)",
      })),
    );
    await expect(desktopVerifyUpdateManifest("UkRNLVVQRDE=", "3.0.0")).rejects.toThrow(
      /signature verification failed/,
    );
  });

  it("checks staged update manifest via desktop_check_update_manifest (null when disabled/absent)", async () => {
    setInternals(
      fakeInternals((cmd, args) => {
        expect(cmd).toBe("desktop_check_update_manifest");
        expect(args).toMatchObject({ currentVersion: "3.0.0" });
        return null;
      }),
    );
    expect(await desktopCheckUpdateManifest("3.0.0")).toBeNull();
  });

  it("stages and verifies a picked manifest file via desktop_stage_update_manifest_file", async () => {
    setInternals(
      fakeInternals((cmd, args) => {
        expect(cmd).toBe("desktop_stage_update_manifest_file");
        expect(args).toMatchObject({
          path: "/Users/test/Downloads/latest.manifest",
          currentVersion: "3.0.0",
        });
        return {
          version: "3.2.0",
          notes: "Security release",
          artifact_name: "rdm-studio_3.2.0.dmg",
          artifact_sha256: "deadbeef",
          artifact_platform: "darwin-aarch64",
        };
      }),
    );
    const verified = await desktopStageUpdateManifestFile(
      "/Users/test/Downloads/latest.manifest",
      "3.0.0",
    );
    expect(verified.version).toBe("3.2.0");
    expect(verified.artifact_platform).toBe("darwin-aarch64");
  });

  it("reads and toggles desktop settings via desktop_get_settings and desktop_set_updates_enabled", async () => {
    setInternals(
      fakeInternals((cmd, args) => {
        if (cmd === "desktop_get_settings") {
          return {
            thread_count: null,
            memory_cap_mib: null,
            language: "fr",
            national_annex: "FR",
            firm_branding: null,
            updates_enabled: false,
          };
        }
        expect(cmd).toBe("desktop_set_updates_enabled");
        expect(args).toMatchObject({ enabled: true });
        return {
          thread_count: null,
          memory_cap_mib: null,
          language: "fr",
          national_annex: "FR",
          firm_branding: null,
          updates_enabled: true,
        };
      }),
    );
    expect((await desktopGetSettings()).updates_enabled).toBe(false);
    expect((await desktopSetUpdatesEnabled(true)).updates_enabled).toBe(true);
  });
});
