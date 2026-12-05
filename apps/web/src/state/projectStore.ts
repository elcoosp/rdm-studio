import { get as idbGet, set as idbSet } from "idb-keyval";
import { temporal } from "zundo";
import { create } from "zustand";
import { trackProductEvent } from "@/lib/productTelemetry";
import { recordModelKeyframe } from "@/lib/flightRecorder";
import { STEEL_GRADES, STEEL_GRADE_235JR } from "@/lib/catalogDefaults";
import {
  ENGINEERING_TEMPLATES,
  canonicalSupports,
  type TemplateSeed,
} from "@/lib/engineeringTemplates";
import { subdivideBeam as subdivideBeamModel } from "@/modeling/modelCleanup";
import * as v from "valibot";
import { i18n } from "@lingui/core";
import { msg } from "@lingui/core/macro";
import { toast } from "sonner";
import { PersistedEnvelopeSchema, ProjectFileSchema } from "@/schemas/project.schema";
import {
  addBeamPatch,
  addLoadPatch,
  addSupportPatch,
  deleteLoadPatch,
  deleteSupportPatch,
  emitStorePatch,
  moveNodePatch,
  resyncHandleAfterHistory,
  setMemberReleasesPatch,
  setMemberSectionPatch,
} from "@/wasmBridge/handlePatch";

/**
 * Model store (ARCHITECTURE.md section 5, `store.ts`): Zustand + Zundo
 * history + idb-keyval persistence. The stored shape mirrors the canonical
 * `.rdm` JSON exactly (snake_case, SI units) so the worker receives the
 * project file verbatim.
 */
export interface NodeData {
  id: number;
  x: number;
  y: number;
  z: number;
}

export interface BeamData {
  id: number;
  n1: number;
  n2: number;
  section_id: string;
  material_id: string;
  roll_angle_rad: number;
  releases_start: boolean[];
  releases_end: boolean[];
  k_buckling_y: number;
  k_buckling_z: number;
  /** v1.7.0: linear depth taper (scale at n2). */
  taper_end_scale?: number;
  /** v1.7.0: rigid end offsets along the axis (m). */
  end_offsets?: [number, number];
  /** v1.7.0: Standard | TensionOnly | CompressionOnly. */
  behavior?: "Standard" | "TensionOnly" | "CompressionOnly";
}

export interface SupportData {
  node_id: number;
  locked_dofs: boolean[];
  spring_stiffness: number[];
  /** v1.7.0: inclined support direction (global unit vector). */
  incline?: { x: number; y: number; z: number };
  /** v1.7.0: prescribed support settlement (m / rad). */
  settlement?: number[];
}

/**
 * M11.1 (mirrors `rdm_model::CompositeSectionDef`, strict SI): a persisted
 * built-up cross-section. Beams reference it through
 * `section_id === name`; the WASM bridge resolves the exact mechanical
 * properties into the section table before validation and solving.
 */
export interface CompositeElementData {
  kind:
    | { kind: "plate"; length: number; thickness: number }
    | { kind: "profile"; designation: string }
    | { kind: "chs"; diameter: number; thickness: number }
    | { kind: "rhs"; height: number; width: number; thickness: number };
  /** Centroid offset along the composite y axis (m). */
  dy: number;
  /** Centroid offset along the composite z axis (m). */
  dz: number;
  /** In-plane rotation about the element centroid (rad). */
  theta: number;
  /** Mirrors the element about its own local z axis before rotating. */
  mirror_y: boolean;
  /** Mirrors the element about its own local y axis before rotating. */
  mirror_z: boolean;
}

export interface CompositeSectionDefData {
  /** Unique section name (the `section_id` beams reference). */
  name: string;
  /** Steel grade driving the EN 1993-1-1 Table 5.2 classification. */
  grade: (typeof STEEL_GRADES)[number];
  elements: CompositeElementData[];
}

export interface GlobalForcesData {
  fx: number;
  fy: number;
  fz: number;
  mx: number;
  my: number;
  mz: number;
}

export type LoadData =
  | { case: LoadCaseId; kind: "Nodal"; node_id: number; forces: GlobalForcesData }
  | {
      case: LoadCaseId;
      kind: "PointOnSpan";
      beam_id: number;
      position_ratio: number;
      forces: GlobalForcesData;
    }
  | {
      case: LoadCaseId;
      kind: "Trapezoid";
      beam_id: number;
      q_start: number;
      q_end: number;
      direction: { x: number; y: number; z: number };
      a_start?: number | null;
      a_end?: number | null;
      local_axes?: {
        x: { x: number; y: number; z: number };
        y: { x: number; y: number; z: number };
        z: { x: number; y: number; z: number };
      } | null;
    }
  | {
      // v2.0.2: EN 1991 generators emit Uniform beam loads (snow / wind /
      // imposed) with q_start = q_end and a declared direction.
      case: LoadCaseId;
      kind: "Uniform";
      beam_id: number;
      q_start: number;
      q_end: number;
      direction: { x: number; y: number; z: number };
    }
  | {
      // v2.0.0 schema v2: thermal action (uniform ΔT + gradients, K).
      case: LoadCaseId;
      kind: "Thermal";
      beam_id: number;
      dt: number;
      dt_y?: number;
      dt_z?: number;
    }
  | {
      case: LoadCaseId;
      kind: "AccelerationField";
      ax_g: number;
      ay_g: number;
      az_g: number;
    };

export type LoadCaseId = "Permanent" | "Variable" | "Wind" | "Snow" | "Acceleration";

/** v1.7.0 schema-v2 solver / standard settings. */
export interface ModelSettingsData {
  national_annex: "FR" | "BE" | "DE" | "UK" | "EN";
  combination_method: "Eq610" | "Eq610ab";
  shear_deformation: boolean;
  plane_frame_2d: boolean;
  p_delta?: boolean;
}

/** M15 Part 2: surface (slab / wall) definition — polygon on a level plane. */
export interface SurfaceData {
  id: number;
  /** Polygon vertices in global XYZ (m) — CCW, closed implicitly. */
  polygon: [number, number, number][];
  /** Optional holes (inner polygons). */
  holes: [number, number, number][][];
  /** Constant thickness (m). */
  thickness: number;
  /** Material id (steel grade or concrete class). */
  material_id: string;
  /** Optional local axis for orthotropic materials. */
  local_axis?: [number, number, number] | null;
  /** Target mesh size (m) — quad-dominant conforming mesh. */
  mesh_size?: number | null;
  /** Diaphragm flag for rigid floor behavior. */
  diaphragm: boolean;
  /** Surface load case id (Permanent | Variable | Wind | Snow | Acceleration). */
  load_case?: LoadCaseId;
  /** Uniform pressure (N/m², positive = downward -Z). */
  pressure?: number;
  /** Assigned surface_id for result grouping (auto = index + 1). */
  surface_id?: number;
}

export interface ProjectData {
  version: number;
  name: string;
  structure: {
    nodes: NodeData[];
    beams: BeamData[];
    supports: SupportData[];
    loads: LoadData[];
    sections: Record<string, unknown>;
    materials: Record<string, unknown>;
    self_weight_enabled: boolean;
    /** v1.7.0 schema v2: settings / load cases / groups / levels. */
    settings?: ModelSettingsData;
    load_cases?: {
      id: number;
      code: string;
      category: string;
      psi0: number;
      psi1: number;
      psi2: number;
      include_self_weight: boolean;
    }[];
    groups?: { id: number; name: string; beam_ids: number[] }[];
    levels?: { id: number; elevation: number; name?: string }[];
    /** M11.1: user-authored built-up cross-sections (schema v2). */
    custom_sections?: CompositeSectionDefData[];
    /** M15 Part 2: surfaces (slabs / walls). */
    surfaces?: SurfaceData[];
    /**
     * M22.33/M22.34 — fabrication meta (NF EN 1090-2 execution class `EXC1`
     * …`EXC4` + ISO 12944-5 corrosivity `C1`…`CX`), captured by the Charpente
     * workbench and consumed by the note's fabrication chapter. Optional:
     * absent until the user sets it (no hardcoded default).
     */
    fabrication?: { exc_class: string; corrosivity_class: string };
    /**
     * M22.32/M22.34 — user-supplied cost pack (off by default; the engine
     * never invents €/kg). Captured by the Charpente workbench and consumed
     * by the optimiser's cost objective.
     */
    cost_pack?: {
      steel_cost_per_kg: number;
      connection_costs: { connection_type: string; unit_cost: number }[];
    };
  };
}

/**
 * v2.1.0 URL-first refactor: the SINGLE selection (`nodeId` / `beamId`)
 * lives in the URL (`?node=` / `?beam=`, read through `useSelectedIds()`)
 * and is NOT mirrored here. This store keeps only the multi-beam batch
 * selection (shift-click) which is a transient editing affordance.
 */
export interface BatchSelection {
  /** Multi-beam selection (v1.4.0 batch inspector). */
  selectedBeamIds: number[];
}

interface ProjectState {
  project: ProjectData;
  batch: BatchSelection;
  /**
   * M22-audit R3: the last IndexedDB write failure message, surfaced instead
   * of `.catch(() => undefined)` silent data loss. `null` = the last write
   * succeeded (or no write has been attempted). UI surfaces this as a toast.
   */
  persistenceError: string | null;
  clearPersistenceError: () => void;
  setName: (name: string) => void;
  /** v1.7.0: updates the solver/standard settings (schema v2). */
  updateSettings: (patch: Partial<ModelSettingsData>) => void;
  addNode: (x: number, y: number, z: number) => number;
  moveNode: (id: number, x: number, y: number, z: number) => void;
  removeNode: (id: number) => void;
  addBeam: (n1: number, n2: number, sectionId: string, materialId: string) => number;
  removeBeam: (id: number) => void;
  /** Patches one member (section, releases, roll angle, buckling lengths). */
  updateBeam: (id: number, patch: Partial<BeamData>) => void;
  /**
   * Batch member patch (v1.1.0 bug 9: multi-select editor) — every id in
   * `ids` receives the same partial patch.
   */
  batchUpdateBeams: (ids: number[], patch: Partial<BeamData>) => void;
  /**
   * Distributed / span load on one member (v1.1.0 bug 9). `Trapezoid`
   * covers uniform (`qStart === qEnd`) and linearly varying loads in N/m
   * along `direction`; `PointOnSpan` places a concentrated load
   * (`GlobalForcesData`) at `positionRatio` in [0, 1].
   */
  /**
   * Global acceleration field (v1.3.0): dimensionless g multiples solved
   * analytically as `q = ρ·A·g·(ax, ay, az)` body force in Rust.
   */
  addAccelerationField: (input: {
    loadCase: LoadCaseId;
    axG: number;
    ayG: number;
    azG: number;
  }) => void;
  addBeamSpanLoad: (input: {
    beamId: number;
    loadCase: LoadCaseId;
    kind: "Trapezoid" | "PointOnSpan";
    qStart?: number;
    qEnd?: number;
    direction?: { x: number; y: number; z: number };
    forces?: GlobalForcesData;
    positionRatio?: number;
  }) => void;
  toggleBeamSelection: (id: number) => void;
  selectAllBeams: () => void;
  /** M22.34 — replaces the batch selection with the given beam ids (charpente family batch-select). */
  setBeamSelection: (ids: number[]) => void;
  invertBeamSelection: () => void;
  clearBeamSelection: () => void;
  setSupport: (nodeId: number, lockedDofs: boolean[]) => void;
  /**
   * v1.6.0: elastic spring stiffnesses `[kx..krz]` (N/m, N·m/rad) of one
   * support — wired to `Support.spring_stiffness` in Step 2.
   */
  setSupportSprings: (nodeId: number, springs: number[]) => void;
  /**
   * v2.1.0 (M10.2, RDM 7): prescribed support displacements
   * `[Δux..Δrz]` (m, rad) applied on the locked DOFs of one support —
   * wired to `Support.settlement` in Step 2.
   */
  setSupportSettlement: (nodeId: number, settlement: number[]) => void;
  /**
   * M10.5: replaces the custom elementary load-case table
   * (`LoadCaseDef[]`, schema v2) — Step 3 "Cas de charges" manager.
   */
  setLoadCases: (
    cases: {
      id: number;
      code: string;
      category: string;
      psi0: number;
      psi1: number;
      psi2: number;
      include_self_weight: boolean;
    }[],
  ) => void;
  /**
   * M11.1: persists (or replaces by name) a composite section definition
   * on the model state and optionally assigns it to the given beams — the
   * WASM solver then resolves the section natively.
   */
  upsertCompositeSection: (def: CompositeSectionDefData, beamIds?: number[]) => Promise<void>;
  /** M11.1: removes one composite section definition from the model. */
  removeCompositeSection: (name: string) => void;
  /**
   * M12.3: creates (or renames by id) a named member group over the given
   * beam ids (`Poteaux`, `Traverses`, `Diagonales`, ...).
   */
  upsertMemberGroup: (name: string, beamIds: number[], groupId?: number) => void;
  /**
   * M22.34 — sets the charpente fabrication meta (NF EN 1090-2 execution
   * class + ISO 12944-5 corrosivity class) and the user-supplied cost pack
   * (off by default; the engine never invents €/kg). Either field may be
   * omitted to keep the existing value.
   */
  setCharpenteMeta: (meta: {
    fabrication?: { exc_class: string; corrosivity_class: string };
    cost_pack?: {
      steel_cost_per_kg: number;
      connection_costs: { connection_type: string; unit_cost: number }[];
    };
  }) => void;
  /** M12.3: removes one member group by id. */
  removeMemberGroup: (groupId: number) => void;
  /** M12.3: replaces the storey level table (elevations Z in m). */
  setLevels: (levels: { id: number; elevation: number; name?: string }[]) => void;
  /**
   * M12.4: persists a user-defined material into `structure.materials`
   * (strict SI: E/G in Pa, rho kg/m³, fy/fu Pa) and optionally assigns it
   * to the given beams.
   */
  upsertCustomMaterial: (
    name: string,
    properties: { e: number; g: number; nu: number; rho: number; fy: number; fu: number },
    beamIds?: number[],
  ) => void;
  /**
   * M12.4: sets the inclined-roller direction of one support from the
   * deck angle α (deg) — unit normal `(sin α, 0, cos α)`.
   */
  setSupportIncline: (nodeId: number, angleDeg: number) => void;
  /** v1.6.0: removes the support on one node (Step 2 `×` button). */
  removeSupport: (nodeId: number) => void;
  /** Removes every support (v1.3.0 "Tout supprimer", undoable upstream). */
  clearSupports: () => void;
  addNodalLoad: (
    nodeId: number,
    fz: number,
    loadCase: LoadCaseId,
    fx?: number,
    fy?: number,
    moments?: { mx: number; my: number; mz: number },
  ) => void;
  /**
   * v1.6.0: splits one member into `N` equal collinear segments with
   * intermediate nodes, preserving section, material, roll angle and
   * `k_buckling` (Step 1 `Subdiviser en N tronçons`); undoable via zundo.
   */
  subdivideBeam: (beamId: number, segments: number) => void;
  /** Replaces the whole load list (v1.3.0: "Vider les charges" undo). */
  replaceLoads: (loads: LoadData[]) => void;
  removeLoad: (index: number) => void;
  toggleSelfWeight: () => void;
  /** M15 Part 2: adds a surface (slab / wall) to the model. */
  addSurface: (surface: Omit<SurfaceData, "id">) => number;
  /** M15 Part 2: updates a surface (thickness, material, mesh, pressure). */
  updateSurface: (id: number, patch: Partial<SurfaceData>) => void;
  /** M15 Part 2: removes a surface from the model. */
  removeSurface: (id: number) => void;
  /** M15 Part 2: clears all surfaces (undoable). */
  clearSurfaces: () => void;
  loadProject: (project: ProjectData) => void;
  resetDemo: () => void;
}

/** Beam member factory (dense 1-based ids, full releases off). */
function member(
  id: number,
  n1: number,
  n2: number,
  sectionId = "IPE 200",
  materialId = STEEL_GRADE_235JR,
): BeamData {
  return {
    id,
    n1,
    n2,
    section_id: sectionId,
    material_id: materialId,
    roll_angle_rad: 0,
    releases_start: [false, false, false, false, false, false],
    releases_end: [false, false, false, false, false, false],
    k_buckling_y: 1,
    k_buckling_z: 1,
  };
}

function point(id: number, x: number, y: number, z: number): NodeData {
  return { id, x, y, z };
}

/**
 * Converts an `ENGINEERING_TEMPLATES` seed into a loadable project —
 * the same mapping the gallery uses (v2.3.0): explicit seed supports
 * win over the canonical ground restraints (naval cradle, lifting
 * beam), the `AccelerationField` load rides through verbatim, and
 * nodal loads keep their horizontal (fx / fy) components.
 */
function projectFromTemplateSeed(seed: TemplateSeed): ProjectData {
  return {
    version: 1,
    name: seed.name,
    structure: {
      nodes: seed.nodes,
      beams: seed.beams.map((beam) => ({
        ...beam,
        roll_angle_rad: 0,
        releases_start: [false, false, false, false, false, false],
        releases_end: [false, false, false, false, false, false],
        k_buckling_y: 1,
        k_buckling_z: 1,
      })),
      supports: (seed.supports ?? canonicalSupports(seed)).map((sup) => ({
        ...sup,
        spring_stiffness: [0, 0, 0, 0, 0, 0] as number[],
      })),
      loads: seed.loads.map((load) =>
        load.kind === "AccelerationField"
          ? {
              case: load.case,
              kind: "AccelerationField" as const,
              ax_g: load.ax_g,
              ay_g: load.ay_g,
              az_g: load.az_g,
            }
          : {
              case: load.case,
              kind: load.kind,
              beam_id: load.beam_id ?? 0,
              node_id: load.node_id ?? 0,
              position_ratio: load.position_ratio ?? 0.5,
              q_start: load.q_start ?? 0,
              q_end: load.q_end ?? 0,
              forces: {
                fx: load.fx ?? 0,
                fy: load.fy ?? 0,
                fz: load.fz ?? 0,
                mx: 0,
                my: 0,
                mz: 0,
              },
              direction: load.direction ?? { x: 0, y: 0, z: -1 },
            },
      ),
      sections: {},
      materials: {},
      self_weight_enabled: false,
    },
  };
}

/**
 * Canonical English `?template=` slugs → legacy quick-start kind
 * (`portal-frame` is the 18 m portal, `warren-truss` the 24 m Warren,
 * `continuous-beam` the 3-span beam, `cantilever` the jib).
 */
const CANONICAL_QUICK_START: Record<string, "warren" | "portique" | "potence" | "travees"> = {
  "portal-frame": "portique",
  "warren-truss": "warren",
  "continuous-beam": "travees",
  cantilever: "potence",
};

/**
 * English `?template=` slugs for the gallery engineering templates
 * (the `TemplateSlug` picklist values with no French id of their own).
 */
const ENGLISH_TEMPLATE_SLUGS: Record<string, string> = {
  "pitched-portal": "portique-2-versants",
  "pratt-truss": "treillis-pratt",
  "howe-truss": "treillis-howe",
  "braced-frame": "ossature-r2",
  "cantilever-canopy": "auvent-porte-a-faux",
  "pedestrian-bridge": "passerelle-pietonne",
  "glulam-beam": "poutre-gl24h",
  "offshore-skid": "naval-cradle",
  "simply-supported-beam": "poutre-isostatique",
  "continuous-beam-3-spans": "poutre-continue-3-travees",
};

/**
 * The one-click quick-start templates of the Step 1 empty state
 * (mockups tape_1): Warren truss, portal frame, cantilever and a
 * 3-span continuous beam — plus the naval & lifting flagships
 * (v2.3.0) and every `ENGINEERING_TEMPLATES` id, all reachable from
 * `?template=<slug>`.
 */
export function quickStartProject(kind: QuickStartKind): ProjectData {
  const normalized = CANONICAL_QUICK_START[kind] ?? kind;
  if (normalized === "warren") {
    // Treillis Warren 24 m: 4 bays × 6 m, bottom chord z = 0, top chord
    // z = 3 m — the same geometry as the gallery parametric Warren
    // (`buildTemplate("warren")`). v2.3.0: the old layout spanned 12 m
    // (4 m bays) despite the "24 m" title. Supports mirror the
    // parametric Warren (encastre + Tz roller) so the Rx rigid mode is
    // restrained and the model solves out of the box.
    const nodes = [
      point(1, 0, 0, 0),
      point(2, 6, 0, 0),
      point(3, 12, 0, 0),
      point(4, 18, 0, 0),
      point(5, 24, 0, 0),
      point(6, 3, 0, 3),
      point(7, 9, 0, 3),
      point(8, 15, 0, 3),
      point(9, 21, 0, 3),
    ];
    const beams = [
      member(1, 1, 6),
      member(2, 6, 2),
      member(3, 2, 7),
      member(4, 7, 3),
      member(5, 3, 8),
      member(6, 8, 4),
      member(7, 4, 9),
      member(8, 9, 5),
      member(9, 6, 7),
      member(10, 7, 8),
      member(11, 8, 9),
    ];
    return {
      version: 1,
      name: "Treillis Warren 24 m",
      structure: {
        nodes,
        beams,
        supports: [
          {
            node_id: 1,
            locked_dofs: [true, true, true, true, true, true],
            spring_stiffness: [0, 0, 0, 0, 0, 0],
          },
          {
            node_id: 5,
            locked_dofs: [false, false, true, false, false, false],
            spring_stiffness: [0, 0, 0, 0, 0, 0],
          },
        ],
        loads: [],
        sections: {},
        materials: {},
        self_weight_enabled: false,
      },
    };
  }
  if (normalized === "portique") {
    // Portique 18 m: two 5 m columns + an 18 m? -> standard 18 m portal.
    const nodes = [point(1, 0, 0, 0), point(2, 0, 0, 5), point(3, 18, 0, 5), point(4, 18, 0, 0)];
    return {
      version: 1,
      name: "Portique 18 m",
      structure: {
        nodes,
        beams: [member(1, 1, 2, "HEA 200"), member(2, 2, 3, "IPE 300"), member(3, 3, 4, "HEA 200")],
        supports: [
          {
            node_id: 1,
            locked_dofs: [true, true, true, true, false, false],
            spring_stiffness: [0, 0, 0, 0, 0, 0],
          },
          {
            node_id: 4,
            locked_dofs: [false, true, true, false, false, false],
            spring_stiffness: [0, 0, 0, 0, 0, 0],
          },
        ],
        // v2.3.0: realistic roof load (-12 kN/m on the IPE 300 rafter)
        // so Step 4 shows non-zero moments, deflections and EC3 rates
        // with zero manual setup.
        loads: [
          {
            case: "Permanent",
            kind: "Trapezoid",
            beam_id: 2,
            q_start: -12000,
            q_end: -12000,
            direction: { x: 0, y: 0, z: -1 },
          },
        ],
        sections: {},
        materials: {},
        self_weight_enabled: false,
      },
    };
  }
  if (normalized === "potence") {
    // Potence HEA 200: 6 m cantilever + tie.
    const nodes = [point(1, 0, 0, 0), point(2, 6, 0, 0), point(3, 0, 0, 4)];
    return {
      version: 1,
      name: "Potence HEA 200",
      structure: {
        nodes,
        beams: [member(1, 1, 2, "HEA 200"), member(2, 2, 3, "IPE 140")],
        supports: [
          {
            node_id: 1,
            locked_dofs: [true, true, true, true, true, true],
            spring_stiffness: [0, 0, 0, 0, 0, 0],
          },
          {
            node_id: 3,
            locked_dofs: [false, true, true, false, false, false],
            spring_stiffness: [0, 0, 0, 0, 0, 0],
          },
        ],
        loads: [],
        sections: {},
        materials: {},
        self_weight_enabled: false,
      },
    };
  }
  // v2.3.0: naval & lifting flagships + every ENGINEERING_TEMPLATES id
  // (plus the English template slugs) resolve through the seed table —
  // anything else falls through to the 3-span beam below.
  const templateId = ENGLISH_TEMPLATE_SLUGS[normalized] ?? normalized;
  const seed = ENGINEERING_TEMPLATES.find((t) => t.id === templateId);
  if (seed !== undefined) {
    return projectFromTemplateSeed(seed);
  }
  // Poutre 3 travées: 12 m, 3 × 4 m spans, continuous.
  // v2.1.1: node 1 also locks Rx (torsion) — a 3D 6-DOF model without ANY
  // Rx restraint can rotate about the global X axis and the solver
  // (rightly) rejects it as a mechanism.
  const nodes = [0, 4, 8, 12].map((x, i) => point(i + 1, x, 0, 0));
  return {
    version: 1,
    name: "Poutre 3 travées",
    structure: {
      nodes,
      beams: [member(1, 1, 2), member(2, 2, 3), member(3, 3, 4)],
      supports: [
        {
          node_id: 1,
          locked_dofs: [true, true, true, true, false, false],
          spring_stiffness: [0, 0, 0, 0, 0, 0],
        },
        {
          node_id: 2,
          locked_dofs: [false, true, true, false, false, false],
          spring_stiffness: [0, 0, 0, 0, 0, 0],
        },
        {
          node_id: 3,
          locked_dofs: [false, true, true, false, false, false],
          spring_stiffness: [0, 0, 0, 0, 0, 0],
        },
        {
          node_id: 4,
          locked_dofs: [false, true, true, false, false, false],
          spring_stiffness: [0, 0, 0, 0, 0, 0],
        },
      ],
      loads: [],
      sections: {},
      materials: {},
      self_weight_enabled: false,
    },
  };
}

/**
 * v2.3.0: every `?template=` slug the studio resolves — the 4 legacy
 * French kinds, the canonical English slugs, the naval & lifting
 * flagships, the English gallery slugs and every
 * `ENGINEERING_TEMPLATES` id.
 */
export type QuickStartKind =
  | "warren"
  | "portique"
  | "potence"
  | "travees"
  | "portal-frame"
  | "warren-truss"
  | "continuous-beam"
  | "cantilever"
  | "naval-cradle"
  | "lifting-beam"
  | "workshop-jib"
  | "pitched-portal"
  | "pratt-truss"
  | "howe-truss"
  | "braced-frame"
  | "cantilever-canopy"
  | "pedestrian-bridge"
  | "glulam-beam"
  | "offshore-skid"
  | "composite-beam"
  | "poutre-isostatique"
  | "poutre-continue-3-travees"
  | "portique-simple"
  | "portique-2-versants"
  | "treillis-warren-24"
  | "treillis-pratt"
  | "treillis-howe"
  | "potence-encastree"
  | "ossature-r2"
  | "auvent-porte-a-faux"
  | "passerelle-pietonne"
  | "poutre-gl24h";

/** Canonical demo model: simply supported IPE 200 beam, 4 m, 10 kN midspan. */
export function demoProject(): ProjectData {
  return {
    version: 1,
    name: "Poutre démo",
    structure: {
      nodes: [
        { id: 1, x: 0, y: 0, z: 0 },
        { id: 2, x: 2, y: 0, z: 0 },
        { id: 3, x: 4, y: 0, z: 0 },
      ],
      beams: [
        {
          id: 1,
          n1: 1,
          n2: 2,
          section_id: "IPE 200",
          material_id: STEEL_GRADE_235JR,
          roll_angle_rad: 0,
          releases_start: [false, false, false, false, false, false],
          releases_end: [false, false, false, false, false, false],
          k_buckling_y: 1,
          k_buckling_z: 1,
        },
        {
          id: 2,
          n1: 2,
          n2: 3,
          section_id: "IPE 200",
          material_id: STEEL_GRADE_235JR,
          roll_angle_rad: 0,
          releases_start: [false, false, false, false, false, false],
          releases_end: [false, false, false, false, false, false],
          k_buckling_y: 1,
          k_buckling_z: 1,
        },
      ],
      supports: [
        {
          node_id: 1,
          locked_dofs: [true, true, true, true, false, false],
          spring_stiffness: [0, 0, 0, 0, 0, 0],
        },
        {
          node_id: 3,
          locked_dofs: [false, true, true, false, false, false],
          spring_stiffness: [0, 0, 0, 0, 0, 0],
        },
      ],
      loads: [
        {
          case: "Variable",
          kind: "PointOnSpan",
          beam_id: 1,
          position_ratio: 0.5,
          forces: { fx: 0, fy: 0, fz: -10000, mx: 0, my: 0, mz: 0 },
        },
      ],
      sections: {},
      materials: {},
      self_weight_enabled: true,
      surfaces: [],
    },
  };
}

const IDB_KEY = "rdm-studio-project";

export const useProjectStore = create<ProjectState>()(
  temporal(
    (set, get) => ({
      project: demoProject(),
      batch: { selectedBeamIds: [] },
      persistenceError: null,
      clearPersistenceError: () => set({ persistenceError: null }),
      setName: (name) => set((st) => ({ project: { ...st.project, name } })),
      updateSettings: (patch) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              settings: {
                national_annex: "FR",
                combination_method: "Eq610",
                shear_deformation: true,
                plane_frame_2d: false,
                ...st.project.structure.settings,
                ...patch,
              } as ModelSettingsData,
            },
          },
        })),
      addNode: (x, y, z) => {
        const id = get().project.structure.nodes.reduce((m, n) => Math.max(m, n.id), 0) + 1;
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              nodes: [...st.project.structure.nodes, { id, x, y, z }],
            },
          },
        }));
        return id;
      },
      moveNode: (id, x, y, z) => {
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              nodes: st.project.structure.nodes.map((n) => (n.id === id ? { ...n, x, y, z } : n)),
            },
          },
        }));
        // M19.11: the same edit mirrors into the worker-owned handle as a
        // typed reversible geometry patch (fire-and-forget — the store
        // stays the rendering source of truth; ≥ 30 updates/s drag rate).
        void emitStorePatch(moveNodePatch(id, [x, y, z]));
      },
      removeNode: (id) => {
        void emitStorePatch({ DeleteNode: { node_id: id } });
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              nodes: st.project.structure.nodes.filter((n) => n.id !== id),
              beams: st.project.structure.beams.filter((b) => b.n1 !== id && b.n2 !== id),
              supports: st.project.structure.supports.filter((s) => s.node_id !== id),
              loads: st.project.structure.loads.filter(
                (l) => l.kind !== "Nodal" || l.node_id !== id,
              ),
            },
          },
        }));
      },
      addBeam: (n1, n2, sectionId, materialId) => {
        const id = get().project.structure.beams.reduce((m, b) => Math.max(m, b.id), 0) + 1;
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              beams: [
                ...st.project.structure.beams,
                {
                  id,
                  n1,
                  n2,
                  section_id: sectionId,
                  material_id: materialId,
                  roll_angle_rad: 0,
                  releases_start: [false, false, false, false, false, false],
                  releases_end: [false, false, false, false, false, false],
                  k_buckling_y: 1,
                  k_buckling_z: 1,
                },
              ],
            },
          },
        }));
        // M19.11: mirror the canonical beam record into the engine handle
        // (read back post-commit so the patch is exactly the stored shape).
        const beamRecord = get().project.structure.beams.find((b) => b.id === id);
        if (beamRecord) {
          void emitStorePatch(addBeamPatch(beamRecord as unknown as Record<string, unknown>));
        }
        return id;
      },
      updateBeam: (id, patch) => {
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              beams: st.project.structure.beams.map((b) => (b.id === id ? { ...b, ...patch } : b)),
            },
          },
        }));
        // M19.11: mirror the merged member record — a section/material or
        // end-release edit rides the exact `SetMemberSection` /
        // `SetMemberReleases` vocabulary.
        const beam = get().project.structure.beams.find((b) => b.id === id);
        if (beam) {
          if (
            typeof patch.releases_start !== "undefined" ||
            typeof patch.releases_end !== "undefined"
          ) {
            void emitStorePatch(setMemberReleasesPatch(id, beam.releases_start, beam.releases_end));
          }
          if (typeof patch.section_id !== "undefined") {
            void emitStorePatch(setMemberSectionPatch(id, beam.section_id));
          }
        }
      },
      batchUpdateBeams: (ids, patch) =>
        set((st) => {
          const selected = new Set(ids);
          return {
            project: {
              ...st.project,
              structure: {
                ...st.project.structure,
                beams: st.project.structure.beams.map((b) =>
                  selected.has(b.id) ? { ...b, ...patch } : b,
                ),
              },
            },
          };
        }),
      addAccelerationField: (input) =>
        set((st) => {
          // Replace any existing field: one acceleration state per project.
          const loads = st.project.structure.loads.filter((l) => l.kind !== "AccelerationField");
          return {
            project: {
              ...st.project,
              structure: {
                ...st.project.structure,
                loads: [
                  ...loads,
                  {
                    case: input.loadCase,
                    kind: "AccelerationField",
                    ax_g: input.axG,
                    ay_g: input.ayG,
                    az_g: input.azG,
                  },
                ],
              },
            },
          };
        }),
      addBeamSpanLoad: (input) =>
        set((st) => {
          const load: LoadData =
            input.kind === "Trapezoid"
              ? {
                  case: input.loadCase,
                  kind: "Trapezoid",
                  beam_id: input.beamId,
                  q_start: input.qStart ?? 0,
                  q_end: input.qEnd ?? input.qStart ?? 0,
                  direction: input.direction ?? { x: 0, y: 0, z: -1 },
                }
              : {
                  case: input.loadCase,
                  kind: "PointOnSpan",
                  beam_id: input.beamId,
                  position_ratio: input.positionRatio ?? 0.5,
                  forces: input.forces ?? { fx: 0, fy: 0, fz: 0, mx: 0, my: 0, mz: 0 },
                };
          return {
            project: {
              ...st.project,
              structure: {
                ...st.project.structure,
                loads: [...st.project.structure.loads, load],
              },
            },
          };
        }),
      removeBeam: (id) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              beams: st.project.structure.beams.filter((b) => b.id !== id),
            },
          },
        })),
      /** Shift+Click / batch inspector multi-select (v1.4.0). */
      toggleBeamSelection: (id) =>
        set((st) => {
          const ids = st.batch.selectedBeamIds.includes(id)
            ? st.batch.selectedBeamIds.filter((b) => b !== id)
            : [...st.batch.selectedBeamIds, id];
          return { batch: { selectedBeamIds: ids } };
        }),
      selectAllBeams: () =>
        set((st) => ({
          batch: { selectedBeamIds: st.project.structure.beams.map((b) => b.id) },
        })),
      // M22.34: charpente family batch-select — replace the batch with a family's ids.
      setBeamSelection: (ids) => set(() => ({ batch: { selectedBeamIds: ids } })),
      invertBeamSelection: () =>
        set((st) => ({
          batch: {
            selectedBeamIds: st.project.structure.beams
              .map((b) => b.id)
              .filter((id) => !st.batch.selectedBeamIds.includes(id)),
          },
        })),
      clearBeamSelection: () => set((st) => ({ batch: { ...st.batch, selectedBeamIds: [] } })),
      clearSupports: () =>
        set((st) => ({
          project: {
            ...st.project,
            structure: { ...st.project.structure, supports: [] },
          },
        })),
      setSupport: (nodeId, lockedDofs) => {
        // M19.11: a support edit is DeleteSupport + AddSupport in the
        // patch vocabulary (one support per node).
        const previous = get().project.structure.supports.find((s) => s.node_id === nodeId);
        if (previous) {
          void emitStorePatch(deleteSupportPatch(nodeId));
        }
        set((st) => {
          const others = st.project.structure.supports.filter((s) => s.node_id !== nodeId);
          const existing = st.project.structure.supports.find((s) => s.node_id === nodeId);
          return {
            project: {
              ...st.project,
              structure: {
                ...st.project.structure,
                supports: [
                  ...others,
                  {
                    node_id: nodeId,
                    locked_dofs: lockedDofs,
                    spring_stiffness: existing?.spring_stiffness ?? [0, 0, 0, 0, 0, 0],
                    settlement: existing?.settlement ?? [0, 0, 0, 0, 0, 0],
                  },
                ],
              },
            },
          };
        });
        const support = get().project.structure.supports.find((s) => s.node_id === nodeId);
        if (support) {
          void emitStorePatch(addSupportPatch(support as unknown as Record<string, unknown>));
        }
      },
      setSupportSprings: (nodeId, springs) =>
        set((st) => {
          const others = st.project.structure.supports.filter((s) => s.node_id !== nodeId);
          const existing = st.project.structure.supports.find((s) => s.node_id === nodeId);
          const normalized = [0, 0, 0, 0, 0, 0].map(
            (fallback, i) => springs[i] ?? existing?.spring_stiffness[i] ?? fallback,
          );
          return {
            project: {
              ...st.project,
              structure: {
                ...st.project.structure,
                supports: [
                  ...others,
                  {
                    node_id: nodeId,
                    locked_dofs: existing?.locked_dofs ?? [
                      false,
                      false,
                      false,
                      false,
                      false,
                      false,
                    ],
                    spring_stiffness: normalized,
                    settlement: existing?.settlement ?? [0, 0, 0, 0, 0, 0],
                  },
                ],
              },
            },
          };
        }),
      // v2.1.0 (M10.2, RDM 7): prescribed displacements `[Δux..Δrz]`
      // (m, rad) applied on the locked DOFs of one support.
      setSupportSettlement: (nodeId, settlement) =>
        set((st) => {
          const others = st.project.structure.supports.filter((s) => s.node_id !== nodeId);
          const existing = st.project.structure.supports.find((s) => s.node_id === nodeId);
          const normalized = [0, 0, 0, 0, 0, 0].map(
            (fallback, i) => settlement[i] ?? existing?.settlement?.[i] ?? fallback,
          );
          return {
            project: {
              ...st.project,
              structure: {
                ...st.project.structure,
                supports: [
                  ...others,
                  {
                    node_id: nodeId,
                    locked_dofs: existing?.locked_dofs ?? [
                      false,
                      false,
                      false,
                      false,
                      false,
                      false,
                    ],
                    spring_stiffness: existing?.spring_stiffness ?? [0, 0, 0, 0, 0, 0],
                    settlement: normalized,
                  },
                ],
              },
            },
          };
        }),
      removeSupport: (nodeId) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              supports: st.project.structure.supports.filter((s) => s.node_id !== nodeId),
            },
          },
        })),
      // M10.5: replaces the elementary load-case table (Step 3 manager).
      setLoadCases: (cases) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              load_cases: cases,
            },
          },
        })),
      upsertCompositeSection: async (def, beamIds) => {
        let nextProject: ProjectData | undefined;
        set((st) => {
          const others = (st.project.structure.custom_sections ?? []).filter(
            (d) => d.name !== def.name,
          );
          const selected = new Set(beamIds ?? []);
          nextProject = {
            ...st.project,
            structure: {
              ...st.project.structure,
              custom_sections: [...others, def],
              beams: st.project.structure.beams.map((b) =>
                selected.has(b.id) ? { ...b, section_id: def.name } : b,
              ),
            },
          };
          return { project: nextProject };
        });
        if (nextProject !== undefined) {
          await idbSet(IDB_KEY, nextProject);
        }
      },
      removeCompositeSection: (name) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              custom_sections: (st.project.structure.custom_sections ?? []).filter(
                (d) => d.name !== name,
              ),
            },
          },
        })),
      // M12.3: named member groups over the batch selection.
      upsertMemberGroup: (name, beamIds, groupId) =>
        set((st) => {
          const groups = st.project.structure.groups ?? [];
          const id = groupId ?? groups.reduce((m, g) => Math.max(m, g.id), 0) + 1;
          const nextGroups = groups.some((g) => g.id === id)
            ? groups.map((g) => (g.id === id ? { id, name, beam_ids: beamIds } : g))
            : [...groups, { id, name, beam_ids: beamIds }];
          return {
            project: {
              ...st.project,
              structure: {
                ...st.project.structure,
                groups: nextGroups,
              },
            },
          };
        }),
      // M22.34: charpente fabrication + cost-pack meta (no hardcoded defaults).
      setCharpenteMeta: (meta) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              ...(meta.fabrication !== undefined ? { fabrication: meta.fabrication } : {}),
              ...(meta.cost_pack !== undefined ? { cost_pack: meta.cost_pack } : {}),
            },
          },
        })),
      removeMemberGroup: (groupId) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              groups: (st.project.structure.groups ?? []).filter((g) => g.id !== groupId),
            },
          },
        })),
      // M12.3: storey level table (elevations Z in m).
      setLevels: (levels) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: { ...st.project.structure, levels },
          },
        })),
      // M12.4: user-defined material persisted in `structure.materials`.
      upsertCustomMaterial: (name, properties, beamIds) =>
        set((st) => {
          const selected = new Set(beamIds ?? []);
          return {
            project: {
              ...st.project,
              structure: {
                ...st.project.structure,
                materials: {
                  ...st.project.structure.materials,
                  [name]: properties,
                },
                beams: st.project.structure.beams.map((b) =>
                  selected.has(b.id) ? { ...b, material_id: name } : b,
                ),
              },
            },
          };
        }),
      // M12.4: inclined roller direction from the deck angle α (deg) —
      // the unit normal (sin α, 0, cos α) consumed by `Support.incline`.
      setSupportIncline: (nodeId, angleDeg) =>
        set((st) => {
          const alpha = (angleDeg * Math.PI) / 180;
          const incline = { x: Math.sin(alpha), y: 0, z: Math.cos(alpha) };
          const exists = st.project.structure.supports.some((s) => s.node_id === nodeId);
          const supports = exists
            ? st.project.structure.supports.map((s) =>
                s.node_id === nodeId ? { ...s, incline } : s,
              )
            : [
                ...st.project.structure.supports,
                {
                  node_id: nodeId,
                  locked_dofs: [false, false, true, false, false, false],
                  spring_stiffness: [0, 0, 0, 0, 0, 0],
                  incline,
                },
              ];
          return {
            project: { ...st.project, structure: { ...st.project.structure, supports } },
          };
        }),
      replaceLoads: (loads) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: { ...st.project.structure, loads },
          },
        })),
      addNodalLoad: (nodeId, fz, loadCase, fx = 0, fy = 0, moments) => {
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              loads: [
                ...st.project.structure.loads,
                {
                  case: loadCase,
                  kind: "Nodal",
                  node_id: nodeId,
                  forces: {
                    fx,
                    fy,
                    fz,
                    mx: moments?.mx ?? 0,
                    my: moments?.my ?? 0,
                    mz: moments?.mz ?? 0,
                  },
                },
              ],
            },
          },
        }));
        // M19.11: the load edit rides the exact `AddLoad` patch (the
        // handle allocates the arena id — M19.08 load-id monotonicity).
        const load = get().project.structure.loads[get().project.structure.loads.length - 1];
        if (load) {
          void emitStorePatch(addLoadPatch(load as unknown as Record<string, unknown>));
        }
      },
      subdivideBeam: (beamId, segments) =>
        set((st) => {
          // M9.2 (Ossatures §3.8.13): the pure `modelCleanup` transform
          // owns the geometry — N equal tronçons (2–50), outer releases
          // preserved, interior junctions rigid, loads remapped.
          const result = subdivideBeamModel(st.project, beamId, segments);
          if (result.project === st.project) {
            return st;
          }
          return { project: result.project };
        }),
      removeLoad: (index) => {
        // M19.11: loads are append-only in the store, so the store index
        // IS the handle's arena id (`DeleteLoad`).
        void emitStorePatch(deleteLoadPatch(index));
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              loads: st.project.structure.loads.filter((_, i) => i !== index),
            },
          },
        }));
      },
      toggleSelfWeight: () =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              self_weight_enabled: !st.project.structure.self_weight_enabled,
            },
          },
        })),
      /** M15 Part 2: adds a surface (slab / wall) to the model. */
      addSurface: (surface) => {
        let newId = 0;
        set((st) => {
          newId = (st.project.structure.surfaces ?? []).reduce((m, s) => Math.max(m, s.id), 0) + 1;
          return {
            project: {
              ...st.project,
              structure: {
                ...st.project.structure,
                surfaces: [...(st.project.structure.surfaces ?? []), { ...surface, id: newId }],
              },
            },
          };
        });
        return newId;
      },
      /** M15 Part 2: updates a surface (thickness, material, mesh, pressure). */
      updateSurface: (id, patch) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              surfaces: (st.project.structure.surfaces ?? []).map((s) =>
                s.id === id ? { ...s, ...patch } : s,
              ),
            },
          },
        })),
      /** M15 Part 2: removes a surface from the model. */
      removeSurface: (id) =>
        set((st) => ({
          project: {
            ...st.project,
            structure: {
              ...st.project.structure,
              surfaces: (st.project.structure.surfaces ?? []).filter((s) => s.id !== id),
            },
          },
        })),
      /** M15 Part 2: clears all surfaces (undoable). */
      clearSurfaces: () =>
        set((st) => ({
          project: {
            ...st.project,
            structure: { ...st.project.structure, surfaces: [] },
          },
        })),
      loadProject: (project) => {
        // M24: every full-project load lands a keyframe on the flight-
        // recorder timeline (instant timeline scrubbing without replaying
        // from t = 0). The canonical model hash arrives with the handle
        // open (`setRecorderModelHash`) — an empty hash here is expected.
        const normalized: ProjectData = {
          ...project,
          structure: {
            ...project.structure,
            nodes: project.structure.nodes ?? [],
            beams: project.structure.beams ?? [],
            supports: project.structure.supports ?? [],
            loads: project.structure.loads ?? [],
            sections: project.structure.sections ?? {},
            materials: project.structure.materials ?? {},
            load_cases: project.structure.load_cases ?? [],
            groups: project.structure.groups ?? [],
            levels: project.structure.levels ?? [],
            custom_sections: project.structure.custom_sections ?? [],
            surfaces: project.structure.surfaces ?? [],
          },
        };
        set({ project: normalized });
        recordModelKeyframe("load_project", normalized, "");
      },
      resetDemo: () => {
        const demo = demoProject();
        set({ project: demo });
        recordModelKeyframe("reset_demo", demo, "");
      },
    }),
    {
      limit: 50,
      partialize: (st) => ({ project: st.project }),
    },
  ),
);

export function nextNodeId(project: ProjectData): number {
  return project.structure.nodes.reduce((m, n) => Math.max(m, n.id), 0) + 1;
}

// --- idb-keyval persistence (debounced) --------------------------------
let persistTimer: ReturnType<typeof setTimeout> | undefined;

/**
 * M14.0 (M12.3 full-suite race): every persisted copy carries a monotonic
 * `saved_at` stamp. The `/results?modal=optim` full navigation fires
 * `pagehide` while the debounced IndexedDB write may still be in flight —
 * and in the parallel Playwright suite a PREVIOUS page's late IDB commit
 * can even land after the current page's. `rehydrateProject` therefore
 * reads BOTH stores and loads whichever stamp is newer instead of
 * trusting IDB unconditionally.
 */
interface PersistedEnvelope {
  version: 1;
  saved_at: number;
  project: ProjectData;
}

let lastSavedAt = 0;

function nowStamp(): number {
  lastSavedAt = Math.max(Date.now(), lastSavedAt + 1);
  return lastSavedAt;
}

/**
 * M22-audit R3 (Part 4): surfaces an IndexedDB write failure instead of the
 * `.catch(() => undefined)` silent data-loss pattern. The error is recorded
 * on the store (`persistenceError`), logged so a CI/E2E failure is
 * observable, AND raised as a user-facing `toast.warning` (sonner) so the
 * data loss is visible — not swallowed.
 */
function reportPersistError(reason: unknown): void {
  const message = reason instanceof Error ? reason.message : String(reason);
  // eslint-disable-next-line no-console
  console.warn(`[projectStore] persistence write failed: ${message}`);
  useProjectStore.setState({ persistenceError: message });
  toast.warning(i18n._(msg`Échec d'enregistrement du projet : ${message}`));
}

function envelope(project: ProjectData): PersistedEnvelope {
  return { version: 1, saved_at: nowStamp(), project };
}

/** Rehydrates a persisted payload into a typed `PersistedEnvelope`.
 *
 * M22-audit R3 (Part 4): rehydration is validated through the canonical
 * `project.schema.ts` (`PersistedEnvelopeSchema` / `ProjectFileSchema`) and
 * returns the valibot-PARSED output (not a raw `as ProjectData` cast), so a
 * malformed persisted project (short `locked_dofs`, dangling refs, missing
 * `structure`) is rejected to `null` (fresh state) instead of crashing the
 * store mid-rehydration. Unknown keys (e.g. `custom_sections`) pass through
 * valibot's object passthrough into the parsed output, so no fields are
 * lost. A legacy raw project (pre-M14.0, no envelope) is migrated explicitly
 * to the v1 envelope shape.
 */
function normalizePersisted(raw: unknown): PersistedEnvelope | null {
  if (raw === null || typeof raw !== "object") {
    return null;
  }
  const envelopeParse = v.safeParse(PersistedEnvelopeSchema, raw);
  if (envelopeParse.success) {
    return envelopeParse.output;
  }
  // Explicit versioned migration: a legacy raw project (pre-M14.0, no
  // envelope) is validated as a bare `ProjectFile` and migrated to the v1
  // envelope shape (`saved_at: 0` — the original stamp is unknown).
  const projectParse = v.safeParse(ProjectFileSchema, raw);
  if (projectParse.success) {
    return { version: 1, saved_at: 0, project: projectParse.output };
  }
  return null;
}

useProjectStore.subscribe((state) => {
  // M12.3: the localStorage mirror is written SYNCHRONOUSLY on every change
  // so a navigation inside the 300 ms debounce window (member-group E2E)
  // always finds the latest model; IndexedDB follows on the debounce.
  snapshotToLocalStorage();
  if (persistTimer !== undefined) {
    clearTimeout(persistTimer);
  }
  persistTimer = setTimeout(() => {
    idbSet(IDB_KEY, envelope(state.project)).catch(reportPersistError);
  }, 300);
});

/** M12.3: synchronous localStorage mirror of the persisted project — the
 * `/results?modal=optim` flow navigates inside the 300 ms debounce window
 * (member-group E2E) and the IndexedDB write issued during `pagehide` may
 * not complete before the page unloads; localStorage is synchronous. */
const LS_SNAPSHOT_KEY = "rdm-studio-project-snapshot";

function snapshotToLocalStorage(): void {
  try {
    const project = useProjectStore.getState().project;
    window.localStorage.setItem(LS_SNAPSHOT_KEY, JSON.stringify(envelope(project)));
  } catch {
    // Quota errors are non-fatal: idb-keyval remains the primary store.
  }
}

/** M12.3: flush the pending persist immediately (IDB + sync LS mirror). */
function flushPersist(): void {
  if (persistTimer !== undefined) {
    clearTimeout(persistTimer);
    persistTimer = undefined;
  }
  snapshotToLocalStorage();
  idbSet(IDB_KEY, envelope(useProjectStore.getState().project)).catch(reportPersistError);
}
if (typeof window !== "undefined") {
  window.addEventListener("pagehide", flushPersist);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") {
      flushPersist();
    }
  });
}

/** Undo/Redo over the model history (zundo temporal). */
export function undoModel(): void {
  useProjectStore.temporal.getState().undo();
  // M19.11: re-sync the engine-side handle with the restored snapshot —
  // the zundo walk restores the store; the handle mirror re-opens on the
  // canonical project (exact, idempotent).
  void resyncHandleAfterHistory(JSON.stringify(useProjectStore.getState().project));
  const count = useProjectStore.getState().batch.selectedBeamIds.length;
  void trackProductEvent("undo_burst", { count });
}

export function redoModel(): void {
  useProjectStore.temporal.getState().redo();
  // M19.11: same handle re-sync as the undo path (exact mirror parity).
  void resyncHandleAfterHistory(JSON.stringify(useProjectStore.getState().project));
}

/** Reads a legacy-or-envelope IDB entry, `null` on any failure. */
async function readIdbEnvelope(): Promise<PersistedEnvelope | null> {
  try {
    const raw = (await idbGet(IDB_KEY)) as unknown;
    if (raw === undefined) {
      return null;
    }
    return normalizePersisted(raw);
  } catch {
    return null;
  }
}

/** Reads the localStorage snapshot, `null` when absent or corrupt. */
function readLsEnvelope(): PersistedEnvelope | null {
  try {
    const snapshot = window.localStorage.getItem(LS_SNAPSHOT_KEY);
    if (snapshot === null) {
      return null;
    }
    return normalizePersisted(JSON.parse(snapshot) as unknown);
  } catch {
    return null;
  }
}

/**
 * Rehydrates the last persisted project, if any.
 *
 * M14.0 (M12.3 full-suite race): the IDB entry can be STALE — the previous
 * page's debounced or `pagehide` write may not have committed before the
 * navigation, and in the parallel suite an older page's late commit can
 * even land after the current one. Both stores are read CONCURRENTLY and
 * the copy with the newest `saved_at` stamp wins (legacy un-stamped
 * entries lose against any stamped one).
 */
export async function rehydrateProject(): Promise<boolean> {
  const fromIdb = await readIdbEnvelope();
  const fromLs = readLsEnvelope();
  const newest = (() => {
    if (fromIdb === null) return fromLs;
    if (fromLs === null) return fromIdb;
    return fromLs.saved_at >= fromIdb.saved_at ? fromLs : fromIdb;
  })();
  if (newest === null) {
    recordModelKeyframe("init", useProjectStore.getState().project, "");
    return false;
  }
  useProjectStore.getState().loadProject(newest.project);
  // Backfill the losing store so both converge on the loaded copy.
  // IndexedDB may be unavailable (node env, private mode): the
  // synchronous LS mirror remains the source of truth.
  try {
    idbSet(IDB_KEY, newest).catch(reportPersistError);
  } catch {
    // IndexedDB unavailable: LS stays the store.
  }
  try {
    window.localStorage.setItem(LS_SNAPSHOT_KEY, JSON.stringify(newest));
  } catch {
    // Quota errors are non-fatal.
  }
  return true;
}
