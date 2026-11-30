import { useEffect, useMemo, useRef, useState } from "react";
import type { ReactElement } from "react";
import { Trans } from "@lingui/react/macro";
import { t } from "@lingui/core/macro";
import { StatusBadge } from "@rdm-studio/ui/interior";
import { DialogContent, DialogHeader, DialogRoot, DialogTitle } from "@/components/ui/dialog";
import { useProjectStore } from "@/state/projectStore";
import { useSelectedIds, useViewportParams } from "@/hooks/useStudioQuery";
import { feaClient } from "@/wasmBridge/workerClient";
import {
  generateAuthorKey,
  liveEvents,
  mergeEvents,
  signEvent,
  verifyBinding,
  verifyEvent,
  type ReviewAnchor,
  type ReviewEvent,
  type ReviewAuthorKey,
} from "@/lib/review";
import { trackProductEvent } from "@/lib/productTelemetry";

/**
 * M16.43 — Panneau de revue (review UI): signed comments anchored to the
 * current selection (node / member), the active result view or the camera
 * preset, with a per-comment verify badge (`verifyEvent`), the
 * M16.44 model-hash binding warning (`verifyBinding` + the WASM
 * `project_fingerprint` hash) and `.rdmreview` export/import of the whole
 * event log as JSON (download / upload, zero backend).
 *
 * Persistence is LOCAL-ONLY and IN-MEMORY (the mandate: no backend, no
 * IndexedDB) — the module-level log below survives modal open/close and
 * route switches within the session. `mergeEvents` unions by id, so an
 * imported `.rdmreview` merges losslessly with the local log.
 */

/** In-memory session log + author key (survives dialog close). */
const memoryLog: ReviewEvent[] = [];
let authorKey: ReviewAuthorKey | null = null;
const logListeners = new Set<(events: ReviewEvent[]) => void>();

function notifyLog(): void {
  for (const listener of logListeners) listener(memoryLog.slice());
}

function shortKey(keyId: string): string {
  return keyId.slice(0, 8);
}

/** Camera anchor ref: the current URL-backed camera feed (preset + render). */
function cameraRef(view: string, render: string): string {
  return `cam:${view}:${render}`;
}

export function ReviewPanel({ open, onClose }: { open: boolean; onClose: () => void }) {
  const project = useProjectStore((s) => s.project);
  const { beamId, nodeId } = useSelectedIds();
  const { view, render } = useViewportParams();
  const [events, setEvents] = useState<ReviewEvent[]>(memoryLog.slice());
  const [draft, setDraft] = useState("");
  const [modelHash, setModelHash] = useState<string | null>(null);
  const [importError, setImportError] = useState<string | null>(null);
  const fileInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    logListeners.add(setEvents);
    return () => {
      logListeners.delete(setEvents);
    };
  }, []);

  // M16.44: bind events to the canonical model hash (WASM fingerprint).
  useEffect(() => {
    if (!open) return;
    let cancelled = false;
    void feaClient
      .projectFingerprint(JSON.stringify(project))
      .then((hash) => {
        if (!cancelled) setModelHash(hash);
      })
      .catch(() => {
        if (!cancelled) setModelHash(null);
      });
    return () => {
      cancelled = true;
    };
  }, [open, project]);

  /** The anchor the NEXT comment is written against (current selection +
   * camera feed): node first, then member, else the camera slot. */
  const anchor: ReviewAnchor = useMemo(() => {
    if (nodeId !== null) return { kind: "node", ref: `N${nodeId}` };
    if (beamId !== null) return { kind: "member", ref: `B${beamId}` };
    return { kind: "camera", ref: cameraRef(view, render) };
  }, [nodeId, beamId, view, render]);

  const binding = useMemo(
    () => (modelHash !== null ? verifyBinding(memoryLog, modelHash) : null),
    [modelHash, events],
  );

  const comments = useMemo(() => {
    const verified = events.filter((e) => e.kind === "comment" && verifyEvent(e).ok);
    const live = liveEvents(verified);
    return [...live].sort((a, b) => b.ts - a.ts);
  }, [events]);

  const submit = (): void => {
    const body = draft.trim();
    if (body.length === 0 || modelHash === null) return;
    authorKey ??= generateAuthorKey();
    const unsigned = {
      kind: "comment" as const,
      id: crypto.randomUUID(),
      ts: Date.now(),
      anchor,
      body,
      authorKeyId: authorKey.keyId,
      modelHash,
    };
    memoryLog.push(signEvent(unsigned, authorKey.secretKey));
    notifyLog();
    setDraft("");
    void trackProductEvent("review_comment_added", { anchor: anchor.kind });
  };

  const tombstone = (targetId: string): void => {
    if (authorKey === null || modelHash === null) return;
    const unsigned = {
      kind: "tombstone" as const,
      id: crypto.randomUUID(),
      ts: Date.now(),
      targetId,
      authorKeyId: authorKey.keyId,
      modelHash,
    };
    memoryLog.push(signEvent(unsigned, authorKey.secretKey));
    notifyLog();
  };

  /** Export the WHOLE event log (comments + tombstones) as .rdmreview JSON. */
  const exportLog = (): void => {
    const payload = {
      format: "rdmreview",
      version: 1,
      exported_at: new Date().toISOString(),
      events: memoryLog,
    };
    const blob = new Blob([JSON.stringify(payload, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "revue.rdmreview.json";
    a.click();
    URL.revokeObjectURL(url);
  };

  /** Import a .rdmreview JSON log (fail-closed validation per event). */
  const importLog = (file: File): void => {
    setImportError(null);
    const reader = new FileReader();
    reader.onload = () => {
      try {
        const parsed = JSON.parse(String(reader.result ?? "")) as { events?: unknown };
        if (!Array.isArray(parsed.events)) {
          setImportError(t`Fichier invalide — log d'événements attendu.`);
          return;
        }
        let accepted = 0;
        for (const raw of parsed.events) {
          const event = raw as ReviewEvent;
          if (
            (event?.kind === "comment" || event?.kind === "tombstone") &&
            typeof event.id === "string" &&
            typeof event.sig === "string" &&
            verifyEvent(event).ok
          ) {
            accepted += 1;
          } else {
            setImportError(t`Événements invalides rejetés (signature).`);
          }
        }
        if (accepted > 0) {
          const merged = mergeEvents(
            memoryLog,
            (parsed.events as ReviewEvent[]).filter((e) => verifyEvent(e).ok),
          );
          memoryLog.length = 0;
          memoryLog.push(...merged);
          notifyLog();
        }
      } catch {
        setImportError(t`JSON illisible.`);
      }
    };
    reader.readAsText(file);
  };

  if (!open) return <></>;

  return (
    <DialogRoot open={open} onOpenChange={(next) => (next ? undefined : onClose())}>
      <DialogContent className="flex max-h-[92dvh] w-[min(640px,94vw)] max-w-none flex-col gap-0 overflow-hidden p-0">
        <DialogHeader className="shrink-0 border-b border-hairline px-4 py-3">
          <DialogTitle className="text-[15px] font-semibold">
            <Trans>Revue signée du modèle</Trans>
            <span className="font-data ml-2 text-[12px] text-ink-muted">M16.43</span>
          </DialogTitle>
        </DialogHeader>
        <div className="flex min-h-0 flex-1 flex-col overflow-y-auto p-4">
          {/* Anchor + model binding status. */}
          <div className="mb-2 flex flex-wrap items-center gap-2">
            <span
              className="rounded-[2px] border border-accent-ring bg-panel px-1.5 py-0.5 font-data text-[11px] text-accent"
              data-testid="review-anchor"
            >
              {anchor.kind === "node"
                ? t`Ancre : nœud ${anchor.ref}`
                : anchor.kind === "member"
                  ? t`Ancre : barre ${anchor.ref}`
                  : t`Ancre : caméra (${anchor.ref.replace("cam:", "")})`}
            </span>
            {modelHash !== null ? (
              <span className="font-data text-[10px] text-ink-muted">
                {t`Empreinte modèle`} {modelHash.slice(0, 12)}…
              </span>
            ) : null}
            {authorKey !== null ? (
              <span className="font-data text-[10px] text-ink-muted">
                {t`Signé par`} {shortKey(authorKey.keyId)}…
              </span>
            ) : null}
          </div>
          {binding !== null && !binding.ok ? (
            <p className="mb-2 rounded-[4px] border border-amber-500/50 bg-amber-500/10 px-2 py-1 text-[11px] text-amber-700">
              {t`Le modèle a changé depuis ces commentaires`} — {binding.removed.length}{" "}
              {t`événement(s) d'une révision antérieure`} ({t`diff`} : +{binding.added.length} / −
              {binding.removed.length}).
            </p>
          ) : null}

          {/* Composer. */}
          <div className="mb-3">
            <textarea
              data-testid="review-comment-input"
              className="font-data min-h-16 w-full rounded-[4px] border border-hairline bg-panel p-2 text-[12px] text-ink-primary focus-visible:outline-2 focus-visible:outline-accent-ring"
              placeholder={t`Commentaire (signé Ed25519, ancré au modèle)…`}
              value={draft}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) {
                  e.preventDefault();
                  submit();
                }
              }}
            />
            <div className="mt-1 flex items-center gap-2">
              <button
                type="button"
                className="rounded-[4px] bg-accent px-3 py-1.5 text-xs font-semibold text-white hover:bg-accent/90 disabled:opacity-50"
                data-testid="review-submit"
                disabled={draft.trim().length === 0 || modelHash === null}
                onClick={submit}
              >
                <Trans>Signer & publier</Trans>
              </button>
              <span className="text-[10px] text-ink-muted">Ctrl+↵</span>
              <span className="ml-auto flex gap-1">
                <button
                  type="button"
                  className="rounded-[4px] border border-hairline bg-panel px-2 py-1 text-[11px] text-ink-secondary hover:text-accent"
                  onClick={exportLog}
                >
                  <Trans>Exporter .rdmreview</Trans>
                </button>
                <button
                  type="button"
                  className="rounded-[4px] border border-hairline bg-panel px-2 py-1 text-[11px] text-ink-secondary hover:text-accent"
                  onClick={() => fileInputRef.current?.click()}
                >
                  <Trans>Importer…</Trans>
                </button>
                <input
                  ref={fileInputRef}
                  type="file"
                  accept=".json,.rdmreview,application/json"
                  className="hidden"
                  onChange={(e) => {
                    const file = e.target.files?.[0];
                    if (file !== undefined) importLog(file);
                    e.target.value = "";
                  }}
                />
              </span>
            </div>
            {importError !== null ? (
              <p className="mt-1 text-[11px] text-red-600">{importError}</p>
            ) : null}
          </div>

          {/* Thread. */}
          <div className="min-h-0 flex-1 space-y-2" data-testid="review-thread">
            {comments.length === 0 ? (
              <p className="text-[12px] text-ink-muted">
                <Trans>
                  Aucun commentaire — sélectionnez un nœud ou une barre, puis publiez : le
                  commentaire est signé (Ed25519) et lié à l'empreinte du modèle.
                </Trans>
              </p>
            ) : null}
            {comments.map((event) => {
              const verdict = verifyEvent(event);
              const sameModel = modelHash !== null && event.modelHash === modelHash;
              if (event.kind !== "comment") return null;
              return (
                <div
                  key={event.id}
                  data-testid="review-comment-item"
                  className="rounded-[8px] border border-hairline bg-panel p-2"
                >
                  <div className="mb-1 flex flex-wrap items-center gap-1.5">
                    <span
                      data-testid="review-verify-badge"
                      className={`rounded-[2px] border px-1.5 py-0.5 font-data text-[10px] ${
                        verdict.ok && sameModel
                          ? "border-pass/40 bg-pass/10 text-pass-text"
                          : verdict.ok
                            ? "border-amber-500/50 bg-amber-500/10 text-amber-700"
                            : "border-red-600/50 bg-red-600/10 text-red-700"
                      }`}
                    >
                      {verdict.ok
                        ? sameModel
                          ? t`Signé · modèle identique`
                          : t`Signé · modèle antérieur`
                        : t`Signature invalide`}
                    </span>
                    <span className="font-data text-[10px] text-ink-muted">
                      {event.anchor.kind === "camera"
                        ? t`caméra`
                        : event.anchor.kind === "member"
                          ? t`barre`
                          : t`nœud`}{" "}
                      {event.anchor.ref} · {new Date(event.ts).toLocaleString()}
                    </span>
                    <span className="font-data text-[10px] text-ink-muted">
                      {t`par`} {shortKey(event.authorKeyId)}…
                    </span>
                    <button
                      type="button"
                      className="ml-auto text-[10px] text-ink-muted hover:text-red-600"
                      onClick={() => tombstone(event.id)}
                      aria-label={t`Masquer ce commentaire`}
                    >
                      ✕
                    </button>
                  </div>
                  <p className="text-[12px] text-ink-primary">{event.body}</p>
                </div>
              );
            })}
          </div>
          <div className="mt-2">
            <StatusBadge
              tone={binding !== null && binding.ok ? "pass" : "warn"}
              mono
              testId="review-binding"
            >
              {binding === null
                ? t`Empreinte en cours…`
                : binding.ok
                  ? `${t`Log vérifié`} · ${binding.added.length} ${t`événement(s) lié(s) au modèle`}`
                  : `${binding.removed.length} ${t`événement(s) d'une autre révision`}`}
            </StatusBadge>
          </div>
        </div>
      </DialogContent>
    </DialogRoot>
  );
}

/** Header trigger (house pattern). */
export function ReviewTrigger({ onOpen }: { onOpen: () => void }): ReactElement {
  return (
    <button
      type="button"
      data-testid="review-open"
      className="flex h-7 shrink-0 items-center rounded-[4px] border border-hairline bg-panel px-2 text-[12px] font-medium text-ink-secondary hover:bg-panel-subtle hover:text-ink-primary"
      onClick={onOpen}
    >
      <Trans>Revue</Trans>
    </button>
  );
}
