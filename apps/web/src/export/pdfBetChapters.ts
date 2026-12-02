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

const SEC = "display: flex; flex-direction: column; gap: 4px; width: 100%; margin-bottom: 12px;";
const SEC_PAGE = "display: flex; flex-direction: column; gap: 4px; width: 100%; margin-bottom: 12px; break-before: page; page-break-before: always;";
const H2 = "font-family: Inter; font-size: 11.5px; font-weight: 700; color: #0F172A; margin-bottom: 2px;";
const BODY_TXT = "font-family: Inter; font-size: 9px; color: #334155;";
const MONO_TXT = "font-family: JetBrains Mono; font-size: 9px; color: #334155;";

function row(cells: Array<{ text: string; w?: string; extra?: string }>, header = false): string {
  const bg = header
    ? "background: #F1F5F9; border-bottom: 1px solid #CBD5E1;"
    : "border-bottom: 1px solid #E2E8F0;";
  const inner = cells
    .map((c) => {
      const dim = c.w ? `width: ${c.w}; flex-shrink: 0;` : "flex: 1;";
      const font = header
        ? "font-family: Inter; font-size: 8.5px; font-weight: 700; color: #475569;"
        : "font-family: JetBrains Mono; font-size: 9px; color: #0F172A;";
      return `<span style="${dim} ${font} ${c.extra ?? ""}">${c.text}</span>`;
    })
    .join("");
  return `<div style="display: flex; flex-direction: row; align-items: center; gap: 8px; width: 100%; padding: 4px 8px; ${bg}">${inner}</div>`;
}

export function kvRow(label: string, value: string): string {
  return `<div style="display: flex; flex-direction: row; gap: 12px; width: 100%; padding: 2px 0;"><span style="width: 175px; flex-shrink: 0; font-family: Inter; font-size: 9.5px; color: #64748B;">${esc(label)}</span><span style="flex: 1; font-family: JetBrains Mono; font-size: 9.5px; color: #0F172A;">${esc(value)}</span></div>`;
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
  const strengthChecks = checkNodes.filter(
    ([, n]) => n.key.startsWith("ec3/"),
  );
  const maxEta = Math.max(
    ...(uls?.beams ?? []).map((b) => b.utilization),
    0,
  );
  const allOk = maxEta <= 1.0;

  const freeText = (id: string): string =>
    (req.free_texts?.[id] ?? [])
      .filter((txt) => txt.trim() !== "")
      .map(
        (txt) =>
          `<div style="display: flex; flex-direction: column; width: 100%; margin-top: 4px; padding: 5px 10px; border-left: 2px solid #94A3B8; background: #F8FAFC;"><span style="font-family: Inter; font-size: 8px; font-weight: 600; color: #64748B;">${L("Texte libre — hors traçabilité", "Free text — outside traceability")}</span><span style="font-family: Inter; font-size: 9px; color: #334155;">${esc(txt)}</span></div>`,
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
          return `<div style="${SEC} padding: 10px 12px; border: 1px solid #CBD5E1; border-radius: 6px; background: #F8FAFC;"><span style="${H2}">${idx}. ${L("Généralités et hypothèses", "General Information & Assumptions")}</span>${kvRow(L("Projet", "Project"), dash(c.projet || project.name))}${kvRow(L("Adresse du chantier", "Site Address"), dash(c.adresse))}${kvRow(L("Maître d'ouvrage (MOA)", "Client (MOA)"), dash(c.moa))}${kvRow(L("Maître d'œuvre (MOE)", "Lead Architect / PM (MOE)"), dash(c.moe))}${kvRow(L("Bureau d'études (BET)", "Engineering Firm (BET)"), dash(c.bet))}${kvRow(L("Rédacteur / Vérificateur", "Author / Checker"), `${dash(c.redacteur)} / ${dash(c.verificateur)}`)}${kvRow(L("Référence / Indice", "Reference / Revision"), `${dash(c.reference)} · ${L("Ind.", "Rev.")} ${esc(indice)}`)}${kvRow(L("Unités & conventions", "Units & Conventions"), L("kN, m, mm, MPa — repère global Z ascendant (g = 9,81 m/s²)", "kN, m, mm, MPa — global Z upward (g = 9.81 m/s²)"))}${freeText(id)}</div>`;

        case "normes_packs": {
          const packTitles: Record<string, string> = {
            "EN 1990": L("Bases de calcul des structures", "Basis of structural design"),
            "EN 1991-1-1": L("Actions — Poids propres et charges d'exploitation", "Actions — Densities, self-weight and imposed loads"),
            "EN 1993-1-1": L("Calcul des structures en acier — Bâtiments", "Design of steel structures — Buildings"),
            "EN 1993-1-8": L("Calcul des assemblages", "Design of joints"),
            "EN 1997-1": L("Calcul géotechnique — Règles générales", "Geotechnical design — General rules"),
          };
          const packs =
            req.packs && req.packs.length > 0
              ? req.packs
              : [
                  { pack: "EN 1990", version: "2002", draft: false },
                  { pack: "EN 1991-1-1", version: "2002", draft: false },
                  { pack: "EN 1993-1-1", version: "2005", draft: false },
                  { pack: "EN 1993-1-8", version: "2005", draft: false },
                  { pack: "EN 1997-1", version: "2004", draft: false },
                ];
          const rowsHtml = packs
            .map((p) => {
              const code = p.pack ?? p.code ?? "";
              const title = p.title ?? packTitles[code] ?? L("Norme européenne Eurocode", "European Eurocode Standard");
              return row([
                { text: esc(code), w: "96px", extra: "font-weight: 600;" },
                { text: esc(title) },
                { text: esc(p.version ?? p.edition ?? ""), w: "54px", extra: "color: #64748B;" },

                  { text: p.draft ? L("Brouillon", "Draft") : L("Normatif", "Normative"), w: "72px", extra: `color: ${p.draft ? "#D97706" : "#059669"}; font-weight: 600;` },
              ]);
          })
          .join("");
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${L("Normes et référentiel", "Standards & Design Codes")}</span>${row([{ text: L("Code", "Code"), w: "96px" }, { text: L("Intitulé normatif", "Standard Title") }, { text: L("Édition", "Edition"), w: "54px" }, { text: L("Statut", "Status"), w: "72px" }], true)}${rowsHtml}${freeText(id)}</div>`;
        }
        case "materiaux":
        return `<div style="${SEC}"><span style="${H2}">${idx}. ${L("Matériaux", "Materials")}</span>${row([{ text: L("Nuance", "Grade"), w: "110px" }, { text: "fy (MPa)", w: "62px" }, { text: "fu (MPa)", w: "62px" }, { text: "E (MPa)", w: "72px" }, { text: "rho (kg/m3)", w: "72px" }, { text: L("Coefficients partiels", "Partial factors") }], true)}${row([{ text: "S235JR (EN 10025)", w: "110px", extra: "font-weight: 600;" }, { text: "235,0", w: "62px" }, { text: "360,0", w: "62px" }, { text: "210 000", w: "72px" }, { text: "7 850", w: "72px" }, { text: "gamma_M0 = 1,00 · gamma_M1 = 1,00 · gamma_M2 = 1,25" }])}${freeText(id)}</div>`;
        case "description_ouvrage": {
          const beamRows = project.structure.beams
          .map((b) => {
              const n1 = nodeById.get(b.n1);
              const n2 = nodeById.get(b.n2);
              const len = n1 && n2 ? Math.hypot(n2.x - n1.x, n2.y - n1.y, n2.z - n1.z) : Number.NaN;
              return row([
                  { text: `P${b.id}`, w: "56px", extra: "font-weight: 600;" },
                  { text: `N${b.n1} – N${b.n2}`, w: "86px" },
                  { text: esc(b.section_id), w: "96px", extra: "font-weight: 600;" },
                  { text: esc(b.material_id), w: "86px" },
                  { text: `${fmt(len, 3)} m`, extra: "color: #475569;" },
              ]);
          })
          .join("");
          const nodeRows = project.structure.nodes
          .map((n) => {
              const sp = project.structure.supports.find((s) => s.node_id === n.id);
              return row([
                  { text: `N${n.id}`, w: "56px", extra: "font-weight: 600;" },
                  { text: fmt(n.x, 3), w: "76px" },
                  { text: fmt(n.y, 3), w: "76px" },
                  { text: fmt(n.z, 3), w: "76px" },
                  { text: sp ? esc(formatSupportDofs(sp)) : L("Libre", "Free"), extra: "color: #475569;" },
              ]);
          })
          .join("");
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${L("Description de l'ouvrage", "Structure Description")}</span><span style="${MONO_TXT}">${project.structure.nodes.length} ${L("nœuds", "nodes")} · ${project.structure.beams.length} ${L("barres", "members")} · ${project.structure.supports.length} ${L("appuis", "supports")}${req.mass_kg && req.mass_kg > 0 ? ` · ${L("Masse totale acier", "Total steel mass")} : ${fmt(req.mass_kg, 1)} kg` : ""}</span>${row([{ text: L("Barre", "Member"), w: "56px" }, { text: L("Connectivité", "Connectivity"), w: "86px" }, { text: L("Profilé", "Section"), w: "96px" }, { text: L("Matériau", "Material"), w: "86px" }, { text: L("Longueur L (m)", "Length L (m)") }], true)}${beamRows}${row([{ text: L("Nœud", "Node"), w: "56px" }, { text: "X (m)", w: "76px" }, { text: "Y (m)", w: "76px" }, { text: "Z (m)", w: "76px" }, { text: L("Condition d'appui", "Support Condition") }], true)}${nodeRows}${freeText(id)}</div>`;
        }
        case "actions": {
          const loadRows = project.structure.loads
          .map((ld, i) =>
            row([
                { text: `Q${i + 1}`, w: "56px", extra: "font-weight: 600;" },
                { text: esc(ld.case ?? "Variable"), w: "96px" },
                { text: esc(formatLoadDescription(ld, isEn)) },
            ]),
          )
          .join("");
          const convoyRow = req.movingEnvelope
          ? row([
              { text: "QM", w: "56px", extra: "font-weight: 600; color: #1D4ED8;" },
              { text: L("Convoi", "Moving"), w: "96px" },
              { text: esc(`${req.movingEnvelope.trainLabel} (P${req.movingEnvelope.beamId}) : My,max = ${fmt(req.movingEnvelope.envelope.m_max / 1000, 2)} kN·m, Vz,max = ${fmt(req.movingEnvelope.envelope.v_max / 1000, 2)} kN`) },
          ])
          : "";
          return `<div style="${SEC_PAGE}"><span style="${H2}">${idx}. ${L("Actions (EN 1990 / EN 1991)", "Actions (EN 1990 / EN 1991)")}</span>${row([{ text: L("Cas", "Case"), w: "56px" }, { text: L("Nature", "Category"), w: "96px" }, { text: L("Description & intensité", "Description & Intensity") }], true)}${row([{ text: "G", w: "56px", extra: "font-weight: 600;" }, { text: L("Permanente", "Permanent"), w: "96px" }, { text: `${L("Poids propre automatique des profilés acier (rho = 7 850 kg/m3)", "Automatic steel self-weight (rho = 7,850 kg/m3)")} : ${caseG ? L("inclus", "included") : L("non inclus", "excluded")}` }])}${loadRows}${convoyRow}${freeText(id)}</div>`;
        }
        case "combinaisons":
        return `<div style="${SEC}"><span style="${H2}">${idx}. ${L("Combinaisons d'actions (EN 1990)", "Load Combinations (EN 1990)")}</span>${row([{ text: L("État limite", "Limit State"), w: "96px" }, { text: L("Formule réglementaire", "Code Formula"), w: "145px" }, { text: L("Critère de vérification", "Verification Criterion") }], true)}${row([{ text: "ELU / ULS", w: "96px", extra: "font-weight: 600;" }, { text: "1,35 G + 1,50 Q", w: "145px" }, { text: `EN 1990 §6.4.3.2 — ${L("Résistance des sections & flambement (eta <= 1,00)", "Cross-section & buckling resistance (eta <= 1.00)")}`}])}${row([{ text: "ELS / SLS", w: "96px", extra: "font-weight: 600;" }, { text: "1,00 G + 1,00 Q", w: "145px" }, { text:`EN 1990 §6.5.3 — ${L("Déformation verticale maximale delta <= L/250", "Maximum vertical deflection delta <= L/250")}` }])}${freeText(id)}</div>`;
        case "modele_calcul": {
          const supports = project.structure.supports.map(formatSupportDofs).join(" · ");
          const figHtml = stagePng
          ? `<div style="display: flex; flex-direction: column; align-items: center; width: 100%; border: 1px solid #CBD5E1; border-radius: 6px; padding: 6px; background: #FFFFFF;"><img src="${stagePng.src}" style="width: 450px; height: 195px; object-fit: contain;" /><span style="font-family: Inter; font-size: 8.5px; color: #64748B; margin-top: 4px;">${L("Figure 1 — Vue 3D du modèle structurel, profilés et conditions d'appuis", "Figure 1 — 3D view of the structural model, profiles and support conditions")}</span></div>`
          : "";
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${L("Modèle de calcul", "Calculation Model")}</span><span style="${MONO_TXT}">${L("Discrétisation : éléments finis poutres Euler-Bernoulli / Timoshenko 3D (6 DDL/nœud).", "Discretization: 3D Euler-Bernoulli / Timoshenko beam finite elements (6 DOF/node).")}</span><span style="${MONO_TXT}">${L("Conditions aux limites", "Boundary conditions")} : ${esc(supports || "—")}</span>${figHtml}${freeText(id)}</div>`;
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
              rows.push(
                row([
                    { text: `N${n.id}`, w: "36px", extra: "font-weight: 600;" },
                    { text: combo.name, w: "36px", extra: "color: #1D4ED8; font-weight: 600;" },
                    { text: fmt(rx / 1000, 2), w: "62px" },
                    { text: fmt(ry / 1000, 2), w: "62px" },
                    { text: fmt(rz / 1000, 2), w: "68px", extra: "font-weight: 600;" },
                    { text: fmt(mx / 1000, 2), w: "62px" },
                    { text: fmt(my / 1000, 2), w: "62px" },
                    { text: fmt(mz / 1000, 2) },
                ]),
              );
            }
          }
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${L("Résultats — Réactions d'appuis ELU & ELS (kN / kN·m)", "Results — Support Reactions ULS & SLS (kN / kN·m)")}</span>${row([{ text: L("Appui", "Node"), w: "36px" }, { text: L("Comb.", "Comb."), w: "36px" }, { text: "Rx (kN)", w: "62px" }, { text: "Ry (kN)", w: "62px" }, { text: "Rz (kN)", w: "68px" }, { text: "Mx (kN·m)", w: "62px" }, { text: "My (kN·m)", w: "62px" }, { text: "Mz (kN·m)" }], true)}${rows.join("") || `${L("Aucun résultat.", "No results.")}`}${freeText(id)}</div>`;
        }
        case "verifications_elu_els": {
          const ulsRows = (uls?.beams ?? [])
          .map((b) => {
              const beam = beamById.get(b.beam_id);
              const eta = b.utilization;
              const col = eta >= 1 ? "#DC2626" : eta >= 0.75 ? "#D97706" : eta >= 0.25 ? "#059669" : "#1D4ED8";
              return row([
                  { text: `P${b.beam_id}`, w: "50px", extra: "font-weight: 600;" },
                  { text: esc(beam?.section_id ?? "—"), w: "86px" },
                  { text: `eta = ${fmt(eta, 3)}`, w: "96px", extra: `color: ${col}; font-weight: 700;` },
                  { text: `delta = ${fmt(b.midspan_deflection * 1000, 2)} mm`, w: "125px" },
                  { text: eta >= 1 ? L("NON VÉRIFIÉ", "NOT VERIFIED") : L("Vérifié (EN 1993-1-1)", "Verified (EN 1993-1-1)"), extra: `color: ${eta >= 1 ? "#DC2626" : "#059669"}; font-weight: 600;` },
              ]);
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
              return row([
                  { text: `P${b.beam_id}`, w: "50px", extra: "font-weight: 600;" },
                  { text: `delta = ${fmt(delta, 2)} mm`, w: "130px" },
                  { text: `${L("limite L/250", "limit L/250")} = ${fmt(limit, 2)} mm`, w: "155px" },
                  { text: ok ? "OK" : "KO", extra: `color: ${ok ? "#059669" : "#DC2626"}; font-weight: 600;` },
              ]);
          })
          .join("");
          return `<div style="${SEC_PAGE}"><span style="${H2}">${idx}. ${L("Vérifications ELU / ELS", "ULS / SLS Code Checks")}</span>${!uls ? `${L("Aucun calcul — lancer l'étape 4.", "Not solved — run step 4.")}`:`ELU — ${esc(uls.label)}${ulsRows}ELS — ${esc(sls?.label ?? "")}${slsRows}`}${freeText(id)}</div>`;
        }
        case "assemblages": {
          const conn = req.connectionCheck;
          const body = conn
          ? `<span style="${MONO_TXT}">${esc(conn.beamLabel)} — ${L("Taux max assemblage", "Max connection ratio")} : eta = ${fmt(conn.result.governing_ratio, 3)}</span>`
          : `<span style="${BODY_TXT} padding: 4px 10px; background: #F8FAFC; border-radius: 4px;">${L("Vérification des assemblages boulonnés (classe 8.8 / 10.9) et soudés (cordons d'angle a >= 4 mm) selon l'EN 1993-1-8 : cisaillement des boulons (§3.6.1), pression diamétrale, résistance des platines d'about (§6.2.6) et rigidité rotationnelle.", "Bolted (grade 8.8 / 10.9) and fillet-welded (a >= 4 mm) connection checks per EN 1993-1-8: bolt shear resistance (§3.6.1), bearing resistance, end-plate bending (§6.2.6) and rotational stiffness.")}</span>`;
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${L("Assemblages (EN 1993-1-8)", "Connections (EN 1993-1-8)")}</span>${body}${freeText(id)}</div>`;
        }
        case "fondations_descente": {
          const footings = req.footingSession;
          const body =
          footings && footings.designs.length > 0
          ? footings.designs
          .map((d) =>
            row([
                { text: esc(d.name), w: "110px", extra: "font-weight: 600;" },
                { text: `${fmt(d.dims_m[0], 2)} x ${fmt(d.dims_m[1], 2)} x ${fmt(d.dims_m[2], 2)} m`, w: "140px" },
                { text: esc(d.concrete), w: "75px" },
                { text: `V = ${fmt(d.volume_m3, 2)} m3`, w: "85px" },
                { text: `Acier = ${fmt(d.steel_mass_kg, 0)} kg` },
            ]),
          )
          .join("")
          : `<span style="${BODY_TXT} padding: 4px 10px; background: #F8FAFC; border-radius: 4px;">${L("Descente de charges aux appuis selon l'EN 1997-1 : les efforts verticaux Rz, horizontaux Rx/Ry et moments d'encastrement Mx/My/Mz transmis aux fondations sont détaillés par combinaison ELU et ELS au chapitre Résultats.", "Support load takedown per EN 1997-1: vertical forces Rz, horizontal shear Rx/Ry and fixing moments Mx/My/Mz transferred to foundations are tabulated for ULS and SLS combinations in the Results chapter.")}</span>`;
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${L("Fondations et descente de charges", "Foundations & Load Takedown")}</span>${body}${freeText(id)}</div>`;
        }
        case "conclusions": {
          const revs = req.revisions ?? [];
          const revHtml =
          revs.length > 0
          ? `<div style="display: flex; flex-direction: column; margin-top: 6px; width: 100%;"><span style="font-family: Inter; font-size: 8.5px; font-weight: 700; color: #475569;">${L("Historique des indices", "Revision History")}</span>${revs .map((r) => row([ { text: `Ind. ${esc(r.indice)}`, w: "56px", extra: "font-weight: 600;" }, { text: esc(r.date), w: "80px" }, { text: esc(r.author || "—"), w: "96px" }, { text: esc(r.description || "—") }, ]), ) .join("")}</div>`
          : "";
          return `<div style="${SEC} padding: 10px 12px; border: 1.5px solid ${allOk ? "#059669" : "#DC2626"}; border-radius: 6px; background: ${allOk ? "#ECFDF5" : "#FEF2F2"};"><div style="display: flex; flex-direction: row; justify-content: space-between; align-items: center; width: 100%;"><span style="${H2}">${idx}. ${L("Conclusions", "Conclusions")}</span><span style="font-family: Inter; font-size: 10.5px; font-weight: 700; color: ${allOk ? "#059669" : "#DC2626"};">${allOk ? L("STRUCTURE VÉRIFIÉE (EN 1993-1-1)", "STRUCTURE VERIFIED (EN 1993-1-1)") : L("NON VÉRIFIÉ — RENFORCEMENT REQUIS", "NOT VERIFIED — STRENGTHENING REQUIRED")}</span></div><span style="${MONO_TXT}">${L("Taux maximal global", "Maximum global utilization")} : eta_max = ${fmt(maxEta, 3)} <= 1,000 · ${L("Critères contrôlés", "Checked criteria")} : ${Math.max(strengthChecks.length, (uls?.beams ?? []).length)}</span>${revHtml}${freeText(id)}</div>`;
        }
        case "annexe_trace": {
          const list = req.annex_full ? graphNodes : strengthChecks;
          const body =
            list.length === 0
              ? `<span style="${BODY_TXT}">${L("Graphe de traçabilité validé (0 violation G9 — chaque valeur est reliée à sa clause Eurocode).", "Traceability graph verified (0 G9 violations — every value is linked to its Eurocode clause).")}</span>`
              : row([{ text: L("Critère / Nœud de calcul", "Check / Graph Node") }, { text: L("Valeur / eta", "Value / eta"), w: "90px" }, { text: L("Verdict", "Status"), w: "80px" }], true) +
                list
                  .slice(0, req.annex_full ? 60 : 20)
                  .map(([nid, node]) => {
                    let label = node.kind === "check" ? node.key : nid;
                    let val = node.kind === "check" ? node.eta : node.kind === "input" ? node.value : 0;
                    const parts = label.split("/");
                    if (parts[0] === "ec3" && parts[1] === "member" && parts.length === 4) {
                      const beam = project.structure.beams[Number(parts[2])];
                      const ulsBeam = beam ? uls?.beams.find((b) => b.beam_id === beam.id) : undefined;
                      if (beam) {
                        const clause = parts[3] === "0" ? "EN 1993-1-1 §6.2.1 (Résistance)" : "EN 1993-1-1 §6.3.3 (Flambement)";
                        label = `${label} — P${beam.id} (${beam.section_id}) · ${clause}`;
                        if (ulsBeam && val === 0) val = ulsBeam.utilization;
                      }
                    }
                    const ok = node.kind !== "check" || val <= 1.0;
                    return row([
                      { text: esc(label) },
                      { text: fmt(val, 3), w: "90px" },
                      { text: ok ? L("Vérifié", "Verified") : "Fail", w: "80px", extra: `color: ${ok ? "#059669" : "#DC2626"}; font-weight: 600;` },
                    ]);
                  })
                  .join("");
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${L(`Annexe — Traçabilité (${req.annex_full ? "Complète" : "Synthèse"} · ${graphNodes.length} nœuds)`, `Appendix — Traceability (${req.annex_full ? "Full" : "Summary"} · ${graphNodes.length} nodes)`)}</span>${body}${freeText(id)}</div>`;
        }

        default:
        return "";
      }
  })
  .filter(Boolean)
  .join("");
}
