/**
 * bench-mirrors.mjs — exact-semantics ArkType 3.0.3 mirrors of the real
 * production Valibot schemas (apps/web/src/schemas/*, wasmBridge DTOs,
 * beta-telemetry strict body). Imported by bench-schemas.mjs and
 * bench-schemas-cold.mjs. Syntax verified empirically against arktype@3.0.3.
 */
import * as pkg from "arktype";

const t = pkg.type;
const ForceArk = t({
  fx: "number",
  fy: "number",
  fz: "number",
  mx: "number",
  my: "number",
  mz: "number",
});
const Dir3Ark = t({ x: "number", y: "number", z: "number" });
const LocalAxesArk = t({ x: Dir3Ark, y: Dir3Ark, z: Dir3Ark });
const Coord3Ark = t(["number", "number", "number"]);
const LoadCaseNameArk = "'Permanent' | 'Variable' | 'Wind' | 'Snow' | 'Acceleration'";
const Releases6Ark = ["boolean[]", "=", () => [false, false, false, false, false, false]];

const LoadArk = t({
  case: LoadCaseNameArk,
  kind: "'Nodal'",
  node_id: "number.integer",
  forces: ForceArk,
})
  .onUndeclaredKey("delete")
  .or({
    case: LoadCaseNameArk,
    kind: "'PointOnSpan'",
    beam_id: "number.integer",
    position_ratio: "number >= 0 & number <= 1",
    forces: ForceArk,
  })
  .onUndeclaredKey("delete")
  .or({
    case: LoadCaseNameArk,
    kind: "'Trapezoid'",
    beam_id: "number.integer",
    q_start: "number",
    q_end: "number",
    direction: Dir3Ark,
    a_start: ["(number | null)", "?"],
    a_end: ["(number | null)", "?"],
    local_axes: [LocalAxesArk.or("null"), "?"],
  })
  .onUndeclaredKey("delete")
  .or({
    case: LoadCaseNameArk,
    kind: "'Uniform'",
    beam_id: "number.integer",
    q_start: "number",
    q_end: "number",
    direction: Dir3Ark,
  })
  .onUndeclaredKey("delete")
  .or({
    case: LoadCaseNameArk,
    kind: "'Thermal'",
    beam_id: "number.integer",
    dt: "number",
    dt_y: "number = 0",
    dt_z: "number = 0",
  })
  .onUndeclaredKey("delete")
  .or({
    case: LoadCaseNameArk,
    kind: "'AccelerationField'",
    ax_g: "number",
    ay_g: "number",
    az_g: "number",
  })
  .onUndeclaredKey("delete");

const StructureArk = t({
  nodes: t({ id: "number.integer", x: "number", y: "number", z: "number" }).array(),
  beams: t({
    id: "number.integer",
    n1: "number.integer",
    n2: "number.integer",
    section_id: "string",
    material_id: "string",
    roll_angle_rad: "number = 0",
    releases_start: Releases6Ark,
    releases_end: Releases6Ark,
    k_buckling_y: "number = 1",
    k_buckling_z: "number = 1",
    behavior: "'Standard' | 'TensionOnly' | 'CompressionOnly' = 'Standard'",
  }).array(),
  supports: t({
    node_id: "number.integer",
    locked_dofs: ["boolean", "boolean", "boolean", "boolean", "boolean", "boolean"],
    spring_stiffness: ["number[]", "=", () => [0, 0, 0, 0, 0, 0]],
    settlement: ["number[]", "=", () => [0, 0, 0, 0, 0, 0]],
  }).array(),
  loads: LoadArk.array(),
  sections: { "[string]": "unknown" },
  materials: { "[string]": "unknown" },
  self_weight_enabled: "boolean = true",
  settings: [
    t({
      national_annex: "'FR' | 'BE' | 'DE' | 'UK' | 'EN' = 'FR'",
      combination_method: "'Eq610' | 'Eq610ab' = 'Eq610'",
      p_delta: "boolean = false",
      shear_deformation: "boolean = true",
      plane_frame_2d: "boolean = false",
    }),
    "?",
  ],
  load_cases: [
    t({
      id: "number.integer",
      code: "string",
      category:
        "'Permanent' | 'Variable' | 'Wind' | 'Snow' | 'Temperature' | 'Accidental' | 'Acceleration'",
      psi0: "number = 1",
      psi1: "number = 0",
      psi2: "number = 0",
      include_self_weight: "boolean = false",
    }).array(),
    "?",
  ],
  groups: [t({ id: "number.integer", name: "string", beam_ids: "number.integer[]" }).array(), "?"],
  levels: [t({ id: "number.integer", elevation: "number", name: "string?" }).array(), "?"],
  surfaces: t({
    id: "number.integer",
    polygon: Coord3Ark.array(),
    holes: Coord3Ark.array()
      .array()
      .default(() => []),
    thickness: "number",
    material_id: "string",
    local_axis: [Coord3Ark.or("null"), "?"],
    mesh_size: [["number", "|", "null"], "?"],
    diaphragm: "boolean = false",
  })
    .array()
    .default(() => []),
  custom_sections: ["unknown[]", "=", () => []],
  surface_loads: [
    t({
      id: "number.integer",
      surface_id: "number.integer",
      load_case: "string = 'G'",
      kind: t({ tag: "'UniformPressure'", p: "number" })
        .or({ tag: "'UniformGlobalZ'", q: "number" })
        .or({ tag: "'SelfWeight'" })
        .or({ tag: "'Hydrostatic'", rho: "number", z_ref: "number" })
        .or({ tag: "'UniformTemperature'", delta_t: "number" })
        .or({ tag: "'ThermalGradient'", delta_t_grad: "number" }),
    }).array(),
    "=",
    () => [],
  ],
  line_supports: [
    t({
      id: "number.integer",
      surface_id: "number.integer",
      edge: ["number.integer", "number.integer"],
      stiffness_per_m: ["number", "number", "number", "number", "number", "number"],
    }).array(),
    "=",
    () => [],
  ],
});

const ProjectFileArk = t({ version: "number.integer", name: "string", structure: StructureArk });
const PersistedEnvelopeArk = t({ version: "1", saved_at: "number", project: ProjectFileArk });

/* Search schemas — valibot `v.fallback(..., undefined)` becomes
   parse-or-undefined (graceful fallback), the only way to express it in
   ArkType. SelectedId keeps the string→number coercion morph. */

const SelectedIdArk = t("string | number")
  .pipe((input) => {
    if (typeof input === "string") {
      const n = Number(input);
      return Number.isNaN(n) ? input : n;
    }
    return input;
  })
  .narrow((n) => Number.isInteger(n) && n >= 0);

const LayerFlagsArk = /^[nblsLdmr]{0,8}$/u;

const StudioBaseSearchArk = t({
  p: ["(string <= 120000)", "?"],
  template: [
    "('portal-frame' | 'warren-truss' | 'continuous-beam' | 'cantilever' | 'pitched-portal' | 'pratt-truss' | 'howe-truss' | 'braced-frame' | 'cantilever-canopy' | 'pedestrian-bridge' | 'naval-cradle' | 'lifting-beam' | 'workshop-jib' | 'offshore-skid' | 'glulam-beam' | 'composite-beam' | 'simply-supported-beam' | 'continuous-beam-3-spans')",
    "?",
  ],
  beam: [SelectedIdArk, "?"],
  node: [SelectedIdArk, "?"],
  view: "('iso' | 'top-xy' | 'face-xz' | 'side-yz')?",
  render: "('volumetric' | 'wireframe')?",
  snap: "(10 | 50 | 100)?",
  layers: [LayerFlagsArk, "?"],
  cutBeam: [SelectedIdArk, "?"],
  cut: ["(number >= 0) & (number <= 1)", "?"],
  lang: "('fr' | 'en')?",
});

const GeometrySearchArk = t({
  family: "('all' | 'IPE' | 'HEA' | 'UPN' | 'CHS' | 'RHS' | 'L' | 'custom')?",
  tab: "('nodes' | 'beams')?",
  dock: "(0 | 1)?",
});
const LoadsSearchArk = t({
  case: "('Permanent' | 'Variable' | 'Wind' | 'Snow' | 'Acceleration')?",
  loadTab: "('nodal' | 'uniform' | 'trapezoid' | 'point')?",
});
const ResultsSearchArk = t({
  combo: "(string <= 40)?",
  scale: "('ec3' | 'svm' | 'auto')?",
  sls: "(200 | 250 | 300)?",
  diagrams: "(0 | 1)?",
  modal: "('optim' | 'compare' | 'connection')?",
});

const GeometryFullSearchArk = StudioBaseSearchArk.and(GeometrySearchArk);
const LoadsFullSearchArk = StudioBaseSearchArk.and(LoadsSearchArk);
const ResultsFullSearchArk = StudioBaseSearchArk.and(ResultsSearchArk);

/** Graceful fallback: any invalid value → undefined (v.fallback parity). */
function arkFallback(schema, input) {
  const out = schema(input);
  return out instanceof pkg.ArkErrors ? undefined : out;
}

/**
 * Per-key fallback parse (v.fallback parity for the search schemas): each
 * declared key is validated independently; an invalid value becomes
 * `undefined` while valid keys survive, unknown keys are dropped — exactly
 * what the valibot `v.fallback(v.optional(X), undefined)` composition does.
 * This is also the honest implementation cost ArkType imposes for that
 * behavior (no built-in per-key fallback).
 */
function arkSearchParse(objectType, input) {
  if (input === null || typeof input !== "object" || Array.isArray(input)) return undefined;
  const out = {};
  for (const key of Object.keys(input)) {
    const propType = objectType.get(key);
    if (!propType) continue;
    const r = propType(input[key]);
    if (r instanceof pkg.ArkErrors) {
      if (input[key] !== undefined) out[key] = undefined;
    } else if (r !== undefined) {
      out[key] = r;
    }
  }
  return out;
}

/* WASM bridge DTO mirrors. */
const SourceRefArk = t({
  pack: "string",
  version: "string",
  annex: "(string | null)?",
  hash: "(string | null)?",
  draft: "boolean",
});
const TraceNodeArk = t({
  kind: "'input'",
  id: "string",
  key: "string",
  label: "string",
  value: "number",
  unit: "string",
  source: SourceRefArk,
})
  .onUndeclaredKey("delete")
  .or({
    kind: "'value'",
    id: "string",
    key: "string",
    label: "string",
    value: "number",
    unit: "string",
    origin: "(string | null)?",
  })
  .onUndeclaredKey("delete")
  .or({
    kind: "'formula'",
    id: "string",
    key: "string",
    latex: "string",
    ast: ["unknown", "?"],
    substituted: "string",
    result: "string",
    operands: "string[]",
    clause: "(string | null)?",
  })
  .onUndeclaredKey("delete")
  .or({
    kind: "'clause'",
    id: "string",
    reference: "string",
    title: "string",
    source: SourceRefArk,
  })
  .onUndeclaredKey("delete")
  .or({
    kind: "'check'",
    id: "string",
    key: "string",
    label: "string",
    eta: "number",
    limit: "number",
    unit: "string",
    passed: "boolean",
    formula: "string",
    clause: "string",
  })
  .onUndeclaredKey("delete");
const GraphDtoArk = t({
  nodes: { "[string]": TraceNodeArk },
  roots: "string[]",
  meta: { model_hash: "string", stamp: "string" },
});
const G9ViolationArk = t({
  chapter: "string",
  block_index: "number",
  row: "number | null",
  column: "number | null",
  reason: "string",
});
const G9ArrayArk = G9ViolationArk.array();
const HandleSummaryArk = t({
  n_nodes: "number",
  n_beams: "number",
  n_surfaces: "number",
  n_loads: "number",
  n_supports: "number",
  n_hinges: "number",
  next_node_id: "number",
  next_beam_id: "number",
  next_load_id: "number",
  model_hash: "string",
});

/* beta-telemetry strict body mirror (verbatim shape of apps/web/api/beta-telemetry.ts). */
const BetaTelemetryBodyArk = t({
  session_id: "string",
  app_version: "string",
  user_agent_short: "string",
  events: t({ ts: "number", kind: "string", props: [{ "[string]": "unknown" }, "?"] })
    .onUndeclaredKey("reject")
    .array(),
  rdmrec_base64: "string?",
  utm_source: ["(string <= 128)", "?"],
  utm_campaign: ["(string <= 128)", "?"],
  feedback: [
    t({
      id: "string",
      category: "string",
      comment: "string",
      include_model: "boolean",
    }).onUndeclaredKey("reject"),
    "?",
  ],
}).onUndeclaredKey("reject");

export {
  ProjectFileArk,
  PersistedEnvelopeArk,
  StudioBaseSearchArk,
  GeometrySearchArk,
  LoadsSearchArk,
  ResultsSearchArk,
  GeometryFullSearchArk,
  LoadsFullSearchArk,
  ResultsFullSearchArk,
  arkFallback,
  arkSearchParse,
  TraceNodeArk,
  GraphDtoArk,
  G9ArrayArk,
  HandleSummaryArk,
  BetaTelemetryBodyArk,
  LoadArk,
  StructureArk,
};
