import * as v from "valibot";

/**
 * Valibot mirror of the canonical `.rdm` model (SI units) — used to
 * validate every external payload (.rdm import, URL share) before it
 * reaches the solver, per ARCHITECTURE.md section 12.
 */
const NodeSchema = v.object({
  id: v.pipe(v.number(), v.integer()),
  x: v.number(),
  y: v.number(),
  z: v.number(),
});

const BeamSchema = v.object({
  id: v.pipe(v.number(), v.integer()),
  n1: v.pipe(v.number(), v.integer()),
  n2: v.pipe(v.number(), v.integer()),
  section_id: v.string(),
  material_id: v.string(),
  roll_angle_rad: v.optional(v.number(), 0),
  releases_start: v.optional(v.array(v.boolean()), [false, false, false, false, false, false]),
  releases_end: v.optional(v.array(v.boolean()), [false, false, false, false, false, false]),
  k_buckling_y: v.optional(v.number(), 1),
  k_buckling_z: v.optional(v.number(), 1),
  /** v2.1.0 (M10.3): Standard | TensionOnly | CompressionOnly axial behavior. */
  behavior: v.optional(v.picklist(["Standard", "TensionOnly", "CompressionOnly"]), "Standard"),
});

const SupportSchema = v.object({
  node_id: v.pipe(v.number(), v.integer()),
  // M22-audit R3: locked_dofs is a fixed 6-boolean tuple
  // `[Ux, Uy, Uz, Rx, Ry, Rz]` — a 5- or 7-element array is a malformed
  // support (rejected) instead of silently accepted and later indexing out
  // of bounds. Valibot unknown-key passthrough keeps the rest of the
  // persisted support intact.
  locked_dofs: v.tuple([
    v.boolean(),
    v.boolean(),
    v.boolean(),
    v.boolean(),
    v.boolean(),
    v.boolean(),
  ]),
  spring_stiffness: v.optional(v.array(v.number()), [0, 0, 0, 0, 0, 0]),
  /** v2.1.0 (M10.2, RDM 7): prescribed displacements `[Δux..Δrz]` (m, rad). */
  settlement: v.optional(v.array(v.number()), [0, 0, 0, 0, 0, 0]),
});

const LoadCase = v.picklist(["Permanent", "Variable", "Wind", "Snow", "Acceleration"]);

/** M15.17 — planar surface (slab / wall / diaphragm), strict SI. */
export const SurfaceSchema = v.object({
  id: v.pipe(v.number(), v.integer()),
  polygon: v.array(v.tuple([v.number(), v.number(), v.number()])),
  holes: v.optional(v.array(v.array(v.tuple([v.number(), v.number(), v.number()]))), []),
  thickness: v.number(),
  material_id: v.string(),
  local_axis: v.optional(v.nullable(v.tuple([v.number(), v.number(), v.number()]))),
  mesh_size: v.optional(v.nullable(v.number())),
  diaphragm: v.optional(v.boolean(), false),
});

/** M15.26 — surface load entry. */
export const SurfaceLoadSchema = v.object({
  id: v.pipe(v.number(), v.integer()),
  surface_id: v.pipe(v.number(), v.integer()),
  load_case: v.optional(v.string(), "G"),
  kind: v.variant("tag", [
    v.object({ tag: v.literal("UniformPressure"), p: v.number() }),
    v.object({ tag: v.literal("UniformGlobalZ"), q: v.number() }),
    v.object({ tag: v.literal("SelfWeight") }),
    v.object({
      tag: v.literal("Hydrostatic"),
      rho: v.number(),
      z_ref: v.number(),
    }),
    v.object({ tag: v.literal("UniformTemperature"), delta_t: v.number() }),
    v.object({ tag: v.literal("ThermalGradient"), delta_t_grad: v.number() }),
  ]),
});

const Forces = v.object({
  fx: v.number(),
  fy: v.number(),
  fz: v.number(),
  mx: v.number(),
  my: v.number(),
  mz: v.number(),
});

// The variant discriminates the WHOLE load on "kind"; `case` is a sibling
// field repeated in each option.
const LoadSchema = v.variant("kind", [
  v.object({
    case: LoadCase,
    kind: v.literal("Nodal"),
    node_id: v.pipe(v.number(), v.integer()),
    forces: Forces,
  }),
  v.object({
    case: LoadCase,
    kind: v.literal("PointOnSpan"),
    beam_id: v.pipe(v.number(), v.integer()),
    position_ratio: v.pipe(v.number(), v.minValue(0), v.maxValue(1)),
    forces: Forces,
  }),
  v.object({
    case: LoadCase,
    kind: v.literal("Trapezoid"),
    beam_id: v.pipe(v.number(), v.integer()),
    q_start: v.number(),
    q_end: v.number(),
    direction: v.object({ x: v.number(), y: v.number(), z: v.number() }),
    // v2.0.0 schema v2: optional partial-span extents + local axes.
    a_start: v.optional(v.nullable(v.number())),
    a_end: v.optional(v.nullable(v.number())),
    local_axes: v.optional(
      v.nullable(
        v.object({
          x: v.object({ x: v.number(), y: v.number(), z: v.number() }),
          y: v.object({ x: v.number(), y: v.number(), z: v.number() }),
          z: v.object({ x: v.number(), y: v.number(), z: v.number() }),
        }),
      ),
    ),
  }),
  v.object({
    case: LoadCase,
    // v2.0.2: EN 1991 generators emit Uniform beam loads (snow / wind /
    // imposed) with q_start = q_end and a declared direction — the
    // round-trip `.rdm` import must accept them (22fd9fa audit item).
    kind: v.literal("Uniform"),
    beam_id: v.pipe(v.number(), v.integer()),
    q_start: v.number(),
    q_end: v.number(),
    direction: v.object({ x: v.number(), y: v.number(), z: v.number() }),
  }),
  v.object({
    case: LoadCase,
    // v2.0.0 schema v2: thermal action — uniform ΔT plus the linear
    // gradients (K); the solver builds the axial + fixed-end moment pairs.
    kind: v.literal("Thermal"),
    beam_id: v.pipe(v.number(), v.integer()),
    dt: v.number(),
    dt_y: v.optional(v.number(), 0),
    dt_z: v.optional(v.number(), 0),
  }),
  v.object({
    case: LoadCase,
    // v1.3.0: global acceleration field in dimensionless g multiples;
    // the solver integrates q = ρ·A·g·(ax, ay, az) exactly.
    kind: v.literal("AccelerationField"),
    ax_g: v.number(),
    ay_g: v.number(),
    az_g: v.number(),
  }),
]);

/** v2.0.0 schema v2: solver / standard settings block. */
export const SettingsSchema = v.object({
  national_annex: v.optional(v.picklist(["FR", "BE", "DE", "UK", "EN"]), "FR"),
  combination_method: v.optional(v.picklist(["Eq610", "Eq610ab"]), "Eq610"),
  p_delta: v.optional(v.boolean(), false),
  shear_deformation: v.optional(v.boolean(), true),
  plane_frame_2d: v.optional(v.boolean(), false),
});

/** v2.0.0 schema v2: elementary load-case definitions with ψ families. */
export const LoadCaseDefSchema = v.object({
  id: v.pipe(v.number(), v.integer()),
  code: v.string(),
  category: v.picklist([
    "Permanent",
    "Variable",
    "Wind",
    "Snow",
    "Temperature",
    "Accidental",
    "Acceleration",
  ]),
  psi0: v.optional(v.number(), 1.0),
  psi1: v.optional(v.number(), 0.0),
  psi2: v.optional(v.number(), 0.0),
  include_self_weight: v.optional(v.boolean(), false),
});

/** v2.0.0 schema v2: member groups + storey levels. */
export const GroupSchema = v.object({
  id: v.pipe(v.number(), v.integer()),
  name: v.string(),
  beam_ids: v.array(v.pipe(v.number(), v.integer())),
});

export const LevelSchema = v.object({
  id: v.pipe(v.number(), v.integer()),
  elevation: v.number(),
  name: v.optional(v.string()),
});

export const StructureSchema = v.object({
  nodes: v.array(NodeSchema),
  beams: v.array(BeamSchema),
  supports: v.array(SupportSchema),
  loads: v.array(LoadSchema),
  sections: v.record(v.string(), v.any()),
  materials: v.record(v.string(), v.any()),
  self_weight_enabled: v.optional(v.boolean(), true),
  settings: v.optional(SettingsSchema),
  load_cases: v.optional(v.array(LoadCaseDefSchema)),
  groups: v.optional(v.array(GroupSchema)),
  levels: v.optional(v.array(LevelSchema)),
  /** M15 Part 2: legacy `.rdm` files load unchanged (all optional). */
  surfaces: v.optional(v.array(SurfaceSchema), []),
  /** M11: custom/composite sections survive rehydration (typed elsewhere). */
  custom_sections: v.optional(v.array(v.any()), []),
  surface_loads: v.optional(v.array(SurfaceLoadSchema), []),
  line_supports: v.optional(
    v.array(
      v.object({
        id: v.pipe(v.number(), v.integer()),
        surface_id: v.pipe(v.number(), v.integer()),
        edge: v.tuple([v.pipe(v.number(), v.integer()), v.pipe(v.number(), v.integer())]),
        stiffness_per_m: v.tuple([
          v.number(),
          v.number(),
          v.number(),
          v.number(),
          v.number(),
          v.number(),
        ]),
      }),
    ),
    [],
  ),
});

export const ProjectFileSchema = v.object({
  version: v.pipe(v.number(), v.integer()),
  name: v.string(),
  structure: StructureSchema,
});

/**
 * M22-audit R3 — the persisted envelope (`{version: 1, saved_at, project}`).
 * `projectStore.normalizePersisted` validates rehydrated payloads through
 * this schema instead of a raw `as ProjectData` cast, so a malformed
 * persisted project (short `locked_dofs`, dangling refs, missing
 * `structure`) is rejected to `null` (fresh state) instead of crashing the
 * store mid-rehydration. Unknown keys (e.g. `custom_sections`) pass through
 * — the store returns the original raw object on success, so no fields are
 * lost.
 */
export const PersistedEnvelopeSchema = v.object({
  version: v.literal(1),
  saved_at: v.number(),
  project: ProjectFileSchema,
});

export type ProjectFileInput = v.InferInput<typeof ProjectFileSchema>;
