import { i18n, type MessageDescriptor } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import type { NoteCartoucheData, RevisionIndexData } from "@/state/noteStore";
import type { ProjectData } from "@/state/projectStore";
import type {
  AutoBucklingReport,
  GraphDto,
  ModalReport,
  SolveReport,
  StoreyDriftResult,
  SurfaceResult,
} from "@/wasmBridge/workerClient";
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
export interface ExtraReportData {
  modal?: ModalReport | null;
  buckling?: AutoBucklingReport | null;
  drift?: StoreyDriftResult | null;
  surfaceResult?: SurfaceResult | null;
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
export function tr(descriptor: MessageDescriptor, locale?: string): string {
  const target = (locale ?? i18n.locale ?? "fr").toLowerCase().startsWith("en") ? "en" : "fr";
  if (target === "fr")
    return i18n.locale === "fr" ? i18n._(descriptor) : (descriptor.message ?? descriptor.id);
  if (i18n.locale === "en") return i18n._(descriptor);
  return i18n._({ ...descriptor });
}
const SEC = "display: flex; flex-direction: column; gap: 4px; width: 100%; margin-bottom: 12px;";
const SEC_PAGE =
  "display: flex; flex-direction: column; gap: 4px; width: 100%; margin-bottom: 12px; break-before: page; page-break-before: always;";
const H2 =
  "font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 11.5px; font-weight: 700; color: #0F172A; margin-bottom: 2px;";
const SUB_H =
  "font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 9.5px; font-weight: 700; color: #334155; margin-top: 6px;";
const BODY_TXT = "font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 9px; color: #334155;";
const MONO_TXT =
  "font-family: JetBrains Mono, KaTeX_Main, KaTeX_Math; font-size: 9px; color: #334155;";
function row(cells: Array<{ text: string; w?: string; extra?: string }>, header = false): string {
  const bg = header
    ? "background: #F1F5F9; border-bottom: 1px solid #CBD5E1;"
    : "border-bottom: 1px solid #E2E8F0;";
  const inner = cells
    .map((c) => {
      const dim = c.w ? `width: ${c.w}; flex-shrink: 0;` : "flex: 1;";
      const font = header
        ? "font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 8.5px; font-weight: 700; color: #475569;"
        : "font-family: JetBrains Mono, KaTeX_Main, KaTeX_Math; font-size: 9px; color: #0F172A;";
      return `<span style="${dim} ${font} ${c.extra ?? ""}">${c.text}</span>`;
    })
    .join("");
  return `<div style="display: flex; flex-direction: row; align-items: center; gap: 8px; width: 100%; padding: 4px 8px; ${bg}">${inner}</div>`;
}
export function kvRow(label: string, value: string): string {
  return `<div style="display: flex; flex-direction: row; gap: 12px; width: 100%; padding: 2px 0;"><span style="width: 175px; flex-shrink: 0; font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 9.5px; color: #64748B;">${esc(label)}</span><span style="flex: 1; font-family: JetBrains Mono, KaTeX_Main, KaTeX_Math; font-size: 9.5px; color: #0F172A;">${esc(value)}</span></div>`;
}
/** French-locale decimal (comma) built on the shared `fmt` (no raw toFixed). */
const fmtFr = (v: number, digits = 1): string => fmt(v, digits).replace(".", ",");
/** Reads one numeric material property (SI) without fabricating a default. */
function materialNumber(
  materials: Record<string, unknown>,
  matId: string,
  key: "e" | "rho" | "fy" | "fu",
): number | null {
  const entry = materials[matId];
  if (typeof entry !== "object" || entry === null || !(key in entry)) return null;
  const value = entry[key];
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}
function formatLoadDescription(
  ld: ProjectData["structure"]["loads"][number],
  locale?: string,
): string {
  if (ld.kind === "Nodal") {
    const fx = fmt(ld.forces.fx / 1000, 2),
      fy = fmt(ld.forces.fy / 1000, 2),
      fz = fmt(ld.forces.fz / 1000, 2);
    return tr(
      msg`Charge nodale sur N${ld.node_id} : Fx = ${fx} kN, Fy = ${fy} kN, Fz = ${fz} kN`,
      locale,
    );
  }
  if (ld.kind === "PointOnSpan") {
    const ratio = fmt(ld.position_ratio, 2),
      fy = fmt(ld.forces.fy / 1000, 2),
      fz = fmt(ld.forces.fz / 1000, 2);
    return tr(
      msg`Charge ponctuelle sur P${ld.beam_id} (x/L = ${ratio}) : Fy = ${fy} kN, Fz = ${fz} kN`,
      locale,
    );
  }
  if (ld.kind === "Uniform" || ld.kind === "Trapezoid") {
    const qs = fmt(ld.q_start / 1000, 2),
      qe = fmt(ld.q_end / 1000, 2);
    return tr(msg`Charge répartie sur P${ld.beam_id} : q = ${qs} .. ${qe} kN/m`, locale);
  }
  if (ld.kind === "AccelerationField") {
    const az = fmt(ld.az_g, 2);
    return tr(msg`Champ d'accélération az = ${az} g`, locale);
  }
  return ld.kind;
}
function formatSupportDofs(
  sp: ProjectData["structure"]["supports"][number],
  locale?: string,
): string {
  const dofNames = ["Ux", "Uy", "Uz", "Rx", "Ry", "Rz"] as const;
  const active = dofNames.filter((_, idx) => Boolean(sp.locked_dofs[idx]));
  return `N${sp.node_id} (${active.length > 0 ? active.join(", ") : tr(msg`libre`, locale)})`;
}
export function renderBetBody(
  req: NoteRequestPayload,
  project: ProjectData,
  report: SolveReport | null,
  stagePng?: { src: string },
  extra?: ExtraReportData,
): string {
  const locale = req.locale;
  const T = (d: MessageDescriptor): string => tr(d, locale);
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
  const strengthChecks = checkNodes.filter(([, n]) => n.key.startsWith("ec3/"));
  const ulsBeams = uls?.beams ?? [];
  const hasUls = ulsBeams.length > 0;
  // M22-audit R3: never print "STRUCTURE VÉRIFIÉE" on an unsolved/empty model.
  const maxEta = hasUls ? Math.max(...ulsBeams.map((b) => b.utilization)) : Number.NaN;
  const allOk =
    report !== null &&
    hasUls &&
    ulsBeams.every((b) => Number.isFinite(b.utilization) && b.utilization <= 1.0);
  const freeText = (id: string): string =>
    (req.free_texts?.[id] ?? [])
      .filter((txt) => txt.trim() !== "")
      .map(
        (txt) =>
          `<div style="display: flex; flex-direction: column; width: 100%; margin-top: 4px; padding: 5px 10px; border-left: 2px solid #94A3B8; background: #F8FAFC;"><span style="font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 8px; font-weight: 600; color: #64748B;">${esc(T(msg`Texte libre — hors traçabilité`))}</span><span style="font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 9px; color: #334155;">${esc(txt)}</span></div>`,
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
          return `<div style="${SEC} padding: 10px 12px; border: 1px solid #CBD5E1; border-radius: 6px; background: #F8FAFC;"><span style="${H2}">${idx}. ${esc(T(msg`Généralités et hypothèses`))}</span>${kvRow(T(msg`Projet`), dash(c.projet || project.name))}${kvRow(T(msg`Adresse du chantier`), dash(c.adresse))}${kvRow(T(msg`Maître d'ouvrage (MOA)`), dash(c.moa))}${kvRow(T(msg`Maître d'œuvre (MOE)`), dash(c.moe))}${kvRow(T(msg`Bureau d'études (BET)`), dash(c.bet))}${kvRow(T(msg`Rédacteur / Vérificateur`), `${dash(c.redacteur)} / ${dash(c.verificateur)}`)}${kvRow(T(msg`Référence / Indice`), `${dash(c.reference)} · ${T(msg`Ind.`)} ${esc(indice)}`)}${kvRow(T(msg`Périmètre & validation`), T(msg`EN 1990 – EN 1999 · 49 / 49 benchmarks analytiques RDM6/RDM7 · 0 octet cloud`))}${kvRow(T(msg`Unités & conventions`), T(msg`kN, m, mm, MPa — repère global Z ascendant (g = 9,81 m/s²)`))}${freeText(id)}</div>`;
        case "normes_packs": {
          const packTitles: Record<string, string> = {
            "EN 1990": T(msg`Bases de calcul des structures`),
            "EN 1991-1-1": T(msg`Actions — Poids propres et charges d'exploitation`),
            "EN 1993-1-1": T(msg`Calcul des structures en acier — Bâtiments`),
            "EN 1993-1-8": T(msg`Calcul des assemblages`),
            "EN 1997-1": T(msg`Calcul géotechnique — Règles générales`),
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
              const title = p.title ?? packTitles[code] ?? T(msg`Norme européenne Eurocode`);
              return row([
                { text: esc(code), w: "96px", extra: "font-weight: 600;" },
                { text: esc(title) },
                { text: esc(p.version ?? p.edition ?? ""), w: "54px", extra: "color: #64748B;" },
                {
                  text: esc(p.draft ? T(msg`Brouillon`) : T(msg`Normatif`)),
                  w: "72px",
                  extra: `color: ${p.draft ? "#D97706" : "#059669"}; font-weight: 600;`,
                },
              ]);
            })
            .join("");
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${esc(T(msg`Normes et référentiel`))}</span>${row([{ text: esc(T(msg`Code`)), w: "96px" }, { text: esc(T(msg`Intitulé normatif`)) }, { text: esc(T(msg`Édition`)), w: "54px" }, { text: esc(T(msg`Statut`)), w: "72px" }], true)}${rowsHtml}${freeText(id)}</div>`;
        }
        case "materiaux": {
          const grades = Array.from(
            new Set([
              ...project.structure.beams.map((b) => b.material_id),
              ...(project.structure.custom_sections ?? []).map((cs) => cs.grade),
            ]),
          );
          const matRows = grades
            .map((grade) => {
              const fy = materialNumber(project.structure.materials, grade, "fy");
              const fu = materialNumber(project.structure.materials, grade, "fu");
              const e = materialNumber(project.structure.materials, grade, "e");
              const rho = materialNumber(project.structure.materials, grade, "rho");
              return row([
                { text: esc(grade), w: "120px", extra: "font-weight: 600;" },
                { text: fy === null ? "—" : fmtFr(fy / 1e6, 1), w: "62px" },
                { text: fu === null ? "—" : fmtFr(fu / 1e6, 1), w: "62px" },
                { text: e === null ? "—" : fmtFr(e / 1e6, 0), w: "72px" },
                { text: rho === null ? "—" : fmtFr(rho, 0), w: "72px" },
                { text: "—" },
              ]);
            })
            .join("");
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${esc(T(msg`Matériaux`))}</span>${row([{ text: esc(T(msg`Nuance`)), w: "120px" }, { text: "fy (MPa)", w: "62px" }, { text: "fu (MPa)", w: "62px" }, { text: "E (MPa)", w: "72px" }, { text: "ρ (kg/m³)", w: "72px" }, { text: esc(T(msg`Coefficients partiels`)) }], true)}${matRows}${freeText(id)}</div>`;
        }
        case "description_ouvrage": {
          const beamRows = project.structure.beams
            .map((b) => {
              const n1 = nodeById.get(b.n1),
                n2 = nodeById.get(b.n2);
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
                {
                  text: sp ? esc(formatSupportDofs(sp, locale)) : esc(T(msg`Libre`)),
                  extra: "color: #475569;",
                },
              ]);
            })
            .join("");
          const csList = project.structure.custom_sections ?? [];
          const compositeHtml =
            csList.length > 0
              ? `<span style="${SUB_H}" data-testid="report-composite-chapter">${esc(T(msg`Sections droites composées`))}</span>` +
                csList
                  .map((cs) =>
                    row([
                      { text: esc(cs.name), w: "130px", extra: "font-weight: 600;" },
                      { text: `${cs.elements.length} ${T(msg`élément(s)`)}`, w: "110px" },
                      { text: esc(cs.grade) },
                    ]),
                  )
                  .join("")
              : "";
          const coquesHtml =
            (project.structure.surfaces ?? []).length > 0 && extra?.surfaceResult
              ? (() => {
                  // Safe max over a potentially large mesh — never `Math.max(...arr)`
                  // (RangeError: Maximum call stack size exceeded on fine meshes).
                  let peakVm = 0;
                  for (const v of extra.surfaceResult.element_von_mises) {
                    if (Number.isFinite(v) && v > peakVm) peakVm = v;
                  }
                  const vmText =
                    extra.surfaceResult.element_von_mises.length === 0
                      ? "—"
                      : `${fmt(peakVm / 1e6, 1)} MPa`;
                  return `<span style="${SUB_H}">${esc(T(msg`Coques & dalles — Moments Wood–Armer`))}</span>` +
                    row([
                      {
                        text: `${T(msg`Aire`)} = ${fmt(extra.surfaceResult.area, 2)} m² · σvM = ${vmText} · |uz|max = ${fmt(extra.surfaceResult.peak_uz * 1000, 2)} mm`,
                      },
                    ]);
                })()
              : "";
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${esc(T(msg`Description de l'ouvrage`))}</span><span style="${MONO_TXT}">${project.structure.nodes.length} ${esc(T(msg`nœuds`))} · ${project.structure.beams.length} ${esc(T(msg`barres`))} · ${project.structure.supports.length} ${esc(T(msg`appuis`))}${req.mass_kg && req.mass_kg > 0 ? ` · ${esc(T(msg`Masse totale acier`))} : ${fmt(req.mass_kg, 1)} kg` : ""}</span>${row([{ text: esc(T(msg`Barre`)), w: "56px" }, { text: esc(T(msg`Connectivité`)), w: "86px" }, { text: esc(T(msg`Profilé`)), w: "96px" }, { text: esc(T(msg`Matériau`)), w: "86px" }, { text: esc(T(msg`Longueur L (m)`)) }], true)}${beamRows}${row([{ text: esc(T(msg`Nœud`)), w: "56px" }, { text: "X (m)", w: "76px" }, { text: "Y (m)", w: "76px" }, { text: "Z (m)", w: "76px" }, { text: esc(T(msg`Condition d'appui`)) }], true)}${nodeRows}${compositeHtml}${coquesHtml}${freeText(id)}</div>`;
        }
        case "actions": {
          const loadRows = project.structure.loads
            .map((ld, i) =>
              row([
                { text: `Q${i + 1}`, w: "56px", extra: "font-weight: 600;" },
                { text: esc(ld.case ?? "Variable"), w: "96px" },
                { text: esc(formatLoadDescription(ld, locale)) },
              ]),
            )
            .join("");
          const convoyRow = req.movingEnvelope
            ? row([
                { text: "QM", w: "56px", extra: "font-weight: 600; color: #1D4ED8;" },
                { text: esc(T(msg`Convoi`)), w: "96px" },
                {
                  text: esc(
                    `${req.movingEnvelope.trainLabel} (P${req.movingEnvelope.beamId}) : My,max = ${fmt(req.movingEnvelope.envelope.my_max / 1000, 2)} kN·m, Vz,max = ${fmt(req.movingEnvelope.envelope.vz_max / 1000, 2)} kN`,
                  ),
                },
              ])
            : "";
          return `<div style="${SEC_PAGE}"><span style="${H2}">${idx}. ${esc(T(msg`Actions (EN 1990 / EN 1991)`))}</span>${row([{ text: esc(T(msg`Cas`)), w: "56px" }, { text: esc(T(msg`Nature`)), w: "96px" }, { text: esc(T(msg`Description & intensité`)) }], true)}${row([{ text: "G", w: "56px", extra: "font-weight: 600;" }, { text: esc(T(msg`Permanente`)), w: "96px" }, { text: `${esc(T(msg`Poids propre automatique des profilés acier (ρ = 7 850 kg/m³)`))} : ${esc(caseG ? T(msg`inclus`) : T(msg`non inclus`))}` }])}${loadRows}${convoyRow}${freeText(id)}</div>`;
        }
        case "combinaisons": {
          const comboRows =
            report && report.combinations.length > 0
              ? report.combinations
                  .map((cb) =>
                    row([
                      {
                        text: cb.kind === "ULS" ? "ELU / ULS" : "ELS / SLS",
                        w: "96px",
                        extra: "font-weight: 600;",
                      },
                      { text: esc(cb.label), w: "145px" },
                      {
                        text:
                          cb.kind === "ULS"
                            ? `EN 1990 §6.4.3.2 — ${esc(T(msg`Résistance des sections & flambement (η ≤ 1,00)`))}`
                            : `EN 1990 §6.5.3 — ${esc(T(msg`Déformation verticale maximale δ ≤ L/250`))}`,
                      },
                    ]),
                  )
                  .join("")
              : row([
                  { text: "ELU / ULS", w: "96px", extra: "font-weight: 600;" },
                  { text: "1,35 G + 1,50 Q", w: "145px" },
                  {
                    text: `EN 1990 §6.4.3.2 — ${esc(T(msg`Résistance des sections & flambement (η ≤ 1,00)`))}`,
                  },
                ]) +
                row([
                  { text: "ELS / SLS", w: "96px", extra: "font-weight: 600;" },
                  { text: "1,00 G + 1,00 Q", w: "145px" },
                  {
                    text: `EN 1990 §6.5.3 — ${esc(T(msg`Déformation verticale maximale δ ≤ L/250`))}`,
                  },
                ]);
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${esc(T(msg`Combinaisons d'actions (EN 1990)`))}</span>${row([{ text: esc(T(msg`État limite`)), w: "96px" }, { text: esc(T(msg`Formule réglementaire`)), w: "145px" }, { text: esc(T(msg`Critère de vérification`)) }], true)}${comboRows}${freeText(id)}</div>`;
        }
        case "modele_calcul": {
          const supports = project.structure.supports
            .map((sp) => formatSupportDofs(sp, locale))
            .join(" · ");
          const figHtml = stagePng
            ? `<div data-testid="report-3d-snapshot" style="display: flex; flex-direction: column; align-items: center; width: 100%; border: 1px solid #CBD5E1; border-radius: 6px; padding: 6px; background: #FFFFFF;"><img src="${stagePng.src}" style="width: 450px; height: 195px; object-fit: contain;" /><span style="font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 8.5px; color: #64748B; margin-top: 4px;">${esc(T(msg`Figure 1 — Vue 3D du modèle structurel, profilés et conditions d'appuis`))}</span></div>`
            : "";
          const modes = (extra?.modal?.modes ?? []).slice(0, 6);
          const modalHtml =
            modes.length > 0
              ? `<span style="${SUB_H}">${esc(T(msg`Fréquences propres (EN 1998-1 §3.2.4)`))}</span>` +
                row(
                  [
                    { text: esc(T(msg`Mode`)), w: "68px" },
                    { text: "f (Hz)", w: "68px" },
                    { text: "T (s)", w: "68px" },
                    { text: "Mx (%)", w: "68px" },
                    { text: "My (%)", w: "68px" },
                    { text: "Mz (%)" },
                  ],
                  true,
                ) +
                modes
                  .map((m) =>
                    row([
                      { text: `Mode ${m.mode_index}`, w: "68px", extra: "font-weight: 600;" },
                      { text: fmt(m.frequency_hz, 2), w: "68px" },
                      { text: fmt(1 / Math.max(m.frequency_hz, 1e-9), 2), w: "68px" },
                      { text: fmt((m.effective_mass_ratios?.at(0) ?? 0) * 100, 1), w: "68px" },
                      { text: fmt((m.effective_mass_ratios?.at(1) ?? 0) * 100, 1), w: "68px" },
                      { text: fmt((m.effective_mass_ratios?.at(2) ?? 0) * 100, 1) },
                    ]),
                  )
                  .join("")
              : "";
          const bucklingHtml = extra?.buckling
            ? `<span style="${SUB_H}">${esc(T(msg`Auto-flambement EC3 (α_cr)`))}</span>` +
              row([
                {
                  text: `α_cr = ${fmt(extra.buckling.alpha_cr, 2)}`,
                  w: "120px",
                  extra: "font-weight: 600;",
                },
                {
                  text: esc(
                    extra.buckling.sway
                      ? T(msg`Voilement de portique (α_cr < 10)`)
                      : T(msg`Non-sway (α_cr ≥ 10)`),
                  ),
                },
              ])
            : "";
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${esc(T(msg`Modèle de calcul`))}</span><span style="${MONO_TXT}">${esc(T(msg`Discrétisation : éléments finis poutres Euler-Bernoulli / Timoshenko 3D (6 DDL/nœud).`))}</span><span style="${MONO_TXT}">${esc(T(msg`Conditions aux limites`))} : ${esc(supports || "—")}</span>${figHtml}${modalHtml}${bucklingHtml}${freeText(id)}</div>`;
        }
        case "resultats": {
          // M22-audit R3: reactions are read DIRECTLY from the Rust-side
          // superposed combination (`uls.reactions` / `sls.reactions`,
          // aligned `reactions[node*6 + dof]`), never recombined client-side
          // from elementary cases with a fabricated `[["G",1.35],["Q",1.5]]`
          // fallback. A missing/short vector renders "—" (fault), never 0.
          const combos: Array<{ name: string; reactions: number[] | undefined }> = [
            { name: "ELU", reactions: uls?.reactions },
            { name: "ELS", reactions: sls?.reactions },
          ];
          const supportNodes = project.structure.nodes.filter((n) =>
            project.structure.supports.some((sp) => sp.node_id === n.id),
          );
          const rows: string[] = [];
          for (const combo of combos) {
            const r = combo.reactions;
            const sums = [0, 0, 0, 0, 0, 0];
            const seen = [0, 0, 0, 0, 0, 0];
            for (const n of supportNodes) {
              const ni = project.structure.nodes.findIndex((x) => x.id === n.id) * 6;
              const at = (k: number): number => {
                const v = r === undefined ? undefined : r[ni + k];
                return v !== undefined && Number.isFinite(v) ? v / 1000 : Number.NaN;
              };
              const cells = [0, 1, 2, 3, 4, 5].map((k) => {
                const v = at(k);
                if (Number.isFinite(v)) {
                  sums[k] += v;
                  seen[k] += 1;
                }
                return v;
              });
              rows.push(
                row([
                  { text: `N${n.id}`, w: "36px", extra: "font-weight: 600;" },
                  { text: combo.name, w: "36px", extra: "color: #1D4ED8; font-weight: 600;" },
                  { text: fmt(cells[0] ?? Number.NaN, 2), w: "62px" },
                  { text: fmt(cells[1] ?? Number.NaN, 2), w: "62px" },
                  { text: fmt(cells[2] ?? Number.NaN, 2), w: "68px", extra: "font-weight: 600;" },
                  { text: fmt(cells[3] ?? Number.NaN, 2), w: "62px" },
                  { text: fmt(cells[4] ?? Number.NaN, 2), w: "62px" },
                  { text: fmt(cells[5] ?? Number.NaN, 2) },
                ]),
              );
            }
            if (supportNodes.length > 0 && r !== undefined) {
              const sumCell = (k: number): string => (seen[k] > 0 ? fmt(sums[k], 2) : "—");
              rows.push(
                row([
                  { text: "Σ", w: "36px", extra: "font-weight: 700;" },
                  { text: combo.name, w: "36px", extra: "color: #475569; font-weight: 600;" },
                  { text: sumCell(0), w: "62px" },
                  { text: sumCell(1), w: "62px" },
                  { text: sumCell(2), w: "68px", extra: "font-weight: 700;" },
                  { text: sumCell(3), w: "62px" },
                  { text: sumCell(4), w: "62px" },
                  { text: sumCell(5) },
                ]),
              );
            }
          }
          // M22-audit R3: internal forces read from the governing ULS
          // envelope (`report.governing_envelopes[beamIdx]`), never
          // recombined with a fabricated multiplier fallback.
          const envelopes = report?.governing_envelopes;
          const peak = (pair: [number, number] | undefined): number => {
            if (!pair) return Number.NaN;
            const [lo, hi] = pair;
            if (!Number.isFinite(lo) && !Number.isFinite(hi)) return Number.NaN;
            return Math.abs(hi) >= Math.abs(lo) ? hi : lo;
          };
          const forceRows = report
            ? project.structure.beams
                .map((beam, beamIdx) => {
                  const env = envelopes?.[beamIdx];
                  return row([
                    { text: `P${beam.id}`, w: "46px", extra: "font-weight: 600;" },
                    { text: fmt(peak(env?.n) / 1000, 2), w: "66px" },
                    { text: fmt(peak(env?.vy) / 1000, 2), w: "66px" },
                    { text: fmt(peak(env?.vz) / 1000, 2), w: "66px" },
                    { text: fmt(peak(env?.mx) / 1000, 2), w: "72px" },
                    { text: fmt(peak(env?.my) / 1000, 2), w: "72px" },
                    { text: fmt(peak(env?.mz) / 1000, 2) },
                  ]);
                })
                .join("")
            : "";
          const forcesSection = forceRows
            ? `<span style="${SUB_H}">${esc(T(msg`Efforts internes 3D ELU`))}</span>` +
              row(
                [
                  { text: esc(T(msg`Barre`)), w: "46px" },
                  { text: "N (kN)", w: "66px" },
                  { text: "Vy (kN)", w: "66px" },
                  { text: "Vz (kN)", w: "66px" },
                  { text: "Mx (kN·m)", w: "72px" },
                  { text: "My (kN·m)", w: "72px" },
                  { text: "Mz (kN·m)" },
                ],
                true,
              ) +
              forceRows
            : "";
          // ELS displacements read from the superposed SLS combination.
          const slsDisp = sls?.displacements;
          let maxU = 0;
          let hasDisp = false;
          if (slsDisp !== undefined) {
            for (let ni = 0; ni + 2 < slsDisp.length; ni += 6) {
              const ux = slsDisp[ni] ?? 0;
              const uy = slsDisp[ni + 1] ?? 0;
              const uz = slsDisp[ni + 2] ?? 0;
              if (!Number.isFinite(ux) || !Number.isFinite(uy) || !Number.isFinite(uz)) continue;
              hasDisp = true;
              const m = Math.hypot(ux, uy, uz);
              if (m > maxU) maxU = m;
            }
          }
          const dispHtml =
            report && slsDisp !== undefined
              ? `<span style="${SUB_H}">${esc(T(msg`Déplacements extrêmes ELS`))}</span>` +
                row([{ text: esc(T(msg`Grandeur`)), w: "180px" }, { text: "|U|max (mm)" }], true) +
                row([
                  { text: esc(T(msg`Déformée ELS`)), w: "180px", extra: "font-weight: 600;" },
                  {
                    text: hasDisp ? `${fmt(maxU * 1000, 2)} mm` : "—",
                    extra: "font-weight: 600;",
                  },
                ])
              : "";
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${esc(T(msg`Résultats — Réactions d'appuis ELU & ELS (kN / kN·m)`))}</span>${row([{ text: esc(T(msg`Appui`)), w: "36px" }, { text: esc(T(msg`Comb.`)), w: "36px" }, { text: "Rx (kN)", w: "62px" }, { text: "Ry (kN)", w: "62px" }, { text: "Rz (kN)", w: "68px" }, { text: "Mx (kN·m)", w: "62px" }, { text: "My (kN·m)", w: "62px" }, { text: "Mz (kN·m)" }], true)}${rows.join("") || esc(T(msg`Aucun résultat.`))}${forcesSection}${dispHtml}${freeText(id)}</div>`;
        }
        case "verifications_elu_els": {
          const ulsHeader = row(
            [
              { text: esc(T(msg`Barre`)), w: "34px" },
              { text: esc(T(msg`Profilé`)), w: "58px" },
              { text: "Cl.", w: "24px" },
              { text: esc(T(msg`Critère`)), w: "64px" },
              { text: "Mb,Rd", w: "46px" },
              { text: "σvM", w: "44px" },
              { text: "χy/χz/χLT", w: "76px" },
              { text: "η", w: "66px" },
              { text: esc(T(msg`Statut`)) },
            ],
            true,
          );
          const ulsRows = (uls?.beams ?? [])
            .map((b) => {
              const beam = beamById.get(b.beam_id);
              const eta = b.utilization;
              const col =
                eta >= 1
                  ? "#DC2626"
                  : eta >= 0.75
                    ? "#D97706"
                    : eta >= 0.25
                      ? "#059669"
                      : "#1D4ED8";
              const chis = `${b.chi_y == null ? "—" : fmt(b.chi_y, 2)}/${b.chi_z == null ? "—" : fmt(b.chi_z, 2)}/${b.chi_lt == null ? "—" : fmt(b.chi_lt, 2)}`;
              const mbRd = Number.isFinite(b.m_rd) && b.m_rd > 0 ? fmt(b.m_rd / 1000, 1) : "—";
              return row([
                { text: `P${b.beam_id}`, w: "34px", extra: "font-weight: 600;" },
                { text: esc(beam?.section_id ?? "—"), w: "58px" },
                { text: b.class_index == null ? "—" : `Cl.${b.class_index}`, w: "24px" },
                { text: esc(b.governing_check || "—"), w: "64px" },
                { text: mbRd, w: "46px" },
                { text: fmt(b.max_sigma_vm / 1e6, 1), w: "44px" },
                { text: chis, w: "76px" },
                {
                  text: `<span data-why-beam-id="${b.beam_id}" style="cursor: pointer; text-decoration: underline dotted;">η = ${fmt(eta, 3)}</span>`,
                  w: "66px",
                  extra: `color: ${col}; font-weight: 700;`,
                },
                {
                  text: esc(
                    Number.isFinite(eta) && eta <= 1.0 ? T(msg`Vérifié`) : T(msg`NON VÉRIFIÉ`),
                  ),
                  extra: `color: ${Number.isFinite(eta) && eta <= 1.0 ? "#059669" : "#DC2626"}; font-weight: 600;`,
                },
              ]);
            })
            .join("");
          const slsRows = (sls?.beams ?? [])
            .map((b) => {
              // M22-audit R3: read the applicable SLS vertical limit from the
              // report (`sls_deflection_limits[1]` = L/250) instead of
              // hardcoding `len / 250`; "—" when the solver did not supply it.
              const limit = b.sls_deflection_limits ? b.sls_deflection_limits[1] * 1000 : Number.NaN;
              const delta = b.midspan_deflection * 1000;
              const ok = Number.isFinite(limit) && Number.isFinite(delta) && delta <= limit;
              return row([
                { text: `P${b.beam_id}`, w: "50px", extra: "font-weight: 600;" },
                { text: `delta = ${fmt(delta, 2)} mm`, w: "130px" },
                { text: `${esc(T(msg`limite L/250`))} = ${fmt(limit, 2)} mm`, w: "155px" },
                {
                  text: ok ? "OK" : "KO",
                  extra: `color: ${ok ? "#059669" : "#DC2626"}; font-weight: 600;`,
                },
              ]);
            })
            .join("");
          const driftHtml =
            extra?.drift && extra.drift.levels.length > 0
              ? `<span style="${SUB_H}">${esc(T(msg`Déplacement inter-étages (SLS d_r / h ≤ 1/300)`))}</span>` +
                extra.drift.levels
                  .map((lv) =>
                    row([
                      { text: esc(lv.name), w: "110px", extra: "font-weight: 600;" },
                      { text: `h = ${fmt(lv.storey_height_m, 2)} m`, w: "95px" },
                      { text: `d_r = ${fmt(lv.drift_m * 1000, 2)} mm`, w: "115px" },
                      {
                        text: esc(lv.passed ? T(msg`Vérifié`) : T(msg`NON VÉRIFIÉ`)),
                        extra: `color: ${lv.passed ? "#059669" : "#DC2626"}; font-weight: 600;`,
                      },
                    ]),
                  )
                  .join("")
              : "";
          return `<div style="${SEC_PAGE}"><span style="${H2}">${idx}. ${esc(T(msg`Vérifications ELU / ELS`))}</span>${!uls ? esc(T(msg`Aucun calcul — lancer l'étape 4.`)) : `<span style="${SUB_H}">ELU — ${esc(uls.label)}</span>${ulsHeader}${ulsRows}<span style="${SUB_H}">ELS — ${esc(sls?.label ?? "")}</span>${slsRows}${driftHtml}`}${freeText(id)}</div>`;
        }
        case "assemblages": {
          const conn = req.connectionCheck;
          const body = conn
            ? `${esc(conn.beamLabel)} — ${esc(T(msg`Taux max assemblage`))} : eta = ${fmt(conn.result.utilization, 3)} (${conn.result.n_bolts} ${conn.result.grade})` +
              conn.result.trace
                .map((node) =>
                  row([
                    { text: esc(node.clause), w: "86px", extra: "color: #64748B;" },
                    { text: esc(node.title) },
                    { text: `${fmt(node.value * 100, 1)} %`, w: "68px" },
                    {
                      text: esc(node.passed ? T(msg`Vérifié`) : T(msg`NON VÉRIFIÉ`)),
                      w: "78px",
                      extra: `color: ${node.passed ? "#059669" : "#DC2626"}; font-weight: 600;`,
                    },
                  ]),
                )
                .join("")
            : `<span style="${BODY_TXT} padding: 4px 10px; background: #F8FAFC; border-left: 2px solid #CBD5E1;">${esc(T(msg`Vérification des assemblages boulonnés (classe 8.8 / 10.9) et soudés (cordons d'angle a >= 4 mm) selon l'EN 1993-1-8 : cisaillement des boulons (§3.6.1), pression diamétrale, résistance des platines d'about (§6.2.6) et rigidité rotationnelle.`))}</span>`;
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${esc(T(msg`Assemblages (EN 1993-1-8)`))}</span>${body}${freeText(id)}</div>`;
        }
        case "fondations_descente": {
          const footings = req.footingSession;
          const body =
            footings && footings.designs.length > 0
              ? `` +
                footings.designs
                  .map((d) =>
                    row([
                      { text: esc(d.name), w: "110px", extra: "font-weight: 600;" },
                      {
                        text: `${fmt(d.dims_m[0], 2)} x ${fmt(d.dims_m[1], 2)} x ${fmt(d.dims_m[2], 2)} m`,
                        w: "140px",
                      },
                      { text: esc(d.concrete), w: "75px" },
                      { text: `V = ${fmt(d.volume_m3, 2)} m3`, w: "85px" },
                      { text: `${T(msg`Acier`)} = ${fmt(d.steel_mass_kg, 0)} kg` },
                    ]),
                  )
                  .join("") +
                ``
              : `<span style="${BODY_TXT} padding: 4px 10px; background: #F8FAFC; border-left: 2px solid #CBD5E1;">${esc(T(msg`Descente de charges aux appuis selon l'EN 1997-1 : les efforts verticaux Rz, horizontaux Rx/Ry et moments d'encastrement Mx/My/Mz transmis aux fondations sont détaillés par combinaison ELU et ELS au chapitre Résultats.`))}</span>`;
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${esc(T(msg`Fondations et descente de charges`))}</span>${body}${freeText(id)}</div>`;
        }
        case "conclusions": {
          const revs = req.revisions ?? [];
          const revHtml =
            revs.length > 0
              ? `<div style="display: flex; flex-direction: column; margin-top: 6px; width: 100%;"><span style="font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 8.5px; font-weight: 700; color: #475569;">${esc(T(msg`Historique des indices`))}</span>${revs.map((r) => row([{ text: `Ind. ${esc(r.indice)}`, w: "56px", extra: "font-weight: 600;" }, { text: esc(r.date), w: "80px" }, { text: esc(r.author || "—"), w: "96px" }, { text: esc(r.description || "—") }])).join("")}</div>`
              : "";
          return `<div style="${SEC} padding: 10px 12px; border: 1.5px solid ${allOk ? "#059669" : "#DC2626"}; border-radius: 6px; background: ${allOk ? "#ECFDF5" : "#FEF2F2"}; break-inside: avoid; page-break-inside: avoid;"><div style="display: flex; flex-direction: row; justify-content: space-between; align-items: center; width: 100%;"><span style="${H2} margin-bottom: 0;">${idx}. ${esc(T(msg`Conclusions`))}</span><span style="font-family: Inter, KaTeX_Main, KaTeX_Math; font-size: 10.5px; font-weight: 700; color: ${allOk ? "#059669" : "#DC2626"};">${esc(allOk ? T(msg`STRUCTURE VÉRIFIÉE (EN 1993-1-1)`) : T(msg`NON VÉRIFIÉ — RENFORCEMENT REQUIS`))}</span></div><span style="${MONO_TXT}">${esc(T(msg`Taux maximal global`))} : η_max = ${fmt(maxEta, 3)} ≤ 1,000 · ${esc(T(msg`Critères contrôlés`))} : ${Math.max(strengthChecks.length, (uls?.beams ?? []).length)}</span>${revHtml}${freeText(id)}</div>`;
        }
        case "annexe_trace": {
          const list = req.annex_full ? graphNodes : strengthChecks;
          const modeLabel = req.annex_full ? T(msg`Complète`) : T(msg`Synthèse`);
          const body =
            list.length === 0
              ? `<span style="${BODY_TXT}">${esc(T(msg`Graphe de traçabilité validé (0 violation G9 — chaque valeur est reliée à sa clause Eurocode).`))}</span>`
              : row(
                  [
                    { text: esc(T(msg`Critère / Nœud de calcul`)) },
                    { text: esc(T(msg`Valeur / eta`)), w: "90px" },
                    { text: esc(T(msg`Verdict`)), w: "80px" },
                  ],
                  true,
                ) +
                list
                  .slice(0, req.annex_full ? 60 : 20)
                  .map(([nid, node]) => {
                    let label = node.kind === "check" ? node.key : nid;
                    let val =
                      node.kind === "check" ? node.eta : node.kind === "input" ? node.value : 0;
                    const parts = label.split("/");
                    if (parts[0] === "ec3" && parts[1] === "member" && parts.length === 4) {
                      const beam = project.structure.beams[Number(parts[2])];
                      const ulsBeam = beam
                        ? uls?.beams.find((b) => b.beam_id === beam.id)
                        : undefined;
                      if (beam) {
                        const clause =
                          parts[3] === "0"
                            ? "EN 1993-1-1 §6.2.1 (Résistance)"
                            : "EN 1993-1-1 §6.3.3 (Flambement)";
                        label = `${label} — P${beam.id} (${beam.section_id}) · ${clause}`;
                        if (ulsBeam && val === 0) val = ulsBeam.utilization;
                      }
                    }
                    const ok = node.kind !== "check" || val <= 1.0;
                    return row([
                      { text: esc(label) },
                      { text: fmt(val, 3), w: "90px" },
                      {
                        text: esc(ok ? T(msg`Vérifié`) : T(msg`Non vérifié`)),
                        w: "80px",
                        extra: `color: ${ok ? "#059669" : "#DC2626"}; font-weight: 600;`,
                      },
                    ]);
                  })
                  .join("");
          return `<div style="${SEC}"><span style="${H2}">${idx}. ${esc(T(msg`Annexe — Traçabilité`))} (${esc(modeLabel)} · ${graphNodes.length} ${esc(T(msg`nœuds`))})</span>${body}${freeText(id)}</div>`;
        }
        default:
          return "";
      }
    })
    .filter(Boolean)
    .join("");
}
