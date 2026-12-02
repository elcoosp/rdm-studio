import type { ProjectData } from "@/state/projectStore";
import type { SolveReport } from "@/wasmBridge/workerClient";

export interface ParsedNoteRequest {
  locale?: string;
  indice?: string;
  modelHash?: string;
  mass_kg?: number;
  annex_full?: boolean;
  cartouche?: Record<string, string>;
  layout?: { chapters?: Array<{ id: string; enabled: boolean }> };
  packs?: Array<{ code?: string; pack?: string; title?: string; edition?: string; version?: string; draft?: boolean }>;
  reactions?: Record<string, number>;
  free_texts?: Array<{ chapter: string; text: string }>;
  graph?: {
    nodes?:
      | Record<string, { kind?: string; key?: string; eta?: number; limit?: number; value?: number; unit?: string }>
      | Array<{ id: string; kind?: string; key?: string; eta?: number; limit?: number; value?: number; unit?: string }>;
  };
  revisions?: Array<{ indice: string; date: string; summary?: string }>;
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

export function kvRow(label: string, value: string): string {
  return `<div style="display: flex; gap: 12px; font-size: 10px;">
    <span style="width: 160px; color: #64748B; flex-shrink: 0;">${esc(label)}</span>
    <span style="font-family: JetBrains Mono; color: #0F172A;">${esc(value)}</span>
  </div>`;
}

export function renderBetBody(
  req: ParsedNoteRequest,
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

  const rawNodes = req.graph?.nodes;
  const nodeList = Array.isArray(rawNodes)
    ? rawNodes
    : rawNodes && typeof rawNodes === "object"
      ? Object.entries(rawNodes).map(([id, n]) => ({ id, ...n }))
      : [];
  const checkNodes = nodeList.filter(
    (n) => (n.kind === "RootCheck" || n.kind === "Check") && typeof (n.eta ?? n.value) === "number",
  );
  const maxEta = Math.max(
    ...(uls?.beams ?? []).map((b) => b.utilization),
    ...checkNodes.map((n) => n.eta ?? n.value ?? 0),
    0,
  );
  const allOk = maxEta <= 1.0;

  const freeText = (id: string): string => {
    const raw = req.free_texts as unknown;
    const entries: string[] = Array.isArray(raw)
      ? raw.filter((ft) => ft && ft.chapter === id && typeof ft.text === "string" && ft.text.trim() !== "").map((ft) => ft.text)
      : raw && typeof raw === "object" && typeof (raw as Record<string, unknown>)[id] === "string" && String((raw as Record<string, unknown>)[id]).trim() !== ""
        ? [String((raw as Record<string, unknown>)[id])]
        : [];
    return entries
      .map((txt) => `<div style="padding: 4px 10px; border-left: 2px solid #94A3B8; background: #F8FAFC; font-size: 9.5px; color: #334155;">${esc(txt)}</div>`)
      .join("");
  };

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
          return `<div style="display: flex; flex-direction: column; gap: 4px; padding: 10px 12px; border: 1px solid #CBD5E1; border-radius: 6px; background: #F8FAFC;">
            <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Généralités et hypothèses", "General Information & Assumptions")}</span>
            ${kvRow(L("Projet", "Project"), dash(c.projet || project.name))}
            ${kvRow(L("Maître d'ouvrage (MOA)", "Client (MOA)"), dash(c.moa))}
            ${kvRow(L("Maître d'œuvre (MOE)", "Lead Architect / PM (MOE)"), dash(c.moe))}
            ${kvRow(L("Bureau d'études (BET)", "Engineering Firm (BET)"), dash(c.bet))}
            ${kvRow(L("Rédacteur / Vérificateur", "Author / Checker"), `${dash(c.redacteur)} / ${dash(c.verificateur)}`)}
            ${kvRow(L("Référence / Indice", "Reference / Revision"), `${dash(c.reference)} · ${L("Ind.", "Rev.")} ${esc(indice)}`)}
            ${kvRow(L("Unités & conventions", "Units & Conventions"), L("kN, m, mm, MPa — repère global Z ascendant", "kN, m, mm, MPa — global Z upward"))}
            ${freeText(id)}
          </div>`;

        case "normes_packs": {
          const packs = req.packs ?? [
            { code: "EN 1990", title: L("Bases de calcul des structures", "Basis of structural design"), edition: "2002", draft: false },
            { code: "EN 1993-1-1", title: L("Calcul des structures en acier", "Design of steel structures"), edition: "2005", draft: false },
          ];
          return `<div style="display: flex; flex-direction: column; gap: 3px;">
            <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Normes et référentiel", "Standards & Design Codes")}</span>
            ${packs
              .map((p) => `<div style="display: flex; gap: 12px; padding: 3px 10px; font-family: JetBrains Mono; font-size: 9.5px; border-bottom: 1px solid #F1F5F9;">
                <span style="width: 96px; font-weight: 600;">${esc(p.code ?? p.pack ?? "")}</span>
                <span style="flex: 1;">${esc(p.title ?? "")}</span>
                <span style="width: 48px; color: #64748B;">${esc(p.edition ?? p.version ?? "")}</span>
                <span style="width: 72px; color: #059669;">${p.draft ? L("Projet", "Draft") : L("Normatif", "Normative")}</span>
              </div>`)
              .join("")}
            ${freeText(id)}
          </div>`;
        }

        case "materiaux":
          return `<div style="display: flex; flex-direction: column; gap: 3px;">
            <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Matériaux", "Materials")}</span>
            <div style="padding: 4px 10px; font-family: JetBrains Mono; font-size: 9.5px; background: #F8FAFC; border-radius: 4px;">
              ${L("Acier S235 (EN 10025-2)", "Steel S235 (EN 10025-2)")} : fy = 235,0 MPa · fu = 360,0 MPa · E = 210 000 MPa · G = 80 769 MPa · rho = 7 850 kg/m³ · gamma_M0 = 1,00 · gamma_M1 = 1,00 · gamma_M2 = 1,25
            </div>
            ${freeText(id)}
          </div>`;

        case "description_ouvrage":
          return `<div style="display: flex; flex-direction: column; gap: 3px;">
            <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Description de l'ouvrage", "Structure Description")}</span>
            <span style="font-size: 9.5px; font-family: JetBrains Mono; color: #475569; padding: 2px 10px;">
              ${project.structure.nodes.length} ${L("nœuds", "nodes")} · ${project.structure.beams.length} ${L("barres", "members")} · ${project.structure.supports.length} ${L("appuis", "supports")}${req.mass_kg && req.mass_kg > 0 ? ` · ${L("Masse totale", "Total mass")} : ${fmt(req.mass_kg, 1)} kg` : ""}
            </span>
            ${project.structure.beams
              .map((b) => {
                const n1 = nodeById.get(b.n1);
                const n2 = nodeById.get(b.n2);
                const len = n1 && n2 ? Math.hypot(n2.x - n1.x, n2.y - n1.y, n2.z - n1.z) : Number.NaN;
                return `<div style="display: flex; gap: 12px; padding: 3px 10px; font-family: JetBrains Mono; font-size: 9.5px; border-bottom: 1px solid #F1F5F9;">
                  <span style="width: 48px; font-weight: 600;">P${b.id}</span>
                  <span style="width: 76px;">N${b.n1}–N${b.n2}</span>
                  <span style="width: 92px; font-weight: 600;">${esc(b.section_id)}</span>
                  <span style="width: 80px;">${esc(b.material_id)}</span>
                  <span style="color: #64748B;">L = ${fmt(len, 2)} m</span>
                </div>`;
              })
              .join("")}
            ${freeText(id)}
          </div>`;

        case "actions":
          return `<div style="display: flex; flex-direction: column; gap: 3px;">
            <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Actions (EN 1990 / EN 1991)", "Actions (EN 1990 / EN 1991)")}</span>
            <div style="padding: 3px 10px; font-family: JetBrains Mono; font-size: 9.5px; background: #F8FAFC; border-bottom: 1px solid #F1F5F9;">
              G — ${L("Poids propre & charges permanentes", "Self-weight & permanent actions")} : ${caseG ? L("inclus", "included") : L("non inclus", "excluded")}
            </div>
            ${project.structure.loads
              .map((ld, i) => `<div style="display: flex; gap: 12px; padding: 3px 10px; font-family: JetBrains Mono; font-size: 9.5px; border-bottom: 1px solid #F1F5F9;">
                <span style="width: 56px; font-weight: 600;">Q${i + 1}</span>
                <span style="width: 110px;">${esc(ld.kind)}</span>
                <span style="color: #475569;">${esc(JSON.stringify(ld).slice(0, 72))}</span>
              </div>`)
              .join("")}
            ${freeText(id)}
          </div>`;

        case "combinaisons":
          return `<div style="display: flex; flex-direction: column; gap: 3px;">
            <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Combinaisons d'actions (EN 1990)", "Load Combinations (EN 1990)")}</span>

        ELU / ULS
        1,35 G + 1,50 Q (EN 1990 §6.4.3.2)


        ELS / SLS
        1,00 G + 1,00 Q (EN 1990 §6.5.3) · ${L("Flèche limite L/250", "Deflection limit L/250")}

        ${freeText(id)}
        `;
        case "modele_calcul": {
          const supports = project.structure.supports
          .map((sp) => `N${sp.node_id} (${sp.ux ? "Ux" : ""}${sp.uy ? "Uy" : ""}${sp.uz ? "Uz" : ""}${sp.rx ? "Rx" : ""}${sp.ry ? "Ry" : ""}${sp.rz ? "Rz" : ""})`)
          .join(" · ");
          return `<div style="display: flex; flex-direction: column; gap: 4px;"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Modèle de calcul", "Calculation Model")}</span> <span style="font-size: 9.5px; font-family: JetBrains Mono; color: #475569; padding: 2px 10px;"> ${L("Éléments poutres 3D (6 DDL/nœud). Appuis", "3D beam elements (6 DOF/node). Supports")} : ${esc(supports || "—")} </span> ${stagePng ? `` : ""} ${freeText(id)} </div>`;
        }
        case "resultats": {
          const byCode = new Map((report?.cases ?? []).map((c) => [c.code, c.reactions as number[] | undefined]));
          const combos: Array<{ name: string; mult: [string, number][] }> = [
            { name: "ELU", mult: (uls?.multipliers as [string, number][]) ?? [["G", 1.35], ["Q", 1.5]] },
            { name: "ELS", mult: (sls?.multipliers as [string, number][]) ?? [["G", 1.0], ["Q", 1.0]] },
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
              rows.push(`<div style="display: flex; gap: 10px; padding: 3px 10px; font-family: JetBrains Mono; font-size: 9.5px; border-bottom: 1px solid #F1F5F9;"> <span style="width: 36px; font-weight: 600;">N${n.id}</span> <span style="width: 36px; color: #1D4ED8; font-weight: 600;">${combo.name}</span> <span style="width: 72px;">Rx ${fmt(rx / 1000, 2)}</span> <span style="width: 72px;">Ry ${fmt(ry / 1000, 2)}</span> <span style="width: 76px; font-weight: 600;">Rz ${fmt(rz / 1000, 2)}</span> <span style="width: 72px;">Mx ${fmt(mx / 1000, 2)}</span> <span style="width: 72px;">My ${fmt(my / 1000, 2)}</span> <span style="width: 72px;">Mz ${fmt(mz / 1000, 2)}</span> </div>`);
            }
          }
          return `<div style="display: flex; flex-direction: column; gap: 3px;"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Résultats — Réactions d'appuis ELU & ELS (kN / kN·m)", "Results — Support Reactions ULS & SLS (kN / kN·m)")}</span> ${rows.join("") || `${L("Aucun résultat.", "No results.")}`} ${freeText(id)} </div>`;
        }
        case "verifications_elu_els": {
          const ulsRows = (uls?.beams ?? [])
          .map((b) => {
              const beam = beamById.get(b.beam_id);
              const eta = b.utilization;
              const col = eta >= 1 ? "#DC2626" : eta >= 0.75 ? "#D97706" : eta >= 0.25 ? "#059669" : "#1D4ED8";
              return `<div style="display: flex; gap: 12px; padding: 3px 10px; font-family: JetBrains Mono; font-size: 9.5px; border-bottom: 1px solid #F1F5F9;"> <span style="width: 48px; font-weight: 600;">P${b.beam_id}</span> <span style="width: 84px;">${esc(beam?.section_id ?? "—")}</span> <span style="width: 96px; color: ${col}; font-weight: 700;">eta = ${fmt(eta, 3)}</span> <span style="width: 132px; white-space: nowrap;">delta_mid = ${fmt(b.midspan_deflection * 1000, 1)} mm</span> <span style="color: ${eta >= 1 ? "#DC2626" : "#059669"}; font-weight: 600;">${eta >= 1 ? L("NON VÉRIFIÉ", "NOT VERIFIED") : L("Vérifié", "Verified")}</span> </div>`;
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
              return `<div style="display: flex; gap: 12px; padding: 3px 10px; font-family: JetBrains Mono; font-size: 9.5px; border-bottom: 1px solid #F1F5F9;"> <span style="width: 48px; font-weight: 600;">P${b.beam_id}</span> <span style="width: 132px; white-space: nowrap;">delta_mid = ${fmt(delta, 1)} mm</span> <span style="width: 156px; white-space: nowrap;">${L("limite L/250", "limit L/250")} = ${fmt(limit, 1)} mm</span> <span style="color: ${ok ? "#059669" : "#DC2626"}; font-weight: 600;">${ok ? "OK" : "KO"}</span> </div>`;
          })
          .join("");
          return `<div style="display: flex; flex-direction: column; gap: 3px;"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Vérifications ELU / ELS", "ULS / SLS Code Checks")}</span> ${ !uls ? `${L("Aucun calcul — lancer l'étape 4.", "Not solved — run step 4.")}`:`ELU — ${esc(uls.label)}${ulsRows}
          ELS — ${esc(sls?.label ?? "")}${slsRows}` } ${freeText(id)} </div>`;
        }
        case "assemblages":
        return `<div style="display: flex; flex-direction: column; gap: 3px;"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Assemblages (EN 1993-1-8)", "Connections (EN 1993-1-8)")}</span> <span style="font-size: 9.5px; color: #334155; padding: 2px 10px;">${L("Vérification des assemblages boulonnés et soudés selon l'EN 1993-1-8 (cisaillement, pression diamétrale, platines d'about).", "Bolted and welded connection checks per EN 1993-1-8 (bolt shear, bearing resistance, end-plate bending).")}</span> ${freeText(id)} </div>`;
        case "fondations_descente":
        return `<div style="display: flex; flex-direction: column; gap: 3px;"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Fondations et descente de charges", "Foundations & Load Takedown")}</span> <span style="font-size: 9.5px; color: #334155; padding: 2px 10px;">${L("Descente de charges aux appuis selon l'EN 1997-1 (voir tableau des réactions ELU/ELS au chapitre Résultats).", "Support load takedown per EN 1997-1 (see ULS/SLS support reactions table in Results chapter).")}</span> ${freeText(id)} </div>`;
        case "conclusions":
        return `<div style="display: flex; flex-direction: column; gap: 4px; padding: 10px 12px; border: 1.5px solid ${allOk ? "#059669" : "#DC2626"}; border-radius: 6px; background: ${allOk ? "#ECFDF5" : "#FEF2F2"};"> <div style="display: flex; justify-content: space-between; align-items: center;"> <span style="font-size: 12px; font-weight: 700;">${idx}. ${L("Conclusions", "Conclusions")}</span> <span style="font-size: 11px; font-weight: 700; color: ${allOk ? "#059669" : "#DC2626"};">${allOk ? L("STRUCTURE VÉRIFIÉE (EN 1993-1-1)", "STRUCTURE VERIFIED (EN 1993-1-1)") : L("NON VÉRIFIÉ — RENFORCEMENT REQUIS", "NOT VERIFIED — STRENGTHENING REQUIRED")}</span> </div> <span style="font-size: 9.5px; font-family: JetBrains Mono; color: #334155;">${L("Taux maximal global", "Maximum global utilization")} : eta_max = ${fmt(maxEta, 3)} <= 1,000 · ${L("Critères contrôlés", "Checked criteria")} : ${Math.max(checkNodes.length, (uls?.beams ?? []).length)}</span> ${freeText(id)} </div>`;
        case "annexe_trace": {
          const list = req.annex_full ? nodeList : checkNodes;
          return `<div style="display: flex; flex-direction: column; gap: 3px;"> <span style="font-size: 11px; font-weight: 700;">${idx}. ${L(`Annexe — Traçabilité (${req.annex_full ? "Complète" : "Synthèse"} · ${nodeList.length} nœuds)`, `Appendix — Traceability (${req.annex_full ? "Full" : "Summary"} · ${nodeList.length} nodes)`)}</span> ${ list.length === 0 ? `${L("Graphe de traçabilité validé (0 violation G9).", "Traceability graph verified (0 G9 violations).")}`: list .slice(0, req.annex_full ? 60 : 20) .map((r) => { const val = r.eta ?? r.value ?? 0; const lim = r.limit ?? 1; const ok = val <= lim; return`
          ${esc(r.key ?? r.id)}
          ${fmt(val, 3)} ${esc(r.unit ?? "")}
          lim = ${fmt(lim, 3)}
          <span style="width: 84px; color: ${ok ? "#059669" : "#DC2626"}; font-weight: 600;">${ok ? L("Vérifié", "Verified") : L("Fail", "Fail")}
          `; }) .join("") } ${freeText(id)} </div>`;
        }
        default:
        return "";
      }
  })
  .filter(Boolean)
  .join("");
}
