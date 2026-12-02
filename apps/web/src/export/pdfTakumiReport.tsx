import type { ProjectData } from "@/state/projectStore";
import type { ModalReport, SolveReport } from "@/wasmBridge/workerClient";
import { esc, renderBetBody, type NoteRequestPayload } from "./pdfBetChapters";

export interface ReportMeta {
  /** Interactive 3D share URL encoded in the QR code. */
  shareUrl: string;
  /** True when solved under the current model (report fresh). */
  fresh: boolean;
}

/** Builds a clean, multi-page A4 engineering calculation report for takumi-pdf with all 13 BET chapters + full FR/EN i18n. */
export function buildReportHtml(
  project: ProjectData,
  report: SolveReport | null,
  meta: ReportMeta,
  qrPng?: { src: string; data: Uint8Array },
  stagePng?: { src: string; data: Uint8Array },
  options?: {
    watermark?: boolean;
    modal?: ModalReport | null;
    firmLogoDataUrl?: string | null;
    noteRequestJson?: string;
  },
): { html: string; images?: { src: string; data: Uint8Array }[] } {
  let req: NoteRequestPayload = {};
  if (options?.noteRequestJson) {
    try {
      req = JSON.parse(options.noteRequestJson) as NoteRequestPayload;
    } catch {
      req = {};
    }
  }

  const isEn = (req.locale ?? "fr").toLowerCase().startsWith("en");
  const L = (fr: string, en: string): string => (isEn ? en : fr);
  const c = req.cartouche ?? {};
  const dash = (v?: string): string => (v && v.trim() !== "" ? v : "—");
  const indice = dash(req.indice ?? "A");
  const today = new Date().toISOString().slice(0, 10);

  const firmLogoImg =
    options?.firmLogoDataUrl && options.firmLogoDataUrl.startsWith("data:image/")
      ? `<img src="${options.firmLogoDataUrl}" style="height: 34px; max-width: 140px; object-fit: contain;" />`
      : "";

  const header = `
    <div style="display: flex; justify-content: space-between; align-items: center; border-bottom: 2px solid #1D4ED8; padding-bottom: 10px;">
      <div style="display: flex; align-items: center; gap: 12px;">
        ${firmLogoImg}
        <div style="display: flex; flex-direction: column; gap: 2px;">
          <span style="font-size: 17px; font-weight: 700; color: #0F172A;">RDM Studio — ${L("Rapport de calcul", "Calculation Report")}</span>
          <span style="font-size: 10px; color: #64748B;">${L("Vérification réglementaire Eurocodes EN 1990 / EN 1993-1-1 — Indice", "Eurocode Regulatory Verification EN 1990 / EN 1993-1-1 — Revision")} ${esc(indice)}</span>
        </div>
      </div>
      <div style="display: flex; flex-direction: column; align-items: flex-end; gap: 2px;">
        <span style="font-size: 10px; font-weight: 600; color: ${meta.fresh ? "#059669" : "#D97706"};">${meta.fresh ? L("Résultats à jour", "Results up to date") : L("Modèle modifié — relancer le calcul", "Model modified — re-run solve")}</span>
        <span style="font-size: 10px; color: #64748B; font-family: JetBrains Mono;">${esc(dash(c.date || today))}</span>
      </div>
    </div>`;

  const body = renderBetBody(req, project, report, stagePng);
  const qrImage = qrPng ? `<img src="${qrPng.src}" style="width: 72px; height: 72px;" />` : "";
  const images = [...(qrPng ? [qrPng] : []), ...(stagePng ? [stagePng] : [])];

  const html = `
    <div style="display: flex; flex-direction: column; gap: 11px; font-family: Inter; color: #0F172A;">
      ${header}
      ${body}
      <div style="display: flex; justify-content: space-between; align-items: center; border-top: 1px solid #CBD5E1; padding-top: 8px; margin-top: 4px;">
        <div style="display: flex; gap: 10px; align-items: center;">
          ${qrImage}
          <div style="display: flex; flex-direction: column; gap: 2px;">
            <span style="font-size: 9.5px; font-weight: 600;">${L("Lien interactif 3D & contrôle d'intégrité", "Interactive 3D Link & Integrity Check")}</span>
            <span style="font-size: 8.5px; color: #64748B; font-family: JetBrains Mono;">${esc(meta.shareUrl.slice(0, 88))}</span>
            ${req.modelHash ? `<span style="font-size: 8.5px; color: #64748B; font-family: JetBrains Mono;">SHA-256 : ${esc(req.modelHash.slice(0, 24))}… · ${L("Ind.", "Rev.")} ${esc(indice)}</span>` : ""}
          </div>
        </div>
        ${
          options?.watermark === true
            ? `<span style="font-size: 9px; color: #64748B;">RDM Studio — ${L("Édition Open Source", "Open Source Edition")}</span>`
            : `<span style="font-size: 9px; font-weight: 600; color: #1D4ED8;">${esc(dash(c.bet || "RDM Studio Pro"))}</span>`
        }
      </div>
    </div>`;

  return { html, images: images.length > 0 ? images : undefined };
}
