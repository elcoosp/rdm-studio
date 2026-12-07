import init, {
  DynamicsJob,
  ModelSession,
  vault_header,
  vault_open,
  vault_seal,
  vault_seal_with_params,
  beam_span_forces,
  buckling_analysis_json,
  fire_check_json,
  hall_template_json,
  family_tree_json,
  select_purlin_json,
  semi_rigid_sway_stiffness_json,
  build_combinations_v2_json,
  catalog_materials,
  catalog_section_properties,
  catalog_section_shapes,
  catalog_sections,
  compute_composite_section,
  compute_envelopes_json,
  custom_section_preview,
  design_footing,
  dyn_import_record,
  dyn_process_record,
  dyn_synthesize_record,
  ec3_connection_check,
  export_bim,
  auto_buckling_lengths_json,
  generate_climatic_loads_json,
  generate_env_loads_json,
  generate_parametric_structure,
  import_bim,
  import_cad,
  import_dxf,
  import_dxf_v2_report,
  model_doctor_findings,
  nomenclature_rows,
  paint_schedule_rows,
  parse_command_coordinate,
  suggest_layer_sections,
  weights_by_level_payload,
  shortcut_conflicts,
  influence_line_json,
  member_calc_trace,
  moving_load_train_json,
  moving_loads_envelope_json,
  multi_material_check_json,
  migrate_project_json,
  modal_analysis,
  optimize_sections_json,
  pattern_loads_envelope_json,
  project_fingerprint,
  run_validation_suite,
  section_stress_grid,
  pushover_analysis_json,
  seismic_modal_combine_json,
  seismic_spectrum_json,
  solve,
  solve_fem2d_json,
  solve_surface_json,
  storey_drift_json,
  validate_model_issues,
  handle_open,
  handle_apply_patch,
  handle_undo,
  handle_query_summary,
  handle_query_case,
  handle_query_stats,
  handle_query_repro_stamp,
  handle_export_json,
  handle_close,
  recorder_encode_rdmrec,
  recorder_decode_rdmrec,
  recorder_verify_determinism,
  recorder_magic_bytes,
  recorder_looks_like_rdmrec,
  note_generate_docx,
  note_generate_pdf,
  note_g9_audit,
  note_layout_json,
  note_revision_diff,
  note_visa_keypair,
  note_visa_sign_bytes,
  note_visa_verify_bytes,
  note_verify_bytes,
  trace_graph_json,
  trace_member_graph,
  trace_why_chain,
} from "../wasm-pkg/rdm_wasm.js";
import * as wb from "./wasmBoundary";

/**
 * fea.worker.ts (ARCHITECTURE.md section 4): every matrix computation runs
 * here at 60 FPS; the main thread never touches WASM.
 */

export interface SolveRequest {
  type: "SOLVE_MODEL";
  project: unknown;
}

export interface CatalogRequest {
  type: "FETCH_CATALOG";
}

export interface ModalRequest {
  type: "MODAL_ANALYSIS";
  project: unknown;
  nModes: number;
}

export interface SectionStressRequest {
  type: "SECTION_STRESS";
  project: unknown;
  beamId: number;
  ratio: number;
  gridN: number;
}

export interface SpanForcesRequest {
  type: "SPAN_FORCES";
  project: unknown;
  beamId: number;
  nRatios: number;
}

export interface CatalogPropertiesRequest {
  type: "CATALOG_PROPERTIES";
  designation: string;
}

export interface ImportDxfRequest {
  type: "IMPORT_DXF";
  bytes: ArrayBuffer;
  name: string;
}

/** v1.4.0: canonical SHA-256 fingerprint request. */
export interface FingerprintRequest {
  type: "FINGERPRINT";
  projectJson: string;
}

/** v1.3.0: extension-dispatched DXF/STEP/IGES import. */
export interface ImportCadRequest {
  type: "IMPORT_CAD";
  bytes: ArrayBuffer;
  filename: string;
  name: string;
}

export interface RenderPdfRequest {
  type: "RENDER_PDF";
  html: string;
  images?: { src: string; data: Uint8Array }[];
}

/** v1.6.0: structured pre-solve validation request. */
export interface ModelIssuesRequest {
  type: "MODEL_ISSUES";
  project: unknown;
}

/** v1.6.0: parametric structure generation request. */
/** v1.8.0: live drag-solve lane request (latest-wins coalescing). */
export interface LiveSolveRequest {
  type: "LIVE_SOLVE";
  token: number;
  project: unknown;
}

/** v1.8.0: case superposition from the cached factorization (< 2 ms). */
export interface SolveCaseRhsRequest {
  type: "SOLVE_CASE_RHS";
  token: number;
  weights: { case: string; weight: number }[];
}

/** v1.8.0: cancels any pending live solve. */
export interface CancelSolveRequest {
  type: "CANCEL_SOLVE";
}

/** v1.8.0: validation suite request (49 closed-form benchmarks). */
export interface ValidationRequest {
  type: "VALIDATION_SUITE";
}

/** v1.8.0: generic named-call lane for the v1.8/v1.9 surface.
 * v2.0.1: every call carries a unique monotonically increasing `callId`
 * echoed back in `ENGINE_RESULT`, so concurrent calls to the same WASM
 * function never overwrite each other's Promise callbacks. */
export interface EngineCallRequest {
  type: "ENGINE_CALL";
  callId: number;
  fn:
    | "build_combinations_v2_json"
    | "model_doctor_findings"
    | "nomenclature_rows"
    | "paint_schedule_rows"
    | "weights_by_level_payload"
    | "parse_command_coordinate"
    | "suggest_layer_sections"
    | "shortcut_conflicts"
    | "import_dxf_v2_report"
    | "member_calc_trace"
    | "compute_envelopes_json"
    | "custom_section_preview"
    | "generate_env_loads_json"
    | "optimize_sections_json"
    | "buckling_analysis_json"
    | "second_order_workflow_json"
    | "fire_check_json"
    | "hall_template_json"
    | "family_tree_json"
    | "select_purlin_json"
    | "semi_rigid_sway_stiffness_json"
    | "seismic_spectrum_json"
    | "seismic_modal_combine_json"
    | "export_bim"
    | "multi_material_check_json"
    | "moving_loads_envelope_json"
    | "migrate_project_json"
    | "compute_composite_section"
    | "ec3_connection_check"
    | "influence_line_json"
    | "moving_load_train_json"
    | "pattern_loads_envelope_json"
    | "solve_surface_json"
    | "storey_drift_json"
    | "import_bim"
    | "solve_fem2d_json"
    | "generate_climatic_loads_json"
    | "auto_buckling_lengths_json"
    | "pushover_analysis_json"
    // M16.15/M16.33: dynamics record utilities + EC2/EC7 footing design.
    | "design_footing"
    | "dyn_import_record"
    | "dyn_process_record"
    | "dyn_synthesize_record"
    // M18.20/M18.23: .rdmx vault facade.
    | "vault_seal"
    | "vault_seal_with_params"
    | "vault_open"
    | "vault_header"
    // M19.10/M19.11: the worker-owned ProjectHandle (typed reversible
    // patches — no whole-project JSON crosses the boundary after open).
    | "handle_open"
    | "handle_apply_patch"
    | "handle_undo"
    | "handle_query_summary"
    | "handle_query_case"
    | "handle_query_stats"
    | "handle_query_repro_stamp"
    | "handle_export_json"
    | "handle_close"
    // M24 — the `.rdmrec` flight recorder (encode / decode / determinism).
    | "recorder_encode_rdmrec"
    | "recorder_decode_rdmrec"
    | "recorder_verify_determinism"
    | "recorder_magic_bytes"
    | "recorder_looks_like_rdmrec"
    // M20 — calculation graph & BET-grade note de calcul (the small JSON
    // endpoints; the multi-hundred-kB .docx/PDF bytes ride NOTE_COMMAND).
    | "trace_graph_json"
    | "trace_member_graph"
    | "trace_why_chain"
    | "note_layout_json"
    | "note_visa_keypair"
    | "note_visa_sign_bytes"
    | "note_visa_verify_bytes"
    | "note_verify_bytes"
    | "note_revision_diff"
    | "note_g9_audit";
  args: unknown[];
}

/** M20.12–M20.30: renders the BET note (.docx / PDF/A bytes). The result
 * posts back as `NOTE_BYTES_RESULT` with the `ArrayBuffer` TRANSFERRED
 * (zero structured-clone copy — the same contract as `RENDER_PDF`). */
export interface NoteCommandRequest {
  type: "NOTE_COMMAND";
  command: "note_generate_docx" | "note_generate_pdf";
  requestJson: string;
}

export interface GenerateParametricRequest {
  type: "GENERATE_PARAMETRIC";
  params: {
    template: string;
    span_m: number;
    height_m: number;
    bays: number;
    primary_section: string;
    secondary_section: string;
    material_id: string;
  };
  name: string;
}

/** M16.13/M16.15: chunked time-history job request (see rdm-wasm README).
 * The worker builds `new DynamicsJob(requestJson)`, polls window-by-window
 * (posting `DYN_PROGRESS` after EVERY poll) and yields to the worker event
 * loop between polls so a queued `CANCEL_DYN` can be dispatched. */
export interface DynTimeHistoryRequest {
  type: "DYN_TIME_HISTORY";
  token: number;
  requestJson: string;
}

/** M16.13: idempotent cancel of the in-flight `DYN_TIME_HISTORY` job. */
export interface CancelDynRequest {
  type: "CANCEL_DYN";
  token: number;
}

export type WorkerRequest =
  | SolveRequest
  | CatalogRequest
  | RenderPdfRequest
  | LiveSolveRequest
  | SolveCaseRhsRequest
  | CancelSolveRequest
  | ValidationRequest
  | EngineCallRequest
  | ModalRequest
  | SectionStressRequest
  | ImportDxfRequest
  | ImportCadRequest
  | FingerprintRequest
  | CatalogPropertiesRequest
  | SpanForcesRequest
  | ModelIssuesRequest
  | GenerateParametricRequest
  | DynTimeHistoryRequest
  | CancelDynRequest
  | NoteCommandRequest;

/**
 * takumi-pdf state (ARCHITECTURE.md section 6: PDF generation runs in the
 * worker). Lazily initialized on the first report render; fonts come from
 * the self-hosted /fonts directory (service-worker precached, offline ok).
 */
let takumiReady: Promise<unknown> | null = null;
const fontCache = new Map<string, { name: string; weight: number; data: Uint8Array }>();

async function ensureTakumi(): Promise<void> {
  takumiReady ??= (async () => {
    const [{ default: initTakumi, PdfRenderer }, { default: takumiWasmUrl }] = await Promise.all([
      import("takumi-pdf"),
      import("takumi-pdf/wasm-url"),
    ]);
    await initTakumi({ module_or_path: takumiWasmUrl });
    return PdfRenderer;
  })();
  await takumiReady;
}

async function loadFont(name: string, weight: number, file: string) {
  const cached = fontCache.get(file);
  if (cached !== undefined) {
    return cached;
  }
  const response = await fetch(`/fonts/${file}`);
  const data = new Uint8Array(await response.arrayBuffer());
  const font = { name, weight, data };
  fontCache.set(file, font);
  return font;
}

let ready: Promise<unknown> | null = null;

async function ensureReady(): Promise<void> {
  ready ??= init() as Promise<unknown>;
  await ready;
}

// ---------------------------------------------------------------------------
// M24 — non-blocking solver timing hooks (docs/plans/rdmrec.md, subsystem 2).
// Every solve lane posts a SOLVE_TELEMETRY message back to the worker
// client, which feeds the flight recorder WITHOUT touching the result
// delivery paths (no queue slot, no await, no latency added).
// ---------------------------------------------------------------------------

const ENGINE_TELEMETRY_FNS: ReadonlySet<string> = new Set([
  "handle_query_case",
  "solve_fem2d_json",
  "solve_surface_json",
]);

function workerNowMs(): number {
  return typeof performance !== "undefined" ? performance.now() : Date.now();
}

function emitSolveTelemetry(
  lane: string,
  startMs: number,
  nNodes: number,
  nBeams: number,
  maxEta: number | null,
  faultKind: string | null,
): void {
  self.postMessage({
    type: "SOLVE_TELEMETRY",
    telemetry: {
      lane,
      durationMs: workerNowMs() - startMs,
      nNodes,
      nBeams,
      maxEta,
      faultKind,
    },
  });
}

/** Extracts a string fault kind from an untyped wasm fault payload. */
function faultKindOf(payload: unknown): string {
  if (typeof payload === "object" && payload !== null && "kind" in payload) {
    if (typeof payload.kind === "string" && payload.kind.length > 0) {
      return payload.kind;
    }
  }
  return "fault";
}

/** v1.8.0: stateful session (cached factorization) + latest-wins token. */
let session: ModelSession | null = null;
let liveToken = 0;
/** M16.13: in-flight chunked time-history jobs keyed by request token
 * (the CANCEL_DYN handler cancels the job of the matching token). */
const dynJobs = new Map<number, DynamicsJob>();

const PROFILE_VARIANT_MAP: Record<string, string> = {
  IPE: "DoubleSymmetricI",
  HEA: "DoubleSymmetricI",
  HEB: "DoubleSymmetricI",
  HEM: "DoubleSymmetricI",
  I: "DoubleSymmetricI",
  UPN: "Channel",
  UPE: "Channel",
  U: "Channel",
  CHS: "CircularHollow",
  RHS: "RectangularHollow",
  SHS: "RectangularHollow",
  L: "Angle",
};

function normalizeProfileVariant(obj: Record<string, unknown>): Record<string, unknown> {
  const out = { ...obj };
  if (typeof out.kind === "string" && PROFILE_VARIANT_MAP[out.kind]) {
    out.kind = PROFILE_VARIANT_MAP[out.kind];
  }
  if (typeof out.shape === "string" && PROFILE_VARIANT_MAP[out.shape]) {
    out.shape = PROFILE_VARIANT_MAP[out.shape];
  }
  if (typeof out.profile === "string" && PROFILE_VARIANT_MAP[out.profile]) {
    out.profile = PROFILE_VARIANT_MAP[out.profile];
  }
  if (typeof out.profile === "object" && out.profile !== null) {
    out.profile = normalizeProfileVariant(out.profile as Record<string, unknown>);
  }
  return out;
}

function flattenCompositeDef(raw: unknown): unknown {
  if (typeof raw !== "object" || raw === null) return raw;
  const base = normalizeProfileVariant(raw as Record<string, unknown>);
  const def = base as { elements?: unknown[]; [k: string]: unknown };
  if (!Array.isArray(def.elements)) return base;
  return {
    ...def,
    elements: def.elements.map((el) => {
      if (typeof el !== "object" || el === null) return el;
      const item = el as { kind?: unknown; [k: string]: unknown };
      if (typeof item.kind === "object" && item.kind !== null) {
        const { kind, ...rest } = item;
        return normalizeProfileVariant({ ...(kind as Record<string, unknown>), ...rest });
      }
      return normalizeProfileVariant(item as Record<string, unknown>);
    }),
  };
}

const hydratedSectionCache = new Map<string, Record<string, unknown>>();
let hydratedMaterialCache: Map<string, Record<string, unknown>> | null = null;

function inferSectionShape(designation: string): string {
  const u = designation.toUpperCase();
  if (u.startsWith("L")) return "Angle";
  if (u.startsWith("UP") || u.startsWith("UPE")) return "Channel";
  if (u.startsWith("CHS") || u.startsWith("RO")) return "CircularHollow";
  if (u.startsWith("RHS") || u.startsWith("SHS")) return "RectangularHollow";
  return "DoubleSymmetricI";
}

function hydrateSectionEntry(designation: string, raw: unknown): Record<string, unknown> {
  const obj =
    typeof raw === "object" && raw !== null
      ? normalizeProfileVariant(raw as Record<string, unknown>)
      : {};
  const hasComplete =
    typeof obj.shape === "string" &&
    typeof obj.a === "number" &&
    typeof obj.iy === "number" &&
    typeof obj.iz === "number" &&
    typeof obj.it === "number" &&
    typeof obj.wel_y === "number" &&
    typeof obj.wel_z === "number";
  if (hasComplete) {
    return obj;
  }
  let cached = hydratedSectionCache.get(designation);
  if (!cached) {
    try {
      const cat = catalog_section_properties(designation) as Record<string, unknown>;
      if (cat && cat.kind !== "Fault" && typeof cat.it === "number") {
        const { designation: _d, ...rest } = cat;
        const norm = normalizeProfileVariant(rest);
        const iy = typeof norm.iy === "number" ? norm.iy : 1.943e-5;
        const iz = typeof norm.iz === "number" ? norm.iz : 1.42e-6;
        cached = {
          ...norm,
          shape: typeof norm.shape === "string" ? norm.shape : inferSectionShape(designation),
          wel_y: typeof norm.wel_y === "number" ? norm.wel_y : iy / 0.1,
          wel_z: typeof norm.wel_z === "number" ? norm.wel_z : iz / 0.05,
        };
      }
    } catch {
      // Fallback below if designation is custom/non-catalog.
    }
    if (!cached) {
      const a = typeof obj.a === "number" ? obj.a : 0.00285;
      const iy = typeof obj.iy === "number" ? obj.iy : 1.943e-5;
      const iz = typeof obj.iz === "number" ? obj.iz : 1.42e-6;
      cached = {
        shape: typeof obj.shape === "string" ? obj.shape : inferSectionShape(designation),
        a,
        iy,
        iz,
        it: typeof obj.it === "number" ? obj.it : 6.98e-8,
        iw: obj.iw ?? null,
        wel_y: typeof obj.wel_y === "number" ? obj.wel_y : iy / 0.1,
        wel_z: typeof obj.wel_z === "number" ? obj.wel_z : iz / 0.05,
      };
    }
    hydratedSectionCache.set(designation, cached);
  }
  return { ...cached, ...obj, shape: cached.shape ?? obj.shape ?? inferSectionShape(designation) };
}

function hydrateMaterialEntry(designation: string, raw: unknown): Record<string, unknown> {
  const obj = typeof raw === "object" && raw !== null ? (raw as Record<string, unknown>) : {};
  const hasComplete =
    typeof obj.e === "number" &&
    typeof obj.g === "number" &&
    typeof obj.nu === "number" &&
    typeof obj.rho === "number" &&
    typeof obj.fy === "number" &&
    typeof obj.fu === "number";
  if (hasComplete) {
    return obj;
  }
  if (hydratedMaterialCache === null) {
    hydratedMaterialCache = new Map();
    try {
      const list = catalog_materials() as Array<Record<string, unknown>>;
      if (Array.isArray(list)) {
        for (const m of list) {
          if (typeof m.designation === "string") {
            const { designation: _d, ...rest } = m;
            hydratedMaterialCache.set(m.designation, rest);
          }
        }
      }
    } catch {
      // Ignore if called before WASM catalog init.
    }
  }
  const cat = hydratedMaterialCache.get(designation);
  if (cat) {
    return { ...cat, ...obj, g: cat.g, nu: cat.nu, rho: cat.rho, fy: cat.fy, fu: cat.fu };
  }
  return {
    e: 210e9,
    g: 81e9,
    nu: 0.3,
    rho: 7850,
    fy: 235e6,
    fu: 360e6,
    ...obj,
  };
}

function serializeProjectForWasm(project: unknown): string {
  if (typeof project === "string") {
    return serializeProjectForWasm(JSON.parse(project));
  }
  if (typeof project === "object" && project !== null) {
    const p = project as {
      structure?: {
        beams?: Array<{ section_id?: string; material_id?: string }>;
        sections?: Record<string, unknown>;
        materials?: Record<string, unknown>;
        custom_sections?: unknown[];
        [k: string]: unknown;
      };
      [k: string]: unknown;
    };
    if (p.structure && typeof p.structure === "object") {
      const nextStructure: Record<string, unknown> = { ...p.structure };
      if (Array.isArray(p.structure.custom_sections)) {
        nextStructure.custom_sections = p.structure.custom_sections.map(flattenCompositeDef);
      }
      const rawSections =
        typeof p.structure.sections === "object" &&
        p.structure.sections !== null &&
        !Array.isArray(p.structure.sections)
          ? (p.structure.sections as Record<string, unknown>)
          : {};
      const mappedSections: Record<string, unknown> = {};
      for (const [k, v] of Object.entries(rawSections)) {
        mappedSections[k] = hydrateSectionEntry(k, v);
      }
      if (Array.isArray(p.structure.beams)) {
        for (const b of p.structure.beams) {
          if (typeof b.section_id === "string" && !(b.section_id in mappedSections)) {
            mappedSections[b.section_id] = hydrateSectionEntry(b.section_id, null);
          }
        }
      }
      nextStructure.sections = mappedSections;

      const rawMaterials =
        typeof p.structure.materials === "object" &&
        p.structure.materials !== null &&
        !Array.isArray(p.structure.materials)
          ? (p.structure.materials as Record<string, unknown>)
          : {};
      const mappedMaterials: Record<string, unknown> = {};
      for (const [k, v] of Object.entries(rawMaterials)) {
        mappedMaterials[k] = hydrateMaterialEntry(k, v);
      }
      if (Array.isArray(p.structure.beams)) {
        for (const b of p.structure.beams) {
          if (typeof b.material_id === "string" && !(b.material_id in mappedMaterials)) {
            mappedMaterials[b.material_id] = hydrateMaterialEntry(b.material_id, null);
          }
        }
      }
      nextStructure.materials = mappedMaterials;

      return JSON.stringify({ ...p, structure: nextStructure });
    }
  }
  return JSON.stringify(project);
}

function ensureSession(): ModelSession {
  session ??= new ModelSession();
  return session;
}

self.onmessage = async (event: MessageEvent<WorkerRequest>) => {
  const request = event.data;
  await ensureReady();
  if (request.type === "CANCEL_SOLVE") {
    liveToken = 0;
    ensureSession().cancel();
    return;
  }
  if (request.type === "LIVE_SOLVE") {
    liveToken = request.token;
    const session = ensureSession();
    const liveT0 = workerNowMs();
    const applied: void | { kind?: string } = session.apply_delta(
      serializeProjectForWasm(request.project),
    ) as unknown as void | { kind?: string };
    if (applied !== undefined && applied.kind === "Fault") {
      emitSolveTelemetry("live_solve", liveT0, 0, 0, null, faultKindOf(applied));
      self.postMessage({ type: "LIVE_FAULT", token: request.token, fault: applied });
      return;
    }
    const ok: boolean | { kind?: string } = session.solve_session() as unknown as boolean;
    // Latest-wins: a newer request superseded this pass.
    if (liveToken !== request.token) {
      return;
    }
    if (ok !== true) {
      emitSolveTelemetry("live_solve", liveT0, 0, 0, null, faultKindOf(ok));
      self.postMessage({
        type: "LIVE_FAULT",
        token: request.token,
        fault: ok as unknown as Record<string, string>,
      });
      return;
    }
    emitSolveTelemetry("live_solve", liveT0, 0, 0, null, null);
    self.postMessage({ type: "LIVE_RESULT", token: request.token });
    return;
  }
  if (request.type === "SOLVE_CASE_RHS") {
    const session = ensureSession();
    if (!session.has_cached_solve()) {
      self.postMessage({
        type: "CASE_FAULT",
        token: request.token,
        fault: { kind: "Fault", message: "no cached solve" },
      });
      return;
    }
    const weights = request.weights.map((w) => `["${w.case}", ${w.weight}]`).join(",");
    // Case codes map onto the LoadCase enum spellings.
    const caseT0 = workerNowMs();
    const result = session.solve_case_rhs(
      `[${weights}]`
        .replaceAll('"G"', '"Permanent"')
        .replaceAll('"Q"', '"Variable"')
        .replaceAll('"W"', '"Wind"')
        .replaceAll('"S"', '"Snow"')
        .replaceAll('"Acc"', '"Acceleration"'),
    );
    if ((result as { kind?: string }).kind === "Fault") {
      emitSolveTelemetry("solve_case_rhs", caseT0, 0, 0, null, faultKindOf(result));
      self.postMessage({ type: "CASE_FAULT", token: request.token, fault: result });
      return;
    }
    if (liveToken !== 0 && request.token !== liveToken) {
      return;
    }
    emitSolveTelemetry("solve_case_rhs", caseT0, 0, 0, null, null);
    self.postMessage({ type: "CASE_RESULT", token: request.token, response: result });
    return;
  }
  if (request.type === "VALIDATION_SUITE") {
    const results = run_validation_suite();
    self.postMessage({ type: "VALIDATION_RESULT", results });
    return;
  }
  if (request.type === "ENGINE_CALL") {
    const args = request.args as unknown[];
    let result: unknown;
    const engineT0 = workerNowMs();
    try {
      switch (request.fn) {
        case "model_doctor_findings":
          result = model_doctor_findings(serializeProjectForWasm(args[0]));
          break;
        case "nomenclature_rows":
          result = nomenclature_rows(serializeProjectForWasm(args[0]));
          break;
        case "paint_schedule_rows":
          result = paint_schedule_rows(serializeProjectForWasm(args[0]));
          break;
        case "weights_by_level_payload":
          result = weights_by_level_payload(serializeProjectForWasm(args[0]));
          break;
        case "parse_command_coordinate":
          result = parse_command_coordinate(
            args[0] as string,
            args[1] as number[],
            args[2] as number[],
          );
          break;
        case "suggest_layer_sections":
          result = suggest_layer_sections(JSON.stringify(args[0]));
          break;
        case "shortcut_conflicts":
          result = shortcut_conflicts(JSON.stringify(args[0]));
          break;
        case "import_dxf_v2_report":
          result = import_dxf_v2_report(args[0] as Uint8Array);
          break;
        case "build_combinations_v2_json":
          result = build_combinations_v2_json(serializeProjectForWasm(args[0]));
          break;
        case "member_calc_trace":
          result = member_calc_trace(serializeProjectForWasm(args[0]), (args[1] as number) ?? 0);
          break;
        case "compute_envelopes_json":
          result = compute_envelopes_json(serializeProjectForWasm(args[0]));
          break;
        case "custom_section_preview":
          result = custom_section_preview(
            args[0] as string,
            args[1] as number,
            args[2] as number,
            args[3] as number,
            args[4] as number,
          );
          break;
        case "generate_env_loads_json":
          result = generate_env_loads_json(
            args[0] as string,
            args[1] as number,
            args[2] as number,
            args[3] as number,
          );
          break;
        case "optimize_sections_json":
          result = optimize_sections_json(
            serializeProjectForWasm(args[0]),
            JSON.stringify(args[1]),
          );
          break;
        case "buckling_analysis_json":
          result = buckling_analysis_json(
            serializeProjectForWasm(args[0]),
            (args[1] as number) ?? 4,
          );
          break;
        case "fire_check_json":
          result = fire_check_json(args[0] as number, args[1] as number, args[2] as number);
          break;
        case "family_tree_json": {
          const groups = Array.isArray(args[1])
            ? (args[1] as { id?: number; name?: string }[])
            : [];
          result = family_tree_json(
            serializeProjectForWasm(args[0]),
            groups.map((g) => g.id ?? 0),
            groups.map((g) => g.name ?? ""),
          );
          break;
        }
        case "hall_template_json":
          result = hall_template_json(
            args[0] as number,
            args[1] as number,
            args[2] as number,
            args[3] as number,
          );
          break;
        case "select_purlin_json":
          result = select_purlin_json(args[0] as number, args[1] as number, args[2] as number);
          break;
        case "semi_rigid_sway_stiffness_json":
          result = semi_rigid_sway_stiffness_json(
            args[0] as number,
            args[1] as number,
            args[2] as number,
          );
          break;
        case "seismic_spectrum_json":
          result = seismic_spectrum_json(
            args[0] as number,
            args[1] as string,
            args[2] as string,
            JSON.stringify(args[3]),
          );
          break;
        case "seismic_modal_combine_json":
          result = seismic_modal_combine_json(
            serializeProjectForWasm(args[0]),
            args[1] as number,
            args[2] as string,
            args[3] as string,
            args[4] as string,
            args[5] as string,
          );
          break;
        case "generate_climatic_loads_json":
          result = generate_climatic_loads_json(
            serializeProjectForWasm(args[0]),
            JSON.stringify(args[1] ?? {}),
          );
          break;
        case "auto_buckling_lengths_json":
          result = auto_buckling_lengths_json(serializeProjectForWasm(args[0]));
          break;
        case "pushover_analysis_json":
          result = pushover_analysis_json(
            serializeProjectForWasm(args[0]),
            JSON.stringify(args[1] ?? {}),
          );
          break;
        case "export_bim":
          result = export_bim(serializeProjectForWasm(args[0]), args[1] as string);
          break;
        case "multi_material_check_json":
          result = multi_material_check_json(
            serializeProjectForWasm(args[0]),
            JSON.stringify(args[1]),
          );
          break;
        case "migrate_project_json":
          result = migrate_project_json(args[0] as string);
          break;
        case "moving_loads_envelope_json":
          result = moving_loads_envelope_json(
            serializeProjectForWasm(args[0]),
            args[1] as number,
            args[2] as number,
          );
          break;
        case "compute_composite_section": {
          const parsed = typeof args[0] === "string" ? JSON.parse(args[0]) : args[0];
          result = JSON.parse(
            compute_composite_section(JSON.stringify(flattenCompositeDef(parsed))),
          );
          break;
        }
        case "ec3_connection_check":
          result = ec3_connection_check(JSON.stringify(args[0]));
          break;
        case "influence_line_json":
          result = influence_line_json(
            serializeProjectForWasm(args[0]),
            args[1] as number,
            args[2] as number,
            args[3] as string,
          );
          break;
        case "moving_load_train_json":
          result = moving_load_train_json(
            serializeProjectForWasm(args[0]),
            args[1] as number,
            JSON.stringify(args[2]),
            (args[3] as number) ?? 24,
          );
          break;
        case "pattern_loads_envelope_json":
          result = pattern_loads_envelope_json(serializeProjectForWasm(args[0]));
          break;
        case "storey_drift_json":
          result = storey_drift_json(serializeProjectForWasm(args[0]), (args[1] as number) ?? 300);
          break;
        case "import_bim":
          result = import_bim(
            args[0] as string,
            args[1] as string,
            (args[2] as string) || "Import",
          );
          break;
        case "solve_fem2d_json":
          result = solve_fem2d_json(JSON.stringify(args[0]));
          break;
        case "solve_surface_json":
          result = solve_surface_json(JSON.stringify(args[0]));
          break;
        case "design_footing":
          // M16.33: reactions rows + FootingOptions (both JSON strings).
          result = unwrapWasm(design_footing(args[0] as string, args[1] as string));
          break;
        case "dyn_import_record":
          // M16.15: format "" = auto-detect (csv / peer_at2 / esm).
          result = dyn_import_record(args[0] as string, args[1] as string);
          break;
        case "dyn_process_record":
          // M16.15: options_json "" = defaults (baseline, scale, spectrum).
          result = dyn_process_record(args[0] as string, args[1] as string, args[2] as string);
          break;
        case "dyn_synthesize_record":
          // M16.15: spectrum-matched synthetic record + acceptance report.
          result = dyn_synthesize_record(JSON.stringify(args[0] ?? {}));
          break;
        case "vault_seal":
          // M18.23: .rdmx encryption — same rdm-vault containers as the
          // desktop shell (byte-identical files on both transports).
          result = Array.from(vault_seal(args[0] as string, args[1] as string) as Uint8Array);
          break;
        case "vault_seal_with_params":
          // Autosave path: lighter pinned Argon2id parameters (M18.23).
          result = Array.from(
            vault_seal_with_params(
              args[0] as string,
              args[1] as string,
              args[2] as number,
              args[3] as number,
              args[4] as number,
              args[5] as boolean,
            ) as Uint8Array,
          );
          break;
        case "vault_open":
          result = vault_open(args[0] as string, new Uint8Array(args[1] as number[]));
          break;
        case "vault_header":
          result = vault_header(new Uint8Array(args[0] as number[]));
          break;
        // M19.10/M19.11 — ProjectHandle registry over the boundary: an
        // edit sends one typed patch (~hundreds of bytes) and receives
        // the small outcome + summary payloads (< 2 KB budget).
        case "handle_open":
          result = handle_open(serializeProjectForWasm(args[0]));
          break;
        case "handle_apply_patch":
          result = handle_apply_patch(args[0] as number, args[1] as string);
          break;
        case "handle_undo":
          result = handle_undo(args[0] as number, args[1] as string);
          break;
        case "handle_query_summary":
          result = handle_query_summary(args[0] as number);
          break;
        case "handle_query_case":
          result = handle_query_case(args[0] as number, args[1] as string);
          break;
        case "handle_query_stats":
          result = handle_query_stats(args[0] as number);
          break;
        case "handle_query_repro_stamp":
          result = handle_query_repro_stamp(args[0] as number);
          break;
        case "handle_export_json":
          result = handle_export_json(args[0] as number);
          break;
        case "handle_close":
          handle_close(args[0] as number);
          result = { closed: true };
          break;
        // M20 — calculation graph & BET note endpoints (JSON lane).
        case "trace_graph_json":
          result = wb.parseWasmJson(
            unwrapWasm(trace_graph_json(serializeProjectForWasm(args[0]))),
            wb.isGraphDto,
            "trace_graph_json",
          );
          break;
        case "trace_member_graph":
          result = wb.parseWasmJson(
            unwrapWasm(
              trace_member_graph(serializeProjectForWasm(args[0]), (args[1] as number) ?? 0),
            ),
            wb.isGraphDto,
            "trace_member_graph",
          );
          break;
        case "trace_why_chain":
          result = unwrapWasm(
            trace_why_chain(
              typeof args[0] === "string" ? args[0] : JSON.stringify(args[0]),
              args[1] as string,
            ),
          );
          break;
        case "note_visa_keypair":
          result = unwrapWasm(note_visa_keypair(args[0] as string));
          break;
        case "note_layout_json":
          result = unwrapWasm(note_layout_json(args[0] as string));
          break;
        case "note_visa_sign_bytes":
          result = unwrapWasm(
            note_visa_sign_bytes(
              typeof args[0] === "string" ? args[0] : JSON.stringify(args[0]),
              args[1] instanceof Uint8Array ? args[1] : new Uint8Array(args[1] as number[]),
              args[2] as string,
            ),
          );
          break;
        case "note_visa_verify_bytes":
          result = note_visa_verify_bytes(
            typeof args[0] === "string" ? args[0] : JSON.stringify(args[0]),
            args[1] instanceof Uint8Array ? args[1] : new Uint8Array(args[1] as number[]),
          );
          break;
        case "note_verify_bytes":
          result = note_verify_bytes(
            args[0] instanceof Uint8Array ? args[0] : new Uint8Array(args[0] as number[]),
            serializeProjectForWasm(args[1]),
          );
          break;
        case "note_revision_diff":
          result = unwrapWasm(
            note_revision_diff(
              typeof args[0] === "string" ? args[0] : JSON.stringify(args[0]),
              typeof args[1] === "string" ? args[1] : JSON.stringify(args[1]),
            ),
          );
          break;
        case "note_g9_audit": {
          const rawReq = typeof args[0] === "string" ? JSON.parse(args[0]) : args[0];
          if (rawReq && typeof rawReq === "object" && "project" in rawReq) {
            rawReq.project = serializeProjectForWasm(
              typeof rawReq.project === "string" ? JSON.parse(rawReq.project) : rawReq.project,
            );
          }
          result = wb.parseWasmJson(
            unwrapWasm(note_g9_audit(JSON.stringify(rawReq))),
            wb.isG9ViolationArray,
            "note_g9_audit",
          );
          break;
        }
        case "recorder_encode_rdmrec": {
          // M24 — the `.rdmrec` flight recorder (session JSON in, binary
          // container out; the scrubber runs engine-side when requested).
          const sessionJson = args[0];
          if (typeof sessionJson === "string") {
            result = recorder_encode_rdmrec(sessionJson, args[1] === true, args[2] === true);
          } else {
            result = {
              kind: "Fault",
              message: "recorder_encode_rdmrec expects a session JSON string",
            };
          }
          break;
        }
        case "recorder_decode_rdmrec": {
          const bytes = args[0];
          if (bytes instanceof Uint8Array) {
            result = recorder_decode_rdmrec(bytes);
          } else {
            result = { kind: "Fault", message: "recorder_decode_rdmrec expects Uint8Array bytes" };
          }
          break;
        }
        case "recorder_verify_determinism": {
          const bytes = args[0];
          if (bytes instanceof Uint8Array) {
            result = recorder_verify_determinism(bytes);
          } else {
            result = {
              kind: "Fault",
              message: "recorder_verify_determinism expects Uint8Array bytes",
            };
          }
          break;
        }
        case "recorder_magic_bytes":
          result = recorder_magic_bytes();
          break;
        case "recorder_looks_like_rdmrec":
          result = recorder_looks_like_rdmrec(args[0]);
          break;
        default:
          result = { kind: "Fault", message: "unrouted engine call" };
      }
    } catch (error) {
      const msg =
        error instanceof Map
          ? JSON.stringify(Object.fromEntries(error))
          : typeof error === "object" && error !== null
            ? JSON.stringify(error)
            : String(error);
      result = { kind: "Fault", message: msg };
    }
    // M24: solve-shaped engine calls ride the same non-blocking telemetry
    // lane (duration only — node/beam counts are query-lane boundaries).
    if (ENGINE_TELEMETRY_FNS.has(request.fn)) {
      const faulted = typeof result === "object" && result !== null && "kind" in result;
      emitSolveTelemetry(
        `engine:${request.fn}`,
        engineT0,
        0,
        0,
        null,
        faulted ? faultKindOf(result) : null,
      );
    }
    self.postMessage({
      type: "ENGINE_RESULT",
      callId: request.callId,
      fn: request.fn,
      result,
    });
    return;
  }
  if (request.type === "FETCH_CATALOG") {
    const sections = catalog_sections();
    const materials = catalog_materials();
    // v1.0.0 bug 2: true SI outline dims for the 3D extrusion.
    const sectionDims = catalog_section_shapes();
    self.postMessage({ type: "CATALOG", sections, materials, sectionDims });
    return;
  }
  if (request.type === "MODAL_ANALYSIS") {
    const modalT0 = workerNowMs();
    const report = modal_analysis(serializeProjectForWasm(request.project), request.nModes);
    if ((report as { kind?: string }).kind === "Fault") {
      emitSolveTelemetry("modal_analysis", modalT0, 0, 0, null, faultKindOf(report));
      self.postMessage({ type: "MODAL_FAULT", fault: report });
      return;
    }
    emitSolveTelemetry("modal_analysis", modalT0, 0, 0, null, null);
    self.postMessage({ type: "MODAL_RESULT", report });
    return;
  }
  if (request.type === "SECTION_STRESS") {
    const grid = section_stress_grid(
      serializeProjectForWasm(request.project),
      request.beamId,
      "ULS",
      request.ratio,
      request.gridN,
    );
    if ((grid as { kind?: string }).kind === "Fault") {
      self.postMessage({ type: "STRESS_FAULT", fault: grid });
      return;
    }
    self.postMessage({ type: "STRESS_RESULT", grid });
    return;
  }
  if (request.type === "SPAN_FORCES") {
    const forces = beam_span_forces(
      serializeProjectForWasm(request.project),
      request.beamId,
      "ULS",
      request.nRatios,
    );
    if ((forces as { kind?: string }).kind === "Fault") {
      self.postMessage({ type: "SPAN_FORCES_FAULT", fault: forces });
      return;
    }
    self.postMessage({ type: "SPAN_FORCES_RESULT", forces });
    return;
  }
  if (request.type === "CATALOG_PROPERTIES") {
    const props = catalog_section_properties(request.designation);
    if ((props as { kind?: string }).kind === "Fault") {
      self.postMessage({ type: "CATALOG_PROPS_FAULT", fault: props });
      return;
    }
    self.postMessage({ type: "CATALOG_PROPS_RESULT", props });
    return;
  }
  if (request.type === "FINGERPRINT") {
    // v1.4.0: deterministic model hash for the report sheet and PDF.
    const hash = project_fingerprint(request.projectJson);
    if ((hash as { kind?: string }).kind === "Fault") {
      self.postMessage({ type: "DXF_FAULT", fault: hash });
      return;
    }
    self.postMessage({ type: "FINGERPRINT_RESULT", hash });
    return;
  }
  if (request.type === "IMPORT_CAD") {
    // v1.3.0: extension-dispatched DXF/STEP/IGES import.
    const json = import_cad(new Uint8Array(request.bytes), request.filename, request.name);
    if ((json as { kind?: string }).kind === "Fault") {
      self.postMessage({ type: "DXF_FAULT", fault: json });
      return;
    }
    self.postMessage({ type: "DXF_RESULT", json });
    return;
  }
  if (request.type === "IMPORT_DXF") {
    const json = import_dxf(new Uint8Array(request.bytes), request.name);
    if ((json as { kind?: string }).kind === "Fault") {
      self.postMessage({ type: "DXF_FAULT", fault: json });
      return;
    }
    self.postMessage({ type: "DXF_RESULT", json });
    return;
  }
  if (request.type === "MODEL_ISSUES") {
    // v1.6.0: structured pre-solve diagnostics for the Steps 1–3 badges.
    const issues = validate_model_issues(serializeProjectForWasm(request.project));
    if ((issues as { kind?: string }).kind === "Fault") {
      self.postMessage({ type: "MODEL_ISSUES_FAULT", fault: issues });
      return;
    }
    self.postMessage({ type: "MODEL_ISSUES_RESULT", issues });
    return;
  }
  if (request.type === "GENERATE_PARAMETRIC") {
    // v1.6.0: pure-Rust parametric structure generator.
    const json = generate_parametric_structure(JSON.stringify(request.params), request.name);
    if ((json as { kind?: string }).kind === "Fault") {
      self.postMessage({ type: "PARAMETRIC_FAULT", fault: json });
      return;
    }
    self.postMessage({ type: "PARAMETRIC_RESULT", json });
    return;
  }
  function unwrapWasm(v: unknown): unknown {
    if (v instanceof Map) {
      const o: Record<string, unknown> = {};
      for (const [k, val] of v.entries()) o[String(k)] = unwrapWasm(val);
      return o;
    }
    if (Array.isArray(v)) return v.map(unwrapWasm);
    return v;
  }
  if (request.type === "CANCEL_DYN") {
    // M16.13: idempotent — the next poll of the job returns `cancelled`.
    dynJobs.get(request.token)?.cancel();
    return;
  }
  if (request.type === "NOTE_COMMAND") {
    // M20.12–M20.30: BET note rendering (.docx / PDF/A bytes). The WASM
    // export returns a fresh JS-owned Uint8Array whose buffer transfers
    // by ownership — the main thread receives it without a clone copy.
    try {
      const rawReq = JSON.parse(request.requestJson);
      if (rawReq && typeof rawReq === "object" && "project" in rawReq) {
        rawReq.project = serializeProjectForWasm(
          typeof rawReq.project === "string" ? JSON.parse(rawReq.project) : rawReq.project,
        );
      }
      const normJson = JSON.stringify(rawReq);
      const bytes =
        request.command === "note_generate_docx"
          ? note_generate_docx(normJson)
          : note_generate_pdf(normJson);
      const safeBytes = wb.detachWasmBytes(bytes);
      self.postMessage({ type: "NOTE_BYTES_RESULT", command: request.command, bytes: safeBytes }, [
        safeBytes.buffer,
      ]);
    } catch (error) {
      self.postMessage({
        type: "NOTE_COMMAND_FAULT",
        command: request.command,
        fault: { kind: "note", message: String(error) },
      });
    }
    return;
  }
  if (request.type === "DYN_TIME_HISTORY") {
    let job: DynamicsJob;
    try {
      // Validation happens here; faults throw BEFORE anything integrates.
      job = new DynamicsJob(request.requestJson);
    } catch (error) {
      self.postMessage({
        type: "DYN_FAULT",
        token: request.token,
        fault: { kind: "time_history", message: String(error) },
      });
      return;
    }
    dynJobs.set(request.token, job);
    void (async () => {
      try {
        for (;;) {
          const status = unwrapWasm(job.poll()) as {
            kind: "progress" | "done" | "fault" | "cancelled";
            step: number;
            total_steps: number;
            result?: unknown;
            message?: string;
          };
          // After EVERY poll: live progress for the UI progress bar.
          self.postMessage({
            type: "DYN_PROGRESS",
            token: request.token,
            step: status.step,
            total_steps: status.total_steps,
          });
          if (status.kind === "done") {
            self.postMessage({ type: "DYN_RESULT", token: request.token, report: status.result });
            return;
          }
          if (status.kind === "fault") {
            self.postMessage({
              type: "DYN_FAULT",
              token: request.token,
              fault: { kind: "time_history", message: status.message ?? "time history fault" },
            });
            return;
          }
          if (status.kind === "cancelled") {
            self.postMessage({ type: "DYN_CANCELLED", token: request.token });
            return;
          }
          // Yield the worker event loop so a queued CANCEL_DYN dispatches.
          await new Promise((r) => setTimeout(r, 0));
        }
      } catch (error) {
        self.postMessage({
          type: "DYN_FAULT",
          token: request.token,
          fault: { kind: "time_history", message: String(error) },
        });
      } finally {
        dynJobs.delete(request.token);
        job.free();
      }
    })();
    return;
  }
  if (request.type === "RENDER_PDF") {
    await ensureTakumi();
    const { PdfRenderer } = await import("takumi-pdf");
    const fonts = await Promise.all([
      loadFont("Inter", 400, "inter-latin-400-normal.ttf"),
      loadFont("Inter", 600, "inter-latin-600-normal.ttf"),
      loadFont("Inter", 700, "inter-latin-700-normal.ttf"),
      loadFont("JetBrains Mono", 400, "jetbrains-mono-latin-400-normal.ttf"),
      loadFont("JetBrains Mono", 600, "jetbrains-mono-latin-600-normal.ttf"),
      loadFont("KaTeX_Main", 400, "katex-main-400.ttf"),
      loadFont("KaTeX_Main", 700, "katex-main-700.ttf"),
      loadFont("KaTeX_Math", 400, "katex-math-400.ttf"),
      loadFont("KaTeX_Math", 700, "katex-math-700.ttf"),
    ]);
    const renderer = new PdfRenderer();
    const pdf = await renderer.render(request.html, {
      size: "a4",
      margin: 60,
      images: request.images,
      fonts,
    });
    self.postMessage({ type: "PDF_RESULT", pdf }, [pdf.buffer]);
    return;
  }
  // M2 criterion: the first FE calculation is displayed in the Worker
  // console, then posted back to the UI.
  if (request.project === undefined) {
    return;
  }
  const solveT0 = workerNowMs();
  const result = solve(serializeProjectForWasm(request.project));
  const fault = (result as { kind?: string }).kind;
  if (typeof fault === "string") {
    emitSolveTelemetry("solve_model", solveT0, 0, 0, null, fault);
    console.error("[fea.worker] solve fault:", fault, (result as { message?: string }).message);
    self.postMessage({ type: "SOLVE_FAULT", fault: result });
    return;
  }
  const report = result as {
    n_nodes: number;
    n_beams: number;
    combinations: { kind: string; label: string }[];
  };
  console.info(
    "[fea.worker] solved",
    report.n_nodes,
    "nodes /",
    report.n_beams,
    "beams —",
    report.combinations.map((c) => c.label).join(", "),
  );
  emitSolveTelemetry("solve_model", solveT0, report.n_nodes, report.n_beams, null, null);
  self.postMessage({ type: "SOLVE_RESULT", report: result });
};
