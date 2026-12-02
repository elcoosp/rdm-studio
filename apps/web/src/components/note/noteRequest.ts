import { getConnectionCheck, getMovingEnvelope } from "@/export/sessionChecks";
import { buildReportHtml } from "@/export/pdfTakumiReport";
import type { ProjectData } from "@/state/projectStore";
import { useProjectStore } from "@/state/projectStore";
import { useLicenseStore } from "@/state/licenseStore";
import { useNoteSettingsStore, type NoteCartoucheData } from "@/state/noteStore";
import { computeModelMassKg } from "@/lib/resultsMath";
import { captureViewportPng } from "@/state/stageStore";
import {
  feaClient,
  type GraphDto,
  type NoteSnapshotDto,
  getLastModalReport,
  type ModalReport,
  type SolveReport,
} from "@/wasmBridge/workerClient";

/**
 * M20 — BET note request assembly: builds the `note_generate_docx` /
 * `note_generate_pdf` / `note_g9_audit` request DTO from the LIVE project,
 * solve report and persisted note settings. Every number rides engine data
 * (graph roots, solve report multipliers, catalog areas) — zero Eurocode
 * or unit math is re-implemented here; this is pure serialization.
 */

/** A data-URL → raw bytes (figures + firm logo embedding). */
export async function dataUrlToBytes(dataUrl: string): Promise<Uint8Array> {
  const response = await fetch(dataUrl);
  return new Uint8Array(await response.arrayBuffer());
}

/** M20.13 — firm-profile prefill: every empty note field falls back to the
 * license/firm settings (the exact `Cartouche::prefill_from_firm` rule). */
export interface FirmProfileFields extends Partial<NoteCartoucheData> {
  /** License-store engineer identity (maps to `redacteur`). */
  engineerName?: string;
  /** License-store checker identity (maps to `verificateur`). */
  checkerName?: string;
}

export function mergeCartouche(
  firm: FirmProfileFields,
  note: NoteCartoucheData,
): NoteCartoucheData {
  const pick = (firmValue: string, noteValue: string): string =>
    noteValue.trim() === "" ? firmValue : noteValue;
  return {
    projet: pick(firm.projet ?? "", note.projet),
    moa: pick(firm.moa ?? "", note.moa),
    moe: pick(firm.moe ?? "", note.moe),
    bet: pick(firm.bet ?? "", note.bet),
    redacteur: pick(firm.engineerName ?? firm.redacteur ?? "", note.redacteur),
    verificateur: pick(firm.checkerName ?? firm.verificateur ?? "", note.verificateur),
    indice: pick(firm.indice ?? "", note.indice),
    date: pick(firm.date ?? "", note.date),
    reference: pick(firm.reference ?? "", note.reference),
    adresse: pick(firm.adresse ?? "", note.adresse),
  };
}

/** One superposed support reaction row (N / N·m, strict SI). */
export interface ReactionRow {
  key: string;
  values: [number, number, number, number, number, number];
}

/**
 * M20.24 — per-support superposed reactions for ONE combination: the
 * engine's elementary case solutions × the engine's own EN 1990
 * multipliers (the identical superposition the report sheet renders).
 */
export function superposeReactions(
  project: ProjectData,
  report: SolveReport | null,
  multipliers: readonly (readonly [string, number])[],
  comboKey: string,
): ReactionRow[] {
  const supported = new Set(project.structure.supports.map((sp) => sp.node_id));
  const rows: ReactionRow[] = [];
  if (report === null) {
    return rows;
  }
  const byCode = new Map(report.cases.map((c) => [c.code, c.reactions]));
  for (const node of project.structure.nodes) {
    if (!supported.has(node.id)) {
      continue;
    }
    const nodeIndex = project.structure.nodes.findIndex((x) => x.id === node.id);
    const base = nodeIndex * 6;
    const values: [number, number, number, number, number, number] = [0, 0, 0, 0, 0, 0];
    for (const [code, factor] of multipliers) {
      const reactions = byCode.get(code);
      if (reactions === undefined) {
        continue;
      }
      for (let k = 0; k < 6; k++) {
        values[k] = (values[k] ?? 0) + factor * (reactions[base + k] ?? 0);
      }
    }
    rows.push({ key: `N${node.id}/${comboKey}`, values });
  }
  return rows;
}

/** Dedupes the ENGINE SourceRefs of the graph into the standards chapter
 * listing (M20.22 — pack, version, draft flag, no web-side registry). */
export function packsFromGraph(graph: GraphDto): {
  pack: string;
  version: string;
  draft: boolean;
  hash: string | null;
}[] {
  const seen = new Map<
    string,
    { pack: string; version: string; draft: boolean; hash: string | null }
  >();
  for (const node of Object.values(graph.nodes)) {
    const sources: { pack: string; version: string; draft: boolean; hash: string | null }[] = [];
    if (node.kind === "clause" || node.kind === "input") {
      sources.push({
        pack: node.source.pack,
        version: node.source.version,
        draft: node.source.draft,
        hash: node.source.hash ?? null,
      });
    }
    for (const source of sources) {
      const key = `${source.pack}|${source.version}`;
      const existing = seen.get(key);
      if (existing === undefined) {
        seen.set(key, source);
      } else {
        existing.draft = existing.draft || source.draft;
      }
    }
  }
  return [...seen.values()].sort((a, b) => a.pack.localeCompare(b.pack));
}

/** Pure part of the snapshot (M20.14/15): scalar inputs of the model. */
export function snapshotInputs(
  project: ProjectData,
  areas: Map<string, number>,
): Record<string, number> {
  const inputs: Record<string, number> = {};
  for (const beam of project.structure.beams) {
    inputs[`inputs/beam/${beam.id}/a`] = areas.get(beam.section_id) ?? 0;
  }
  for (const [index, load] of project.structure.loads.entries()) {
    const key = `inputs/load/${index}`;
    if (load.kind === "Nodal") {
      inputs[`${key}/fz`] = load.forces.fz;
      inputs[`${key}/fy`] = load.forces.fy;
    } else if (load.kind === "PointOnSpan") {
      inputs[`${key}/fz`] = load.forces.fz;
      inputs[`${key}/ratio`] = load.position_ratio;
    } else if (load.kind === "Trapezoid" || load.kind === "Uniform") {
      inputs[`${key}/q_start`] = load.q_start;
      inputs[`${key}/q_end`] = load.q_end;
    } else if (load.kind === "AccelerationField") {
      inputs[`${key}/az_g`] = load.az_g;
    }
  }
  return inputs;
}

/**
 * M20.14 — freezes the CURRENT model into a note snapshot (async: the η
 * map comes from the engine graph). Returns the frozen snapshot.
 */
export async function freezeSnapshot(
  project: ProjectData,
  report: SolveReport | null,
): Promise<NoteSnapshotDto> {
  const graph = await feaClient.traceGraph(project);
  const etas: Record<string, number> = {};
  for (const root of graph.roots) {
    const node = graph.nodes[root];
    if (node?.kind === "check") {
      etas[node.key] = node.eta;
    }
  }
  const areas = new Map<string, number>();
  try {
    const catalog = await feaClient.fetchCatalog();
    for (const dim of catalog.sectionDims) {
      if (dim.a > 0) {
        areas.set(dim.designation, dim.a);
      }
    }
  } catch {
    // Catalog unavailable (worker-less env): areas stay empty.
  }
  const reactions: Record<string, number> = {};
  const uls = report?.combinations.find((c) => c.kind === "ULS");
  const sls = report?.combinations.find((c) => c.kind === "SLS");
  for (const [combo, multipliers] of [
    [
      "ELU",
      uls?.multipliers ?? [
        ["G", 1.35],
        ["Q", 1.5],
      ],
    ],
    [
      "ELS",
      sls?.multipliers ?? [
        ["G", 1],
        ["Q", 1],
      ],
    ],
  ] as const) {
    for (const row of superposeReactions(project, report, multipliers, combo)) {
      reactions[row.key] = row.values[2];
    }
  }
  return {
    inputs: snapshotInputs(project, areas),
    etas,
    mass_kg: computeModelMassKg(project, areas),
    reactions,
  };
}

/** The full note request DTO (M20.12–M20.30) as a JSON string. */
export async function buildNoteRequest(
  report: SolveReport | null,
  stagePngDataUrl: string | null,
): Promise<string> {
  const project = useProjectStore.getState().project;
  const settings = useNoteSettingsStore.getState();
  const license = useLicenseStore.getState();
  const graph = await feaClient.traceGraph(project);
  const packs = packsFromGraph(graph);
  // Cartouche: note-specific fields win, empties prefill from the firm
  // profile (M20.13). The project name and today's ISO date seed the title
  // block so a fresh note never ships with blank « Projet » / « Date ».
  const cartouche = mergeCartouche(
    {
      projet: project.name,
      date: new Date().toISOString().slice(0, 10),
      bet: license.tier === "pro" ? license.firmName : "",
      redacteur: license.engineerName,
      verificateur: license.checkerName,
    },
    settings.cartouche,
  );
  const freeTexts: Record<string, string[]> = {};
  for (const entry of settings.freeTexts) {
    (freeTexts[entry.chapter] ??= []).push(entry.text);
  }
  for (const cs of project.structure.custom_sections ?? []) {
    (freeTexts.description_ouvrage ??= []).push(
      `Section composée ${cs.name} — acier ${cs.grade} (${cs.elements.length} élément(s))`,
    );
  }
  // M20.19 — the live 3D view rides the note as a print-resolution figure.
  const figures: { png: number[]; caption: string; alt_text: string; width_mm: number }[] = [];
  if (stagePngDataUrl !== null) {
    const png = await dataUrlToBytes(stagePngDataUrl);
    figures.push({
      png: Array.from(png),
      caption: "Vue 3D du modèle — maillage volumique",
      alt_text: "Rendu 3D du modèle structurel avec profilés et appuis",
      width_mm: 170,
    });
  }
  const uls = report?.combinations.find((c) => c.kind === "ULS");
  const sls = report?.combinations.find((c) => c.kind === "SLS");
  const reactions: Record<string, number> = {};
  for (const [combo, multipliers] of [
    [
      "ELU",
      uls?.multipliers ?? [
        ["G", 1.35],
        ["Q", 1.5],
      ],
    ],
    [
      "ELS",
      sls?.multipliers ?? [
        ["G", 1],
        ["Q", 1],
      ],
    ],
  ] as const) {
    for (const row of superposeReactions(project, report, multipliers, combo)) {
      // One row per component (M20.24 per-support ELU/ELS tables).
      reactions[`${row.key}/Rz`] = row.values[2];
      reactions[`${row.key}/Rx`] = row.values[0];
      reactions[`${row.key}/Ry`] = row.values[1];
      reactions[`${row.key}/Mx`] = row.values[3];
      reactions[`${row.key}/My`] = row.values[4];
      reactions[`${row.key}/Mz`] = row.values[5];
    }
  }
  // M20.12/28 — the user's chapter overrides. When the registry has not
  // been hydrated yet (`chapters: []`), omit the field entirely so the
  // engine falls back to `NoteLayout::default_layout()` (all 13 BET
  // chapters) instead of rendering an empty cover sheet.
  const chapters = settings.layout.map((entry) => ({ id: entry.id, enabled: entry.enabled }));
  const modelHash = await feaClient.projectFingerprint(JSON.stringify(project)).catch(() => "");
  const request = {
    project: JSON.stringify(project),
    locale: settings.noteLanguage,
    indice: cartouche.indice === "" ? "A" : cartouche.indice,
    modelHash,
    cartouche,
    layout: chapters.length > 0 ? { chapters } : undefined,
    annex_full: settings.annexMode === "full",
    packs,
    reactions,
    mass_kg: computeModelMassKg(project, await catalogAreas()),
    free_texts: freeTexts,
    figures,
    graph,
    revisions: settings.ledger,
    connectionCheck: getConnectionCheck(),
    movingEnvelope: getMovingEnvelope(),
    footingSession: (() => {
      try {
        const r =
          typeof sessionStorage !== "undefined"
            ? sessionStorage.getItem("rdm-footing-session")
            : null;
        return r ? JSON.parse(r) : null;
      } catch {
        return null;
      }
    })(),
  };
  return JSON.stringify(request);
}

async function catalogAreas(): Promise<Map<string, number>> {
  const areas = new Map<string, number>();
  try {
    const catalog = await feaClient.fetchCatalog();
    for (const dim of catalog.sectionDims) {
      if (dim.a > 0) {
        areas.set(dim.designation, dim.a);
      }
    }
  } catch {
    // Worker-less env: the mass falls back to the resultsMath default.
  }
  return areas;
}

/**
 * Single source of truth for document export: solve the live project,
 * capture the persistent 3D stage and assemble the M20 BET request. Shared
 * by the Step 5 rail and the BET export panel so both buttons (PDF Takumi
 * and Word) ride the identical note pipeline.
 */
export async function buildLiveNoteRequest(): Promise<string> {
  const project = useProjectStore.getState().project;
  const report = await feaClient.solveModel(project).catch(() => null);
  return buildNoteRequest(report, captureViewportPng());
}

/** Render the exact note bytes for the requested document format. */
export async function renderNoteBytes(
  format: "docx" | "pdf",
  requestJson: string,
  options?: {
    qrPng?: { src: string; data: Uint8Array };
    shareUrl?: string;
    modal?: ModalReport | null;
  },
): Promise<Uint8Array> {
  if (format === "docx") {
    return feaClient.noteDocument("note_generate_docx", requestJson);
  }
  const project = useProjectStore.getState().project;
  const report = await feaClient.solveModel(project).catch(() => null);
  const stageDataUrl = captureViewportPng();
  const stagePng = stageDataUrl
    ? { src: "stage.png", data: await dataUrlToBytes(stageDataUrl) }
    : undefined;
  const { html, images } = buildReportHtml(
    project,
    report,
    {
      shareUrl: options?.shareUrl ?? (typeof window !== "undefined" ? window.location.href : ""),
      fresh: report !== null,
    },
    options?.qrPng,
    stagePng,
    {
      watermark: useLicenseStore.getState().tier !== "pro",
      modal: options?.modal ?? getLastModalReport(),
      firmLogoDataUrl:
        useLicenseStore.getState().tier === "pro"
          ? useLicenseStore.getState().firmLogoDataUrl
          : null,
      noteRequestJson: requestJson,
    },
  );
  return feaClient.renderReportPdf(html, images);
}
