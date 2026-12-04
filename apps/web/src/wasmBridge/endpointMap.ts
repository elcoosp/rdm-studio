/**
 * `endpointMap.ts` — the single typed WASM boundary (M22-audit R2).
 *
 * The audit found four competing decode lanes (`workerClient.engineCall` raw,
 * `wasmBoundary.parseWasmJson` with shallow `Array.isArray` guards,
 * `engineResult.toEngineResult` with `raw as T`, and `parseValidatedEngineJson`
 * wired to nothing). R2 collapses them to ONE lane: every response goes
 * through `parseValidatedEngineJson` against a valibot schema declared in
 * this `EndpointMap`.
 *
 * `EndpointMap` is `{ [K in EngineFn]: { args: [...]; result: DTO; schema: v.Schema } }`.
 * `FeaClient.typedCall<K>(fn, args)` is generic; positional `args[i] as X`
 * and `as Promise<X>` casts disappear for every wired endpoint.
 *
 * This module wires **every** `EngineFn` endpoint (the handle lane plus the
 * ~60 vault / cad / trace / note / fem2d / surface / connection / drift /
 * dynamics / seismic endpoints). Each entry binds the endpoint to its
 * argument tuple and a valibot schema for its result. Schemas validate the
 * real wire contract — a malformed payload becomes an `EngineFaultPayload`
 * (thrown by `typedCall`), never a partially-typed object that `?? 0` later.
 *
 * The complex `TraceNode` / `GraphDto` / `G9Violation` schemas are shared
 * with `wasmBoundary.ts` (the live `parseWasmJson` guards) so the two lanes
 * cannot drift.
 */
import * as v from "valibot";
import type { CalcTraceNodeDto, EngineFn } from "./workerClient";
import { parseValidatedEngineJson, type EngineResult } from "./engineResult";
import { G9ViolationSchema, GraphDtoSchema, TraceNodeSchema } from "./wasmBoundary";

// --- the discriminated `ApiFault` union (mirrors Rust `ApiFaultKind`) --------

/**
 * M22-audit R2: the discriminated `ApiFault` union. The Rust `ApiFault` is
 * a struct `{ kind: ApiFaultKind, message: String }` (the wire contract —
 * NOT a `#[serde(tag = "kind")]` enum, because `serde_wasm_bindgen` silently
 * emits `{}` for tagged enums with struct-variant fields; see AGENTS.md
 * §2.4). `ApiFaultKind` is the 21-variant snake_case enum in
 * `crates/rdm-api/src/support.rs`; this union keeps it exhaustive so a new
 * Rust kind added without a TS arm fails the `isKnownApiFault` narrow.
 */
export type ApiFaultKind =
  | "invalid_model"
  | "invalid_geometry"
  | "invalid_payload"
  | "mechanism"
  | "sparse"
  | "cancelled"
  | "solver"
  | "cad_parse"
  | "dynamics"
  | "internal"
  | "check_unavailable"
  | "unknown_material"
  | "unknown_profile"
  | "pack_parse"
  | "surface"
  | "load"
  | "end_plate"
  | "time_history"
  | "progress"
  | "catalog"
  | "parametric";

export interface KnownApiFault {
  kind: ApiFaultKind;
  message: string;
}

/** Type guard: narrows a raw fault payload to the known `ApiFaultKind` union. */
export function isKnownApiFault(value: unknown): value is KnownApiFault {
  if (typeof value !== "object" || value === null) return false;
  const v = value as { kind?: unknown; message?: unknown };
  if (typeof v.kind !== "string" || typeof v.message !== "string") return false;
  return isApiFaultKind(v.kind);
}

const API_FAULT_KINDS: ReadonlySet<string> = new Set<ApiFaultKind>([
  "invalid_model",
  "invalid_geometry",
  "invalid_payload",
  "mechanism",
  "sparse",
  "cancelled",
  "solver",
  "cad_parse",
  "dynamics",
  "internal",
  "check_unavailable",
  "unknown_material",
  "unknown_profile",
  "pack_parse",
  "surface",
  "load",
  "end_plate",
  "time_history",
  "progress",
  "catalog",
  "parametric",
]);

function isApiFaultKind(value: string): value is ApiFaultKind {
  return API_FAULT_KINDS.has(value);
}

// --- shared leaf schemas ------------------------------------------------------

const StringSchema = v.string();
const BooleanSchema = v.boolean();
const NumberArraySchema = v.array(v.number());
const StringArraySchema = v.array(v.string());
/** An opaque record (object) — real top-level validation that rejects a
 * scalar/array where an object is expected; the field values stay `unknown`
 * for the consumer to narrow (honest passthrough, never `v.unknown()` alone). */
const RecordSchema = v.record(v.string(), v.unknown());
const JsonOrRecordSchema = v.union([v.string(), RecordSchema]);
const RecordArraySchema = v.array(RecordSchema);
const Nullable = <T extends v.BaseSchema<unknown, unknown, v.BaseIssue<unknown>>>(s: T) =>
  v.nullish(s, null);

export const HandleSummarySchema = v.object({
  n_nodes: v.number(),
  n_beams: v.number(),
  n_surfaces: v.number(),
  n_loads: v.number(),
  n_supports: v.number(),
  n_hinges: v.number(),
  next_node_id: v.number(),
  next_beam_id: v.number(),
  next_load_id: v.number(),
  model_hash: v.string(),
});
export type HandleSummary = v.InferOutput<typeof HandleSummarySchema>;

/** M22-audit R2 fix: `handle_query_stats` returns `HandleStats` (cache
 * counters), NOT the summary — the prior skeleton wrongly reused
 * `HandleSummarySchema` here (latent because `typedCall` was unused). */
export const HandleStatsSchema = v.object({
  k_assemblies: v.number(),
  factorizations: v.number(),
  solves: v.number(),
  cache_hits: v.number(),
});
export type HandleStats = v.InferOutput<typeof HandleStatsSchema>;

/** M22-audit R2 fix: `handle_query_repro_stamp` returns `ReproStamp`
 * (solver version + pack hashes + model hash), NOT a bare string. */
export const ReproStampSchema = v.object({
  solver_version: v.string(),
  pack_hashes: v.record(v.string(), v.string()),
  model_hash: v.string(),
});
export type ReproStamp = v.InferOutput<typeof ReproStampSchema>;

export const HandleOpenResultSchema = v.object({
  handleId: v.number(),
  summary: HandleSummarySchema,
});
export type HandleOpenResult = v.InferOutput<typeof HandleOpenResultSchema>;

export const PatchOutcomeSchema = v.object({
  applied: v.record(v.string(), v.unknown()),
  inverse: v.record(v.string(), v.unknown()),
  dirty: v.string(),
  allocated_load_id: v.union([v.number(), v.null()]),
  // M24: post-mutation canonical model hash (the flight recorder's
  // replay-assertion input — merged into the outcome payload engine-side).
  post_hash: v.string(),
});
export type PatchOutcome = v.InferOutput<typeof PatchOutcomeSchema>;

/** `handle_close` acknowledges with `{ closed: true }`. */
const HandleCloseResultSchema = v.object({ closed: v.boolean() });

// --- vault (.rdmx container, M18.20/M18.23) ----------------------------------

export const VaultHeaderSchema = v.object({
  version: v.number(),
  memory_kib: v.number(),
  iterations: v.number(),
  parallelism: v.number(),
  deflated: v.boolean(),
});

// --- 2D FEM / surface (M13) ---------------------------------------------------

export const Fem2dResultSchema = v.object({
  theory: v.string(),
  element: v.string(),
  vertices: v.array(v.tuple([v.number(), v.number()])),
  triangles: v.array(v.tuple([v.number(), v.number(), v.number()])),
  dofs_per_node: v.number(),
  dof_values: NumberArraySchema,
  field_names: StringArraySchema,
  nodal_fields: v.array(NumberArraySchema),
  telemetry: v.object({
    u_max: v.number(),
    sigma_vm_max: v.number(),
    sigma_1_max: v.number(),
    m_max: v.number(),
    kt: Nullable(v.number()),
    n_nodes: v.number(),
    n_elements: v.number(),
    min_angle_deg: v.number(),
    area: v.number(),
  }),
});

export const SurfaceResultSchema = v.object({
  nodes: NumberArraySchema,
  quads: NumberArraySchema,
  tris: NumberArraySchema,
  displacements: NumberArraySchema,
  element_forces: NumberArraySchema,
  element_von_mises: NumberArraySchema,
  wood_armer: NumberArraySchema,
  quality: v.tuple([v.number(), v.number()]),
  load_total: v.tuple([v.number(), v.number(), v.number()]),
  area: v.number(),
  peak_uz: v.number(),
});

// --- connections / influence / trains / patterns / drift (M12) ---------------

// A recursive schema: the explicit `GenericSchema<CalcTraceNodeDto>`
// annotation breaks the circular type inference (TS2448/7022) so the
// self-referential `children` field infers back to the DTO.
const CalcTraceNodeSchema: v.GenericSchema<CalcTraceNodeDto> = v.object({
  clause: v.string(),
  title: v.string(),
  formula_latex: v.string(),
  substituted: v.string(),
  value: v.number(),
  limit: v.number(),
  unit: v.string(),
  passed: v.boolean(),
  children: v.array(v.lazy(() => CalcTraceNodeSchema)),
});

export const ConnectionCheckResultSchema = v.object({
  topology: v.string(),
  topology_label: v.string(),
  grade: v.string(),
  size: v.string(),
  n_bolts: v.number(),
  p1: v.number(),
  p2: v.number(),
  e1: v.number(),
  e2: v.number(),
  plate_t: v.number(),
  d0: v.number(),
  steel_grade: v.string(),
  weld_throat_a: v.number(),
  weld_length: v.number(),
  n_ed: v.number(),
  v_ed: v.number(),
  m_ed: v.number(),
  trace: v.array(CalcTraceNodeSchema),
  utilization: v.number(),
  governing: v.string(),
  fv_rd: v.number(),
  fb_rd: v.number(),
  ft_rd: v.number(),
  v_eff_rd: v.number(),
  fw_rd: v.number(),
});

export const InfluenceLineResultSchema = v.object({
  beam_id: v.number(),
  response: v.string(),
  ratios: NumberArraySchema,
  values: NumberArraySchema,
  at_station: v.number(),
  span_m: v.number(),
});

export const TrainEnvelopeResultSchema = v.object({
  my_max: v.number(),
  my_min: v.number(),
  vz_max: v.number(),
  n_max: v.number(),
  rz_max: v.number(),
  uz_max: v.number(),
  governing_ratio: v.number(),
  train_total_n: v.number(),
});

const PatternBeamEnvelopeSchema = v.object({
  beam_id: v.number(),
  my: v.tuple([v.number(), v.number()]),
  vz: v.tuple([v.number(), v.number()]),
  n: v.tuple([v.number(), v.number()]),
});

export const PatternEnvelopeResultSchema = v.object({
  n_spans: v.number(),
  patterns: v.array(NumberArraySchema),
  span_beam_ids: v.array(NumberArraySchema),
  beams: v.array(PatternBeamEnvelopeSchema),
});

const LevelDriftSchema = v.object({
  elevation: v.number(),
  name: v.string(),
  storey_height_m: v.number(),
  drift_m: v.number(),
  ratio: v.number(),
  limit_denominator: v.number(),
  passed: v.boolean(),
});

export const StoreyDriftResultSchema = v.object({
  levels: v.array(LevelDriftSchema),
  ground_elevation: v.number(),
});

// --- composite section (M11.1) -----------------------------------------------
// The full mechanical property table + nested classification parts and
// outline paths are validated exactly so the inferred type matches
// `CompositeSectionResult` (the studio canvas consumes every field).

const CompositeClassificationPartSchema = v.object({
  label: v.string(),
  c_over_t: v.number(),
  limit_class1: v.number(),
  class: v.number(),
  internal: v.boolean(),
  pure_compression: v.boolean(),
});

const CompositeOutlineSchema = v.object({
  label: v.string(),
  paths: v.array(v.array(v.tuple([v.number(), v.number()]))),
});

export const CompositeSectionResultSchema = v.object({
  name: v.string(),
  grade_code: v.string(),
  a: v.number(),
  mass_per_m: v.number(),
  y_g: v.number(),
  z_g: v.number(),
  iy: v.number(),
  iz: v.number(),
  iyz: v.number(),
  iu: v.number(),
  iv: v.number(),
  alpha_rad: v.number(),
  i_radius_y: v.number(),
  i_radius_z: v.number(),
  z_min: v.number(),
  z_max: v.number(),
  y_min: v.number(),
  y_max: v.number(),
  wel_y_sup: v.number(),
  wel_y_inf: v.number(),
  wel_z_left: v.number(),
  wel_z_right: v.number(),
  wel_y: v.number(),
  wel_z: v.number(),
  wpl_y: v.number(),
  wpl_z: v.number(),
  pna_for_my: v.number(),
  pna_for_mz: v.number(),
  a_vy: v.number(),
  a_vz: v.number(),
  it: v.number(),
  iw: v.number(),
  class_bending: v.number(),
  class_compression: v.number(),
  classification: v.array(CompositeClassificationPartSchema),
  elements: v.array(CompositeOutlineSchema),
  bounds: v.tuple([v.number(), v.number(), v.number(), v.number()]),
  section_properties: v.object({
    shape: v.string(),
    a: v.number(),
    iy: v.number(),
    iz: v.number(),
    it: v.number(),
    iw: Nullable(v.number()),
    wel_y: v.number(),
    wel_z: v.number(),
    wpl_y: Nullable(v.number()),
    wpl_z: Nullable(v.number()),
    h: Nullable(v.number()),
    b: Nullable(v.number()),
    tw: Nullable(v.number()),
    tf: Nullable(v.number()),
    r: Nullable(v.number()),
  }),
});

// --- calculation graph / note (M20) ------------------------------------------

export const TraceNodeArraySchema = v.array(TraceNodeSchema);
export const G9ViolationArraySchema = v.array(G9ViolationSchema);

export const ChapterLayoutSchema = v.array(
  v.object({
    id: v.string(),
    enabled: v.boolean(),
    format: v.union([
      v.literal("a4-portrait"),
      v.literal("a4-landscape"),
      v.literal("a3-landscape"),
    ]),
  }),
);

export const VisaKeypairSchema = v.object({
  publicKey: v.string(),
  secretKey: v.string(),
});

export const VisaSchema = v.object({
  payload: v.object({
    reference: v.string(),
    indice: v.string(),
    model_hash: v.string(),
    content_hash: v.string(),
    checker: v.string(),
    date: v.string(),
  }),
  signature_hex: v.string(),
  public_key_hex: v.string(),
});

const EvolutionSchema = v.variant("kind", [
  v.object({ kind: v.literal("changed_input"), key: v.string(), from: v.number(), to: v.number() }),
  v.object({
    kind: v.literal("eta_shift"),
    key: v.string(),
    from: v.number(),
    to: v.number(),
    shift: v.number(),
  }),
  v.object({ kind: v.literal("mass_change"), from: v.number(), to: v.number() }),
  v.object({
    kind: v.literal("reaction_change"),
    key: v.string(),
    from: v.number(),
    to: v.number(),
  }),
]);

const EvolutionArraySchema = v.array(EvolutionSchema);

// --- the typed endpoint map --------------------------------------------------
// Every `EngineFn` is bound to its argument tuple + result type + valibot
// schema. `typedCall<K>` validates the response through `parseEndpointResponse`
// (the single lane); an untyped call falls back to `engineCall`.

export interface EndpointMap {
  // handle lane (M19)
  handle_open: {
    args: [projectJson: string];
    result: HandleOpenResult;
    schema: typeof HandleOpenResultSchema;
  };
  handle_apply_patch: {
    args: [handleId: number, patchJson: string];
    result: PatchOutcome;
    schema: typeof PatchOutcomeSchema;
  };
  handle_undo: {
    args: [handleId: number, inverseJson: string];
    result: PatchOutcome;
    schema: typeof PatchOutcomeSchema;
  };
  handle_query_summary: {
    args: [handleId: number];
    result: HandleSummary;
    schema: typeof HandleSummarySchema;
  };
  handle_query_case: {
    args: [handleId: number, caseCode: string];
    result: Record<string, unknown>;
    schema: typeof RecordSchema;
  };
  handle_query_stats: {
    args: [handleId: number];
    result: HandleStats;
    schema: typeof HandleStatsSchema;
  };
  handle_query_repro_stamp: {
    args: [handleId: number];
    result: ReproStamp;
    schema: typeof ReproStampSchema;
  };
  handle_export_json: { args: [handleId: number]; result: string; schema: typeof StringSchema };
  handle_close: {
    args: [handleId: number];
    result: { closed: boolean };
    schema: typeof HandleCloseResultSchema;
  };
  // vault (M18.20/M18.23)
  vault_seal: {
    args: [passphrase: string, projectJson: string];
    result: number[];
    schema: typeof NumberArraySchema;
  };
  vault_seal_with_params: {
    args: [
      passphrase: string,
      projectJson: string,
      memoryKib: number,
      iterations: number,
      parallelism: number,
      compress: boolean,
    ];
    result: number[];
    schema: typeof NumberArraySchema;
  };
  vault_open: {
    args: [passphrase: string, containerBytes: number[]];
    result: string;
    schema: typeof StringSchema;
  };
  vault_header: {
    args: [containerBytes: number[]];
    result: v.InferOutput<typeof VaultHeaderSchema>;
    schema: typeof VaultHeaderSchema;
  };
  // migration / model doctor / nomenclature (M21) — dynamic row payloads
  migrate_project_json: {
    args: [projectJson: string];
    result: string;
    schema: typeof StringSchema;
  };
  model_doctor_findings: {
    args: [projectJson: string];
    result: Record<string, unknown>[];
    schema: typeof RecordArraySchema;
  };
  nomenclature_rows: {
    args: [projectJson: string];
    result: Record<string, unknown>[];
    schema: typeof RecordArraySchema;
  };
  paint_schedule_rows: {
    args: [projectJson: string];
    result: Record<string, unknown>[];
    schema: typeof RecordArraySchema;
  };
  weights_by_level_payload: {
    args: [projectJson: string];
    result: Record<string, unknown>;
    schema: typeof RecordSchema;
  };
  parse_command_coordinate: {
    args: [input: string, base: number[], dir: number[]];
    result: Record<string, unknown>;
    schema: typeof RecordSchema;
  };
  shortcut_conflicts: {
    args: [bindings: unknown];
    result: Record<string, unknown>[];
    schema: typeof RecordArraySchema;
  };
  import_dxf_v2_report: {
    args: [bytes: Uint8Array];
    result: Record<string, unknown>;
    schema: typeof RecordSchema;
  };
  suggest_layer_sections: {
    args: [layers: string[]];
    result: Record<string, unknown>[];
    schema: typeof RecordArraySchema;
  };
  // composite / connection (M11/M12)
  compute_composite_section: {
    args: [def: unknown];
    result: v.InferOutput<typeof CompositeSectionResultSchema>;
    schema: typeof CompositeSectionResultSchema;
  };
  ec3_connection_check: {
    args: [input: Record<string, unknown>];
    result: v.InferOutput<typeof ConnectionCheckResultSchema>;
    schema: typeof ConnectionCheckResultSchema;
  };
  // fem2d / surface (M13/M15)
  solve_fem2d_json: {
    args: [spec: unknown];
    result: v.InferOutput<typeof Fem2dResultSchema>;
    schema: typeof Fem2dResultSchema;
  };
  solve_surface_json: {
    args: [spec: unknown];
    result: v.InferOutput<typeof SurfaceResultSchema>;
    schema: typeof SurfaceResultSchema;
  };
  // influence / trains / patterns / drift (M12)
  influence_line_json: {
    args: [project: unknown, beamId: number, response: number, kind: string];
    result: v.InferOutput<typeof InfluenceLineResultSchema>;
    schema: typeof InfluenceLineResultSchema;
  };
  moving_load_train_json: {
    args: [project: unknown, beamId: number, train: unknown, stations: number];
    result: v.InferOutput<typeof TrainEnvelopeResultSchema>;
    schema: typeof TrainEnvelopeResultSchema;
  };
  pattern_loads_envelope_json: {
    args: [project: unknown];
    result: v.InferOutput<typeof PatternEnvelopeResultSchema>;
    schema: typeof PatternEnvelopeResultSchema;
  };
  storey_drift_json: {
    args: [project: unknown, limitDenominator: number];
    result: v.InferOutput<typeof StoreyDriftResultSchema>;
    schema: typeof StoreyDriftResultSchema;
  };
  // BIM import/export
  import_bim: {
    args: [text: string, format: string, name: string];
    result: string | Record<string, unknown>;
    schema: typeof JsonOrRecordSchema;
  };
  export_bim: {
    args: [project: unknown, format: string];
    result: string;
    schema: typeof StringSchema;
  };
  // dynamics record utilities (M16.15)
  dyn_import_record: {
    args: [text: string, format: string];
    result: Record<string, unknown>;
    schema: typeof RecordSchema;
  };
  dyn_process_record: {
    args: [text: string, format: string, optionsJson: string];
    result: Record<string, unknown>;
    schema: typeof RecordSchema;
  };
  dyn_synthesize_record: {
    args: [options: unknown];
    result: Record<string, unknown>;
    schema: typeof RecordSchema;
  };
  // footing design (M16.33)
  design_footing: {
    args: [reactionsRowsJson: string, optionsJson: string];
    result: Record<string, unknown>;
    schema: typeof RecordSchema;
  };
  // calculation graph + note (M20)
  trace_graph_json: {
    args: [project: unknown];
    result: v.InferOutput<typeof GraphDtoSchema>;
    schema: typeof GraphDtoSchema;
  };
  trace_member_graph: {
    args: [project: unknown, beamIndex: number];
    result: v.InferOutput<typeof GraphDtoSchema>;
    schema: typeof GraphDtoSchema;
  };
  trace_why_chain: {
    args: [graphJson: unknown, traceId: string];
    result: v.InferOutput<typeof TraceNodeArraySchema>;
    schema: typeof TraceNodeArraySchema;
  };
  note_layout_json: {
    args: [preset: string];
    result: v.InferOutput<typeof ChapterLayoutSchema>;
    schema: typeof ChapterLayoutSchema;
  };
  note_visa_keypair: {
    args: [seedHex: string];
    result: v.InferOutput<typeof VisaKeypairSchema>;
    schema: typeof VisaKeypairSchema;
  };
  note_visa_sign_bytes: {
    args: [meta: unknown, documentBytes: unknown, seedHex: string];
    result: v.InferOutput<typeof VisaSchema>;
    schema: typeof VisaSchema;
  };
  note_visa_verify_bytes: {
    args: [visa: unknown, documentBytes: unknown];
    result: boolean;
    schema: typeof BooleanSchema;
  };
  note_verify_bytes: {
    args: [documentBytes: unknown, project: unknown];
    result: boolean;
    schema: typeof BooleanSchema;
  };
  note_revision_diff: {
    args: [from: unknown, to: unknown];
    result: v.InferOutput<typeof EvolutionArraySchema>;
    schema: typeof EvolutionArraySchema;
  };
  note_g9_audit: {
    args: [requestJson: string];
    result: v.InferOutput<typeof G9ViolationArraySchema>;
    schema: typeof G9ViolationArraySchema;
  };
  // JSON-lane analysis endpoints (return a JSON string the caller parses)
  build_combinations_v2_json: {
    args: [project: unknown];
    result: string;
    schema: typeof StringSchema;
  };
  member_calc_trace: {
    args: [project: unknown, beamIndex: number];
    result: string;
    schema: typeof StringSchema;
  };
  compute_envelopes_json: { args: [project: unknown]; result: string; schema: typeof StringSchema };
  custom_section_preview: {
    args: [def: string, a: number, b: number, c: number, d: number];
    result: string;
    schema: typeof StringSchema;
  };
  generate_env_loads_json: {
    args: [project: string, a: number, b: number, c: number];
    result: string;
    schema: typeof StringSchema;
  };
  optimize_sections_json: {
    args: [project: unknown, options: unknown];
    result: string;
    schema: typeof StringSchema;
  };
  buckling_analysis_json: {
    args: [project: unknown, modes: number];
    result: string;
    schema: typeof StringSchema;
  };
  second_order_workflow_json: {
    args: [project: unknown, options: unknown];
    result: string;
    schema: typeof StringSchema;
  };
  fire_check_json: {
    args: [a: number, b: number, c: number];
    result: string;
    schema: typeof StringSchema;
  };
  hall_template_json: {
    args: [a: number, b: number, c: number, d: number];
    result: string;
    schema: typeof StringSchema;
  };
  family_tree_json: {
    args: [project: unknown, groups: unknown];
    result: string;
    schema: typeof StringSchema;
  };
  select_purlin_json: {
    args: [a: number, b: number, c: number];
    result: string;
    schema: typeof StringSchema;
  };
  semi_rigid_sway_stiffness_json: {
    args: [a: number, b: number, c: number];
    result: string;
    schema: typeof StringSchema;
  };
  seismic_spectrum_json: {
    args: [agG: number, ground: string, spectrum: string, options: unknown];
    result: string;
    schema: typeof StringSchema;
  };
  seismic_modal_combine_json: {
    args: [
      project: unknown,
      agG: number,
      ground: string,
      spectrum: string,
      method: string,
      direction: string,
    ];
    result: string;
    schema: typeof StringSchema;
  };
  generate_climatic_loads_json: {
    args: [project: unknown, options: unknown];
    result: string;
    schema: typeof StringSchema;
  };
  auto_buckling_lengths_json: {
    args: [project: unknown];
    result: string;
    schema: typeof StringSchema;
  };
  pushover_analysis_json: {
    args: [project: unknown, options: unknown];
    result: string;
    schema: typeof StringSchema;
  };
  multi_material_check_json: {
    args: [project: string, options: unknown];
    result: string;
    schema: typeof StringSchema;
  };
  moving_loads_envelope_json: {
    args: [project: unknown, a: number, b: number];
    result: string;
    schema: typeof StringSchema;
  };
}

/** A key of `EndpointMap` (every `EngineFn` is wired). */
export type TypedEndpoint = keyof EndpointMap;

/**
 * The transport interface a typed client calls into. `call` returns the
 * validated DTO or an `EngineFaultPayload` (never `unknown`).
 */
export interface TypedEngineTransport {
  call<K extends TypedEndpoint>(
    fn: K,
    ...args: EndpointMap[K]["args"]
  ): EngineResult<EndpointMap[K]["result"]>;
}

/**
 * Parses a raw WASM response for endpoint `fn` against its declared schema.
 * This is the single validation lane: a malformed payload becomes an
 * `EngineFaultPayload`, never a partially-typed object that `?? 0` later.
 */
export function parseEndpointResponse<K extends TypedEndpoint>(
  fn: K,
  raw: unknown,
): EngineResult<EndpointMap[K]["result"]> {
  const schema = (ENDPOINT_SCHEMAS as Record<K, EndpointMap[K]["schema"]>)[fn];
  return parseValidatedEngineJson(raw, schema);
}

// --- registry: binds each typed endpoint to its schema (type-erased for lookup) --
const ENDPOINT_SCHEMAS: { [K in TypedEndpoint]: EndpointMap[K]["schema"] } = {
  handle_open: HandleOpenResultSchema,
  handle_apply_patch: PatchOutcomeSchema,
  handle_undo: PatchOutcomeSchema,
  handle_query_summary: HandleSummarySchema,
  handle_query_case: RecordSchema,
  handle_query_stats: HandleStatsSchema,
  handle_query_repro_stamp: ReproStampSchema,
  handle_export_json: StringSchema,
  handle_close: HandleCloseResultSchema,
  vault_seal: NumberArraySchema,
  vault_seal_with_params: NumberArraySchema,
  vault_open: StringSchema,
  vault_header: VaultHeaderSchema,
  migrate_project_json: StringSchema,
  model_doctor_findings: RecordArraySchema,
  nomenclature_rows: RecordArraySchema,
  paint_schedule_rows: RecordArraySchema,
  weights_by_level_payload: RecordSchema,
  parse_command_coordinate: RecordSchema,
  shortcut_conflicts: RecordArraySchema,
  import_dxf_v2_report: RecordSchema,
  suggest_layer_sections: RecordArraySchema,
  compute_composite_section: CompositeSectionResultSchema,
  ec3_connection_check: ConnectionCheckResultSchema,
  solve_fem2d_json: Fem2dResultSchema,
  solve_surface_json: SurfaceResultSchema,
  influence_line_json: InfluenceLineResultSchema,
  moving_load_train_json: TrainEnvelopeResultSchema,
  pattern_loads_envelope_json: PatternEnvelopeResultSchema,
  storey_drift_json: StoreyDriftResultSchema,
  import_bim: JsonOrRecordSchema,
  export_bim: StringSchema,
  dyn_import_record: RecordSchema,
  dyn_process_record: RecordSchema,
  dyn_synthesize_record: RecordSchema,
  design_footing: RecordSchema,
  trace_graph_json: GraphDtoSchema,
  trace_member_graph: GraphDtoSchema,
  trace_why_chain: TraceNodeArraySchema,
  note_layout_json: ChapterLayoutSchema,
  note_visa_keypair: VisaKeypairSchema,
  note_visa_sign_bytes: VisaSchema,
  note_visa_verify_bytes: BooleanSchema,
  note_verify_bytes: BooleanSchema,
  note_revision_diff: EvolutionArraySchema,
  note_g9_audit: G9ViolationArraySchema,
  build_combinations_v2_json: StringSchema,
  member_calc_trace: StringSchema,
  compute_envelopes_json: StringSchema,
  custom_section_preview: StringSchema,
  generate_env_loads_json: StringSchema,
  optimize_sections_json: StringSchema,
  buckling_analysis_json: StringSchema,
  second_order_workflow_json: StringSchema,
  fire_check_json: StringSchema,
  hall_template_json: StringSchema,
  family_tree_json: StringSchema,
  select_purlin_json: StringSchema,
  semi_rigid_sway_stiffness_json: StringSchema,
  seismic_spectrum_json: StringSchema,
  seismic_modal_combine_json: StringSchema,
  generate_climatic_loads_json: StringSchema,
  auto_buckling_lengths_json: StringSchema,
  pushover_analysis_json: StringSchema,
  multi_material_check_json: StringSchema,
  moving_loads_envelope_json: StringSchema,
};

/**
 * Type guard: is `fn` one of the fully-typed endpoints? (Every `EngineFn` is
 * wired in `EndpointMap`, so this is exhaustive — kept for the raw-lane fallback
 * decision at the call site.)
 */
export function isTypedEndpoint(fn: EngineFn): fn is TypedEndpoint {
  return fn in ENDPOINT_SCHEMAS;
}
