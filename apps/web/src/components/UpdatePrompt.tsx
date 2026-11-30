import { useEffect, useRef, useState } from "react";
import { Workbox } from "workbox-window";
import { Trans } from "@lingui/react/macro";

const UPDATE_CHECK_MIN_INTERVAL_MS = 60_000;
const UPDATE_POLL_INTERVAL_MS = 10 * 60_000;

/**
 * PWA update prompt (ARCHITECTURE.md section 5 & 8.7):
 * - Registers `/sw.js` via `workbox-window`.
 * - Because Workbox uses `skipWaiting: true` + `clientsClaim: true`, a new
 *   deployment activates cleanly in the background so the next normal reload
 *   (F5 / Cmd+R) serves the new build immediately without a hard reload.
 * - Distinguishes an actual SW update (`hadControllerRef.current === true`)
 *   from a first-time install so active CAD sessions are never interrupted
 *   mid-task; instead, a non-intrusive toast offers an immediate reload.
 * - Re-checks `wb.update()` when the tab becomes visible or regains network.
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

    hadControllerRef.current = navigator.serviceWorker.controller !== null;
    const wb = new Workbox("/sw.js");
    wbRef.current = wb;

    const markUpdateAvailable = () => {
      setNeedRefresh(true);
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

    const checkForUpdate = (force = false) => {
      const now = Date.now();
      if (!force && now - lastCheckAtRef.current < UPDATE_CHECK_MIN_INTERVAL_MS) {
        return;
      }
      lastCheckAtRef.current = now;
      void wb.update().catch(() => undefined);
    };

    const onVisibilityChange = () => {
      if (document.visibilityState === "visible") {
        checkForUpdate(false);
      }
    };
    const onOnline = () => checkForUpdate(true);

    lastCheckAtRef.current = Date.now();
    void wb.register();

    document.addEventListener("visibilitychange", onVisibilityChange);
    window.addEventListener("online", onOnline);
    const intervalId = window.setInterval(() => checkForUpdate(true), UPDATE_POLL_INTERVAL_MS);

    return () => {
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
