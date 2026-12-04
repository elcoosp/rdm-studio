// apps/web/src/components/BetaFeedbackBar.tsx — M24 high-visibility BET banner
// (docs/plans/rdmrec.md, subsystem 6).
//
// A slim 28px dismissible banner rendered ONLY while the same-origin beta
// relay gate is open (`isBetaTelemetryEnabled()`): standard production and
// Tauri desktop never see it. One-click opt-out
// (localStorage["rdm-telemetry-optout"] = "1") and a direct jump to the
// RDM7 discrepancy report live right in the strip.
import { useEffect, useState, type ReactNode } from "react";
import { Trans, useLingui } from "@lingui/react/macro";
import { Megaphone, X } from "lucide-react";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { isBetaTelemetryEnabled } from "@/lib/betaTelemetryRelay";
import { setTelemetryOptOut, trackProductEvent } from "@/lib/productTelemetry";
import { APP_VERSION } from "@/releases/userChangelog";

const DISMISS_KEY = "rdm-beta-banner-dismissed";

export function BetaFeedbackBar(): ReactNode {
  const { t } = useLingui();
  const [enabled, setEnabled] = useState(false);
  const [visible, setVisible] = useState(true);

  useEffect(() => {
    setEnabled(isBetaTelemetryEnabled());
    try {
      setVisible(window.localStorage.getItem(DISMISS_KEY) !== APP_VERSION);
    } catch {
      setVisible(true);
    }
  }, []);

  if (!enabled || !visible) return null;

  const dismiss = () => {
    try {
      window.localStorage.setItem(DISMISS_KEY, APP_VERSION);
    } catch {
      // storage unavailable — the banner simply comes back next reload
    }
    setVisible(false);
  };

  const optOut = () => {
    setTelemetryOptOut(true);
    void trackProductEvent("optout_toggled", { enabled: true });
    setEnabled(false);
  };

  const reportDiscrepancy = () => {
    window.dispatchEvent(new Event("rdm-open-feedback"));
  };

  return (
    <div
      data-testid={TEST_IDS.betaBanner}
      className="flex h-7 shrink-0 items-center gap-2 border-b border-hairline bg-accent-tint/40 px-3 text-[11.5px] text-ink-primary"
    >
      <Megaphone size={13} className="shrink-0 text-accent" aria-hidden />
      <span className="min-w-0 truncate">
        <span className="font-semibold">
          <Trans>Programme Bêta BET</Trans>
        </span>
        <span className="mx-1.5 text-ink-muted" aria-hidden>
          ·
        </span>
        <Trans>
          Vos modèles et cotes restent 100 % sur votre poste. Seuls des compteurs techniques
          anonymisés sont transmis.
        </Trans>
      </span>
      <button
        type="button"
        data-testid={TEST_IDS.betaBannerOptOut}
        className="shrink-0 rounded-sm border border-hairline bg-panel px-1.5 py-0.5 text-[11px] font-medium text-ink-secondary hover:border-fea-max hover:text-fea-max"
        onClick={optOut}
      >
        <Trans>Désactiver</Trans>
      </button>
      <button
        type="button"
        className="shrink-0 rounded-sm border border-accent bg-panel px-1.5 py-0.5 text-[11px] font-medium text-accent hover:bg-accent-tint/60"
        onClick={reportDiscrepancy}
        aria-label={t`Signaler un écart RDM7`}
      >
        <Trans>Signaler un écart RDM7</Trans>
      </button>
      <button
        type="button"
        aria-label={t`Masquer la bannière bêta`}
        className="ml-auto flex h-5 w-5 shrink-0 items-center justify-center rounded-sm text-ink-muted hover:bg-panel-subtle hover:text-ink-primary"
        onClick={dismiss}
      >
        <X size={12} aria-hidden />
      </button>
    </div>
  );
}
