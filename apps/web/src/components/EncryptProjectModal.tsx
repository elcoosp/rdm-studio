// M18.21/M18.22 — Chiffrer le projet (`.rdmx` passphrase UX): a shadcn
// dialog with a strength meter, an explicit "no recovery" warning and an
// optional session-only "remember here" toggle. The encryption runs
// through the engine vault facade (`rdm-vault` compiled to wasm —
// M18.23), so the web build produces the byte-identical `.rdmx` containers
// the desktop shell opens (and vice versa).

import { useMemo, useRef, useState } from "react";
import type { ReactElement } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { useLingui } from "@lingui/react";
import { DialogContent, DialogHeader, DialogRoot, DialogTitle } from "@rdm-studio/ui/primitives";
import { Button } from "@rdm-studio/ui/primitives";
import { Input } from "@rdm-studio/ui/primitives";
import { Label } from "@rdm-studio/ui/primitives";
import { Checkbox } from "@rdm-studio/ui/primitives";
import { useProjectStore } from "@/state/projectStore";
import { feaClient } from "@/wasmBridge/workerClient";
import { trackProductEvent } from "@/lib/productTelemetry";
import {
  passphraseStrengthBits,
  strengthBand,
} from "@/lib/passphraseStrength";
import {
  rememberVaultKey,
  scheduleIdleLock,
  clearRememberedVaultKey,
  IDLE_LOCK_MINUTES,
} from "@/lib/idleLock";

interface EncryptProjectModalProps {
  open: boolean;
  onClose: () => void;
}

/**
 * The "Chiffrer le projet" modal (M18.21). Flow: passphrase + confirm →
 * explicit no-recovery acknowledgement → `vault_seal` → `.rdmx` download.
 * The optional "remember here" (M18.22) keeps the key in tab memory ONLY
 * (never localStorage, never disk) and arms the idle lock that blanks the
 * canvas and zeroes it after `IDLE_LOCK_MINUTES`.
 */
export function EncryptProjectModal({ open, onClose }: EncryptProjectModalProps): ReactElement {
  const { i18n } = useLingui();
  const projectName = useProjectStore((s) => s.project?.name);
  const projectJson = useProjectStore((s) => s.project);
  const [passphrase, setPassphrase] = useState("");
  const [confirm, setConfirm] = useState("");
  const [acknowledged, setAcknowledged] = useState(false);
  const [remember, setRemember] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const downloadRef = useRef<HTMLAnchorElement | null>(null);

  const bits = useMemo(() => passphraseStrengthBits(passphrase), [passphrase]);
  const band = strengthBand(bits);
  const tooShort = passphrase.length > 0 && passphrase.length < 12;
  const mismatch = confirm.length > 0 && confirm !== passphrase;
  const canEncrypt =
    passphrase.length >= 12 && passphrase === confirm && acknowledged && !busy;

  const strengthLabel: Record<string, string> = {
    empty: t(i18n)`` as unknown as string,
    "very-weak": t(i18n)`Très faible`,
    weak: t(i18n)`Faible`,
    acceptable: t(i18n)`Acceptable`,
    strong: t(i18n)`Fort`,
  } as Record<string, string>;

  const bandColor: Record<string, string> = {
    empty: "bg-hairline",
    "very-weak": "bg-red-500",
    weak: "bg-orange-500",
    acceptable: "bg-amber-500",
    strong: "bg-emerald-600",
  };

  async function handleEncrypt(): Promise<void> {
    if (projectJson === null || !canEncrypt) {
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const serialized = JSON.stringify(projectJson);
      const containerBytes = (await feaClient.vaultSeal(passphrase, serialized)) as number[];
      const blob = new Blob([new Uint8Array(containerBytes)], {
        type: "application/octet-stream",
      });
      const url = URL.createObjectURL(blob);
      const anchor = downloadRef.current;
      if (anchor !== null) {
        anchor.href = url;
        anchor.download = `${(projectName ?? "projet").replace(/[^\p{L}\p{N}_-]+/gu, "-")}.rdmx`;
        anchor.click();
      }
      URL.revokeObjectURL(url);
      if (remember) {
        // M18.22: session-only key memory + idle lock arming. The key is
        // never persisted; the idle lock zeroes it.
        rememberVaultKey(passphrase);
        scheduleIdleLock();
      }
      trackProductEvent("project_encrypted", { remember });
      onClose();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
      // Zero the live passphrase copies from React state.
      setPassphrase("");
      setConfirm("");
      setAcknowledged(false);
    }
  }

  return (
    <DialogRoot
      open={open}
      onOpenChange={(next) => {
        if (!next) {
          clearRememberedVaultKey();
          onClose();
        }
      }}
    >
      <DialogContent className="flex max-h-[92dvh] w-[min(520px,94vw)] max-w-none flex-col gap-0 overflow-hidden p-0">
        <DialogHeader className="shrink-0 border-b border-hairline px-4 py-3">
          <DialogTitle className="text-[15px] font-semibold">
            <Trans>Chiffrer le projet (.rdmx)</Trans>
          </DialogTitle>
        </DialogHeader>
        <div className="flex flex-col gap-4 px-4 py-4 text-[13px]">
          <p className="text-ink-secondary">
            <Trans>
              Le projet sera chiffré avec Argon2id + XChaCha20-Poly1305 dans un conteneur{" "}
              <code className="font-mono text-[12px]">.rdmx</code>. Tout reste local sur votre
              machine.
            </Trans>
          </p>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="rdmx-passphrase">
              <Trans>Phrase secrète</Trans>
            </Label>
            <Input
              id="rdmx-passphrase"
              type="password"
              value={passphrase}
              onChange={(e) => setPassphrase(e.target.value)}
              autoComplete="new-password"
            />
            <div className="flex items-center gap-2">
              <div className="h-1.5 flex-1 overflow-hidden rounded-sm bg-hairline">
                <div
                  data-testid="rdmx-strength-meter"
                  className={`h-full ${bandColor[band]} transition-all`}
                  style={{ width: `${Math.min(100, (bits / 80) * 100)}%` }}
                />
              </div>
              <span className="w-24 text-right text-[12px] text-ink-muted">
                {strengthLabel[band]}
              </span>
            </div>
            {tooShort ? (
              <p className="text-[12px] text-red-600">
                <Trans>12 caractères minimum.</Trans>
              </p>
            ) : null}
          </div>

          <div className="flex flex-col gap-1.5">
            <Label htmlFor="rdmx-confirm">
              <Trans>Confirmer la phrase secrète</Trans>
            </Label>
            <Input
              id="rdmx-confirm"
              type="password"
              value={confirm}
              onChange={(e) => setConfirm(e.target.value)}
              autoComplete="new-password"
            />
            {mismatch ? (
              <p className="text-[12px] text-red-600">
                <Trans>Les deux phrases ne correspondent pas.</Trans>
              </p>
            ) : null}
          </div>

          <label className="flex items-start gap-2 rounded-lg border border-red-300/60 bg-red-500/5 p-3 text-[12px] text-red-700">
            <Checkbox
              data-testid="rdmx-no-recovery"
              checked={acknowledged}
              onCheckedChange={(v) => setAcknowledged(v === true)}
              className="mt-0.5"
            />
            <span>
              <Trans>
                <strong>Aucune récupération possible</strong> : si vous perdez cette phrase
                secrète, le projet est définitivement illisible. Il n'existe ni service de
                récupération, ni copie de secours.
              </Trans>
            </span>
          </label>

          <label className="flex items-center gap-2 text-[12px] text-ink-secondary">
            <Checkbox
              data-testid="rdmx-remember"
              checked={remember}
              onCheckedChange={(v) => setRemember(v === true)}
            />
            <span>
              <Trans>
                Mémoriser ici (cet onglet uniquement, effacée après{" "}
                {IDLE_LOCK_MINUTES} min d'inactivité)
              </Trans>
            </span>
          </label>

          {error !== null ? (
            <p className="text-[12px] text-red-600" role="alert">
              {error}
            </p>
          ) : null}

          <div className="flex justify-end gap-2 border-t border-hairline pt-3">
            <Button variant="outline" onClick={() => onClose()}>
              <Trans>Annuler</Trans>
            </Button>
            <Button
              data-testid="rdmx-encrypt-confirm"
              disabled={!canEncrypt}
              onClick={() => {
                void handleEncrypt();
              }}
            >
              <Trans>Chiffrer et télécharger</Trans>
            </Button>
          </div>
        </div>
        {/* Hidden anchor driving the `.rdmx` download. */}
        <a ref={downloadRef} className="hidden" aria-hidden="true" />
      </DialogContent>
    </DialogRoot>
  );
}
