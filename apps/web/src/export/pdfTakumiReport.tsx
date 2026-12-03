import { msg } from "@lingui/core/macro";
import type { ProjectData } from "@/state/projectStore";
import type { ModalReport, SolveReport } from "@/wasmBridge/workerClient";
import { BRAND } from "@rdm-studio/ui/brand";

const brandName = BRAND.name;

import {
  esc,
  renderBetBody,
  tr,
  type ExtraReportData,
  type NoteRequestPayload,
} from "./pdfBetChapters";

export interface ReportMeta {
  /** Interactive 3D share URL encoded in the QR code. */
  shareUrl: string;
  /** True when solved under the current model (report fresh). */
  fresh: boolean;
}

/**
 * Builds the multi-page A4 engineering calculation report for takumi-pdf
 * and the live Step 5 A4 sheet preview with all 13 BET chapters + Lingui i18n.
 */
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
    extra?: ExtraReportData;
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
  const locale = req.locale;
  const T = (d: Parameters<typeof tr>[0]): string => tr(d, locale);
  const c = req.cartouche ?? {};
  const dash = (v?: string): string => (v && v.trim() !== "" ? v : "—");
  const indice = dash(req.indice ?? "A");
  const today = new Date().toISOString().slice(0, 10);
  const firmLogoImg =
    options?.firmLogoDataUrl && options.firmLogoDataUrl.startsWith("data:image/")
      ? `<img src="${options.firmLogoDataUrl}" style="height: 34px; max-width: 140px; object-fit: contain;" />`
      : "";
  const header = `<div data-testid="report-cover" style="display: flex; flex-direction: row; justify-content: space-between; align-items: center; width: 100%; border-bottom: 2px solid #1D4ED8; padding-bottom: 10px; margin-bottom: 14px;"> <div style="display: flex; flex-direction: row; align-items: center; gap: 12px;"> ${firmLogoImg} <div style="display: flex; flex-direction: column; gap: 2px;"> <span style="font-size: 17px; font-weight: 700; color: #0F172A;">${esc(BRAND.name)} — ${esc(T(msg`Rapport de calcul`))}</span> <span style="font-size: 10px; color: #64748B;">${esc(T(msg`Vérification réglementaire Eurocodes EN 1990 / EN 1993-1-1 — Indice`))} ${esc(indice)}</span> </div> </div> <div style="display: flex; flex-direction: column; align-items: flex-end; gap: 2px;"> <span style="font-size: 10px; font-weight: 600; color: ${meta.fresh ? "#059669" : "#D97706"};">${esc(meta.fresh ? T(msg`Résultats à jour`) : T(msg`Modèle modifié — relancer le calcul`))}</span> <span style="font-size: 10px; color: #64748B; font-family: JetBrains Mono, KaTeX_Main, KaTeX_Math;">${esc(dash(c.date || today))}</span> </div> </div>`;
  const extraData: ExtraReportData = {
    ...options?.extra,
    modal: options?.extra?.modal ?? options?.modal ?? null,
  };
  const body = renderBetBody(req, project, report, stagePng, extraData);
  const qrImage = qrPng ? `<img src="${qrPng.src}" style="width: 72px; height: 72px;" />` : "";
  const images = [...(qrPng ? [qrPng] : []), ...(stagePng ? [stagePng] : [])];
  const watermarkBadge =
    options?.watermark === true
      ? `<span data-testid="edition-watermark" style="font-size: 9px; color: #64748B; font-family: Inter, KaTeX_Main, KaTeX_Math; flex-shrink: 0; text-align: right;">${esc(T(msg`${brandName} — Édition Open Source`))}</span>`
      : `<span style="font-size: 9px; color: #64748B; font-family: Inter, KaTeX_Main, KaTeX_Math; flex-shrink: 0; text-align: right;">${esc(dash(c.bet || `${BRAND.name} Pro`))}</span>`;
  const html = `<div style="display: block; width: 100%; font-family: Inter, KaTeX_Main, KaTeX_Math; color: #0F172A;"> ${header} ${body} <div style="display: flex; flex-direction: row; justify-content: space-between; align-items: center; width: 100%; border-top: 1px solid #CBD5E1; padding-top: 10px; margin-top: 8px; break-inside: avoid; page-break-inside: avoid;"> <div style="display: flex; flex-direction: row; gap: 10px; align-items: center;"> ${qrImage} <div style="display: flex; flex-direction: column; gap: 2px;"> <span style="font-size: 9.5px; font-weight: 600;">${esc(T(msg`Lien interactif 3D & contrôle d'intégrité`))}</span> <span style="font-size: 8.5px; color: #64748B; font-family: JetBrains Mono, KaTeX_Main, KaTeX_Math; max-width: 310px; word-break: break-all;">${esc(meta.shareUrl.slice(0, 76))}</span> ${req.modelHash ? `<span data-testid="model-fingerprint" style="font-size: 8.5px; color: #64748B; font-family: JetBrains Mono, KaTeX_Main, KaTeX_Math;">SHA-256 : ${esc(req.modelHash.slice(0, 24))}… · ${esc(T(msg`Ind.`))} ${esc(indice)}</span>` : ""} </div> </div> ${watermarkBadge} </div> </div>`;
  return { html, images: images.length > 0 ? images : undefined };
}
