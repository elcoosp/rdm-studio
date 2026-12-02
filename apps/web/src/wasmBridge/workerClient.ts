import { useEffect, useState } from "react";
import type { SurfaceData } from "@/state/projectStore";
import type { WorkerRequest } from "./fea.worker";
import { MockEngineTransport, WasmWorkerTransport, type EngineTransport } from "./engineTransport";
import { type EndpointMap, parseEndpointResponse, type TypedEndpoint } from "./endpointMap";

// ---------------------------------------------------------------------------
// M16.13–M16.16 — chunked time-history dynamics (DYN_* priority lane).
// The worker contract (request / poll / cancel message names, poll status
// shape and result DTO) is documented in `bindings/rdm-wasm/README.md`.
// ---------------------------------------------------------------------------

/** One min/max envelope pair, one entry per probe / support column. */
export interface DynEnvelope {
  min: number[];
  max: number[];
}

/** M16.13 `DynamicsResult` (results_version 1): envelopes + probe
 * histories only — NO full-field history (O((probes + supports) × steps)). */
export interface DynamicsResultDto {
  results_version: number;
  dt: number;
  n_steps: number;
  probe_dofs: number[];
  support_dofs: number[];
  displacement_envelope: DynEnvelope;
  velocity_envelope: DynEnvelope;
  acceleration_envelope: DynEnvelope;
  absolute_acceleration_envelope: DynEnvelope;
  reaction_envelope: DynEnvelope;
  /** Row-major `(n_steps + 1) × n_probes` histories (SI). */
  probe_displacement: number[];
  probe_velocity: number[];
  probe_acceleration: number[];
  probe_absolute_acceleration: number[];
  /** Row-major `(n_steps + 1) × n_supports` (empty without supports). */
  reactions: number[];
}

/** Live poll progress of the chunked Newmark run. */
export interface DynProgress {
  step: number;
  total_steps: number;
}

/** M16.19–M16.20 facade: `rdm_foundation::FootingDesign` (SI + kN readouts). */
export interface FootingDesignDto {
  name: string;
  kind: string;
  dims_m: [number, number, number];
  concrete: string;
  cnom_mm: number;
  combinations: {
    kind: string;
    label: string;
    v_kn: number;
    hx_kn: number;
    hy_kn: number;
    mx_knm: number;
    my_knm: number;
    e_b_m: number;
    e_l_m: number;
    b_prime_m: number;
    l_prime_m: number;
    area_m2: number;
    q_ed_kpa: number;
  }[];
  bearing: { kind: string; material_set: string; q_rd_kpa: number; ratio: number }[];
  flexure: {
    direction: string;
    method: string;
    m_ed_knm_m: number;
    d_mm: number;
    x_mm: number;
    z_mm: number;
    as_req_mm2_m: number;
    as_min_mm2_m: number;
    width_mm: number;
    bars: {
      name: string;
      diameter_mm: number;
      count: number;
      spacing_mm: number | null;
      as_prov_mm2: number;
    };
    m_rd_knm_m: number;
    explanation: string;
  }[];
  punching: {
    v_ed_kn: number;
    v_ed_red_kn: number;
    beta: number;
    u1_mm: number;
    u0_mm: number;
    w1_mm3: number;
    v_ed_mpa: number;
  } | null;
  one_way_shear: {
    direction: string;
    a_crit_m: number;
    v_ed_kn_m: number;
    v_rdc_kn_m: number;
    ratio: number;
  }[];
  anchorage: {
    direction: string;
    phi_mm: number;
    fbd_mpa: number;
    lb_rqd_mm: number;
    available_mm: number;
    ratio: number;
  }[];
  sls: {
    q_char_kpa: number;
    q_qp_kpa: number;
    area_char_m2: number;
    settlement_mm: number | null;
    settlement_influence: number | null;
  };
  volume_m3: number;
  steel_mass_kg: number;
  steel_mass_note: string;
  utilisations: {
    check: string;
    value: number;
    limit: number;
    ratio: number;
    clause: string;
    trace: string;
  }[];
}

/** M16.15: EN 1998-1 §3.2.3.1.2 acceptance report of a synthesized record. */
export interface AcceptanceReportDto {
  stationary_duration_s: number;
  pga_ratio: number;
  spectrum_points: number[];
  spectrum_ratios: number[];
  min_spectrum_ratio: number;
  pass: boolean;
}

/** M16.15: synthesized record + its acceptance report (dyn_synthesize_record). */
export interface SynthRecordDto {
  record: { name: string; dt: number; accelerations: number[]; unit: string; source: string };
  acceptance: AcceptanceReportDto;
}

/** M16.15: one processed acceleration record (rdm-dyn serde shape). */
export interface ProcessedRecordDto {
  name: string;
  dt: number;
  accelerations: number[];
  velocity: number[];
  displacement: number[];
  pga: number;
  arias_intensity: number;
  periods: number[];
  sa: number[];
  sd: number[];
}

/** Typed result of a solve (mirrors SolveReport in rdm-wasm). */
export interface CombinationReport {
  kind: string;
  label: string;
  /** v1.6.0: exact EN 1990 multipliers (`["G", 1.35]`, `["Q", 1.5]`, ...). */
  multipliers: [string, number][];
  beams: {
    beam_id: number;
    utilization: number;
    /** v1.3.0: governing resistance name (`Mb,Rd`, `Von Mises`, …). */
    governing_check: string;
    /** v1.4.0: every individual check ratio at the governing station. */
    checks: [string, number][];
    /** v1.4.0: cross-section class 1..=4 (null = n/a). */
    class_index: number | null;
    /** v1.4.0: flexural buckling factors / LTB reduction. */
    chi_y: number | null;
    chi_z: number | null;
    chi_lt: number | null;
    /** v1.4.0: governing bending resistance (N·m) for the capacity line. */
    m_rd: number;
    /** v1.3.0: peak von Mises stress over the stations (Pa). */
    max_sigma_vm: number;
    midspan_deflection: number;
    /** v1.6.0: plastic axial resistance Npl,Rd (N). */
    n_pl_rd: number;
    /** v1.6.0: plastic shear resistance Vpl,Rd (N). */
    v_pl_rd: number;
    /** v1.6.0: elastic critical moment Mcr (N·m, null = LTB n/a). */
    m_cr: number | null;
    /** v1.6.0: LTB slenderness λLT (null = LTB n/a). */
    lambda_lt: number | null;
    /** v1.6.0: member length (m) for the SLS allowance readouts. */
    length: number;
    /** M22-audit R3: SLS vertical deflection limits (m) for the three EN
     * 1990 serviceability denominators — `[L/200, L/250, L/300]`. The
     * renderer selects the applicable one instead of hardcoding `L/250`. */
    sls_deflection_limits: [number, number, number];
  }[];
  /** M22-audit R3: superposed support reactions `[6n]` (N / N·m), aligned
   * with the model node order — `reactions[node*6 + dof]`. The renderer
   * reads this directly instead of recombining `rx += f * (r[ni] ?? 0)`
   * from elementary-case arrays client-side. */
  reactions: number[];
}

/** M22-audit R3: per-beam governing internal-force envelope over all ULS
 * combinations — `[min, max]` of each end-force component. */
export interface BeamEnvelope {
  beam_id: number;
  n: [number, number];
  vy: [number, number];
  vz: [number, number];
  mx: [number, number];
  my: [number, number];
  mz: [number, number];
}

/** M22-audit R3: a material designation resolved against the EN catalog by
 * the solver (`resolve_properties`) — the actual nominal SI strengths the
 * *matériaux* chapter renders instead of a hardcoded `STEEL_GRADES` table.
 * An unknown designation is absent, so the renderer prints `—` (never S235). */
export interface ResolvedMaterial {
  designation: string;
  e: number;
  g: number;
  nu: number;
  rho: number;
  fy: number;
  fu: number;
  alpha_t: number;
}

export interface CaseReport {
  code: string;
  displacements: number[];
  reactions: number[];
  beam_end_forces: number[];
}

export interface SolveReport {
  n_nodes: number;
  n_beams: number;
  cases: CaseReport[];
  combinations: CombinationReport[];
  /** M10.3: ids of the TensionOnly/CompressionOnly members the behavior
   * iteration deactivated (residual axial force < 1e-3 N). */
  inactive_beam_ids: number[];
  /** M22-audit R3: per-beam governing internal-force envelope over all ULS
   * combinations. The renderer reads these directly instead of recombining
   * elementary-case end-force arrays client-side. */
  governing_envelopes: BeamEnvelope[];
  /** M22-audit R3: material designations resolved against the EN catalog by
   * the solver — the actual nominal strengths (`fy`, `fu`, `E`, `rho`) the
   * *matériaux* chapter renders instead of a hardcoded `STEEL_GRADES` table.
   * The web store's `project.structure.materials` is empty for catalog
   * grades (re-derived by designation at solve time), so this is the only
   * honest source of those numbers at render time. */
  materials: ResolvedMaterial[];
}

export interface SolveFault {
  kind: string;
  message: string;
}

/** Structural fault shape (any `{kind, message}` pair): typed Rust domain
 * errors cross the bridge with their variant name in `kind`, so the guard
 * must accept every string kind — a `{kind, message}` object resolved into
 * React state crashes the sheet with error #31. */
function isFaultShape(value: unknown): value is SolveFault {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { kind?: unknown }).kind === "string" &&
    typeof (value as { message?: unknown }).message === "string"
  );
}

export interface SectionSummary {
  designation: string;
  family: string;
  standard: string;
}

/** True SI outline dims of a catalog profile (bug 2 extrusion). */
export interface SectionDims {
  designation: string;
  shape: string;
  h: number | null;
  b: number | null;
  tw: number | null;
  tf: number | null;
  /** v1.6.0: exact catalog area A (m²) — zero extra property roundtrips. */
  a: number;
}

/** One extracted eigenmode (v1.0.0 modal engine). */
export interface ModeShape {
  mode_index: number;
  frequency_hz: number;
  omega: number;
  displacements: number[];
  /** M10.1: effective modal mass ratios `[X, Y, Z]` in `0.0..=1.0`. */
  effective_mass_ratios: number[];
}

export interface ModalReport {
  n_modes: number;
  modes: ModeShape[];
}

/** One sigma_vM point of the cross-section grid (v1.0.0 section cut). */
export interface StressPoint {
  y: number;
  z: number;
  sigma_vm: number;
}

export interface SpanForceSample {
  ratio: number;
  n: number;
  my: number;
  mz: number;
  vz: number;
  /** v1.6.0: torsional moment T (N·m) — the 5th internal-force curve. */
  t: number;
}

/** v1.6.0: structured pre-solve diagnostic (rdm_model::ModelIssue). */
export interface ModelIssue {
  code: string;
  subject: string;
  message: string;
}

/** v1.6.0: parametric generation request (mirrors ParametricParams). */
export interface ParametricParamsInput {
  template: "WarrenTruss" | "PortalFrame" | "Cantilever" | "ContinuousBeam";
  span_m: number;
  height_m: number;
  bays: number;
  primary_section: string;
  secondary_section: string;
  material_id: string;
}

export interface StressGrid {
  bounds: [number, number, number, number];
  points: StressPoint[];
}

// ---------------------------------------------------------------------------
// v1.8.0 / v1.9.0 — priority lanes (latest-wins live solve + engine calls).
// ---------------------------------------------------------------------------

/** One closed-form benchmark result of the Validation modal. */
export interface BenchResultDto {
  id: string;
  title: string;
  expected: number;
  computed: number;
  rel_error: number;
  unit: string;
  passed: boolean;
}

/** One node of the KaTeX CalcTrace tree. */
export interface CalcTraceNodeDto {
  clause: string;
  title: string;
  formula_latex: string;
  substituted: string;
  value: number;
  limit: number;
  unit: string;
  passed: boolean;
  children: CalcTraceNodeDto[];
}

/** Per-member min/max envelope of the internal forces. */
export interface BeamEnvelopeDto {
  beam_id: number;
  n: [number, number];
  my: [number, number];
  mz: [number, number];
  vz: [number, number];
  t: [number, number];
}

/** EC3 optimizer output for one member group. */
export interface GroupOptimizationDto {
  chosen: string | null;
  passes: number;
  pareto: [string, number, number][];
}

/** Linear buckling mode (λcr + normalized shape). */
export interface BucklingModeDto {
  mode_index: number;
  lambda_cr: number;
  shape: number[];
}

export interface BucklingReportDto {
  modes: BucklingModeDto[];
}

/** M14.0: one per-mode seismic contribution (SRSS | CQC combine). */
export interface SeismicModeContribution {
  mode_index: number;
  frequency_hz: number;
  period_s: number;
  mass_ratio: number;
  spectral_g: number;
}

/** M14.0: SRSS / CQC combined seismic modal report. */
export interface SeismicCombineReport {
  method: "srss" | "cqc";
  ground: string;
  spectrum: string;
  ag_g: number;
  direction: string;
  modes: SeismicModeContribution[];
  combined_g: number;
  cumulative_mass_ratio: number;
}

/** M14.1: one generated climatic line load (preview label). */
export interface ClimateLineLoadPreview {
  beam_id: number;
  case: string;
  label: string;
  w: number;
  direction: [number, number, number];
}

/** M14.1: full EN 1991 climatic generator report (SI). */
export interface ClimateReport {
  wind: {
    vb: number;
    kr: number;
    cr: number;
    iv: number;
    qb: number;
    qp: number;
    z_ref: number;
    terrain: string;
  };
  snow: {
    sk: number;
    ce: number;
    ct: number;
    mu1: number;
    mu2: number;
    alpha_deg: number;
    s: number;
    zone: string;
  };
  walls: { a: number; b: number; c: number; d: number; e: number };
  roof_zones: { zone: string; negative: number; positive: number }[];
  n_columns: number;
  n_roof_members: number;
  loads_preview: ClimateLineLoadPreview[];
  /** Canonical rdm_model::Load array (strict SI) ready to inject. */
  loads: unknown[];
}

/** M14.2: recommended buckling length factors of one column. */
export interface ColumnBucklingLengths {
  beam_id: number;
  n_ed: number;
  eta1: number;
  eta2: number;
  k_y: number;
  k_z: number;
  n_cr_y: number;
  n_cr_z: number;
  length: number;
}

/** M14.2: EN 1993-1-1 §5.2.2 auto-buckling report. */
export interface AutoBucklingReport {
  alpha_cr: number;
  sway: boolean;
  columns: ColumnBucklingLengths[];
}

/** M14.3: one pushover capacity-curve point. */
export interface PushoverPoint {
  lambda: number;
  displacement_m: number;
  base_shear_n: number;
}

/** M14.3: one plastic hinge event. */
export interface PushoverHingeEvent {
  lambda: number;
  beam_id: number;
  node_id: number;
  end: string;
  demand_my: number;
  demand_mz: number;
  demand_n: number;
  demand: number;
}

/** M14.3: plastic-hinge pushover report. */
export interface PushoverReport {
  points: PushoverPoint[];
  hinges: PushoverHingeEvent[];
  collapse_lambda: number | null;
  monitored_node: number;
  horizontal_axis: string;
  n_pattern_loads: number;
}

/** M19.10 — one typed reversible patch outcome (mirrors `PatchOutcome`). */
export interface PatchOutcomeDto {
  /** The patch as applied (allocated ids resolved). */
  applied: Record<string, unknown>;
  /** The exact inverse — applying it restores the previous state. */
  inverse: Record<string, unknown>;
  /** Cache-invalidations triggered (`geometry` | `loads` | ...). */
  dirty: string;
  /** Load id allocated by an `AddLoad` patch (`load_id == 0`). */
  allocated_load_id: number | null;
}

/** M19.10 — the small per-edit summary (counts, model hash, next ids). */
export interface HandleSummaryDto {
  n_nodes: number;
  n_beams: number;
  n_surfaces: number;
  n_loads: number;
  n_supports: number;
  n_hinges: number;
  next_node_id: number;
  next_beam_id: number;
  next_load_id: number;
  model_hash: string;
}

/** M19.12 — cache counters of the handle (counter-test evidence). */
export interface HandleStatsDto {
  k_assemblies: number;
  factorizations: number;
  solves: number;
  cache_hits: number;
}

/** M19.16 — the result stamp (ADR-7). */
export interface ReproStampDto {
  solver_version: string;
  pack_hashes: Record<string, string>;
  model_hash: string;
}

export type EngineFn =
  | "second_order_workflow_json"
  | "fire_check_json"
  | "hall_template_json"
  | "select_purlin_json"
  | "semi_rigid_sway_stiffness_json"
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
  | "seismic_spectrum_json"
  | "seismic_modal_combine_json"
  | "generate_climatic_loads_json"
  | "auto_buckling_lengths_json"
  | "pushover_analysis_json"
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
  // M16.15 / M16.33: dynamics record utilities + footing design facade.
  | "design_footing"
  | "dyn_import_record"
  | "dyn_process_record"
  | "dyn_synthesize_record"
  // M18.20/M18.23: .rdmx vault facade (same containers as the desktop).
  | "vault_seal"
  | "vault_seal_with_params"
  | "vault_open"
  | "vault_header"
  // M19.10/M19.11: the worker-owned ProjectHandle — typed reversible
  // patches, small queries, no whole-project JSON after open.
  | "handle_open"
  | "handle_apply_patch"
  | "handle_undo"
  | "handle_query_summary"
  | "handle_query_case"
  | "handle_query_stats"
  | "handle_query_repro_stamp"
  | "handle_export_json"
  | "handle_close"
  // M20 — calculation graph & BET-grade note de calcul (the JSON lane;
  // `note_generate_docx` / `note_generate_pdf` ride NOTE_COMMAND).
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

// ---------------------------------------------------------------------------
// M18.20/M18.23 — .rdmx encrypted project container (rdm-vault facade)
// ---------------------------------------------------------------------------

/** Parsed `.rdmx` header (no decryption — badge + recovery dialog read). */
export interface VaultHeaderInfo {
  version: number;
  memory_kib: number;
  iterations: number;
  parallelism: number;
  deflated: boolean;
}

// ---------------------------------------------------------------------------
// M13.3 — 2D plane stress/strain & DKT plate-bending studio (strict SI)
// ---------------------------------------------------------------------------

/** Telemetry & peak extrema of a 2D FEM solve (SI units). */
export interface Fem2dTelemetry {
  u_max: number;
  sigma_vm_max: number;
  sigma_1_max: number;
  m_max: number;
  kt: number | null;
  n_nodes: number;
  n_elements: number;
  min_angle_deg: number;
  area: number;
}

/** Typed result of `solve_fem2d_json` (mirrors Fem2dReport in rdm-solver). */
export interface Fem2dResult {
  theory: string;
  element: string;
  /** Mesh vertex coordinates (m). */
  vertices: [number, number][];
  /** Counter-clockwise triangle vertex indices. */
  triangles: [number, number, number][];
  dofs_per_node: number;
  /** Nodal DOFs: plane `ux, uy`; plate `w, θx, θy`. */
  dof_values: number[];
  field_names: string[];
  /** Smoothed nodal fields per node (order = field_names). */
  nodal_fields: number[][];
  telemetry: Fem2dTelemetry;
}

/** M15 Part 2 — surface (slab / wall) solve result (strict SI). */
export interface SurfaceResult {
  /** Mesh node coordinates [3n] (m). */
  nodes: number[];
  /** Quad connectivity [4q] (CCW). */
  quads: number[];
  /** Triangle connectivity [3t] (CCW). */
  tris: number[];
  /** Nodal displacements [6n]: ux uy uz rx ry rz (m / rad). */
  displacements: number[];
  /** Per-element [nxx, nyy, nxy, mxx, myy, mxy] (N/m, N·m/m). */
  element_forces: number[];
  /** Per-element [σ_top, σ_bottom] (Pa). */
  element_von_mises: number[];
  /** Per-element [mxt, myt, mxb, myb] Wood–Armer (N·m/m). */
  wood_armer: number[];
  /** [worst aspect ratio, worst minimum angle (deg)]. */
  quality: [number, number];
  /** Total assembled load ΣF (N) — telemetry for ΣF = p·A. */
  load_total: [number, number, number];
  /** Meshed area (m²). */
  area: number;
  /** Peak |uz| (m). */
  peak_uz: number;
}

/** Minimal structural view of the project data the surface solver needs
 * (supports + material properties). Passed in via `solveSurface({ structure })`;
 * absent for legacy callers, in which case the solve fails closed. */
interface SurfaceStructureLike {
  nodes?: { id: number; x: number; y: number; z: number }[];
  supports?: { node_id: number; locked_dofs: boolean[] }[];
  materials?: Record<string, unknown>;
}

type Locked6 = [boolean, boolean, boolean, boolean, boolean, boolean];

/** Resolves a surface's material from the project's material catalog (the
 * honest SI source) — `null` when the designation is unknown or lacks
 * `e`/`nu`/`rho`, so the caller fails closed instead of fabricating steel. */
function resolveSurfaceMaterial(
  materialId: string,
  materials: Record<string, unknown>,
): { e: number; nu: number; rho: number; alpha_t: number } | null {
  const raw = materials[materialId];
  if (raw === null || typeof raw !== "object") return null;
  if (!("e" in raw) || !("nu" in raw) || !("rho" in raw)) return null;
  const e = typeof raw.e === "number" ? raw.e : undefined;
  const nu = typeof raw.nu === "number" ? raw.nu : undefined;
  const rho = typeof raw.rho === "number" ? raw.rho : undefined;
  if (e === undefined || nu === undefined || rho === undefined) return null;
  let alpha_t = 1.0e-5;
  if ("alpha_t" in raw && typeof raw.alpha_t === "number") alpha_t = raw.alpha_t;
  return { e, nu, rho, alpha_t };
}

function edgeLen(a: [number, number, number], b: [number, number, number]): number {
  const dx = a[0] - b[0];
  const dy = a[1] - b[1];
  const dz = a[2] - b[2];
  return Math.sqrt(dx * dx + dy * dy + dz * dz);
}

/** Automatic mesh size (~1/10 of the polygon bounding-box diagonal), mirroring
 * `mesh_size_h` in `crates/rdm-shell/src/surface_model.rs`. */
function autoMeshSize(poly: [number, number, number][]): number {
  let minX = Infinity;
  let minY = Infinity;
  let minZ = Infinity;
  let maxX = -Infinity;
  let maxY = -Infinity;
  let maxZ = -Infinity;
  for (const p of poly) {
    if (p[0] < minX) minX = p[0];
    if (p[1] < minY) minY = p[1];
    if (p[2] < minZ) minZ = p[2];
    if (p[0] > maxX) maxX = p[0];
    if (p[1] > maxY) maxY = p[1];
    if (p[2] > maxZ) maxZ = p[2];
  }
  const d0 = maxX - minX;
  const d1 = maxY - minY;
  const d2 = maxZ - minZ;
  return Math.max(Math.sqrt(d0 * d0 + d1 * d1 + d2 * d2) / 10.0, 1.0e-3);
}

/** Structured-grid corner → mesh-node index map `[0, ni·(nj+1), ni·(nj+1)+nj,
 * nj]`, replicating `grid_divisions` + `corner_of` in `surface_model.rs` so a
 * support on a polygon corner locks the correct grid node. */
function structuredCornerOf(
  poly: [number, number, number][],
  h: number,
): [number, number, number, number] | null {
  if (poly.length !== 4) return null;
  const c0 = poly[0];
  const c1 = poly[1];
  const c2 = poly[2];
  const c3 = poly[3];
  if (!c0 || !c1 || !c2 || !c3) return null;
  const lenI = (edgeLen(c0, c1) + edgeLen(c3, c2)) / 2;
  const lenJ = (edgeLen(c1, c2) + edgeLen(c0, c3)) / 2;
  const hh = Math.max(h, 1.0e-9);
  const ni = Math.min(200, Math.max(1, Math.round(lenI / hh)));
  const nj = Math.min(200, Math.max(1, Math.round(lenJ / hh)));
  return [0, ni * (nj + 1), ni * (nj + 1) + nj, nj];
}

/** Maps the project's support nodes onto surface mesh node indices by matching
 * node coordinates to polygon vertices (general polygon: identity; structured
 * quad grid: the documented corner map). Supports not on this surface are
 * skipped. */
function surfaceSupportIndices(
  surface: SurfaceData,
  nodes: SurfaceStructureLike["nodes"],
  supports: SurfaceStructureLike["supports"],
): [number, Locked6][] {
  const out: [number, Locked6][] = [];
  if (!nodes || !supports || supports.length === 0) return out;
  const poly = surface.polygon;
  const meshSize = surface.mesh_size;
  const h = meshSize === undefined || meshSize === null ? autoMeshSize(poly) : meshSize;
  const cornerOf = structuredCornerOf(poly, h);
  for (const sup of supports) {
    const node = nodes.find((n) => n.id === sup.node_id);
    if (!node) continue;
    let vIdx = -1;
    for (let i = 0; i < poly.length; i++) {
      const p = poly[i];
      if (!p) continue;
      if (
        Math.abs(p[0] - node.x) < 1.0e-6 &&
        Math.abs(p[1] - node.y) < 1.0e-6 &&
        Math.abs(p[2] - node.z) < 1.0e-6
      ) {
        vIdx = i;
        break;
      }
    }
    if (vIdx < 0) continue;
    let meshIdx = vIdx;
    if (cornerOf) {
      const mapped = cornerOf[vIdx];
      if (mapped !== undefined) meshIdx = mapped;
    }
    const locked: Locked6 = [
      sup.locked_dofs[0] === true,
      sup.locked_dofs[1] === true,
      sup.locked_dofs[2] === true,
      sup.locked_dofs[3] === true,
      sup.locked_dofs[4] === true,
      sup.locked_dofs[5] === true,
    ];
    out.push([meshIdx, locked]);
  }
  return out;
}

/** M22-audit: concatenates per-surface reports into one combined mesh (node
 * indices offset per surface), summing the telemetry. */
function mergeSurfaceReports(reports: SurfaceResult[]): SurfaceResult {
  const first = reports[0];
  if (first === undefined) {
    return {
      nodes: [],
      quads: [],
      tris: [],
      displacements: [],
      element_forces: [],
      element_von_mises: [],
      wood_armer: [],
      quality: [0, 0],
      load_total: [0, 0, 0],
      area: 0,
      peak_uz: 0,
    };
  }
  if (reports.length === 1) return first;
  const nodes: number[] = [];
  const quads: number[] = [];
  const tris: number[] = [];
  const displacements: number[] = [];
  const element_forces: number[] = [];
  const element_von_mises: number[] = [];
  const wood_armer: number[] = [];
  let nodeOffset = 0;
  let lt0 = 0;
  let lt1 = 0;
  let lt2 = 0;
  let area = 0;
  let peakUz = 0;
  let qAspect = 0;
  let qAngle = 0;
  for (const r of reports) {
    for (const n of r.nodes) nodes.push(n);
    for (const qi of r.quads) quads.push(qi + nodeOffset);
    for (const ti of r.tris) tris.push(ti + nodeOffset);
    for (const d of r.displacements) displacements.push(d);
    for (const f of r.element_forces) element_forces.push(f);
    for (const v of r.element_von_mises) element_von_mises.push(v);
    for (const w of r.wood_armer) wood_armer.push(w);
    nodeOffset += r.nodes.length / 3;
    lt0 += r.load_total[0];
    lt1 += r.load_total[1];
    lt2 += r.load_total[2];
    area += r.area;
    peakUz = Math.max(peakUz, r.peak_uz);
    qAspect = Math.max(qAspect, r.quality[0]);
    qAngle = Math.max(qAngle, r.quality[1]);
  }
  return {
    nodes,
    quads,
    tris,
    displacements,
    element_forces,
    element_von_mises,
    wood_armer,
    quality: [qAspect, qAngle],
    load_total: [lt0, lt1, lt2],
    area,
    peak_uz: peakUz,
  };
}

// ---------------------------------------------------------------------------
// M12 — connections, influence lines, drift, pattern loads, BIM import
// ---------------------------------------------------------------------------

/** One clause node of the EN 1993-1-8 connection trace (M12.1). */
export interface ConnectionCheckResult {
  topology: string;
  topology_label: string;
  grade: string;
  size: string;
  n_bolts: number;
  p1: number;
  p2: number;
  e1: number;
  e2: number;
  plate_t: number;
  d0: number;
  steel_grade: string;
  weld_throat_a: number;
  weld_length: number;
  n_ed: number;
  v_ed: number;
  m_ed: number;
  trace: CalcTraceNodeDto[];
  utilization: number;
  governing: string;
  fv_rd: number;
  fb_rd: number;
  ft_rd: number;
  v_eff_rd: number;
  fw_rd: number;
}

/** Influence line η(x) of one response function (M12.2). */
export interface InfluenceLineResult {
  beam_id: number;
  response: string;
  ratios: number[];
  values: number[];
  at_station: number;
  span_m: number;
}

/** Governing envelope of one axle-train crossing (M12.2). */
export interface TrainEnvelopeResult {
  my_max: number;
  my_min: number;
  vz_max: number;
  n_max: number;
  rz_max: number;
  uz_max: number;
  governing_ratio: number;
  train_total_n: number;
}

/** One beam's min/max envelope across the checkerboard patterns (M12.4). */
export interface PatternBeamEnvelopeDto {
  beam_id: number;
  my: [number, number];
  vz: [number, number];
  n: [number, number];
}

/** EN 1990 pattern (checkerboard) envelope output (M12.4). */
export interface PatternEnvelopeResult {
  n_spans: number;
  patterns: number[][];
  span_beam_ids: number[][];
  beams: PatternBeamEnvelopeDto[];
}

/** One level of the inter-storey drift report (M12.3). */
export interface LevelDriftDto {
  elevation: number;
  name: string;
  storey_height_m: number;
  drift_m: number;
  ratio: number;
  limit_denominator: number;
  passed: boolean;
}

/** Full storey drift report (M12.3). */
export interface StoreyDriftResult {
  levels: LevelDriftDto[];
  ground_elevation: number;
}

/**
 * M11.1: exact analytical result of a composite cross-section (mirrors
 * `rdm_cad::CompositeSectionResult`, strict SI) — outlines for the studio
 * canvas plus every mechanical property and the projected section props.
 */
export interface CompositeClassificationPart {
  label: string;
  c_over_t: number;
  limit_class1: number;
  class: number;
  internal: boolean;
  pure_compression: boolean;
}

export interface CompositeOutline {
  label: string;
  paths: [number, number][][];
}

export interface CompositeSectionResult {
  name: string;
  grade_code: string;
  a: number;
  mass_per_m: number;
  y_g: number;
  z_g: number;
  iy: number;
  iz: number;
  iyz: number;
  iu: number;
  iv: number;
  alpha_rad: number;
  i_radius_y: number;
  i_radius_z: number;
  z_min: number;
  z_max: number;
  y_min: number;
  y_max: number;
  wel_y_sup: number;
  wel_y_inf: number;
  wel_z_left: number;
  wel_z_right: number;
  wel_y: number;
  wel_z: number;
  wpl_y: number;
  wpl_z: number;
  pna_for_my: number;
  pna_for_mz: number;
  a_vy: number;
  a_vz: number;
  it: number;
  iw: number;
  class_bending: number;
  class_compression: number;
  classification: CompositeClassificationPart[];
  elements: CompositeOutline[];
  bounds: [number, number, number, number];
  section_properties: {
    shape: string;
    a: number;
    iy: number;
    iz: number;
    it: number;
    iw: number | null;
    wel_y: number;
    wel_z: number;
    wpl_y: number | null;
    wpl_z: number | null;
    h: number | null;
    b: number | null;
    tw: number | null;
    tf: number | null;
    r: number | null;
  };
}

// ---------------------------------------------------------------------------
// M20 — calculation graph, "Why?" chain, BET note, visa & revisions.
// Every DTO mirrors the serde shape of `rdm-trace` / `rdm-note` 1:1.
// ---------------------------------------------------------------------------

/** Where a normative datum comes from (pack, edition, draft flag). */
export interface SourceRefDto {
  pack: string;
  version: string;
  annex?: string | null;
  hash?: string | null;
  draft: boolean;
}

/** One node of the calculation graph (tagged union on `kind`). */
export type TraceNodeDto =
  | {
      kind: "input";
      id: string;
      key: string;
      label: string;
      value: number;
      unit: string;
      source: SourceRefDto;
    }
  | {
      kind: "value";
      id: string;
      key: string;
      label: string;
      value: number;
      unit: string;
      origin?: string | null;
    }
  | {
      kind: "formula";
      id: string;
      key: string;
      latex: string;
      ast?: unknown;
      substituted: string;
      result: string;
      operands: string[];
      clause?: string | null;
    }
  | { kind: "clause"; id: string; reference: string; title: string; source: SourceRefDto }
  | {
      kind: "check";
      id: string;
      key: string;
      label: string;
      eta: number;
      limit: number;
      unit: string;
      passed: boolean;
      formula: string;
      clause: string;
    };

/** Graph metadata (model binding, repro stamp). */
export interface GraphMetaDto {
  model_hash: string;
  stamp: string;
}

/** The full calculation graph (`trace_graph_json` / `trace_member_graph`). */
export interface GraphDto {
  nodes: Record<string, TraceNodeDto>;
  roots: string[];
  meta: GraphMetaDto;
}

/** The signed checker visa payload (`rdm_note::visa`). */
export interface VisaDto {
  payload: {
    reference: string;
    indice: string;
    model_hash: string;
    content_hash: string;
    checker: string;
    date: string;
  };
  signature_hex: string;
  public_key_hex: string;
}

/** One G9 violation (`note_g9_audit`, empty = fully traceable). */
export interface G9ViolationDto {
  chapter: string;
  block_index: number;
  row: number | null;
  column: number | null;
  reason: string;
}

/** One « tableau des évolutions » row (`note_revision_diff`). */
export type EvolutionDto =
  | { kind: "changed_input"; key: string; from: number; to: number }
  | { kind: "eta_shift"; key: string; from: number; to: number; shift: number }
  | { kind: "mass_change"; from: number; to: number }
  | { kind: "reaction_change"; key: string; from: number; to: number };

/** One frozen note snapshot (inputs / η / mass / reactions keyed maps). */
export interface NoteSnapshotDto {
  inputs: Record<string, number>;
  etas: Record<string, number>;
  mass_kg: number;
  reactions: Record<string, number>;
}

/** Ed25519 visa keypair derived from a 32-byte seed (`note_visa_keypair`). */
export interface VisaKeypairDto {
  publicKey: string;
  secretKey: string;
}

/** One chapter entry of the engine-resolved note layout (M20.21/M20.28). */
export interface ChapterLayoutEntryDto {
  /** Chapter id (serde snake_case, mirrors `rdm_note::chapters::ChapterId`). */
  id: string;
  enabled: boolean;
  /** Engine print format: `a4-portrait` | `a4-landscape` | `a3-landscape`. */
  format: "a4-portrait" | "a4-landscape" | "a3-landscape";
}

interface LanePending {
  resolve: (value: unknown) => void;
  reject: (fault: SolveFault) => void;
}

/** M16.13: pending `DYN_TIME_HISTORY` job (progress callback + settle). */
interface DynPending {
  onProgress: (progress: DynProgress) => void;
  resolve: (result: DynamicsResultDto) => void;
  reject: (fault: SolveFault) => void;
}

const lanePending = new Map<number, LanePending>();
/** M16.13: in-flight time-history jobs keyed by token (latest wins). */
const dynPending = new Map<number, DynPending>();
let dynTokenCounter = 0;
/** M16.13: token of the latest `solveDynamicsTimeHistory` call. */
let activeDynToken = 0;
/** v2.0.1: the single validation-suite slot (only one runs at a time). */
let validationPending: LanePending | null = null;
/** v2.1.1: the in-flight validation Promise — React 19 StrictMode's
 * double `useEffect` coalesces onto THIS promise instead of rejecting
 * with "validation in flight" (cleared in `.finally(...)`). */
let validationInFlight: Promise<BenchResultDto[]> | null = null;
let liveTokenCounter = 0;
let liveListeners = new Set<(token: number) => void>();

declare global {
  interface Window {
    __rdmLiveSolveListeners?: Set<(token: number) => void>;
  }
}

/** Notification hook used by the drag-solve loop (re-solve coalescing). */
export function onLiveSolve(listener: (token: number) => void): () => void {
  liveListeners.add(listener);
  return () => {
    liveListeners.delete(listener);
  };
}

interface Pending {
  onResult: (data: unknown) => void;
  onError: (fault: SolveFault) => void;
}

/** Last successful solve, shared across routes (report/export step). */
let lastReport: SolveReport | null = null;

export function getLastReport(): SolveReport | null {
  return lastReport;
}

/**
 * 150 ms trailing debounce shared by all callers (bug 10: one timer for the
 * whole app; every call during the window re-arms the same solve).
 */
function createAutoSolve(run: () => Promise<SolveReport>): { trigger: () => Promise<SolveReport> } {
  let timer: ReturnType<typeof setTimeout> | null = null;
  let latest: Promise<SolveReport> = Promise.reject(new Error("never solved"));
  latest.catch(() => undefined);
  return {
    trigger: () => {
      if (timer !== null) {
        clearTimeout(timer);
      }
      latest = new Promise<SolveReport>((resolve, reject) => {
        timer = setTimeout(() => {
          run().then(resolve, reject);
        }, 150);
      });
      return latest;
    },
  };
}

let autoSolveRunner: { trigger: () => Promise<SolveReport> } | null = null;

/** Singleton worker client; requests are queued in order. */
class FeaClient {
  /** `null` in Worker-less environments (unit tests, offline tooling) —
   * the client degrades to a rejecting transport and the M19.11 patch
   * bridge stays a no-op instead of crashing the module load. */
  private worker: Worker | null = null;
  private queue: { request: WorkerRequest; pending: Pending }[] = [];
  private busy = false;
  /** M18.06: every engine call goes through the injected transport —
   * the web app uses WasmWorkerTransport; the desktop build swaps in
   * TauriTransport (M18.11) with zero call-site changes. */
  private readonly transport: EngineTransport;

  constructor() {
    if (typeof Worker === "undefined") {
      // Worker-less environment (vitest node/jsdom without Worker): the
      // client never posts and every engine call rejects — the store's
      // patch emissions stay fire-and-forget no-ops.
      this.worker = null;
      this.transport = new MockEngineTransport();
      this.wireWorkerMessages(null);
      return;
    }
    this.transport = new WasmWorkerTransport((request) => {
      // M22-audit: lazily respawn a dead worker on the next call.
      const worker = this.ensureWorker();
      if (worker !== null) worker.postMessage(request);
    });
    this.ensureWorker();
  }

  /** M22-audit: creates the worker on first use and respawns it after a
   * crash (`error` / `messageerror`), so the engine self-heals without a
   * page reload. */
  private ensureWorker(): Worker | null {
    if (typeof Worker === "undefined") return null;
    if (this.worker === null) {
      this.worker = new Worker(new URL("./fea.worker.ts", import.meta.url), {
        type: "module",
      });
      this.wireWorkerMessages(this.worker);
    }
    return this.worker;
  }

  /** M22-audit: a dead worker rejects every in-flight call (engine lane,
   * ordered queue, live/dyn priority lanes) and is terminated; the next call
   * respawns a fresh worker via `ensureWorker`. */
  private handleWorkerDeath(reason: string): void {
    const message = `engine worker died: ${reason}`;
    if (this.transport instanceof WasmWorkerTransport) {
      this.transport.failAll(new Error(message));
    }
    for (const entry of this.queue) {
      entry.pending.onError({ kind: "Fault", message });
    }
    this.queue = [];
    this.busy = false;
    for (const pending of lanePending.values()) {
      pending.reject({ kind: "Fault", message });
    }
    lanePending.clear();
    for (const pending of dynPending.values()) {
      pending.reject({ kind: "Fault", message });
    }
    dynPending.clear();
    try {
      if (this.worker !== null) this.worker.terminate();
    } catch {
      // best-effort teardown
    }
    this.worker = null;
  }

  /** Routes worker messages through the lane handlers (shared by both
   * construction paths). */
  private wireWorkerMessages(worker: Worker | null): void {
    if (worker !== null) {
      worker.addEventListener("error", () => this.handleWorkerDeath("error"));
      worker.addEventListener("messageerror", () => this.handleWorkerDeath("messageerror"));
    }
    worker?.addEventListener("message", (event: MessageEvent) => {
      const data = event.data as
        | { type: "SOLVE_RESULT"; report: SolveReport }
        | { type: "SOLVE_FAULT"; fault: SolveFault }
        | {
            type: "CATALOG";
            sections: SectionSummary[];
            materials: string[];
            sectionDims: SectionDims[];
          }
        | { type: "PDF_RESULT"; pdf: Uint8Array }
        | { type: "MODAL_RESULT"; report: ModalReport }
        | { type: "MODAL_FAULT"; fault: SolveFault }
        | { type: "STRESS_RESULT"; grid: StressGrid }
        | { type: "STRESS_FAULT"; fault: SolveFault }
        | { type: "DXF_RESULT"; json: string }
        | { type: "FINGERPRINT_RESULT"; hash: string }
        | { type: "DXF_FAULT"; fault: SolveFault }
        | { type: "CATALOG_PROPS_RESULT"; props: unknown }
        | { type: "CATALOG_PROPS_FAULT"; fault: SolveFault }
        | { type: "SPAN_FORCES_RESULT"; forces: SpanForceSample[] }
        | { type: "SPAN_FORCES_FAULT"; fault: SolveFault }
        | { type: "MODEL_ISSUES_RESULT"; issues: ModelIssue[] }
        | { type: "MODEL_ISSUES_FAULT"; fault: SolveFault }
        | { type: "PARAMETRIC_RESULT"; json: string }
        | { type: "PARAMETRIC_FAULT"; fault: SolveFault }
        | { type: "LIVE_RESULT"; token: number }
        | { type: "LIVE_FAULT"; token: number; fault: SolveFault }
        | { type: "CASE_RESULT"; token: number; response: unknown }
        | { type: "CASE_FAULT"; token: number; fault: SolveFault }
        | { type: "VALIDATION_RESULT"; results: BenchResultDto[] }
        | { type: "ENGINE_RESULT"; callId: number; fn: string; result: unknown }
        | { type: "DYN_PROGRESS"; token: number; step: number; total_steps: number }
        | { type: "DYN_RESULT"; token: number; report: DynamicsResultDto }
        | { type: "DYN_FAULT"; token: number; fault: SolveFault }
        | { type: "DYN_CANCELLED"; token: number }
        | { type: "NOTE_BYTES_RESULT"; command: string; bytes: Uint8Array }
        | { type: "NOTE_COMMAND_FAULT"; command: string; fault: SolveFault };
      // v1.8.0: lane messages bypass the ordered queue (priority lanes).
      if (data.type === "ENGINE_RESULT") {
        // M18.06: engine replies route through the injected transport
        // (callId-keyed, fault payloads rejected) — the worker client no
        // longer owns this lane.
        this.transport.handleMessage(data);
        return;
      }
      if (
        data.type === "LIVE_RESULT" ||
        data.type === "LIVE_FAULT" ||
        data.type === "CASE_RESULT" ||
        data.type === "CASE_FAULT" ||
        data.type === "VALIDATION_RESULT" ||
        data.type === "DYN_PROGRESS" ||
        data.type === "DYN_RESULT" ||
        data.type === "DYN_FAULT" ||
        data.type === "DYN_CANCELLED"
      ) {
        if (data.type === "LIVE_RESULT") {
          lanePending.get(data.token)?.resolve(undefined);
          lanePending.delete(data.token);
        } else if (data.type === "LIVE_FAULT") {
          lanePending.get(data.token)?.reject(data.fault);
          lanePending.delete(data.token);
        } else if (data.type === "CASE_RESULT") {
          lanePending.get(data.token)?.resolve(data.response);
          lanePending.delete(data.token);
        } else if (data.type === "CASE_FAULT") {
          lanePending.get(data.token)?.reject(data.fault);
          lanePending.delete(data.token);
        } else if (data.type === "VALIDATION_RESULT") {
          const pending = validationPending;
          validationPending = null;
          if (pending !== null) {
            pending.resolve(data.results);
          }
        } else if (data.type === "DYN_PROGRESS") {
          const pending = dynPending.get(data.token);
          if (pending !== undefined) {
            pending.onProgress({ step: data.step, total_steps: data.total_steps });
          }
        } else if (data.type === "DYN_RESULT") {
          const pending = dynPending.get(data.token);
          dynPending.delete(data.token);
          pending?.resolve(data.report);
        } else if (data.type === "DYN_FAULT") {
          const pending = dynPending.get(data.token);
          dynPending.delete(data.token);
          pending?.reject(data.fault);
        } else if (data.type === "DYN_CANCELLED") {
          const pending = dynPending.get(data.token);
          dynPending.delete(data.token);
          pending?.reject({ kind: "cancelled", message: "time history cancelled" });
        }
        return;
      }
      const pending = this.queue.shift()?.pending;
      if (pending === undefined) {
        return;
      }
      this.busy = false;
      // v2.3.1: every lane payload is shape-gated before it reaches React
      // state — a misdirected reply (a worker lane that answered out of
      // order, a typed fault `{kind, message}` mislabeled as a RESULT, or
      // an unlisted message type) must REJECT its promise instead of
      // resolving foreign data into a component (the SectionCatalogRow
      // `undefined.toFixed` and React error #31 class of crashes).
      const resolveSafe = (value: unknown, ok: (v: unknown) => boolean): void => {
        if (typeof value === "object" && value !== null && isFaultShape(value)) {
          pending.onError(value as SolveFault);
        } else if (ok(value)) {
          pending.onResult(value);
        } else {
          pending.onError({ kind: "Fault", message: "malformed worker reply" });
        }
      };
      if (data.type === "SOLVE_FAULT") {
        pending.onError(data.fault);
      } else if (data.type === "SOLVE_RESULT") {
        if (typeof data.report === "object" && data.report !== null) {
          lastReport = data.report as SolveReport;
          for (const listener of reportListeners) {
            listener(lastReport);
          }
        }
        resolveSafe(data.report, (v) => typeof v === "object" && v !== null);
      } else if (data.type === "PDF_RESULT") {
        resolveSafe(data.pdf, (v) => v instanceof Uint8Array);
      } else if (data.type === "NOTE_BYTES_RESULT") {
        resolveSafe(data.bytes, (v) => v instanceof Uint8Array);
      } else if (data.type === "NOTE_COMMAND_FAULT") {
        pending.onError(data.fault);
      } else if (
        data.type === "MODAL_FAULT" ||
        data.type === "STRESS_FAULT" ||
        data.type === "DXF_FAULT"
      ) {
        pending.onError(data.fault);
      } else if (data.type === "MODAL_RESULT") {
        if (typeof data.report === "object" && data.report !== null && !isFaultShape(data.report)) {
          lastModalReport = data.report as ModalReport;
          for (const listener of modalListeners) {
            listener(lastModalReport);
          }
        }
        resolveSafe(data.report, (v) => typeof v === "object" && v !== null);
      } else if (data.type === "STRESS_RESULT") {
        resolveSafe(data.grid, (v) => typeof v === "object" && v !== null);
      } else if (data.type === "DXF_RESULT") {
        resolveSafe(data.json, (v) => typeof v === "string");
      } else if (data.type === "FINGERPRINT_RESULT") {
        resolveSafe(data.hash, (v) => typeof v === "string");
      } else if (data.type === "SPAN_FORCES_FAULT") {
        pending.onError(data.fault);
      } else if (data.type === "SPAN_FORCES_RESULT") {
        resolveSafe(data.forces, (v) => Array.isArray(v));
      } else if (data.type === "MODEL_ISSUES_FAULT") {
        pending.onError(data.fault);
      } else if (data.type === "MODEL_ISSUES_RESULT") {
        resolveSafe(data.issues, (v) => Array.isArray(v));
      } else if (data.type === "PARAMETRIC_FAULT") {
        pending.onError(data.fault);
      } else if (data.type === "PARAMETRIC_RESULT") {
        resolveSafe(data.json, (v) => typeof v === "string");
      } else if (data.type === "CATALOG_PROPS_FAULT") {
        pending.onError(data.fault);
      } else if (data.type === "CATALOG_PROPS_RESULT") {
        resolveSafe(data.props, (v) => typeof v === "object" && v !== null);
      } else if (data.type === "CATALOG") {
        pending.onResult(data);
      } else {
        // An unlisted message type is never a valid payload — reject the
        // head request instead of resolving the raw message into state.
        pending.onError({
          kind: "Fault",
          message: `unexpected worker reply: ${String((data as { type?: unknown }).type)}`,
        });
      }
      this.drain();
    });
  }

  private drain(): void {
    if (this.busy || this.queue.length === 0) {
      return;
    }
    this.busy = true;
    const next = this.queue[0];
    if (next !== undefined) {
      this.worker?.postMessage(next.request);
    }
  }

  private enqueue(request: WorkerRequest, pending: Pending): void {
    this.queue.push({ request, pending });
    this.drain();
  }

  /**
   * v1.8.0 live drag-solve lane (priority, latest-wins coalescing): every
   * call cancels the previous token so only the newest model state is
   * solved, keeping the UI inside the < 20 ms interactive budget.
   */
  liveSolve(project: unknown): Promise<void> {
    const token = ++liveTokenCounter;
    for (const [pendingToken, pending] of lanePending) {
      if (pendingToken < token) {
        pending.reject({ kind: "Fault", message: "superseded" });
        lanePending.delete(pendingToken);
      }
    }
    for (const listener of liveListeners) {
      listener(token);
    }
    this.worker?.postMessage({ type: "CANCEL_SOLVE" } satisfies WorkerRequest);
    return new Promise<void>((resolve, reject) => {
      lanePending.set(token, {
        resolve: resolve as (value: unknown) => void,
        reject,
      });
      this.worker?.postMessage({ type: "LIVE_SOLVE", token, project } satisfies WorkerRequest);
    });
  }

  /** v1.8.0: cancels the live lane (drag-end). */
  cancelLiveSolve(): void {
    this.worker?.postMessage({ type: "CANCEL_SOLVE" } satisfies WorkerRequest);
    liveTokenCounter += 1;
  }

  /** v1.8.0: < 2 ms case superposition from the cached factorization. */
  solveCaseRhs(weights: { case: string; weight: number }[]): Promise<unknown> {
    const token = ++liveTokenCounter + 1_000_000;
    return new Promise<unknown>((resolve, reject) => {
      lanePending.set(token, {
        resolve: resolve as (value: unknown) => void,
        reject,
      });
      this.worker?.postMessage({ type: "SOLVE_CASE_RHS", token, weights } satisfies WorkerRequest);
    });
  }

  /** v1.8.0: the 49 closed-form benchmarks for the Validation modal.
   * v2.1.1: concurrent callers share the in-flight Promise (StrictMode
   * safe) — the second `useEffect` call awaits the SAME run instead of
   * rejecting with "validation in flight". */
  // ── M18.20/M18.23 — .rdmx vault (desktop-parity encrypted projects) ────

  /** Encrypts the project JSON into an `.rdmx` container (random salt +
   * nonce, default Argon2id parameters, DEFLATE payload). */
  vaultSeal(passphrase: string, projectJson: string): Promise<number[]> {
    return this.typedCall("vault_seal", passphrase, projectJson);
  }

  /** Autosave-weighted seal: lighter pinned Argon2id parameters. */
  vaultSealWithParams(
    passphrase: string,
    projectJson: string,
    memoryKib: number,
    iterations: number,
    parallelism: number,
    compress: boolean,
  ): Promise<number[]> {
    return this.typedCall(
      "vault_seal_with_params",
      passphrase,
      projectJson,
      memoryKib,
      iterations,
      parallelism,
      compress,
    );
  }

  /** Decrypts an `.rdmx` container back to the project JSON (fails closed
   * on a wrong passphrase or tampering). */
  vaultOpen(passphrase: string, containerBytes: number[]): Promise<string> {
    return this.typedCall("vault_open", passphrase, containerBytes);
  }

  /** Reads the container header without decrypting. */
  vaultHeader(containerBytes: number[]): Promise<VaultHeaderInfo> {
    return this.typedCall("vault_header", containerBytes);
  }

  fetchValidationSuite(): Promise<BenchResultDto[]> {
    if (validationInFlight !== null) {
      return validationInFlight;
    }
    const run = new Promise<BenchResultDto[]>((resolve, reject) => {
      validationPending = {
        resolve: resolve as (value: unknown) => void,
        reject,
      };
      this.worker?.postMessage({ type: "VALIDATION_SUITE" } satisfies WorkerRequest);
    });
    validationInFlight = run.finally(() => {
      validationInFlight = null;
    });
    return validationInFlight;
  }

  /** v2.0.2: legacy v1 `.rdm` migration through the worker. */
  migrateProjectJson(projectJson: string): Promise<string> {
    return this.typedCall("migrate_project_json", projectJson);
  }

  /** M21.32: model-doctor findings over the current project. */
  modelDoctorFindings(projectJson: string): Promise<unknown> {
    return this.typedCall("model_doctor_findings", projectJson);
  }

  /** M21.35: nomenclature rows + mass parity payload. */
  nomenclatureRows(projectJson: string): Promise<unknown> {
    return this.typedCall("nomenclature_rows", projectJson);
  }

  /** M21.36: paint / fire-protection schedule rows. */
  paintScheduleRows(projectJson: string): Promise<unknown> {
    return this.typedCall("paint_schedule_rows", projectJson);
  }

  /** M21.37: weights by level + centre of gravity. */
  weightsByLevel(projectJson: string): Promise<unknown> {
    return this.typedCall("weights_by_level_payload", projectJson);
  }

  /** M21.03: command-line coordinate parse (`@3,0,0`, `6<45`). */
  parseCommandCoordinate(input: string, base: number[], dir: number[]): Promise<unknown> {
    return this.typedCall("parse_command_coordinate", input, base, dir);
  }

  /** M21.29: shortcut conflict detection over the bindings map. */
  shortcutConflicts(bindings: unknown): Promise<unknown> {
    return this.typedCall("shortcut_conflicts", bindings);
  }

  /** M21.21: DXF v2 import report (units, layers, skipped entities). */
  importDxfV2Report(bytes: Uint8Array): Promise<unknown> {
    return this.typedCall("import_dxf_v2_report", bytes);
  }

  /** M21.21: layer → section mapping suggestions. */
  suggestLayerSections(layers: string[]): Promise<unknown> {
    return this.typedCall("suggest_layer_sections", layers);
  }

  /**
   * M16.13–M16.15: chunked Newmark time-history run on the DYN_* lane
   * (README contract): the worker builds `new DynamicsJob(requestJson)`,
   * polls window-by-window (each poll posts `DYN_PROGRESS`), yields to the
   * event loop so `cancelDynamics` can dispatch, and settles with
   * `DYN_RESULT` / `DYN_FAULT` / `DYN_CANCELLED`. Starting a new run
   * supersedes any in-flight one (latest-wins, like the live solve lane).
   */
  solveDynamicsTimeHistory(
    requestJson: string,
    onProgress: (progress: DynProgress) => void,
  ): Promise<DynamicsResultDto> {
    // Latest-wins: a newer request supersedes the previous run.
    for (const [pendingToken, pending] of dynPending) {
      pending.reject({ kind: "superseded", message: "a newer time-history run started" });
      dynPending.delete(pendingToken);
      this.worker?.postMessage({ type: "CANCEL_DYN", token: pendingToken } satisfies WorkerRequest);
    }
    const token = ++dynTokenCounter;
    activeDynToken = token;
    return new Promise<DynamicsResultDto>((resolve, reject) => {
      dynPending.set(token, {
        onProgress,
        resolve,
        reject,
      });
      this.worker?.postMessage({
        type: "DYN_TIME_HISTORY",
        token,
        requestJson,
      } satisfies WorkerRequest);
    });
  }

  /** M16.13: cancels the in-flight time-history run (idempotent). */
  cancelDynamics(): void {
    if (activeDynToken > 0 && dynPending.has(activeDynToken)) {
      this.worker?.postMessage({
        type: "CANCEL_DYN",
        token: activeDynToken,
      } satisfies WorkerRequest);
    }
  }

  /**
   * M16.33: EC2/EC7 pad/strip footing design from a reactions table.
   * Thin wrapper over the `design_footing` facade (glue note: the facade
   * takes two JSON strings — rows `{name, kind?, n_kn, vx_kn, vy_kn,
   * my_knm, mz_knm}` and `FootingOptions` minus the load table).
   */
  designFooting(
    reactionsRows: {
      name: string;
      kind?: string;
      n_kn: number;
      vx_kn: number;
      vy_kn: number;
      my_knm: number;
      mz_knm: number;
    }[],
    options: Record<string, unknown>,
  ): Promise<FootingDesignDto> {
    return this.engineCall(
      "design_footing",
      JSON.stringify(reactionsRows),
      JSON.stringify(options),
    ).then((r) => {
      if (r !== null && typeof r === "object" && (r as { kind?: unknown }).kind === "Fault") {
        throw new Error((r as { message?: string }).message ?? "footing design fault");
      }
      return r as FootingDesignDto;
    });
  }

  /** M16.15: imports an acceleration record (`""` = auto-detect format). */
  importDynRecord(text: string, format = ""): Promise<Record<string, unknown>> {
    return this.engineCall("dyn_import_record", text, format).then((r) => {
      if (r !== null && typeof r === "object" && (r as { kind?: unknown }).kind === "Fault") {
        throw new Error((r as { message?: string }).message ?? "record import fault");
      }
      return r as Record<string, unknown>;
    });
  }

  /** M16.15: processes a record (baseline, PGA scale, spectra; `""` = defaults). */
  processDynRecord(text: string, format = "", optionsJson = ""): Promise<ProcessedRecordDto> {
    return this.engineCall("dyn_process_record", text, format, optionsJson).then((r) => {
      if (r !== null && typeof r === "object" && (r as { kind?: unknown }).kind === "Fault") {
        throw new Error((r as { message?: string }).message ?? "record processing fault");
      }
      return r as ProcessedRecordDto;
    });
  }

  /** M16.15: EN 1998-1 spectrum-matched synthetic record + acceptance report. */
  synthesizeDynRecord(spec: Record<string, unknown>): Promise<SynthRecordDto> {
    return this.engineCall("dyn_synthesize_record", spec).then((r) => {
      if (r !== null && typeof r === "object" && (r as { kind?: unknown }).kind === "Fault") {
        throw new Error((r as { message?: string }).message ?? "synthesis fault");
      }
      return r as SynthRecordDto;
    });
  }

  /**
   * M11.1: exact analytical preview of a composite cross-section — the
   * studio canvas telemetry runs through the same engine the solver uses.
   */
  computeCompositeSection(defJson: string): Promise<CompositeSectionResult> {
    return this.typedCall("compute_composite_section", defJson);
  }

  // ---- M19.10/M19.11 — ProjectHandle over the boundary -------------------
  // The worker owns the handle: parse once, edit through typed reversible
  // patches (< 2 KB payloads), query small summaries. These methods are
  // the typed seam the `handlePatch` bridge and the desktop transport use.

  /** Opens the handle (parse once on the Rust side): id + small summary. */
  handleOpen(projectJson: string): Promise<{ handleId: number; summary: HandleSummaryDto }> {
    return this.typedCall("handle_open", projectJson);
  }

  /** Applies one typed reversible patch; the outcome carries the inverse. */
  handleApplyPatch(handleId: number, patchJson: string): Promise<PatchOutcomeDto> {
    return this.typedCall("handle_apply_patch", handleId, patchJson);
  }

  /** Applies an exact inverse patch (the undo path — same atomicity). */
  handleUndo(handleId: number, inverseJson: string): Promise<PatchOutcomeDto> {
    return this.typedCall("handle_undo", handleId, inverseJson);
  }

  /** The small per-edit summary (counts, model hash, next arena ids). */
  handleQuerySummary(handleId: number): Promise<HandleSummaryDto> {
    return this.typedCall("handle_query_summary", handleId);
  }

  /** One elementary case solution from the content-addressed cache. */
  handleQueryCase(handleId: number, caseCode: string): Promise<unknown> {
    return this.engineCall("handle_query_case", handleId, caseCode);
  }

  /** Cache counters (M19.12 counter-test evidence over the boundary). */
  handleQueryStats(handleId: number): Promise<HandleStatsDto> {
    return this.typedCall("handle_query_stats", handleId);
  }

  /** The M19.16 result stamp (solver version, pack hashes, model hash). */
  handleQueryReproStamp(handleId: number): Promise<ReproStampDto> {
    return this.typedCall("handle_query_repro_stamp", handleId);
  }

  /** Whole-project export (the only large payload — caller-initiated). */
  handleExportJson(handleId: number): Promise<string> {
    return this.typedCall("handle_export_json", handleId);
  }

  /** Closes the handle (drops the parsed model + caches). */
  handleClose(handleId: number): Promise<unknown> {
    return this.engineCall("handle_close", handleId);
  }

  // ---- M20 — calculation graph & BET-grade note de calcul -----------------
  // The graph feeds the "Why?" drawer (M20.10) and the note studio (M20.12+)
  // on both transports: the worker lane here, the identical endpoint ids in
  // `rdm-desktop-core::commands` over Tauri IPC (transport-blind UI).

  /** The merged full-note calculation graph of one project (M20.03–M20.08). */
  traceGraph(project: unknown): Promise<GraphDto> {
    return this.typedCall("trace_graph_json", project);
  }

  /** The EC3 member-check graph of ONE member (M20.03) — any beam index. */
  traceMemberGraph(project: unknown, beamIndex: number): Promise<GraphDto> {
    return this.typedCall("trace_member_graph", project, beamIndex);
  }

  /** M20.10 — the "Why?" transitive chain of one trace id (check → formula
   * → substituted values → inputs → clause → source pack). */
  traceWhyChain(graphJson: string, traceId: string): Promise<TraceNodeDto[]> {
    return this.typedCall("trace_why_chain", graphJson, traceId);
  }

  /** M20.21/M20.28 — the trade-preset chapter registry with the
   * ENGINE-resolved print formats (never re-derived in the web layer). */
  noteLayout(preset: string): Promise<ChapterLayoutEntryDto[]> {
    return this.typedCall("note_layout_json", preset);
  }

  /** M20.16 — derives the checker visa Ed25519 keypair from a 32-byte seed. */
  noteVisaKeypair(seedHex: string): Promise<VisaKeypairDto> {
    return this.typedCall("note_visa_keypair", seedHex);
  }

  /** M20.16 — signs the note identity over the rendered document bytes. */
  noteVisaSignBytes(
    meta: { reference: string; indice: string; model_hash: string; checker: string; date: string },
    documentBytes: Uint8Array,
    seedHex: string,
  ): Promise<VisaDto> {
    return this.typedCall("note_visa_sign_bytes", meta, documentBytes, seedHex);
  }

  /** M20.16 — `false` ⇒ « visa invalide » (tampered or wrong key). */
  noteVisaVerifyBytes(visa: VisaDto, documentBytes: Uint8Array): Promise<boolean> {
    return this.typedCall("note_visa_verify_bytes", visa, documentBytes);
  }

  /** M20.30 — « verify note »: does the document embed THIS project's hash? */
  noteVerifyBytes(documentBytes: Uint8Array, project: unknown): Promise<boolean> {
    return this.typedCall("note_verify_bytes", documentBytes, project);
  }

  /** M20.15 — the automatic « tableau des évolutions » between two indices. */
  noteRevisionDiff(from: NoteSnapshotDto, to: NoteSnapshotDto): Promise<EvolutionDto[]> {
    return this.typedCall("note_revision_diff", from, to);
  }

  /** G9 client-side audit: empty list = every number traceable (M20.09). */
  noteG9Audit(requestJson: string): Promise<G9ViolationDto[]> {
    return this.typedCall("note_g9_audit", requestJson);
  }

  /**
   * M20.17/M20.20 — renders the BET note as native `.docx` / PDF/A bytes.
   * The wasm path rides the dedicated `NOTE_COMMAND` lane (the Uint8Array
   * buffer is TRANSFERRED, zero structured-clone copy); worker-less test
   * environments fall back to the programmable mock transport.
   */
  noteDocument(
    command: "note_generate_docx" | "note_generate_pdf",
    requestJson: string,
  ): Promise<Uint8Array> {
    if (this.worker === null) {
      return this.engineCall(command as EngineFn, requestJson) as Promise<Uint8Array>;
    }
    return new Promise<Uint8Array>((resolve, reject) => {
      this.enqueue(
        { type: "NOTE_COMMAND", command, requestJson },
        { onResult: (data) => resolve(data as Uint8Array), onError: reject },
      );
    });
  }

  /** v1.8.0/v1.9.0: named engine call over the generic lane.
   * v2.0.1: callId-keyed routing (owned by the transport, M18.06) so
   * concurrent calls never collide; fault payloads reject. */
  /** M22.23: second-order workflow decision (alpha_cr, imperfections). */
  async secondOrderWorkflow(
    alphaCr: number,
    phi: number,
    nEd: number,
    hOther: number,
  ): Promise<unknown> {
    return this.engineCall("second_order_workflow_json", alphaCr, phi, nEd, hOther);
  }

  /** M22.27: fire check at the R30/R60/R90 checkpoints. */
  async fireCheck(amV: number, amVBox: number, mu0: number): Promise<unknown> {
    return this.engineCall("fire_check_json", amV, amVBox, mu0);
  }

  /** M22.35: complete industrial hall template skeleton. */
  async hallTemplate(span: number, height: number, bay: number, nBays: number): Promise<unknown> {
    return this.engineCall("hall_template_json", span, height, bay, nBays);
  }

  /** M22.29: purlin selection from the manufacturer pack. */
  async selectPurlin(wEd: number, span: number, lu: number): Promise<unknown> {
    return this.engineCall("select_purlin_json", wEd, span, lu);
  }

  /** M22.19: semi-rigid two-spring sway stiffness. */
  async semiRigidSway(ei: number, h: number, sj: number): Promise<unknown> {
    return this.engineCall("semi_rigid_sway_stiffness_json", ei, h, sj);
  }

  engineCall(fn: EngineFn, ...args: unknown[]): Promise<unknown> {
    return this.transport.call(fn, ...args);
  }

  /**
   * M22-audit R2: the single typed boundary. Every fully-typed endpoint call
   * routes through here — the raw `engineCall` result is validated against
   * the endpoint's valibot schema (`parseEndpointResponse`), so a malformed
   * payload throws instead of becoming a partially-typed object that `?? 0`
   * later. The transport already rejects `{kind, message}` fault payloads;
   * this is the second defense (shape validation).
   *
   * A non-validated endpoint stays on the raw `engineCall` lane (incremental
   * migration); every `EngineFn` is wired in `EndpointMap` today.
   */
  async typedCall<K extends TypedEndpoint>(
    fn: K,
    ...args: EndpointMap[K]["args"]
  ): Promise<EndpointMap[K]["result"]> {
    const raw = await this.engineCall(fn, ...args);
    const result = parseEndpointResponse(fn, raw);
    if (!result.ok) {
      throw new Error(result.fault.message ?? result.fault.code ?? "engine fault");
    }
    return result.data;
  }

  /** M12.1: complete EN 1993-1-8 connection check (bolt group + welds). */
  ec3ConnectionCheck(input: Record<string, unknown>): Promise<ConnectionCheckResult> {
    return this.typedCall("ec3_connection_check", input);
  }

  /**
   * M14.0: SRSS / CQC modal combination of the seismic response over the
   * active project (Der Kiureghian ρij correlation for `cqc`).
   */
  seismicModalCombine(
    project: unknown,
    params: { agG: number; ground: string; spectrum: string; method: string; direction: string },
  ): Promise<SeismicCombineReport> {
    return this.engineCall(
      "seismic_modal_combine_json",
      project,
      params.agG,
      params.ground,
      params.spectrum,
      params.method,
      params.direction,
    ).then((r) =>
      typeof r === "string" ? (JSON.parse(r) as SeismicCombineReport) : (r as SeismicCombineReport),
    );
  }

  /**
   * M14.1: EN 1991-1-4 wind & EN 1991-1-3 snow generator (SI report with
   * canonical `Load` array). The payload rides the lane as a JSON string.
   */
  generateClimaticLoads(
    project: unknown,
    params: Partial<{
      wind: { vbMap: number; terrain: string; direction: string };
      snow: { zone: string; sk: number; ce: number; ct: number; arrangement: string };
      frame_spacing_m: number;
    }> = {},
  ): Promise<ClimateReport> {
    return this.engineCall("generate_climatic_loads_json", project, params).then((r) =>
      typeof r === "string" ? (JSON.parse(r) as ClimateReport) : (r as ClimateReport),
    );
  }

  /** M14.2: αcr + sway classification + per-column (ky, kz). */
  autoBucklingLengths(project: unknown): Promise<AutoBucklingReport> {
    return this.engineCall("auto_buckling_lengths_json", project).then((r) =>
      typeof r === "string" ? (JSON.parse(r) as AutoBucklingReport) : (r as AutoBucklingReport),
    );
  }

  /** M14.3: plastic-hinge pushover capacity curve + hinge sequence. */
  pushoverAnalysis(
    project: unknown,
    params: Partial<{ lambda_max: number; monitored_node_id: number; max_hinges: number }> = {},
  ): Promise<PushoverReport> {
    return this.engineCall("pushover_analysis_json", project, params).then((r) =>
      typeof r === "string" ? (JSON.parse(r) as PushoverReport) : (r as PushoverReport),
    );
  }

  /** M13.2b/M13.3: 2D plane stress/strain or DKT plate solve (strict SI). */
  solveFem2d(spec: Record<string, unknown>): Promise<Fem2dResult> {
    return this.typedCall("solve_fem2d_json", spec);
  }

  /** M15 Part 2: solves every surface (slab / wall) spec in the worker with
   * the project's actual supports and material properties, then merges the
   * per-surface meshes. Fails closed when a material is unknown. */
  solveSurface(spec: {
    surfaces?: SurfaceData[];
    structure?: SurfaceStructureLike;
    contour_quantity?: string;
  }): Promise<SurfaceResult> {
    const surfaces = spec.surfaces;
    if (surfaces === undefined || surfaces.length === 0) {
      return Promise.reject(new Error("surface: no surfaces to solve"));
    }
    const structure = spec.structure;
    let materials: Record<string, unknown> = {};
    let nodes: SurfaceStructureLike["nodes"];
    let supports: SurfaceStructureLike["supports"];
    if (structure !== undefined) {
      if (structure.materials !== undefined) materials = structure.materials;
      nodes = structure.nodes;
      supports = structure.supports;
    }
    const solves = surfaces.map((s) => {
      const material = resolveSurfaceMaterial(s.material_id, materials);
      if (material === null) {
        return Promise.reject(
          new Error(`surface: material "${s.material_id}" not found in project materials`),
        );
      }
      const meshSize = s.mesh_size;
      const surfaceSpec = {
        polygon: s.polygon,
        holes: s.holes,
        thickness: s.thickness,
        material,
        mesh_size: meshSize === undefined ? null : meshSize,
        loads: s.pressure !== undefined ? [{ kind: { UniformPressure: { p: s.pressure } } }] : [],
        supports: surfaceSupportIndices(s, nodes, supports),
      };
      return this.typedCall("solve_surface_json", surfaceSpec);
    });
    return Promise.all(solves).then(mergeSurfaceReports);
  }

  /** M12.2: influence line η(x) of one response along a member. */
  influenceLine(
    project: unknown,
    beamId: number,
    stationRatio: number,
    responseKind: string,
  ): Promise<InfluenceLineResult> {
    return this.typedCall("influence_line_json", project, beamId, stationRatio, responseKind);
  }

  /** M12.2: moving-load envelope of an axle-train crossing. */
  movingLoadTrain(
    project: unknown,
    beamId: number,
    train: Record<string, unknown>,
    nPositions: number,
  ): Promise<TrainEnvelopeResult> {
    return this.typedCall("moving_load_train_json", project, beamId, train, nPositions);
  }

  /** M12.4: EN 1990 checkerboard pattern sub-case envelope. */
  patternLoadsEnvelope(project: unknown): Promise<PatternEnvelopeResult> {
    return this.typedCall("pattern_loads_envelope_json", project);
  }

  /** M12.3: SLS inter-storey drift check. */
  storeyDrift(project: unknown, limitDenominator: number): Promise<StoreyDriftResult> {
    return this.typedCall("storey_drift_json", project, limitDenominator);
  }

  /** M12.5: bidirectional BIM import (.ifc / .saf.json → project JSON). */
  importBim(text: string, format: string, name: string): Promise<string> {
    return this.typedCall("import_bim", text, format, name);
  }

  solveModel(project: unknown): Promise<SolveReport> {
    return new Promise<SolveReport>((resolve, reject) => {
      this.enqueue(
        { type: "SOLVE_MODEL", project },
        { onResult: (data) => resolve(data as SolveReport), onError: reject },
      );
    });
  }

  renderReportPdf(html: string, images?: { src: string; data: Uint8Array }[]): Promise<Uint8Array> {
    return new Promise<Uint8Array>((resolve, reject) => {
      this.enqueue(
        { type: "RENDER_PDF", html, images },
        { onResult: (data) => resolve(data as Uint8Array), onError: reject },
      );
    });
  }

  fetchCatalog(): Promise<{
    sections: SectionSummary[];
    materials: string[];
    sectionDims: SectionDims[];
  }> {
    return new Promise<{
      sections: SectionSummary[];
      materials: string[];
      sectionDims: SectionDims[];
    }>((resolve, reject) => {
      this.enqueue(
        { type: "FETCH_CATALOG" },
        {
          onResult: (data) =>
            resolve(
              data as {
                sections: SectionSummary[];
                materials: string[];
                sectionDims: SectionDims[];
              },
            ),
          onError: reject,
        },
      );
    });
  }

  /** Natural frequencies + mode shapes (v1.0.0 modal engine). */
  modalAnalysis(project: unknown, nModes: number): Promise<ModalReport> {
    return new Promise<ModalReport>((resolve, reject) => {
      this.enqueue(
        { type: "MODAL_ANALYSIS", project, nModes },
        { onResult: (data) => resolve(data as ModalReport), onError: reject },
      );
    });
  }

  /** sigma_vM cross-section grid (v1.0.0 section cut). */
  sectionStress(
    project: unknown,
    beamId: number,
    ratio: number,
    gridN: number,
  ): Promise<StressGrid> {
    return new Promise<StressGrid>((resolve, reject) => {
      this.enqueue(
        { type: "SECTION_STRESS", project, beamId, ratio, gridN },
        { onResult: (data) => resolve(data as StressGrid), onError: reject },
      );
    });
  }

  /** EN 10365 properties of one designation (Step 1 inspector). */
  catalogSectionProperties(designation: string): Promise<{
    a: number;
    iy: number;
    iz: number;
    it: number;
    iw: number | null;
    wel_y: number;
    wpl_y: number | null;
    mass_per_m: number;
  }> {
    return new Promise((resolve, reject) => {
      this.enqueue(
        { type: "CATALOG_PROPERTIES", designation },
        {
          onResult: (data) =>
            resolve(
              data as {
                a: number;
                iy: number;
                iz: number;
                it: number;
                iw: number | null;
                wel_y: number;
                wpl_y: number | null;
                mass_per_m: number;
              },
            ),
          onError: reject,
        },
      );
    });
  }

  /** n-point internal forces of one member (Step 4 diagrams). */
  beamSpanForces(project: unknown, beamId: number, nRatios: number): Promise<SpanForceSample[]> {
    return new Promise<SpanForceSample[]>((resolve, reject) => {
      this.enqueue(
        { type: "SPAN_FORCES", project, beamId, nRatios },
        { onResult: (data) => resolve(data as SpanForceSample[]), onError: reject },
      );
    });
  }

  /** DXF import -> fresh .rdm project JSON (v1.0.0 CAD engine). */
  /** v1.4.0: canonical SHA-256 fingerprint of the `.rdm` model. */
  projectFingerprint(projectJson: string): Promise<string> {
    return new Promise<string>((resolve, reject) => {
      this.enqueue(
        { type: "FINGERPRINT", projectJson },
        { onResult: (data) => resolve(data as string), onError: reject },
      );
    });
  }

  /** v1.3.0: extension-dispatched CAD import (.dxf/.step/.stp/.igs/.iges). */
  importCad(bytes: ArrayBuffer, filename: string, name: string): Promise<string> {
    return new Promise<string>((resolve, reject) => {
      this.enqueue(
        { type: "IMPORT_CAD", bytes, filename, name },
        { onResult: (data) => resolve(data as string), onError: reject },
      );
    });
  }

  importDxf(bytes: ArrayBuffer, name: string): Promise<string> {
    return new Promise<string>((resolve, reject) => {
      this.enqueue(
        { type: "IMPORT_DXF", bytes, name },
        { onResult: (data) => resolve(data as string), onError: reject },
      );
    });
  }

  /**
   * Auto-reactive solving (v1.0.0 bug 10): debounced 150 ms after any model
   * mutation so results and the report never go stale.
   */
  autoSolve(getProject: () => unknown): Promise<SolveReport> {
    autoSolveRunner ??= createAutoSolve(() => this.solveModel(getProject()));
    return autoSolveRunner.trigger();
  }

  /**
   * v1.6.0: structured pre-solve diagnostics (`rdm_model::validate_model`)
   * surfaced as live badges on Steps 1–3.
   */
  validateModelIssues(project: unknown): Promise<ModelIssue[]> {
    return new Promise<ModelIssue[]>((resolve, reject) => {
      this.enqueue(
        { type: "MODEL_ISSUES", project },
        { onResult: (data) => resolve(data as ModelIssue[]), onError: reject },
      );
    });
  }

  /**
   * v1.6.0: parametric structure generator — returns the fresh `.rdm`
   * project JSON string produced by `rdm-cad::parametric`.
   */
  generateParametricStructure(params: ParametricParamsInput, name: string): Promise<string> {
    return new Promise<string>((resolve, reject) => {
      this.enqueue(
        { type: "GENERATE_PARAMETRIC", params, name },
        { onResult: (data) => resolve(data as string), onError: reject },
      );
    });
  }
}

export const feaClient = new FeaClient();

/** v1.4.0: last eigen-mode report getter for the report sheet. */
let lastModalReport: ModalReport | null = null;

export function getLastModalReport(): ModalReport | null {
  return lastModalReport;
}

type ModalListener = (report: ModalReport | null) => void;
const modalListeners = new Set<ModalListener>();

export function subscribeLastModalReport(listener: ModalListener): () => void {
  modalListeners.add(listener);
  listener(lastModalReport);
  return () => {
    modalListeners.delete(listener);
  };
}

/** React hook form of {@link subscribeLastModalReport}. */
export function useLastModalReport(): ModalReport | null {
  const [modal, setModal] = useState<ModalReport | null>(lastModalReport);
  useEffect(() => subscribeLastModalReport(setModal), []);
  return modal;
}

/**
 * v1.6.0: last-report pub/sub for the 3D metrology overlays — the
 * ViewportLabels reaction / deflection callouts re-render on every
 * auto-solve without polling the module variable.
 */
type ReportListener = (report: SolveReport | null) => void;
const reportListeners = new Set<ReportListener>();

export function subscribeLastReport(listener: ReportListener): () => void {
  reportListeners.add(listener);
  listener(lastReport);
  return () => {
    reportListeners.delete(listener);
  };
}

/** React hook form of {@link subscribeLastReport}. */
export function useLastReport(): SolveReport | null {
  const [report, setReport] = useState<SolveReport | null>(lastReport);
  useEffect(() => subscribeLastReport(setReport), []);
  return report;
}
