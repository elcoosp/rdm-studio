import { useEffect, useRef, useState } from "react";
import { Workbox } from "workbox-window";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { toast } from "sonner";
import { BRAND } from "@rdm-studio/ui/brand";
import {
  desktopCheckUpdateManifest,
  desktopVerifyUpdateManifest,
  isDesktopLicenseRuntime,
  type DesktopVerifiedManifest,
} from "@/entitlements/desktopLicenseBridge";

const UPDATE_CHECK_MIN_INTERVAL_MS = 60_000;
const UPDATE_POLL_INTERVAL_MS = 10 * 60_000;

/**
 * PWA update prompt (ARCHITECTURE.md section 5 & 8.7):
 * - Registers `/sw.js` via `workbox-window` with `registerType: "prompt"`
 *   (no premature `skipWaiting: true` in `sw.js`, so active CAD sessions are
 *   never disrupted mid-task).
 * - Watches both `workbox-window`'s `waiting` event AND the underlying
 *   `ServiceWorkerRegistration` (`reg.waiting` + `updatefound`) so updates
 *   discovered >60 s after page load (`isExternal` in workbox-window) also
 *   surface the non-intrusive reload prompt reliably.
 */
export function UpdatePrompt() {
  const [needRefresh, setNeedRefresh] = useState(false);
  const userAcceptedReloadRef = useRef(false);
  const hadControllerRef = useRef(false);
  const lastCheckAtRef = useRef(0);
  const wbRef = useRef<Workbox | null>(null);

  useEffect(() => {
    if (!import.meta.env.PROD || !("serviceWorker" in navigator)) {
      return;
    }

    let disposed = false;
    hadControllerRef.current = navigator.serviceWorker.controller !== null;
    const wb = new Workbox("/sw.js");
    wbRef.current = wb;

    const markUpdateAvailable = () => {
      if (!disposed) {
        setNeedRefresh(true);
      }
    };

    wb.addEventListener("waiting", markUpdateAvailable);
    wb.addEventListener("controlling", () => {
      if (userAcceptedReloadRef.current) {
        window.location.reload();
        return;
      }
      if (hadControllerRef.current) {
        markUpdateAvailable();
      }
      hadControllerRef.current = true;
    });

    const attachRegistrationWatcher = (reg: ServiceWorkerRegistration | undefined) => {
      if (!reg || disposed) return;
      if (reg.waiting && navigator.serviceWorker.controller !== null) {
        markUpdateAvailable();
      }
      const onUpdateFound = () => {
        const installing = reg.installing;
        if (!installing) return;
        installing.addEventListener("statechange", () => {
          if (installing.state === "installed" && navigator.serviceWorker.controller !== null) {
            markUpdateAvailable();
          }
        });
      };
      reg.addEventListener("updatefound", onUpdateFound);
    };

    const checkForUpdate = (force = false) => {
      const now = Date.now();
      if (!force && now - lastCheckAtRef.current < UPDATE_CHECK_MIN_INTERVAL_MS) {
        return;
      }
      lastCheckAtRef.current = now;
      void wb
        .update()
        .catch(() => navigator.serviceWorker.getRegistration().then((reg) => reg?.update()))
        .catch(() => undefined);
    };

    const onVisibilityChange = () => {
      if (document.visibilityState === "visible") {
        checkForUpdate(false);
      }
    };
    const onOnline = () => checkForUpdate(true);

    lastCheckAtRef.current = Date.now();
    void wb
      .register()
      .then((reg) => attachRegistrationWatcher(reg))
      .catch(() => undefined);

    document.addEventListener("visibilitychange", onVisibilityChange);
    window.addEventListener("online", onOnline);
    const intervalId = window.setInterval(() => checkForUpdate(true), UPDATE_POLL_INTERVAL_MS);

    return () => {
      disposed = true;
      document.removeEventListener("visibilitychange", onVisibilityChange);
      window.removeEventListener("online", onOnline);
      window.clearInterval(intervalId);
      wbRef.current = null;
    };
  }, []);

  if (!needRefresh) {
    return null;
  }
  return (
    <div
      className="fixed right-4 bottom-20 z-50 flex max-w-sm items-center justify-between gap-3 rounded-panel border border-hairline bg-panel p-3 shadow-lg md:bottom-4"
      role="status"
      data-testid="update-prompt"
    >
      <span className="text-[13px] text-ink-secondary">
        <Trans>Une nouvelle version est disponible.</Trans>
      </span>
      <button
        type="button"
        className="rounded bg-accent px-3 py-1.5 text-[13px] text-white"
        onClick={async () => {
          userAcceptedReloadRef.current = true;
          const reg = await navigator.serviceWorker.getRegistration();
          if (reg?.waiting) {
            wbRef.current?.messageSkipWaiting();
            reg.waiting.postMessage({ type: "SKIP_WAITING" });
            return;
          }
          window.location.reload();
        }}
      >
        <Trans>Recharger</Trans>
      </button>
    </div>
  );
}

/**
 * Desktop auto-updater banner — surfaces the **verified** update manifest
 * metadata (version + artifact) and maps every verification fault
 * (downgrade / signature / wrong-platform / no-platform-artifact) to a
 * clean error state. The verification runs in Rust via
 * `desktop_verify_update_manifest` (never bypassing signature, platform-target
 * or SemVer downgrade checks); the banner only renders inside the Tauri
 * desktop shell.
 */
export function DesktopUpdateBanner({
  signedManifestB64,
  currentVersion,
}: {
  signedManifestB64?: string | null;
  currentVersion: string;
}): React.ReactElement | null {
  const [verified, setVerified] = useState<DesktopVerifiedManifest | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!isDesktopLicenseRuntime() || signedManifestB64 === null) {
      setVerified(null);
      setError(null);
      return;
    }
    let cancelled = false;
    const checkPromise =
      signedManifestB64 !== undefined
        ? desktopVerifyUpdateManifest(signedManifestB64, currentVersion)
        : desktopCheckUpdateManifest(currentVersion);
    void checkPromise
      .then((manifest) => {
        if (!cancelled) {
          setVerified(manifest);
          setError(null);
        }
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        const message = err instanceof Error ? err.message : String(err);
        setError(message);
        setVerified(null);
      });
    return () => {
      cancelled = true;
    };
  }, [signedManifestB64, currentVersion]);

  if (!isDesktopLicenseRuntime() || signedManifestB64 === null) return null;
  if (error !== null) {
    return (
      <div
        className="fixed right-4 bottom-20 z-50 flex max-w-sm flex-col gap-1 rounded-panel border border-warn-border bg-warn-bg p-3 text-[12px] text-warn-text shadow-lg md:bottom-4"
        role="alert"
        data-testid="desktop-update-error"
      >
        <span className="font-medium">{t`Mise à jour refusée`}</span>
        <span className="font-data text-[11px]">{error}</span>
      </div>
    );
  }
  if (verified === null) return null;
  return (
    <div
      className="fixed right-4 bottom-20 z-50 flex max-w-sm items-center justify-between gap-3 rounded-panel border border-hairline bg-panel p-3 shadow-lg md:bottom-4"
      role="status"
      data-testid="desktop-update-prompt"
    >
      <span className="text-[13px] text-ink-secondary">
        {t`${BRAND.name} ${verified.version} — ${verified.artifact_name}`}
      </span>
      <button
        type="button"
        className="rounded bg-accent px-3 py-1.5 text-[13px] text-white"
        onClick={() => toast.info(t`Téléchargement via le gestionnaire de mises à jour du système`)}
      >
        <Trans>Installer</Trans>
      </button>
    </div>
  );
}
