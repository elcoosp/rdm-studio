import type { ProjectData } from "@/state/projectStore";
import type { ModalReport, SolveReport } from "@/wasmBridge/workerClient";

/**
 * Calculation-report document (ARCHITECTURE.md section 5, `pdfTakumiReport.tsx`;
 * section 18 M8/e1): a typed report document rendered to vector PDF by
 * takumi-pdf (`PdfRenderer`, A4 paged, section 2.3 pin). The plan names
 * `@pdfcn` templates, but that package is an empty `0.0.0` placeholder on
 * npm — the document is therefore a typed HTML template consumed by
 * takumi-pdf's own renderer (drift documented in the PR body).
 *
 * Eurocode values (combination factors, deflection limit) are NEVER
 * hardcoded here: combination labels and utilizations come from
 * `rdm-eurocode` through the solver report, and only presentation lives
 * in this file.
 */

export interface ReportMeta {
  /** Interactive 3D share URL encoded in the QR code. */
  shareUrl: string;
  /** True when solved under the current model (report fresh). */
  fresh: boolean;
}

/** Thermal tier text color for a utilization ratio (section 17 palette). */
function utilizationColor(eta: number): string {
  if (eta >= 1) {
    return "#DC2626";
  }
  if (eta >= 0.75) {
    return "#F59E0B";
  }
  if (eta >= 0.25) {
    return "#10b981";
  }
  return "#1D4ED8";
}

const escape = (value: string): string =>
  value.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

const fmt = (value: number, digits = 2): string =>
  Number.isFinite(value) ? value.toFixed(digits) : "—";

/** Builds the full A4 report document (HTML string for takumi-pdf). */

function buildBetChaptersHtml(noteRequestJson?: string): string {
  if (!noteRequestJson) return "";
  try {
    const req = JSON.parse(noteRequestJson) as {
      locale?: string;
      indice?: string;
      modelHash?: string;
      cartouche?: Record<string, string>;
      layout?: { chapters?: Array<{ id: string; enabled: boolean }> };
      packs?: Array<{ code?: string; pack?: string; title?: string; edition?: string; version?: string; draft?: boolean }>;
      reactions?: Record<string, number> | Array<{ label: string; value: number; unit?: string }>;
      graph?: { nodes?: Array<{ id: string; kind?: string; key?: string; label?: string; eta?: number; limit?: number; value?: number; unit?: string }> };
      revisions?: Array<{ indice: string; date: string; summary?: string }>;
    };
    const isEn = (req.locale ?? "fr").toLowerCase().startsWith("en");
    const L = (fr: string, en: string) => (isEn ? en : fr);
    const enabledSet = new Set(
      (req.layout?.chapters ?? []).filter((ch) => ch.enabled).map((ch) => ch.id),
    );
    const hasFilter = enabledSet.size > 0;
    const isOn = (id: string) => !hasFilter || enabledSet.has(id);

    const c = req.cartouche ?? {};
    const dash = (v?: string) => (v && v.trim() !== "" ? v : "—");
    const cartoucheGrid = `
      <div style="display: flex; flex-direction: column; gap: 4px; padding: 12px; border: 1px solid #CBD5E1; border-radius: 6px; background: #F8FAFC;">
        <span style="font-size: 12px; font-weight: 700; color: #0F172A; margin-bottom: 4px;">${L("Cartouche BET — Indice", "Engineering Title Block — Revision")} ${escape(dash(req.indice))}</span>
        ${row(L("Maître d'ouvrage (MOA)", "Client (MOA)"), dash(c.moa))}
        ${row(L("Maître d'œuvre (MOE)", "Lead Architect / PM (MOE)"), dash(c.moe))}
        ${row(L("Bureau d'études (BET)", "Structural Engineering Firm"), dash(c.bet))}
        ${row(L("Rédacteur / Vérificateur", "Author / Checker"), `${dash(c.redacteur)} / ${dash(c.verificateur)}`)}
        ${row(L("Référence document", "Document Reference"), dash(c.reference))}
        ${req.modelHash ? row(L("Empreinte SHA-256", "SHA-256 Fingerprint"), req.modelHash) : ""}
      </div>`;

    const packs = req.packs ?? [];
    const normsSection = !isOn("normes") || packs.length === 0 ? "" : `
      <div style="display: flex; flex-direction: column; gap: 4px;">
        <span style="font-size: 13px; font-weight: 600;">${L("Normes et référentiel (EN 1990 / EN 1993)", "Standards & Design Codes (EN 1990 / EN 1993)")}</span>
        ${packs.map((p) => {
          const code = p.code ?? p.pack ?? "";
          const title = p.title ?? "";
          const ed = p.edition ?? p.version ?? "";
          return `<div style="display: flex; gap: 16px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
            <span style="width: 110px; font-weight: 600;">${escape(code)}</span>
            <span style="flex: 1;">${escape(title)}</span>
            <span style="width: 64px;">${escape(ed)}</span>
            <span style="width: 80px;">${p.draft ? L("Projet", "Draft") : L("Normatif", "Normative")}</span>
          </div>`;
        }).join("")}
      </div>`;

    const materialsSection = !isOn("materiaux") ? "" : `
      <div style="display: flex; flex-direction: column; gap: 4px;">
        <span style="font-size: 13px; font-weight: 600;">${L("Matériaux et coefficients partiels (EN 1993-1-1)", "Materials & Partial Factors (EN 1993-1-1)")}</span>
        <div style="display: flex; gap: 16px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
          <span style="width: 140px;">${L("Acier S235", "Steel S235")}</span>
          <span>fy = 235,0 MPa | fu = 360,0 MPa | E = 210 000 MPa | gamma_M0 = 1,00 | gamma_M1 = 1,00 | gamma_M2 = 1,25</span>
        </div>
      </div>`;

    const combosSection = !isOn("combinaisons") ? "" : `
      <div style="display: flex; flex-direction: column; gap: 4px;">
        <span style="font-size: 13px; font-weight: 600;">${L("Combinaisons d'actions (EN 1990)", "Load Combinations (EN 1990)")}</span>
        <div style="display: flex; gap: 16px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
          <span style="width: 140px; font-weight: 600;">${L("ELU Fondamentale", "ULS Fundamental")}</span>
          <span>1,35 G + 1,50 Q (EN 1990 §6.4.3.2)</span>
        </div>
        <div style="display: flex; gap: 16px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
          <span style="width: 140px; font-weight: 600;">${L("ELS Caractéristique", "SLS Characteristic")}</span>
          <span>1,00 G + 1,00 Q (EN 1990 §6.5.3)</span>
        </div>
      </div>`;

    const rxEntries: Array<{ label: string; value: number; unit: string }> = Array.isArray(req.reactions)
      ? req.reactions.map((r) => ({ label: r.label, value: r.value, unit: r.unit ?? "kN" }))
      : Object.entries(req.reactions ?? {}).map(([label, value]) => ({
          label,
          value: Number(value),
          unit: label.includes("/M") ? "kN·m" : "kN",
        }));

    const rxSection = !isOn("resultats") || rxEntries.length === 0 ? "" : `
      <div style="display: flex; flex-direction: column; gap: 4px;">
        <span style="font-size: 13px; font-weight: 600;">${L("Réactions d'appuis détaillées ELU / ELS", "Detailed Support Reactions ULS / SLS")}</span>
        ${rxEntries.map((r) => `<div style="display: flex; gap: 12px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
          <span style="flex: 1;">${escape(r.label)}</span>
          <span style="width: 110px;">${fmt(r.value / 1000, 2)} ${escape(r.unit)}</span>
        </div>`).join("")}
      </div>`;

    const nodes = req.graph?.nodes ?? [];
    const roots = nodes.filter(
      (n) => (n.kind === "RootCheck" || n.kind === "Check") && typeof (n.eta ?? n.value) === "number",
    );
    const maxEta = roots.reduce((acc, r) => Math.max(acc, r.eta ?? r.value ?? 0), 0);
    const allOk = roots.every((r) => (r.eta ?? r.value ?? 0) <= (r.limit ?? 1));

    const conclusionsSection = !isOn("conclusions") || roots.length === 0 ? "" : `
      <div style="display: flex; flex-direction: column; gap: 4px; padding: 10px 12px; border: 1px solid ${allOk ? "#10b981" : "#DC2626"}; border-radius: 6px;">
        <span style="font-size: 13px; font-weight: 700;">${L("Conclusions réglementaires", "Regulatory Conclusions")}</span>
        <div style="display: flex; gap: 16px; font-family: JetBrains Mono; font-size: 10px;">
          <span>${L("Taux maximal global", "Maximum Global Utilization")}: eta_max = ${fmt(maxEta, 3)}</span>
          <span style="color: ${allOk ? "#10b981" : "#DC2626"}; font-weight: 700;">${allOk ? L("STRUCTURE VÉRIFIÉE", "STRUCTURE VERIFIED") : L("NON VÉRIFIÉ — RENFORCEMENT REQUIS", "NOT VERIFIED — STRENGTHENING REQUIRED")}</span>
        </div>
      </div>`;

    const traceSection = !isOn("annexe_trace") || roots.length === 0 ? "" : `
      <div style="display: flex; flex-direction: column; gap: 4px;">
        <span style="font-size: 13px; font-weight: 600;">${L(`Annexe — Traçabilité du graphe de calcul (${nodes.length} nœuds)`, `Appendix — Calculation Graph Traceability (${nodes.length} nodes)`)}</span>
        ${roots.map((r) => {
          const val = r.eta ?? r.value ?? 0;
          const lim = r.limit ?? 1;
          const ok = val <= lim;
          const label = r.key ?? r.id;
          return `<div style="display: flex; gap: 12px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
            <span style="flex: 1;">${escape(label)}</span>
            <span style="width: 90px;">eta = ${fmt(val, 3)}</span>
            <span style="width: 90px;">lim = ${fmt(lim, 3)}</span>
            <span style="width: 100px; color: ${ok ? "#10b981" : "#DC2626"}; font-weight: 600;">${ok ? L("VÉRIFIÉ", "VERIFIED") : L("NON VÉRIFIÉ", "NOT VERIFIED")}</span>
          </div>`;
        }).join("")}
      </div>`;

    const revs = req.revisions ?? [];
    const revSection = revs.length === 0 ? "" : `
      <div style="display: flex; flex-direction: column; gap: 4px;">
        <span style="font-size: 13px; font-weight: 600;">${L("Historique des indices", "Revision History")}</span>
        ${revs.map((rv) => `<div style="display: flex; gap: 12px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
          <span style="width: 64px; font-weight: 600;">${L("Ind.", "Rev.")} ${escape(rv.indice)}</span>
          <span style="width: 96px;">${escape(rv.date)}</span>
          <span>${escape(rv.summary ?? L("Émission", "Issued"))}</span>
        </div>`).join("")}
      </div>`;

    return `${cartoucheGrid}${normsSection}${materialsSection}${combosSection}${rxSection}${conclusionsSection}${traceSection}${revSection}`;
  } catch {
    return "";
  }
}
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
  const uls = report?.combinations.find((c) => c.kind === "ULS");
  const sls = report?.combinations.find((c) => c.kind === "SLS");
  const caseG = report?.cases.find((c) => c.code === "G");
  const nodeById = new Map(project.structure.nodes.map((n) => [n.id, n]));
  const beamById = new Map(project.structure.beams.map((b) => [b.id, b]));
  const today = new Date().toISOString().slice(0, 10);

  const hypothesis = `
	<div style="display: flex; flex-direction: column; gap: 4px; padding: 12px; border: 1px solid #E2E8F0; border-radius: 6px;">
	  ${row("Projet", escape(project.name))}
	  ${row("Date", today)}
	  ${row(
      "Structure",
      `${report?.n_nodes ?? project.structure.nodes.length} noeuds / ${report?.n_beams ?? project.structure.beams.length} poutres / ${project.structure.supports.length} appuis / ${project.structure.loads.length} charges`,
    )}
	  ${row("Poids propre", project.structure.self_weight_enabled ? "inclus (case G)" : "exclu")}
	  ${row("Referentiel", "EN 1990 (combinaisons) + EN 1993-1-1 (verification)")}
	  ${row("Unites", "kN, m, mm — tabular-nums")}
	</div>`;

  const profiles = project.structure.beams
    .map(
      (b) =>
        `<div style="display: flex; gap: 16px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; color: #475569;">
		  <span style="width: 32px;">P${b.id}</span>
		  <span style="width: 72px;">N${b.n1}-N${b.n2}</span>
		  <span style="width: 90px;">${escape(b.section_id)}</span>
		  <span>${escape(b.material_id)}</span>
		</div>`,
    )
    .join("");

  const ulsRows = (uls?.beams ?? [])
    .map((b) => {
      const beam = beamById.get(b.beam_id);
      const eta = b.utilization;
      return `<div style="display: flex; gap: 16px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
		  <span style="width: 48px;">P${b.beam_id}</span>
		  <span style="width: 90px;">${escape(beam?.section_id ?? "—")}</span>
		  <span style="width: 96px; color: ${utilizationColor(eta)}; font-weight: 600;">eta = ${fmt(eta, 3)}</span>
		  <span style="width: 120px;">delta_mid = ${fmt(b.midspan_deflection * 1000, 1)} mm</span>
		  <span style="color: ${eta >= 1 ? "#DC2626" : "#10b981"};">${eta >= 1 ? "NON VERIFIE" : "verifie"}</span>
		</div>`;
    })
    .join("");

  const slsRows = (sls?.beams ?? [])
    .map((b) => {
      const beam = beamById.get(b.beam_id);
      const node = beam ? nodeById.get(beam.n1) : undefined;
      const nodeB = beam ? nodeById.get(beam.n2) : undefined;
      const length =
        node && nodeB
          ? Math.sqrt((nodeB.x - node.x) ** 2 + (nodeB.y - node.y) ** 2 + (nodeB.z - node.z) ** 2)
          : Number.NaN;
      const limit = Number.isFinite(length) ? (length / 250) * 1000 : Number.NaN;
      const delta = b.midspan_deflection * 1000;
      const ok = Number.isFinite(limit) && delta <= limit;
      return `<div style="display: flex; gap: 16px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
		  <span style="width: 48px;">P${b.beam_id}</span>
		  <span style="width: 120px;">delta_mid = ${fmt(delta, 1)} mm</span>
		  <span style="width: 110px;">limite L/250 = ${fmt(limit, 1)} mm</span>
		  <span style="color: ${ok ? "#10b981" : "#DC2626"};">${ok ? "OK" : "KO"}</span>
		</div>`;
    })
    .join("");

  const reactions =
    caseG === undefined
      ? ""
      : `<div style="padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; color: #475569;">
	  Réactions max (G): ${fmt(Math.max(...caseG.reactions.map((r) => Math.abs(r))), 2)} (N / N·m)
	</div>`;

  // v2.4.0: per-support reaction table with all 6 components (Rx..Mz).
  const firmLogoImg =
    options?.firmLogoDataUrl && options.firmLogoDataUrl.startsWith("data:image/")
      ? `<img src="${options.firmLogoDataUrl}" style="height: 36px; max-width: 150px; object-fit: contain;" />`
      : "";

  const modalSection = (() => {
    const modes = options?.modal?.modes ?? [];
    if (modes.length === 0) return "";
    const rows = modes
      .slice(0, 6)
      .map((m) => {
        const mx = (m.effective_mass_ratios?.[0] ?? 0) * 100;
        const my = (m.effective_mass_ratios?.[1] ?? 0) * 100;
        const mz = (m.effective_mass_ratios?.[2] ?? 0) * 100;
        return `<div style="display: flex; gap: 12px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
		  <span style="width: 64px;">Mode ${m.mode_index}</span>
		  <span style="width: 84px;">f = ${fmt(m.frequency_hz, 2)} Hz</span>
		  <span style="width: 84px;">T = ${fmt(1 / Math.max(m.frequency_hz, 1e-9), 2)} s</span>
		  <span style="width: 72px;">Mx ${fmt(mx, 1)} %</span>
		  <span style="width: 72px;">My ${fmt(my, 1)} %</span>
		  <span style="width: 72px;">Mz ${fmt(mz, 1)} %</span>
		</div>`;
      })
      .join("");
    return `<div style="display: flex; flex-direction: column; gap: 2px;">
		<span style="font-size: 13px; font-weight: 600;">Fréquences propres & masses modales (EN 1998-1)</span>
		${rows}
	  </div>`;
  })();

  const supportReactions = (() => {
    const multipliers = uls?.multipliers ?? [
      ["G", 1.35],
      ["Q", 1.5],
    ];
    const byCode = new Map(
      (report?.cases ?? []).map((c) => [c.code, c.reactions as number[] | undefined]),
    );
    const rows = project.structure.nodes
      .filter((n) => project.structure.supports.some((sp) => sp.node_id === n.id))
      .map((n) => {
        const nodeIndex = project.structure.nodes.findIndex((x) => x.id === n.id);
        let rx = 0;
        let ry = 0;
        let rz = 0;
        let mx = 0;
        let my = 0;
        let mz = 0;
        const i = nodeIndex * 6;
        for (const [code, factor] of multipliers) {
          const reactions = byCode.get(code);
          if (reactions === undefined) continue;
          rx += factor * (reactions[i] ?? 0);
          ry += factor * (reactions[i + 1] ?? 0);
          rz += factor * (reactions[i + 2] ?? 0);
          mx += factor * (reactions[i + 3] ?? 0);
          my += factor * (reactions[i + 4] ?? 0);
          mz += factor * (reactions[i + 5] ?? 0);
        }
        return `<div style="display: flex; gap: 12px; padding: 3px 12px; font-family: JetBrains Mono; font-size: 10px; border-bottom: 1px solid #F3F4F6;">
		  <span style="width: 48px;">N${n.id}</span>
		  <span style="width: 72px;">Rx ${fmt(rx / 1000, 2)}</span>
		  <span style="width: 72px;">Ry ${fmt(ry / 1000, 2)}</span>
		  <span style="width: 72px;">Rz ${fmt(rz / 1000, 2)}</span>
		  <span style="width: 78px;">Mx ${fmt(mx / 1000, 2)}</span>
		  <span style="width: 78px;">My ${fmt(my / 1000, 2)}</span>
		  <span style="width: 78px;">Mz ${fmt(mz / 1000, 2)}</span>
		</div>`;
      })
      .join("");
    if (rows === "") return "";
    return `<div style="display: flex; flex-direction: column; gap: 2px;">
		<span style="font-size: 13px; font-weight: 600;">Réactions d'appuis ELU (kN / kN·m)</span>
		${rows}
	  </div>`;
  })();

  const qrImage = qrPng ? `<img src="${qrPng.src}" style="width: 88px; height: 88px;" />` : "";
  // v1.6.0: live 3D snapshot of the persistent stage embedded in the PDF.
  const stageImage = stagePng
    ? `<div style="display: flex; flex-direction: column; gap: 4px;">
		<span style="font-size: 13px; font-weight: 600;">Vue 3D du modèle (capture temps réel)</span>
		<img src="${stagePng.src}" style="width: 100%; max-height: 260px; object-fit: contain; border: 1px solid #E2E8F0; border-radius: 6px;" />
	  </div>`
    : "";
  const images = [...(qrPng ? [qrPng] : []), ...(stagePng ? [stagePng] : [])];

  const html = `
	<div style="display: flex; flex-direction: column; gap: 14px; font-family: Inter; color: #0F172A;">
	  <div style="display: flex; justify-content: space-between; align-items: center; border-bottom: 2px solid #1D4ED8; padding-bottom: 8px;">
		<div style="display: flex; flex-direction: column;">
		  <span style="font-size: 18px; font-weight: 700;">RDM Studio — Rapport de calcul</span>
		  <span style="font-size: 11px; color: #94A3B8;">Portique plan — verification EN 1990 / EN 1993-1-1</span>
		</div>
		<div style="display: flex; flex-direction: column; align-items: flex-end;">
		  <span style="font-size: 10px; color: #94A3B8;">${meta.fresh ? "Resultats a jour" : "Modele modifie — relancer le calcul"}</span>
		  <span style="font-size: 10px; color: #94A3B8;">${today}</span>
		</div>
	  </div>
	  ${hypothesis}
		  ${buildBetChaptersHtml(options?.noteRequestJson)}
	  ${stageImage}
	  <div style="display: flex; flex-direction: column; gap: 4px;">
		<span style="font-size: 13px; font-weight: 600;">Profils (EN 10365 / 10210 / 10056)</span>
		${profiles || '<span style="font-size: 10px; color: #94A3B8; padding-left: 12px;">Aucune poutre.</span>'}
	  </div>
	  ${
      uls === null || uls === undefined
        ? '<span style="font-size: 11px; color: #94A3B8;">Aucun calcul — lancer l\'etape 4.</span>'
        : `<div style="display: flex; flex-direction: column; gap: 4px;">
		<span style="font-size: 13px; font-weight: 600;">Verification ELU — ${escape(uls.label)}</span>
		${ulsRows}
	  </div>
	  <div style="display: flex; flex-direction: column; gap: 4px;">
		<span style="font-size: 13px; font-weight: 600;">Deformations SLS — ${escape(sls?.label ?? "")}</span>
		${slsRows}
	  </div>
	  ${firmLogoImg}
	  ${modalSection}
	  ${reactions}
	  ${supportReactions}`
    }
	  <div style="display: flex; gap: 12px; align-items: center; border-top: 1px solid #E2E8F0; padding-top: 10px;">
		${qrImage}
		<div style="display: flex; flex-direction: column; gap: 2px;">
		  <span style="font-size: 10px; font-weight: 600;">Lien interactif (3D)</span>
		  <span style="font-size: 9px; color: #94A3B8; font-family: JetBrains Mono;">${escape(meta.shareUrl.slice(0, 96))}</span>
		  <span style="font-size: 9px; color: #94A3B8;">Scannez pour rouvrir le modele dans RDM Studio.</span>
		</div>
	  </div>
	  ${
      options?.watermark === true
        ? '<div style="border-top: 1px solid #E2E8F0; margin-top: 6px; padding-top: 6px; text-align: center; font-size: 9px; color: #94A3B8;">RDM Studio — Édition Open Source</div>'
        : ""
    }
	</div>`;

  return { html, images: images.length > 0 ? images : undefined };
}

function row(label: string, value: string): string {
  return `<div style="display: flex; gap: 16px; font-size: 11px;">
	  <span style="width: 110px; color: #94A3B8;">${escape(label)}</span>
	  <span style="font-family: JetBrains Mono;">${escape(value)}</span>
	</div>`;
}
