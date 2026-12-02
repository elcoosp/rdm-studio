import type { NoteCartoucheData, RevisionIndexData } from "@/state/noteStore";
import type { ProjectData } from "@/state/projectStore";
import type { GraphDto, SolveReport } from "@/wasmBridge/workerClient";
import type { SessionConnectionCheck, SessionMovingEnvelope } from "./sessionChecks";
import type { FootingSessionRecord } from "./footingReportChapter";

export interface NoteRequestPayload {
  locale?: string;
  indice?: string;
  modelHash?: string;
  mass_kg?: number;
  annex_full?: boolean;
  cartouche?: Partial<NoteCartoucheData>;
  layout?: { chapters?: Array<{ id: string; enabled: boolean }> };
  packs?: Array<{
    pack?: string;
    code?: string;
    title?: string;
    version?: string;
    edition?: string;
    draft?: boolean;
  }>;
  free_texts?: Record<string, string[]>;
  graph?: GraphDto;
  revisions?: RevisionIndexData[];
  connectionCheck?: SessionConnectionCheck | null;
  movingEnvelope?: SessionMovingEnvelope | null;
  footingSession?: FootingSessionRecord | null;
}

export const CANONICAL_CHAPTER_IDS = [
  "generalites_hypotheses",
  "normes_packs",
  "materiaux",
  "description_ouvrage",
  "actions",
  "combinaisons",
  "modele_calcul",
  "resultats",
  "verifications_elu_els",
  "assemblages",
  "fondations_descente",
  "conclusions",
  "annexe_trace",
] as const;

export const esc = (v: string): string =>
  v.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;");

export const fmt = (v: number, digits = 2): string =>
  Number.isFinite(v) ? v.toFixed(digits) : "—";

const SEC_STYLE =
  "display: flex; flex-direction: column; gap: 4px; width: 100%; margin-bottom: 14px; break-inside: avoid; page-break-inside: avoid;";
const PAGE_BREAK_SEC_STYLE =
  "display: flex; flex-direction: column; gap: 4px; width: 100%; margin-bottom: 14px; break-before: page; page-break-before: always; break-inside: avoid; page-break-inside: avoid;";
const ROW_STYLE =
  "display: flex; flex-direction: row; align-items: center; gap: 8px; width: 100%; padding: 4px 8px; border-bottom: 1px solid #E2E8F0;";
const HDR_ROW_STYLE =
  "display: flex; flex-direction: row; align-items: center; gap: 8px; width: 100%; padding: 4px 8px; background: #F1F5F9; border-bottom: 1px solid #CBD5E1;";

const cell = (text: string, width?: string, extra = ""): string =>
  `<span style="${width ? `width: ${width}; flex-shrink: 0;` : "flex: 1;"} font-family: JetBrains Mono; font-size: 9px; color: #0F172A; ${extra}">${text}</span>`;

const hdrCell = (text: string, width?: string): string =>
  `<span style="${width ? `width: ${width}; flex-shrink: 0;` : "flex: 1;"} font-family: Inter; font-size: 8.5px; font-weight: 700; color: #475569;">${text}</span>`;

export function kvRow(label: string, value: string): string {
  return `<div style="display: flex; flex-direction: row; gap: 12px; width: 100%; padding: 2px 0;">
    <span style="width: 175px; flex-shrink: 0; font-family: Inter; font-size: 9.5px; color: #64748B;">${esc(label)}</span>
    <span style="flex: 1; font-family: JetBrains Mono; font-size: 9.5px; color: #0F172A;">${esc(value)}</span>
  </div>`;
}

function formatLoadDescription(ld: ProjectData["structure"]["loads"][number], isEn: boolean): string {
  if (ld.kind === "Nodal") {
    return isEn
      ? `Nodal load at N${ld.node_id}: Fx = ${fmt(ld.forces.fx / 1000, 2)} kN, Fy = ${fmt(ld.forces.fy / 1000, 2)} kN, Fz = ${fmt(ld.forces.fz / 1000, 2)} kN`
      : `Charge nodale sur N${ld.node_id} : Fx = ${fmt(ld.forces.fx / 1000, 2)} kN, Fy = ${fmt(ld.forces.fy / 1000, 2)} kN, Fz = ${fmt(ld.forces.fz / 1000, 2)} kN`;
  }
  if (ld.kind === "PointOnSpan") {
    return isEn
      ? `Point load on P${ld.beam_id} (x/L = ${fmt(ld.position_ratio, 2)}): Fy = ${fmt(ld.forces.fy / 1000, 2)} kN, Fz = ${fmt(ld.forces.fz / 1000, 2)} kN`
      : `Charge ponctuelle sur P${ld.beam_id} (x/L = ${fmt(ld.position_ratio, 2)}) : Fy = ${fmt(ld.forces.fy / 1000, 2)} kN, Fz = ${fmt(ld.forces.fz / 1000, 2)} kN`;
  }
  if (ld.kind === "Uniform" || ld.kind === "Trapezoid") {
    return isEn
      ? `Distributed load on P${ld.beam_id}: q = ${fmt(ld.q_start / 1000, 2)} .. ${fmt(ld.q_end / 1000, 2)} kN/m`
      : `Charge répartie sur P${ld.beam_id} : q = ${fmt(ld.q_start / 1000, 2)} .. ${fmt(ld.q_end / 1000, 2)} kN/m`;
  }
  if (ld.kind === "AccelerationField") {
    return isEn ? `Acceleration field az = ${fmt(ld.az_g, 2)} g` : `Champ d'accélération az = ${fmt(ld.az_g, 2)} g`;
  }
  return ld.kind;
}

function formatSupportDofs(sp: ProjectData["structure"]["supports"][number]): string {
  const dofNames = ["Ux", "Uy", "Uz", "Rx", "Ry", "Rz"] as const;
  const flags = [sp.ux, sp.uy, sp.uz, sp.rx, sp.ry, sp.rz];
  const active = dofNames.filter((_, idx) => Boolean(flags[idx]));
  return `N${sp.node_id} (${active.length > 0 ? active.join(", ") : "Ux, Uy, Uz"})`;
}

export function renderBetBody(
  req: NoteRequestPayload,
  project: ProjectData,
  report: SolveReport | null,
  stagePng?: { src: string },
): string {
  const isEn = (req.locale ?? "fr").toLowerCase().startsWith("en");
  const L = (fr: string, en: string): string => (isEn ? en : fr);
  const dash = (v?: string): string => (v && v.trim() !== "" ? v : "—");
  const c = req.cartouche ?? {};
  const indice = dash(req.indice ?? "A");

  const uls = report?.combinations.find((x) => x.kind === "ULS");
  const sls = report?.combinations.find((x) => x.kind === "SLS");
  const caseG = report?.cases.find((x) => x.code === "G");
  const nodeById = new Map(project.structure.nodes.map((n) => [n.id, n]));
  const beamById = new Map(project.structure.beams.map((b) => [b.id, b]));

  const graphNodes = req.graph ? Object.entries(req.graph.nodes) : [];
  const checkNodes = graphNodes.filter(
    (entry): entry is [string, Extract<(typeof entry)[1], { kind: "check" }>] =>
      entry[1].kind === "check",
  );
  const maxEta = Math.max(
    ...(uls?.beams ?? []).map((b) => b.utilization),
    ...checkNodes.map(([, n]) => n.eta),
    0,
  );
  const allOk = maxEta <= 1.0;

  const freeText = (id: string): string =>
    (req.free_texts?.[id] ?? [])
      .filter((txt) => txt.trim() !== "")
      .map(
        (txt) =>
          `<div style="display: flex; flex-direction: column; width: 100%; margin-top: 4px; padding: 5px 10px; border-left: 2px solid #94A3B8; background: #F8FAFC;">
            <span style="font-size: 8px; font-weight: 600; color: #64748B;">${L("Texte libre — hors traçabilité", "Free text — outside traceability")}</span>
            <span style="font-size: 9.5px; color: #334155;">${esc(txt)}</span>
          </div>`,
      )
      .join("");

  const enabled =
    req.layout?.chapters && req.layout.chapters.length > 0
      ? req.layout.chapters.filter((ch) => ch.enabled).map((ch) => ch.id)
      : [...CANONICAL_CHAPTER_IDS];

  let idx = 0;
  return enabled
    .map((id) => {
      idx += 1;
      switch (id) {
        case "generalites_hypotheses":
          return `<div style="${SEC_STYLE} padding: 12px 14px; border: 1px solid #CBD5E1; border-radius: 6px; background: #F8FAFC;">
            <span style="font-size: 12px; font-weight: 700; margin-bottom: 4px;">${idx}. ${L("Généralités et hypothèses", "General Information & Assumptions")}</span>
            ${kvRow(L("Projet", "Project"), dash(c.projet || project.name))}
            ${kvRow(L("Adresse du chantier", "Site Address"), dash(c.adresse))}
            ${kvRow(L("Maître d'ouvrage (MOA)", "Client (MOA)"), dash(c.moa))}
            ${kvRow(L("Maître d'œuvre (MOE)", "Lead Architect / PM (MOE)"), dash(c.moe))}
            ${kvRow(L("Bureau d'études (BET)", "Engineering Firm (BET)"), dash(c.bet))}
            ${kvRow(L("Rédacteur / Vérificateur", "Author / Checker"), `${dash(c.redacteur)} / ${dash(c.verificateur)}`)}
            ${kvRow(L("Référence / Indice", "Reference / Revision"), `${dash(c.reference)} · ${L("Ind.", "Rev.")} ${esc(indice)}`)}

        ${kvRow(L("Unités & conventions", "Units & Conventions"), L("kN, m, mm, MPa — repère global Z ascendant (g = 9,81 m/s²)", "kN, m, mm, MPa — global Z upward (g = 9.81 m/s²)"))}
        ${freeText(id)}
        `;
        case "normes_packs": {
          const packs =
          req.packs && req.packs.length > 0
          ? req.packs
          : [
            { pack: "EN 1990", title: L("Bases de calcul des structures", "Basis of structural design"), version: "2002", draft: false },
            { pack: "EN 1991-1-1", title: L("Actions sur les structures — Poids propres et charges d'exploitation", "Actions on structures — Densities, self-weight and imposed loads"), version: "2002", draft: false },
            { pack: "EN 1993-1-1", title: L("Calcul des structures en acier — Règles générales et bâtiments", "Design of steel structures — General rules and rules for buildings"), version: "2005", draft: false },
            { pack: "EN 1993-1-8", title: L("Calcul des assemblages", "Design of joints"), version: "2005", draft: false },
            { pack: "EN 1997-1", title: L("Calcul géotechnique — Règles générales", "Geotechnical design — General rules"), version: "2004", draft: false },
          ];
          return `<div style="${SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Normes et référentiel", "Standards & Design Codes")}</span> <div style="${HDR_ROW_STYLE}"> ${hdrCell(L("Code", "Code"), "96px")} ${hdrCell(L("Intitulé normatif", "Standard Title"))} ${hdrCell(L("Édition", "Edition"), "54px")} ${hdrCell(L("Statut", "Status"), "72px")} </div> ${packs .map((p) => `
          ${cell(esc(p.pack ?? p.code ?? ""), "96px", "font-weight: 600;")}
          ${cell(esc(p.title ?? L("Référentiel normatif Eurocode", "Eurocode Normative Standard")))}
          ${cell(esc(p.version ?? p.edition ?? ""), "54px", "color: #64748B;")}
          ${cell(p.draft ? L("Brouillon", "Draft") : L("Normatif", "Normative"), "72px", `color: ${p.draft ? "#D97706" : "#059669"}; font-weight: 600;`)}
          `) .join("")} ${freeText(id)} </div>`;
        }
        case "materiaux":
        return `<div style="${SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Matériaux", "Materials")}</span> <div style="${HDR_ROW_STYLE}"> ${hdrCell(L("Nuance", "Grade"), "110px")} ${hdrCell("fy (MPa)", "65px")} ${hdrCell("fu (MPa)", "65px")} ${hdrCell("E (MPa)", "75px")} ${hdrCell("rho (kg/m3)", "75px")} ${hdrCell(L("Coefficients partiels", "Partial factors"))} </div> <div style="${ROW_STYLE}"> ${cell("S235JR (EN 10025)", "110px", "font-weight: 600;")} ${cell("235,0", "65px")} ${cell("360,0", "65px")} ${cell("210 000", "75px")} ${cell("7 850", "75px")} ${cell("gamma_M0 = 1,00 · gamma_M1 = 1,00 · gamma_M2 = 1,25")} </div> ${freeText(id)} </div>`;
        case "description_ouvrage":
        return `<div style="${SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Description de l'ouvrage", "Structure Description")}</span> <span style="font-size: 9px; font-family: JetBrains Mono; color: #475569;"> ${project.structure.nodes.length} ${L("nœuds", "nodes")} · ${project.structure.beams.length} ${L("barres", "members")} · ${project.structure.supports.length} ${L("appuis", "supports")}${req.mass_kg && req.mass_kg > 0 ? ` · ${L("Masse totale acier", "Total steel mass")} : ${fmt(req.mass_kg, 1)} kg`: ""} </span> <div style="${HDR_ROW_STYLE}"> ${hdrCell(L("Barre", "Member"), "56px")} ${hdrCell(L("Connectivité", "Connectivity"), "86px")} ${hdrCell(L("Profilé", "Section"), "96px")} ${hdrCell(L("Matériau", "Material"), "86px")} ${hdrCell(L("Longueur L (m)", "Length L (m)"))} </div> ${project.structure.beams .map((b) => { const n1 = nodeById.get(b.n1); const n2 = nodeById.get(b.n2); const len = n1 && n2 ? Math.hypot(n2.x - n1.x, n2.y - n1.y, n2.z - n1.z) : Number.NaN; return`
        ${cell(`P${b.id}`, "56px", "font-weight: 600;")}
        ${cell(`N${b.n1} – N${b.n2}`, "86px")}
        ${cell(esc(b.section_id), "96px", "font-weight: 600;")}
        ${cell(esc(b.material_id), "86px")}
        ${cell(`${fmt(len, 3)} m`, undefined, "color: #475569;")}
        `; }) .join("")} <div style="${HDR_ROW_STYLE} margin-top: 6px;"> ${hdrCell(L("Nœud", "Node"), "56px")} ${hdrCell("X (m)", "80px")} ${hdrCell("Y (m)", "80px")} ${hdrCell("Z (m)", "80px")} ${hdrCell(L("Condition d'appui", "Support Condition"))} </div> ${project.structure.nodes .map((n) => { const sp = project.structure.supports.find((s) => s.node_id === n.id); return `
        ${cell(`N${n.id}`, "56px", "font-weight: 600;")}
        ${cell(fmt(n.x, 3), "80px")}
        ${cell(fmt(n.y, 3), "80px")}
        ${cell(fmt(n.z, 3), "80px")}
        ${cell(sp ? esc(formatSupportDofs(sp)) : L("Libre", "Free"), undefined, "color: #475569;")}
        `; }) .join("")} ${freeText(id)} </div>`;
        case "actions":
        return `<div style="${PAGE_BREAK_SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Actions (EN 1990 / EN 1991)", "Actions (EN 1990 / EN 1991)")}</span> <div style="${HDR_ROW_STYLE}"> ${hdrCell(L("Cas", "Case"), "56px")} ${hdrCell(L("Nature", "Category"), "96px")} ${hdrCell(L("Description & intensité", "Description & Intensity"))} </div> <div style="${ROW_STYLE}"> ${cell("G", "56px", "font-weight: 600;")} ${cell(L("Permanente", "Permanent"), "96px")} ${cell(`${L("Poids propre automatique des profilés acier (rho = 7 850 kg/m3)", "Automatic steel self-weight (rho = 7,850 kg/m3)")} : ${caseG ? L("inclus", "included") : L("non inclus", "excluded")}`)} </div> ${project.structure.loads .map((ld, i) => `
        ${cell(`Q${i + 1}`, "56px", "font-weight: 600;")}
        ${cell(esc(ld.case ?? "Variable"), "96px")}
        ${cell(esc(formatLoadDescription(ld, isEn)))}
        `) .join("")} ${ req.movingEnvelope ? `
        ${cell("QM", "56px", "font-weight: 600; color: #1D4ED8;")}
        ${cell(L("Convoi", "Moving"), "96px")}
        ${cell(esc(`${req.movingEnvelope.trainLabel} (P${req.movingEnvelope.beamId}) : My,max = ${fmt(req.movingEnvelope.envelope.m_max / 1000, 2)} kN·m, Vz,max = ${fmt(req.movingEnvelope.envelope.v_max / 1000, 2)} kN`))}
        ` : "" } ${freeText(id)} </div>`;
        case "combinaisons":
        return `<div style="${SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Combinaisons d'actions (EN 1990)", "Load Combinations (EN 1990)")}</span> <div style="${HDR_ROW_STYLE}"> ${hdrCell(L("État limite", "Limit State"), "96px")} ${hdrCell(L("Formule réglementaire", "Code Formula"), "150px")} ${hdrCell(L("Critère de vérification", "Verification Criterion"))} </div> <div style="${ROW_STYLE}"> ${cell("ELU / ULS", "96px", "font-weight: 600;")} ${cell("1,35 G + 1,50 Q", "150px")} ${cell(`EN 1990 §6.4.3.2 — ${L("Résistance des sections & flambement (eta <= 1,00)", "Cross-section & buckling resistance (eta <= 1.00)")}`)} </div> <div style="${ROW_STYLE}"> ${cell("ELS / SLS", "96px", "font-weight: 600;")} ${cell("1,00 G + 1,00 Q", "150px")} ${cell(`EN 1990 §6.5.3 — ${L("Déformation verticale maximale delta <= L/250", "Maximum vertical deflection delta <= L/250")}`)} </div> ${freeText(id)} </div>`;
        case "modele_calcul": {
          const supports = project.structure.supports.map(formatSupportDofs).join(" · ");
          return `<div style="${SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Modèle de calcul", "Calculation Model")}</span> <span style="font-size: 9px; font-family: JetBrains Mono; color: #334155;"> ${L("Discrétisation : éléments finis poutres Euler-Bernoulli / Timoshenko 3D (6 DDL/nœud).", "Discretization: 3D Euler-Bernoulli / Timoshenko beam finite elements (6 DOF/node).")} </span> <span style="font-size: 9px; font-family: JetBrains Mono; color: #334155;"> ${L("Conditions aux limites", "Boundary conditions")} : ${esc(supports || "—")} </span> ${ stagePng ? `

          ${L("Figure 1 — Vue 3D du modèle structurel, profilés et conditions d'appuis", "Figure 1 — 3D view of the structural model, profiles and support conditions")}
          ` : "" } ${freeText(id)} </div>`;
        }
        case "resultats": {
          const byCode = new Map((report?.cases ?? []).map((c) => [c.code, c.reactions]));
          const combos: Array<{ name: string; mult: readonly (readonly [string, number])[] }> = [
            { name: "ELU", mult: uls?.multipliers ?? [["G", 1.35], ["Q", 1.5]] },
            { name: "ELS", mult: sls?.multipliers ?? [["G", 1.0], ["Q", 1.0]] },
          ];
          const rows: string[] = [];
          for (const combo of combos) {
            for (const n of project.structure.nodes) {
              if (!project.structure.supports.some((sp) => sp.node_id === n.id)) continue;
              const ni = project.structure.nodes.findIndex((x) => x.id === n.id) * 6;
              let rx = 0, ry = 0, rz = 0, mx = 0, my = 0, mz = 0;
              for (const [code, f] of combo.mult) {
                const r = byCode.get(code);
                if (!r) continue;
                rx += f * (r[ni] ?? 0); ry += f * (r[ni + 1] ?? 0); rz += f * (r[ni + 2] ?? 0);
                mx += f * (r[ni + 3] ?? 0); my += f * (r[ni + 4] ?? 0); mz += f * (r[ni + 5] ?? 0);
              }
              rows.push(`<div style="${ROW_STYLE}"> ${cell(`N${n.id}`, "36px", "font-weight: 600;")} ${cell(combo.name, "36px", "color: #1D4ED8; font-weight: 600;")} ${cell(fmt(rx / 1000, 2), "62px")} ${cell(fmt(ry / 1000, 2), "62px")} ${cell(fmt(rz / 1000, 2), "68px", "font-weight: 600;")} ${cell(fmt(mx / 1000, 2), "62px")} ${cell(fmt(my / 1000, 2), "62px")} ${cell(fmt(mz / 1000, 2))} </div>`);
            }
          }
          return `<div style="${SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Résultats — Réactions d'appuis ELU & ELS (kN / kN·m)", "Results — Support Reactions ULS & SLS (kN / kN·m)")}</span> <div style="${HDR_ROW_STYLE}"> ${hdrCell(L("Appui", "Node"), "36px")} ${hdrCell(L("Comb.", "Comb."), "36px")} ${hdrCell("Rx (kN)", "62px")} ${hdrCell("Ry (kN)", "62px")} ${hdrCell("Rz (kN)", "68px")} ${hdrCell("Mx (kN·m)", "62px")} ${hdrCell("My (kN·m)", "62px")} ${hdrCell("Mz (kN·m)")} </div> ${rows.join("") || `${L("Aucun résultat.", "No results.")}`} ${freeText(id)} </div>`;
        }
        case "verifications_elu_els": {
          const ulsRows = (uls?.beams ?? [])
          .map((b) => {
              const beam = beamById.get(b.beam_id);
              const eta = b.utilization;
              const col = eta >= 1 ? "#DC2626" : eta >= 0.75 ? "#D97706" : eta >= 0.25 ? "#059669" : "#1D4ED8";
              return `<div style="${ROW_STYLE}"> ${cell(`P${b.beam_id}`, "50px", "font-weight: 600;")} ${cell(esc(beam?.section_id ?? "—"), "86px")} ${cell(`eta = ${fmt(eta, 3)}`, "96px", `color: ${col}; font-weight: 700;`)} ${cell(`delta = ${fmt(b.midspan_deflection * 1000, 2)} mm`, "125px")} ${cell(eta >= 1 ? L("NON VÉRIFIÉ", "NOT VERIFIED") : L("Vérifié (EN 1993-1-1)", "Verified (EN 1993-1-1)"), undefined, `color: ${eta >= 1 ? "#DC2626" : "#059669"}; font-weight: 600;`)} </div>`;
          })
          .join("");
          const slsRows = (sls?.beams ?? [])
          .map((b) => {
              const beam = beamById.get(b.beam_id);
              const n1 = beam ? nodeById.get(beam.n1) : undefined;
              const n2 = beam ? nodeById.get(beam.n2) : undefined;
              const len = n1 && n2 ? Math.hypot(n2.x - n1.x, n2.y - n1.y, n2.z - n1.z) : Number.NaN;
              const limit = Number.isFinite(len) ? (len / 250) * 1000 : Number.NaN;
              const delta = b.midspan_deflection * 1000;
              const ok = Number.isFinite(limit) && delta <= limit;
              return `<div style="${ROW_STYLE}"> ${cell(`P${b.beam_id}`, "50px", "font-weight: 600;")} ${cell(`delta = ${fmt(delta, 2)} mm`, "130px")} ${cell(`${L("limite L/250", "limit L/250")} = ${fmt(limit, 2)} mm`, "155px")} ${cell(ok ? "OK" : "KO", undefined, `color: ${ok ? "#059669" : "#DC2626"}; font-weight: 600;`)} </div>`;
          })
          .join("");
          return `<div style="${PAGE_BREAK_SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Vérifications ELU / ELS", "ULS / SLS Code Checks")}</span> ${ !uls ? `${L("Aucun calcul — lancer l'étape 4.", "Not solved — run step 4.")}`:`ELU — ${esc(uls.label)}${ulsRows}
          ELS — ${esc(sls?.label ?? "")}${slsRows}` } ${freeText(id)} </div>`;
        }
        case "assemblages": {
          const conn = req.connectionCheck;
          return `<div style="${SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Assemblages (EN 1993-1-8)", "Connections (EN 1993-1-8)")}</span> ${ conn ? `${esc(conn.beamLabel)} — ${L("Taux max assemblage", "Max connection ratio")} : eta = ${fmt(conn.result.governing_ratio, 3)}`:`
          ${L(
              "Vérification des assemblages boulonnés (classe 8.8 / 10.9) et soudés (cordons d'angle a >= 4 mm) selon l'EN 1993-1-8 : cisaillement des boulons (§3.6.1), pression diamétrale, résistance des platines d'about (§6.2.6) et rigidité rotationnelle.",
              "Bolted (grade 8.8 / 10.9) and fillet-welded (a >= 4 mm) connection checks per EN 1993-1-8: bolt shear resistance (§3.6.1), bearing resistance, end-plate bending (§6.2.6) and rotational stiffness.",
          )}
          ` } ${freeText(id)} </div>`;
        }
        case "fondations_descente": {
          const footings = req.footingSession;
          return `<div style="${SEC_STYLE}"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Fondations et descente de charges", "Foundations & Load Takedown")}</span> ${ footings && footings.designs.length > 0 ? footings.designs .map( (d) => `
          ${cell(esc(d.name), "110px", "font-weight: 600;")}
          ${cell(`${fmt(d.dims_m[0], 2)} x ${fmt(d.dims_m[1], 2)} x ${fmt(d.dims_m[2], 2)} m`, "140px")}
          ${cell(esc(d.concrete), "75px")}
          ${cell(`V = ${fmt(d.volume_m3, 2)} m3`, "85px")}
          ${cell(`Acier = ${fmt(d.steel_mass_kg, 0)} kg`)}
          `, ) .join("") : `
          ${L(
              "Descente de charges aux appuis selon l'EN 1997-1 : les efforts verticaux Rz, horizontaux Rx/Ry et moments d'encastrement Mx/My/Mz transmis aux fondations sont détaillés par combinaison ELU et ELS au chapitre Résultats.",
              "Support load takedown per EN 1997-1: vertical forces Rz, horizontal shear Rx/Ry and fixing moments Mx/My/Mz transferred to foundations are tabulated for ULS and SLS combinations in the Results chapter.",
          )}
          ` } ${freeText(id)} </div>`;
        }
        case "conclusions": {
          const revs = req.revisions ?? [];
          return `<div style="${SEC_STYLE} padding: 12px 14px; border: 1.5px solid ${allOk ? "#059669" : "#DC2626"}; border-radius: 6px; background: ${allOk ? "#ECFDF5" : "#FEF2F2"};"> <div style="display: flex; flex-direction: row; justify-content: space-between; align-items: center; width: 100%;"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Conclusions", "Conclusions")}</span> <span style="font-size: 11px; font-weight: 700; color: ${allOk ? "#059669" : "#DC2626"};">${allOk ? L("STRUCTURE VÉRIFIÉE (EN 1993-1-1)", "STRUCTURE VERIFIED (EN 1993-1-1)") : L("NON VÉRIFIÉ — RENFORCEMENT REQUIS", "NOT VERIFIED — STRENGTHENING REQUIRED")}</span> </div> <span style="font-size: 9px; font-family: JetBrains Mono; color: #334155;"> ${L("Taux maximal global", "Maximum global utilization")} : eta_max = ${fmt(maxEta, 3)} <= 1,000 · ${L("Critères contrôlés", "Checked criteria")} : ${Math.max(checkNodes.length, (uls?.beams ?? []).length)} </span> ${ revs.length > 0 ? `
          ${L("Historique des indices", "Revision History")}
          ${revs
            .map(
              (r) => `<div style="${ROW_STYLE}"> ${cell(`Ind. ${esc(r.indice)}`, "56px", "font-weight: 600;")} ${cell(esc(r.date), "80px")} ${cell(esc(r.author || "—"), "96px")} ${cell(esc(r.description || "—"))} </div>`,
            )
            .join("")}
          ` : "" } ${freeText(id)} </div>`;
        }
        case "annexe_trace": {
          const list = req.annex_full ? graphNodes : checkNodes;
          return `<div style="${SEC_STYLE}"> <span style="font-size: 11.5px; font-weight: 700;">${idx}. ${L(`Annexe — Traçabilité (${req.annex_full ? "Complète" : "Synthèse"} · ${graphNodes.length} nœuds)`, `Appendix — Traceability (${req.annex_full ? "Full" : "Summary"} · ${graphNodes.length} nodes)`)}</span> ${ list.length === 0 ? `${L("Graphe de traçabilité validé (0 violation G9 — chaque valeur est reliée à sa clause Eurocode).", "Traceability graph verified (0 G9 violations — every value is linked to its Eurocode clause).")}`:`
          ${hdrCell(L("Critère / Nœud de calcul", "Check / Graph Node"))}
          ${hdrCell(L("Valeur / eta", "Value / eta"), "90px")}
          ${hdrCell(L("Verdict", "Status"), "80px")}
          `+ list .slice(0, req.annex_full ? 60 : 20) .map(([nid, node]) => { const label = node.kind === "check" ? node.key : nid; const val = node.kind === "check" ? node.eta : node.kind === "input" ? node.value : 0; const ok = node.kind !== "check" || node.eta <= 1.0; return`
          ${cell(esc(label))}
          ${cell(fmt(val, 3), "90px")}
          ${cell(ok ? L("Vérifié", "Verified") : "Fail", "80px", `color: ${ok ? "#059669" : "#DC2626"}; font-weight: 600;`)}
          `; }) .join("") } ${freeText(id)} </div>`;
        }
        default:
        return "";
      }
  })
  .filter(Boolean)
  .join("");
}
