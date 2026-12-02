import { useRef, useState, type ReactElement } from "react";
import { useLingui } from "@lingui/react/macro";
import { Trans } from "@lingui/react/macro";
import { toast } from "sonner";
import { FileCheck2, KeyRound, ShieldCheck } from "lucide-react";
import { Input } from "@rdm-studio/ui";
import { LoadingButton, StatusBadge } from "@rdm-studio/ui/interior";
import { useProjectStore } from "@/state/projectStore";
import { useNoteSettingsStore } from "@/state/noteStore";
import { captureViewportPng } from "@/state/stageStore";
import { feaClient, type G9ViolationDto } from "@/wasmBridge/workerClient";
import { buildNoteRequest } from "./noteRequest";

/**
 * M20.09 / M20.16 / M20.17 / M20.20 / M20.30 — export & visa panel:
 * the client-side G9 gate (blocking audit — untraced numbers surface
 * before any export), the native .docx + PDF/A downloads (transferred
 * Uint8Array buffers), the Ed25519 checker-visa signing over the exact
 * rendered bytes, and the drag-and-drop « Verify note » checker showing
 * valid vs tampered (visa invalide / hash mismatch).
 */

function downloadBytes(filename: string, bytes: Uint8Array, mime: string): void {
  const blob = new Blob([bytes.buffer as ArrayBuffer], { type: mime });
  const url = URL.createObjectURL(blob);
  const anchor = document.createElement("a");
  anchor.href = url;
  anchor.download = filename;
  anchor.click();
  URL.revokeObjectURL(url);
}

export function NoteExportPanel(): ReactElement {
  const { t } = useLingui();
  const project = useProjectStore((s) => s.project);
  const annexMode = useNoteSettingsStore((s) => s.annexMode);
  const visaSeedHex = useNoteSettingsStore((s) => s.visaSeedHex);
  const setVisaSeedHex = useNoteSettingsStore((s) => s.setVisaSeedHex);
  const lastVisa = useNoteSettingsStore((s) => s.lastVisa);
  const setLastVisa = useNoteSettingsStore((s) => s.setLastVisa);
  const cartouche = useNoteSettingsStore((s) => s.cartouche);
  const [g9, setG9] = useState<G9ViolationDto[] | null>(null);
  const [verifying, setVerifying] = useState(false);
  const [verifyResult, setVerifyResult] = useState<{ ok: boolean; detail: string } | null>(null);
  const [dragOver, setDragOver] = useState(false);
  const fileRef = useRef<HTMLInputElement>(null);

  /** G9 gate: audit BEFORE export — violations block the export buttons. */
  const runG9 = async (prebuiltRequestJson?: string): Promise<G9ViolationDto[]> => {
    const requestJson =
      prebuiltRequestJson ??
      (await buildNoteRequest(
        await feaClient.solveModel(project).catch(() => null),
        captureViewportPng(),
      ));
    try {
      const violations = await feaClient.noteG9Audit(requestJson);
      setG9(Array.isArray(violations) ? violations : []);
      return Array.isArray(violations) ? violations : [];
    } catch (err) {
      setG9([]);
      toast.error(String(err));
      return [];
    }
  };

  const exportNote = async (format: "docx" | "pdf"): Promise<void> => {
    try {
      const requestJson = await buildNoteRequest(
        await feaClient.solveModel(project).catch(() => null),
        captureViewportPng(),
      );
      const violations = await runG9(requestJson);
      if (violations.length > 0) {
        toast.error(t`Export bloqué — audit G9`, {
          description: t`Des nombres non tracés bloquent la note (onglet Export).`,
        });
        return;
      }
      const bytes =
        format === "docx"
          ? await feaClient.noteDocument("note_generate_docx", requestJson)
          : await feaClient.noteDocument("note_generate_pdf", requestJson);
      const base = (project.name.replace(/[^\w-]+/g, "_") || "note") + `-${cartouche.indice || "A"}`;
      downloadBytes(
        `${base}.${format}`,
        bytes,
        format === "docx"
          ? "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
          : "application/pdf",
      );
      toast.success(format === "docx" ? t`.docx téléchargé` : t`PDF/A téléchargé`);
      signedBytesRef.current = bytes;
    } catch (err) {
      const msg =
        err instanceof Error
          ? err.message
          : typeof err === "object" && err !== null && "message" in err
            ? String((err as { message: unknown }).message)
            : String(err);
      toast.error(msg);
      throw err;
    }
  };

  const signedBytesRef = useRef<Uint8Array | null>(null);

  /** M20.16 — derive (once) + sign the last rendered document bytes. */
  const signVisa = async (): Promise<void> => {
    const seed = visaSeedHex ?? generateSeed();
    if (visaSeedHex === null) setVisaSeedHex(seed);
    const bytes = signedBytesRef.current;
    if (bytes === null) {
      toast.error(t`Aucun document rendu`, {
        description: t`Exportez d'abord la note (.docx ou PDF) pour signer le visa.`,
      });
      return;
    }
    const hash = await feaClient.projectFingerprint(JSON.stringify(project)).catch(() => "");
    const meta = {
      reference: cartouche.reference,
      indice: cartouche.indice === "" ? "A" : cartouche.indice,
      model_hash: hash,
      checker: cartouche.verificateur,
      date: new Date().toISOString().slice(0, 10),
    };
    const visa = await feaClient.noteVisaSignBytes(meta, bytes, seed);
    setLastVisa(visa);
    toast.success(t`Visa signé (Ed25519)`, {
      description: t`Clé publique ${visa.public_key_hex.slice(0, 12)}…`,
    });
  };

  /** M20.30 — drag-and-drop « Verify note »: integrity + visa validity. */
  const verifyFile = async (file: File): Promise<void> => {
    setVerifying(true);
    setVerifyResult(null);
    try {
      const bytes = new Uint8Array(await file.arrayBuffer());
      const hashOk = await feaClient.noteVerifyBytes(bytes, JSON.stringify(project));
      let visaDetail = t`Aucun visa incorporé — vérifiez le fichier signé (.visa.json).`;
      let visaOk: boolean | null = null;
      const visa = lastVisa;
      if (visa !== null) {
        visaOk = await feaClient.noteVisaVerifyBytes(visa, bytes);
        visaDetail = visaOk
          ? t`Visa Ed25519 valide (${visa.payload.checker}, ${visa.payload.date}).`
          : t`VISA INVALIDE — le document a été modifié après signature.`;
      }
      setVerifyResult({
        ok: hashOk && (visaOk === null || visaOk),
        detail: `${hashOk ? t`Empreinte du modèle correspondante.` : t`EMPREINTE DIFFÉRENTE — le document ne correspond pas au projet ouvert.`} ${visaDetail}`,
      });
    } catch (error) {
      setVerifyResult({ ok: false, detail: String(error) });
    } finally {
      setVerifying(false);
    }
  };

  return (
    <div className="space-y-3">
      {/* G9 gate (M20.09 client-side) */}
      <div className="rounded-md border border-hairline bg-panel-subtle/60 p-2.5">
        <p className="mb-1.5 flex items-center gap-1.5 text-[10.5px] font-semibold text-ink-secondary">
          <ShieldCheck size={12} strokeWidth={1.5} aria-hidden />
          {t`Audit G9 — traçabilité des nombres`}
        </p>
        <LoadingButton
          testId="note-g9-run"
          className="min-h-8 w-full"
          onAction={async () => {
            const violations = await runG9();
            if (violations.length === 0) {
              toast.success(t`G9 vert — tous les nombres sont tracés.`);
            }
          }}
          pendingLabel={t`Audit…`}
          successLabel={t`Audit terminé`}
        >
          {t`Lancer l'audit G9`}
        </LoadingButton>
        {g9 !== null ? (
          g9.length === 0 ? (
            <p
              className="mt-1.5 text-[11px] font-medium text-pass-text"
              data-testid="note-g9-result"
            >
              <Trans>G9 vert — chaque nombre de la note résout vers le graphe.</Trans>
            </p>
          ) : (
            <div className="mt-1.5" data-testid="note-g9-result">
              <p className="text-[11px] font-semibold text-fail-text">
                {t`${g9.length} violation(s) G9 — export bloqué :`}
              </p>
              <ul className="mt-1 space-y-0.5">
                {g9.slice(0, 5).map((violation, index) => (
                  <li key={index} className="font-data text-[10px] text-ink-secondary">
                    {violation.chapter} — {violation.reason}
                  </li>
                ))}
              </ul>
            </div>
          )
        ) : null}
      </div>

      {/* Exports (M20.17 / M20.20) */}
      <div className="grid grid-cols-2 gap-1.5">
        <LoadingButton
          testId="note-export-docx"
          className="min-h-9 w-full"
          onAction={() => exportNote("docx")}
          pendingLabel={t`Génération…`}
          successLabel={t`.docx téléchargé`}
        >
          {t`Note .docx`}
        </LoadingButton>
        <LoadingButton
          testId="note-export-pdf"
          className="min-h-9 w-full"
          onAction={() => exportNote("pdf")}
          pendingLabel={t`Génération…`}
          successLabel={t`PDF téléchargé`}
        >
          {t`Note PDF/A`}
        </LoadingButton>
      </div>
      <p className="text-[10px] text-ink-muted">
        {annexMode === "full"
          ? t`Annexe trace complète — chaque chaîne est imprimée (A3 paysage).`
          : t`Annexe trace synthèse — racines du graphe uniquement.`}
      </p>

      {/* Visa (M20.16) */}
      <div className="rounded-md border border-hairline bg-panel-subtle/60 p-2.5">
        <p className="mb-1.5 flex items-center gap-1.5 text-[10.5px] font-semibold text-ink-secondary">
          <KeyRound size={12} strokeWidth={1.5} aria-hidden />
          {t`Visa vérificateur (Ed25519 local)`}
        </p>
        <LoadingButton
          testId="note-visa-sign"
          className="min-h-8 w-full"
          onAction={() => signVisa()}
          pendingLabel={t`Signature…`}
          successLabel={t`Visa signé`}
        >
          {t`Signer le visa du vérificateur`}
        </LoadingButton>
        {lastVisa !== null ? (
          <p className="font-data mt-1 text-[10px] text-ink-muted" data-testid="note-visa-pubkey">
            {`pk ${lastVisa.public_key_hex.slice(0, 16)}… · ${lastVisa.payload.checker || "—"}`}
          </p>
        ) : null}
      </div>

      {/* Verify note (M20.30) */}
      <div
        className={`rounded-md border border-dashed p-2.5 text-center transition-colors ${
          dragOver ? "border-accent bg-accent-tint/50" : "border-hairline bg-panel-subtle/40"
        }`}
        data-testid="note-verify-drop"
        onDragOver={(e) => {
          e.preventDefault();
          setDragOver(true);
        }}
        onDragLeave={() => setDragOver(false)}
        onDrop={(e) => {
          e.preventDefault();
          setDragOver(false);
          const file = e.dataTransfer.files[0];
          if (file !== undefined) void verifyFile(file);
        }}
      >
        <FileCheck2 size={16} strokeWidth={1.5} className="mx-auto text-ink-muted" aria-hidden />
        <p className="mt-1 text-[11px] text-ink-secondary">
          {t`Glissez une note (.docx / PDF) ici pour la vérifier`}
        </p>
        <button
          type="button"
          data-testid="note-verify-browse"
          disabled={verifying}
          onClick={() => fileRef.current?.click()}
          className="mt-1 rounded-sm border border-hairline bg-panel px-2 py-1 text-[11px] text-ink-secondary hover:border-accent hover:text-accent"
        >
          {t`Parcourir…`}
        </button>
        <Input
          ref={fileRef}
          type="file"
          accept=".docx,.pdf"
          className="hidden"
          onChange={(e) => {
            const file = e.target.files?.[0];
            if (file !== undefined) void verifyFile(file);
          }}
        />
        {verifyResult !== null ? (
          <div className="mt-2" data-testid="note-verify-result" aria-live="polite">
            <StatusBadge tone={verifyResult.ok ? "pass" : "fail"} mono>
              {verifyResult.ok ? t`Note vérifiée` : t`Échec de vérification`}
            </StatusBadge>
            <p
              className={`mt-1 text-[10.5px] ${verifyResult.ok ? "text-pass-text" : "text-fail-text"}`}
            >
              {verifyResult.detail}
            </p>
          </div>
        ) : null}
      </div>
    </div>
  );
}

/** Fresh 32-byte hex seed (OS-grade web crypto). */
function generateSeed(): string {
  const bytes = new Uint8Array(32);
  crypto.getRandomValues(bytes);
  return Array.from(bytes)
    .map((b) => b.toString(16).padStart(2, "0"))
    .join("");
}
