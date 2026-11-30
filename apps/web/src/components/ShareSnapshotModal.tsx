import { useEffect, useRef, useState } from "react";
import type { ReactElement } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { StatusBadge } from "@rdm-studio/ui/interior";
import { DialogContent, DialogHeader, DialogRoot, DialogTitle } from "@/components/ui/dialog";
import { useNavigate } from "@tanstack/react-router";
import { useProjectStore } from "@/state/projectStore";
import { useSelectedIds, useViewportParams } from "@/hooks/useStudioQuery";
import { parseProject } from "@/lib/urlShare";
import {
  estimateShareChars,
  makeShareLink,
  packRdmShare,
  readShareLink,
  unpackRdmShare,
  decryptJson,
  SAFE_LINK_CHARS,
  type Bytes,
} from "@/lib/cryptoShare";
import { trackProductEvent } from "@/lib/productTelemetry";

/**
 * M16.37–M16.40 + M16.45(G7) — Partager l'instantané (share/encrypt UI):
 * zero-cloud sharing of the CURRENT model + exact view.
 *
 * - **Link** (`makeShareLink`): the model is AES-256-GCM encrypted into the
 *   `RDMC1` container; the key rides the URL fragment `#k=…&e=…` (never
 *   sent to any server). `estimateShareChars` drives the size warning
 *   against `SAFE_LINK_CHARS` (8 000).
 * - **.rdmshare file** (`packRdmShare` / `unpackRdmShare`): `RDMS1`
 *   container with an optional passphrase (PBKDF2-SHA-256 310k).
 * - **Snapshot payload (M16.40)**: `{format: "rdmsnap", project, view}` —
   `view` stores the camera preset, render mode, snap step, layer flags
 *   and the selected member/node so OPENING RESTORES THE EXACT VIEW (the
 *   URL search is rewritten on import).
 */

interface SnapView {
  view: string;
  render: string;
  snap: number;
  layers: string | null;
  beam: number | null;
  node: number | null;
}

interface SnapPayload {
  format: "rdmsnap";
  version: 1;
  name: string;
  project: string;
  view: SnapView;
}

export function ShareSnapshotModal({ open, onClose }: { open: boolean; onClose: () => void }) {
  const project = useProjectStore((s) => s.project);
  const { beamId, nodeId } = useSelectedIds();
  const { view, render, snapStep, layers } = useViewportParams();
  const navigate = useNavigate();

  const [passphrase, setPassphrase] = useState("");
  const [importPassphrase, setImportPassphrase] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [link, setLink] = useState<string | null>(null);
  const [estimate, setEstimate] = useState<number | null>(null);
  const [restored, setRestored] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  // Recompute the size estimate live (debounced by the model memo itself).
  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    const modelJson = JSON.stringify(project);
    void estimateShareChars(modelJson)
      .then((chars) => {
        if (!cancelled) setEstimate(chars);
      })
      .catch(() => undefined);
    return () => {
      cancelled = true;
    };
  }, [open, project]);

  /** The exact-view snapshot payload (M16.40). */
  const payload = (): SnapPayload => ({
    format: "rdmsnap",
    version: 1,
    name: project.name,
    project: JSON.stringify(project),
    view: {
      view,
      render,
      snap: snapStep,
      layers: JSON.stringify(layers),
      beam: beamId,
      node: nodeId,
    },
  });

  /** Restores a snapshot payload: project store + URL search (exact view). */
  const restorePayload = (payloadJson: string, label: string): void => {
    let parsedPayload: SnapPayload;
    try {
      parsedPayload = JSON.parse(payloadJson) as SnapPayload;
    } catch {
      setError(t`Charge utile illisible (JSON).`);
      return;
    }
    if (
      parsedPayload === null ||
      parsedPayload.format !== "rdmsnap" ||
      typeof parsedPayload.project !== "string"
    ) {
      setError(t`Instantané invalide — ` + label);
      return;
    }
    const parsed = parseProject(parsedPayload.project);
    if (!parsed.ok) {
      setError(t`Modèle rejeté par la validation Valibot.`);
      return;
    }
    useProjectStore.getState().loadProject(parsed.project as never);
    const v = parsedPayload.view;
    void navigate({
      search: {
        view: v?.view,
        render: v?.render,
        snap: v?.snap,
        ...(v?.layers !== null && v?.layers !== undefined ? { layers: v.layers } : {}),
        ...(v?.beam !== null && v?.beam !== undefined ? { beam: v.beam } : {}),
        ...(v?.node !== null && v?.node !== undefined ? { node: v.node } : {}),
      } as never,
      replace: true,
    });
    setRestored(`${parsedPayload.name ?? label} — ${t`vue restaurée`}`);
    setError(null);
  };

  /** M16.37/38: encrypted share link (key in the fragment). */
  const createLink = (): void => {
    setBusy(true);
    setError(null);
    const modelJson = JSON.stringify(payload());
    void makeShareLink(modelJson, window.location.origin + "/")
      .then(async (created) => {
        setLink(created);
        const chars = await estimateShareChars(modelJson);
        setEstimate(chars);
        void trackProductEvent("share_link_created", { chars });
      })
      .catch((e: unknown) => setError(String(e)))
      .finally(() => setBusy(false));
  };

  const copyLink = (): void => {
    if (link === null) return;
    void navigator.clipboard.writeText(link);
  };

  /** M16.39: pack + download the .rdmshare file (optional passphrase). */
  const downloadFile = async (): Promise<void> => {
    setBusy(true);
    setError(null);
    try {
      const bytes: Bytes = await packRdmShare(
        JSON.stringify(payload()),
        passphrase.length > 0 ? passphrase : undefined,
      );
      const blob = new Blob([bytes as unknown as BlobPart], { type: "application/octet-stream" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `${project.name.replace(/[^\w.-]+/g, "_") || "modele"}.rdmshare`;
      a.click();
      URL.revokeObjectURL(url);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  /** M16.39: open a .rdmshare (fail closed on wrong passphrase). */
  const importFile = async (file: File): Promise<void> => {
    setBusy(true);
    setError(null);
    try {
      const bytes = new Uint8Array(await file.arrayBuffer()) as Bytes;
      const json = await unpackRdmShare(
        bytes,
        importPassphrase.length > 0 ? importPassphrase : undefined,
      );
      restorePayload(json, file.name);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  /** Open a pasted share link (`#k=…&e=…`) — decrypt + restore. */
  const importLink = async (): Promise<void> => {
    const pasted = (window.prompt(t`Collez le lien partagé (#k=…&e=…)`) ?? "").trim();
    if (pasted.length === 0) return;
    setBusy(true);
    setError(null);
    try {
      const hashIndex = pasted.indexOf("#");
      const fragment = hashIndex >= 0 ? pasted.slice(hashIndex) : pasted;
      const parts = readShareLink(fragment);
      if (parts === null) {
        setError(t`Lien sans charge utile #k=…&e=…`);
        return;
      }
      const json = await decryptJson(parts.blob, parts.keyB64);
      restorePayload(json, "link");
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  };

  if (!open) return <></>;

  const overLimit = estimate !== null && estimate > SAFE_LINK_CHARS;

  return (
    <DialogRoot open={open} onOpenChange={(next) => (next ? undefined : onClose())}>
      <DialogContent className="flex max-h-[92dvh] w-[min(720px,94vw)] max-w-none flex-col gap-0 overflow-hidden p-0">
        <DialogHeader className="shrink-0 border-b border-hairline px-4 py-3">
          <DialogTitle className="text-[15px] font-semibold">
            <Trans>Partager l'instantané chiffré</Trans>
            <span className="font-data ml-2 text-[12px] text-ink-muted">M16.37–40</span>
          </DialogTitle>
        </DialogHeader>
        <div className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4">
          <p className="text-[12px] text-ink-secondary">
            <Trans>
              Le modèle ET la vue exacte (caméra, sélection, calques) partent chiffrés en
              AES-256-GCM — la clé vit dans le fragment d'URL, jamais sur un serveur
              (0-bytes-cloud).
            </Trans>
          </p>

          {/* Size estimator + warning (M16.38). */}
          <div className="flex flex-wrap items-center gap-2" data-testid="share-estimate">
            <span className="font-data text-[11px] text-ink-muted">
              {t`Taille estimée du lien`} : {estimate !== null ? estimate.toLocaleString() : "…"} /{" "}
              {SAFE_LINK_CHARS.toLocaleString()} {t`caractères`}
            </span>
            {overLimit ? (
              <span
                data-testid="share-estimate-warning"
                className="rounded-[2px] border border-amber-500/50 bg-amber-500/10 px-1.5 py-0.5 text-[11px] text-amber-700"
              >
                {t`Lien trop long pour les navigateurs / messageries — préférez le fichier .rdmshare`}
              </span>
            ) : null}
          </div>

          {/* Link creation. */}
          <div className="rounded-[8px] border border-hairline p-3">
            <h3 className="mb-2 text-[13px] font-semibold">
              <Trans>Lien chiffré</Trans>
            </h3>
            <div className="flex items-center gap-2">
              <button
                type="button"
                className="rounded-[4px] bg-accent px-3 py-1.5 text-xs font-semibold text-white hover:bg-accent/90 disabled:opacity-50"
                disabled={busy}
                onClick={createLink}
              >
                <Trans>Chiffrer & créer le lien</Trans>
              </button>
              {link !== null ? (
                <button
                  type="button"
                  className="rounded-[4px] border border-hairline bg-panel px-2 py-1.5 text-xs text-ink-secondary hover:text-accent"
                  onClick={copyLink}
                >
                  <Trans>Copier</Trans>
                </button>
              ) : null}
            </div>
            <textarea
              data-testid="share-link-output"
              readOnly
              className="font-data mt-2 min-h-12 w-full rounded-[4px] border border-hairline bg-canvas p-2 text-[11px] text-ink-secondary"
              placeholder={t`Le lien apparaîtra ici — il contient le modèle chiffré + la vue`}
              value={link ?? ""}
            />
          </div>

          {/* .rdmshare file. */}
          <div className="rounded-[8px] border border-hairline p-3">
            <h3 className="mb-2 text-[13px] font-semibold">
              <Trans>Fichier .rdmshare (phrase de passe optionnelle)</Trans>
            </h3>
            <div className="flex flex-wrap items-center gap-2">
              <input
                type="password"
                className="font-data h-7 w-48 rounded-[4px] border border-hairline bg-panel px-1.5 text-[12px]"
                placeholder={t`Phrase de passe (optionnelle)`}
                value={passphrase}
                onChange={(e) => setPassphrase(e.target.value)}
              />
              <button
                type="button"
                className="rounded-[4px] border border-hairline bg-panel px-3 py-1.5 text-xs font-semibold text-ink-secondary hover:text-accent disabled:opacity-50"
                data-testid="share-file-download"
                disabled={busy}
                onClick={() => void downloadFile()}
              >
                <Trans>Télécharger .rdmshare</Trans>
              </button>
              <button
                type="button"
                className="rounded-[4px] border border-hairline bg-panel px-3 py-1.5 text-xs font-semibold text-ink-secondary hover:text-accent disabled:opacity-50"
                data-testid="share-file-import"
                disabled={busy}
                onClick={() => fileInputRef.current?.click()}
              >
                <Trans>Ouvrir un .rdmshare…</Trans>
              </button>
              <button
                type="button"
                className="rounded-[4px] border border-hairline bg-panel px-2 py-1.5 text-xs text-ink-secondary hover:text-accent disabled:opacity-50"
                disabled={busy}
                onClick={() => void importLink()}
              >
                <Trans>Ouvrir un lien…</Trans>
              </button>
              <input
                ref={fileInputRef}
                type="file"
                accept=".rdmshare,application/octet-stream"
                className="hidden"
                onChange={(e) => {
                  const file = e.target.files?.[0];
                  if (file !== undefined) void importFile(file);
                  e.target.value = "";
                }}
              />
              <input
                type="password"
                className="font-data h-7 w-48 rounded-[4px] border border-hairline bg-panel px-1.5 text-[12px]"
                placeholder={t`Phrase de passe à l'ouverture`}
                value={importPassphrase}
                onChange={(e) => setImportPassphrase(e.target.value)}
              />
            </div>
          </div>

          {error !== null ? (
            <p className="text-[11px] text-red-600" data-testid="share-error">
              {error}
            </p>
          ) : null}
          {restored !== null ? (
            <StatusBadge tone="pass" mono testId="share-restored">
              {restored}
            </StatusBadge>
          ) : null}
          <p className="font-data text-[10px] text-ink-muted">
            RDMS1 : PBKDF2-HMAC-SHA-256 · 310 000 itérations · mauvaise phrase = échec fermé (GCM).
          </p>
        </div>
      </DialogContent>
    </DialogRoot>
  );
}

/** Header trigger (house pattern). */
export function ShareTrigger({ onOpen }: { onOpen: () => void }): ReactElement {
  return (
    <button
      type="button"
      data-testid="share-encrypt-open"
      className="flex h-7 shrink-0 items-center rounded-[4px] border border-hairline bg-panel px-2 text-[12px] font-medium text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
      onClick={onOpen}
    >
      <Trans>Partager</Trans>
    </button>
  );
}
