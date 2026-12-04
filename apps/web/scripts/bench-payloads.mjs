/**
 * bench-payloads.mjs — deterministic real-world payloads for the
 * Valibot-vs-ArkType schema benchmark (Session 50).
 *
 * The payloads mirror the actual production data crossing each validated
 * boundary: serialized `.rdm` project files (small portal frame + 200-member
 * hall), the persisted `{version: 1, saved_at, project}` envelope, TanStack
 * Router search-param objects for the four `_studio` search schemas, the
 * WASM bridge DTOs (CalcTrace graph, G9 violations, handle summary) and the
 * `POST /api/beta-telemetry` strict bodies.
 *
 * Every builder is pure/deterministic so runs are comparable.
 */

const DIR = { x: 0, y: 0, z: -1 };
const BOOLS6 = () => [true, false, false, false, false, false];

/** Realistic sections/materials records (valibot `v.record(v.string(), v.any())`). */
function sectionRecord() {
  return {
    IPE200: {
      kind: "IProfile",
      h: 0.2,
      b: 0.1,
      tw: 0.0056,
      tf: 0.0085,
      A: 4.254e-3,
      Iy: 1.943e-5,
      Iz: 2.27e-6,
      It: 1.5e-7,
      Iw: 5.3e-11,
      Av: 1.5e-3,
    },
    HEA200: {
      kind: "IProfile",
      h: 0.19,
      b: 0.2,
      tw: 0.0065,
      tf: 0.01,
      A: 5.383e-3,
      Iy: 3.525e-5,
      Iz: 1.34e-5,
      It: 2.9e-7,
      Iw: 1.1e-10,
      Av: 3.4e-3,
    },
    TIMBER_60x160: {
      kind: "Rect",
      h: 0.16,
      b: 0.06,
      A: 9.6e-3,
      Iy: 2.048e-5,
      Iz: 2.88e-6,
      It: 3.2e-7,
      Iw: 0,
    },
  };
}

function materialRecord() {
  return {
    S355: { E: 2.1e11, nu: 0.3, fy: 3.55e8, fu: 4.7e8, rho: 7850, G: 8.08e10, alpha_t: 1.2e-5 },
    C25_30: { E: 3.05e10, nu: 0.2, fck: 2.5e7, rho: 2500, G: 1.27e10 },
    GL24h: { E: 1.15e10, nu: 0.42, fmk: 2.4e7, rho: 420, G: 4.5e9 },
  };
}

/**
 * Small single-bay portal frame — the cold-start `demoProject()` shape
 * (11 nodes, 14 beams, 4 supports, every load kind represented).
 */
export function smallPortalFrame() {
  const nodes = [
    [0, 0, 0],
    [6, 0, 0],
    [12, 0, 0],
    [0, 6, 0],
    [6, 6, 0],
    [12, 6, 0],
    [3, 6, 0],
    [9, 6, 0],
    [3, 3, 3],
    [9, 3, 3],
    [6, 6, 4],
  ].map(([x, y, z], id) => ({ id, x, y, z }));
  const beamPairs = [
    [0, 3],
    [1, 4],
    [2, 5],
    [3, 4],
    [4, 5],
    [3, 6],
    [6, 4],
    [4, 7],
    [7, 5],
    [3, 8],
    [8, 9],
    [9, 5],
    [6, 10],
    [10, 7],
  ];
  const beams = beamPairs.map(([n1, n2], id) => ({
    id,
    n1,
    n2,
    section_id: id % 2 === 0 ? "IPE200" : "HEA200",
    material_id: "S355",
    roll_angle_rad: 0,
    releases_start: [false, false, false, false, false, false],
    releases_end: [false, false, false, false, false, false],
    k_buckling_y: 1,
    k_buckling_z: 1,
    behavior: "Standard",
  }));
  const supports = [
    {
      node_id: 0,
      locked_dofs: [true, true, true, true, true, false],
      spring_stiffness: [0, 0, 0, 0, 0, 0],
      settlement: [0, 0, 0, 0, 0, 0],
    },
    {
      node_id: 2,
      locked_dofs: [true, true, true, false, false, false],
      spring_stiffness: [0, 0, 0, 0, 0, 0],
      settlement: [0, 0, 0, 0, 0, 0],
    },
    {
      node_id: 3,
      locked_dofs: BOOLS6(),
      spring_stiffness: [0, 0, 0, 0, 0, 0],
      settlement: [0, 0, 0, 0, 0, 0],
    },
    {
      node_id: 5,
      locked_dofs: [true, true, false, false, false, false],
      spring_stiffness: [0, 0, 0, 0, 0, 0],
      settlement: [0, 0, 0, 0, 0, 0],
    },
  ];
  const forces = (fx, fz) => ({ fx, fy: 0, fz, mx: 0, my: 0, mz: 0 });
  const loads = [
    { case: "Permanent", kind: "Nodal", node_id: 10, forces: forces(0, -5e4) },
    { case: "Variable", kind: "Nodal", node_id: 8, forces: forces(1e3, -2e4) },
    { case: "Permanent", kind: "Uniform", beam_id: 3, q_start: 8e3, q_end: 8e3, direction: DIR },
    { case: "Variable", kind: "Uniform", beam_id: 4, q_start: 5e3, q_end: 5e3, direction: DIR },
    { case: "Snow", kind: "Uniform", beam_id: 5, q_start: 3e3, q_end: 3e3, direction: DIR },
    {
      case: "Wind",
      kind: "Trapezoid",
      beam_id: 0,
      q_start: 1.2e3,
      q_end: 3e3,
      direction: { x: 1, y: 0, z: 0 },
      a_start: null,
      a_end: null,
      local_axes: null,
    },
    {
      case: "Wind",
      kind: "Trapezoid",
      beam_id: 2,
      q_start: 2e3,
      q_end: 800,
      direction: { x: -1, y: 0, z: 0 },
      a_start: 0.2,
      a_end: 0.8,
      local_axes: null,
    },
    {
      case: "Variable",
      kind: "PointOnSpan",
      beam_id: 6,
      position_ratio: 0.5,
      forces: forces(0, -1.5e4),
    },
    {
      case: "Permanent",
      kind: "PointOnSpan",
      beam_id: 7,
      position_ratio: 0.25,
      forces: forces(0, -9e3),
    },
    { case: "Permanent", kind: "Thermal", beam_id: 8, dt: 25, dt_y: 0, dt_z: 0 },
    { case: "Acceleration", kind: "AccelerationField", ax_g: 0.35, ay_g: 0, az_g: -1 },
  ];
  const surfaces = [
    {
      id: 0,
      polygon: [
        [0, 0, 0],
        [6, 0, 0],
        [6, 6, 0],
        [0, 6, 0],
      ],
      holes: [
        [
          [2, 2, 0],
          [4, 2, 0],
          [4, 4, 0],
          [2, 4, 0],
        ],
      ],
      thickness: 0.2,
      material_id: "C25_30",
      local_axis: [1, 0, 0],
      mesh_size: 0.5,
      diaphragm: true,
    },
  ];
  const surface_loads = [
    { id: 0, surface_id: 0, load_case: "G", kind: { tag: "UniformPressure", p: 5e3 } },
    { id: 1, surface_id: 0, load_case: "S", kind: { tag: "UniformGlobalZ", q: 2.5e3 } },
  ];
  return {
    version: 2,
    name: "Portique EC3 démo",
    structure: {
      nodes,
      beams,
      supports,
      loads,
      sections: sectionRecord(),
      materials: materialRecord(),
      self_weight_enabled: true,
      settings: {
        national_annex: "FR",
        combination_method: "Eq610",
        p_delta: false,
        shear_deformation: true,
        plane_frame_2d: false,
      },
      load_cases: [
        {
          id: 0,
          code: "G",
          category: "Permanent",
          psi0: 1,
          psi1: 1,
          psi2: 1,
          include_self_weight: true,
        },
        {
          id: 1,
          code: "Q",
          category: "Variable",
          psi0: 0.7,
          psi1: 0.5,
          psi2: 0.3,
          include_self_weight: false,
        },
        {
          id: 2,
          code: "S",
          category: "Snow",
          psi0: 0.5,
          psi1: 0.2,
          psi2: 0,
          include_self_weight: false,
        },
        {
          id: 3,
          code: "W",
          category: "Wind",
          psi0: 0.6,
          psi1: 0.2,
          psi2: 0,
          include_self_weight: false,
        },
        {
          id: 4,
          code: "A",
          category: "Acceleration",
          psi0: 1,
          psi1: 0,
          psi2: 0,
          include_self_weight: false,
        },
      ],
      groups: [
        { id: 0, name: "Poteaux", beam_ids: [0, 1, 2] },
        { id: 1, name: "Traverses", beam_ids: [3, 4, 5] },
      ],
      levels: [
        { id: 0, elevation: 0, name: "R+0" },
        { id: 1, elevation: 6, name: "R+1" },
      ],
      surfaces,
      custom_sections: [],
      surface_loads,
      line_supports: [
        { id: 0, surface_id: 0, edge: [0, 1], stiffness_per_m: [0, 0, 1e8, 0, 0, 0] },
      ],
    },
  };
}

/**
 * 200-member single-storey hall (10×10 m bays, 2 spans × 10 columns) —
 * ~130 nodes, 200 beams, 30 supports, ~180 loads, 4 surfaces.
 */
export function hall200() {
  const _bays = 10;
  const nodes = [];
  const beams = [];
  const supports = [];
  const loads = [];
  // Two 10×10 grid planes (z=0 columns, z=6 roof), 6 nodes per row.
  const gridX = Array.from({ length: 6 }, (_, i) => i * 10);
  const gridY = Array.from({ length: 6 }, (_, i) => i * 10);
  let id = 0;
  const nodeId = new Map();
  for (const z of [0, 6]) {
    for (const y of gridY) {
      for (const x of gridX) {
        nodeId.set(`${x},${y},${z}`, id);
        nodes.push({ id, x, y, z });
        id += 1;
      }
    }
  }
  const beamsAtZ0 = [];
  for (const y of gridY) {
    for (let i = 0; i < gridX.length - 1; i++) {
      beamsAtZ0.push([nodeId.get(`${gridX[i]},${y},0`), nodeId.get(`${gridX[i + 1]},${y},0`)]);
    }
  }
  for (const x of gridX) {
    for (let j = 0; j < gridY.length - 1; j++) {
      beamsAtZ0.push([nodeId.get(`${x},${gridY[j]},0`), nodeId.get(`${x},${gridY[j + 1]},0`)]);
    }
  }
  const roofBeams = [];
  for (const y of gridY) {
    for (let i = 0; i < gridX.length - 1; i++) {
      roofBeams.push([nodeId.get(`${gridX[i]},${y},6`), nodeId.get(`${gridX[i + 1]},${y},6`)]);
    }
  }
  for (const x of gridX) {
    for (let j = 0; j < gridY.length - 1; j++) {
      roofBeams.push([nodeId.get(`${x},${gridY[j]},6`), nodeId.get(`${x},${gridY[j + 1]},6`)]);
    }
  }
  const columns = [];
  for (const y of gridY) {
    for (const x of gridX) {
      columns.push([nodeId.get(`${x},${y},0`), nodeId.get(`${x},${y},6`)]);
    }
  }
  const all = [...columns, ...beamsAtZ0, ...roofBeams].slice(0, 200);
  for (const [n1, n2] of all) {
    beams.push({
      id: beams.length,
      n1,
      n2,
      section_id: beams.length % 3 === 0 ? "HEA200" : beams.length % 3 === 1 ? "IPE200" : "IPE200",
      material_id: beams.length % 7 === 0 ? "S355" : "S355",
      roll_angle_rad: 0,
      releases_start: [false, false, false, false, false, false],
      releases_end: [false, false, false, false, false, false],
      k_buckling_y: 1,
      k_buckling_z: 1,
      behavior: beams.length % 11 === 0 ? "TensionOnly" : "Standard",
    });
  }
  for (const n of nodes) {
    if (n.z === 0 && (n.x === 0 || n.x === 50) && (n.y === 0 || n.y === 50)) {
      supports.push({
        node_id: n.id,
        locked_dofs: BOOLS6(),
        spring_stiffness: [0, 0, 0, 0, 0, 0],
        settlement: [0, 0, 0, 0, 0, 0],
      });
    } else if (n.z === 0 && n.x % 20 === 0 && n.y % 20 === 0) {
      supports.push({
        node_id: n.id,
        locked_dofs: [true, true, true, false, false, false],
        spring_stiffness: [0, 0, 2e7, 0, 0, 0],
        settlement: [0, 0, 0, 0, 0, 0],
      });
    }
  }
  const roofBeamIds = beams.filter((_, i) => i >= 36 + 60).map((b) => b.id);
  for (const bid of roofBeamIds) {
    loads.push({
      case: "Permanent",
      kind: "Uniform",
      beam_id: bid,
      q_start: 8e3,
      q_end: 8e3,
      direction: DIR,
    });
    if (bid % 2 === 0)
      loads.push({
        case: "Variable",
        kind: "Uniform",
        beam_id: bid,
        q_start: 5e3,
        q_end: 5e3,
        direction: DIR,
      });
    if (bid % 4 === 0)
      loads.push({
        case: "Snow",
        kind: "Trapezoid",
        beam_id: bid,
        q_start: 2e3,
        q_end: 3.5e3,
        direction: DIR,
        a_start: null,
        a_end: null,
        local_axes: null,
      });
  }
  for (const s of supports) {
    loads.push({
      case: "Variable",
      kind: "Nodal",
      node_id: s.node_id,
      forces: { fx: 0, fy: 0, fz: -2e4, mx: 0, my: 0, mz: 0 },
    });
  }
  loads.push({ case: "Permanent", kind: "Thermal", beam_id: 0, dt: 20, dt_y: 0, dt_z: 0 });
  loads.push({ case: "Acceleration", kind: "AccelerationField", ax_g: 0.3, ay_g: 0.3, az_g: -1 });
  const surfaces = [];
  for (let q = 0; q < 4; q++) {
    const x0 = (q % 2) * 25;
    const y0 = Math.floor(q / 2) * 25;
    surfaces.push({
      id: q,
      polygon: [
        [x0, y0, 6],
        [x0 + 25, y0, 6],
        [x0 + 25, y0 + 25, 6],
        [x0, y0 + 25, 6],
      ],
      holes: [],
      thickness: 0.18,
      material_id: "C25_30",
      local_axis: null,
      mesh_size: 1,
      diaphragm: true,
    });
  }
  const surface_loads = surfaces.map((s, i) => ({
    id: i,
    surface_id: s.id,
    load_case: i % 2 === 0 ? "G" : "S",
    kind: i % 2 === 0 ? { tag: "UniformPressure", p: 4.5e3 } : { tag: "UniformGlobalZ", q: 3e3 },
  }));
  return {
    version: 2,
    name: "Hall 200 barres — métropole",
    structure: {
      nodes,
      beams,
      supports,
      loads,
      sections: sectionRecord(),
      materials: materialRecord(),
      self_weight_enabled: true,
      settings: {
        national_annex: "FR",
        combination_method: "Eq610ab",
        p_delta: true,
        shear_deformation: true,
        plane_frame_2d: false,
      },
      load_cases: [
        {
          id: 0,
          code: "G",
          category: "Permanent",
          psi0: 1,
          psi1: 1,
          psi2: 1,
          include_self_weight: true,
        },
        {
          id: 1,
          code: "Q",
          category: "Variable",
          psi0: 0.7,
          psi1: 0.5,
          psi2: 0.3,
          include_self_weight: false,
        },
        {
          id: 2,
          code: "S",
          category: "Snow",
          psi0: 0.5,
          psi1: 0.2,
          psi2: 0,
          include_self_weight: false,
        },
        {
          id: 3,
          code: "W",
          category: "Wind",
          psi0: 0.6,
          psi1: 0.2,
          psi2: 0,
          include_self_weight: false,
        },
        {
          id: 4,
          code: "A",
          category: "Acceleration",
          psi0: 1,
          psi1: 0,
          psi2: 0,
          include_self_weight: false,
        },
      ],
      groups: Array.from({ length: 8 }, (_, g) => ({
        id: g,
        name: `Famille ${g}`,
        beam_ids: beams.filter((b) => b.id % 8 === g).map((b) => b.id),
      })),
      levels: [
        { id: 0, elevation: 0, name: "Dalle" },
        { id: 1, elevation: 6, name: "Toiture" },
      ],
      surfaces,
      custom_sections: [],
      surface_loads,
      line_supports: [],
    },
  };
}

export function persistedEnvelope(project) {
  return { version: 1, saved_at: 1_733_300_000_000, project };
}

/** Malformed `.rdm` payloads the schemas must REJECT (each one checked). */
export function invalidProjects() {
  const base = smallPortalFrame();
  const clone = () => JSON.parse(JSON.stringify(base));
  const shortDofs = clone();
  shortDofs.structure.supports[0].locked_dofs = [true, true, true, true, true]; // 5 ≠ 6
  const badKind = clone();
  badKind.structure.loads[0].kind = "Unicorn";
  const missingStructure = clone();
  delete missingStructure.structure;
  const fracId = clone();
  fracId.structure.nodes[3].id = 3.5;
  const badRatio = clone();
  badRatio.structure.loads[7].position_ratio = 1.5;
  const badBehavior = clone();
  badBehavior.structure.beams[0].behavior = "Weird";
  const badCoords = clone();
  badCoords.structure.nodes[0].x = "origin";
  const shortPolygon = clone();
  shortPolygon.structure.surfaces[0].polygon = [
    [0, 0],
    [6, 0],
    [6, 6],
  ];
  const badAnnex = clone();
  badAnnex.structure.settings.national_annex = "XX";
  const badVersion = clone();
  badVersion.version = 1.5;
  return [
    shortDofs,
    badKind,
    missingStructure,
    fracId,
    badRatio,
    badBehavior,
    badCoords,
    shortPolygon,
    badAnnex,
    badVersion,
  ];
}

export function invalidEnvelopes() {
  const env = persistedEnvelope(smallPortalFrame());
  const wrongVersion = { ...env, version: 2 };
  const missingProject = { version: 1, saved_at: 1 };
  const badSavedAt = { ...env, saved_at: "now" };
  return [wrongVersion, missingProject, badSavedAt];
}

const BASE_VALID = {
  p: "U2FsdGVkX1+bGx6eA%3D%3D",
  template: "portal-frame",
  beam: 3,
  node: 7,
  view: "face-xz",
  render: "wireframe",
  snap: 50,
  layers: "nblsL",
  cutBeam: 2,
  cut: 0.5,
  lang: "fr",
};

const BASE_INVALID = {
  p: "x".repeat(130_000),
  template: "bogus",
  beam: "zzz",
  node: -4,
  view: "hack",
  render: "photoreal",
  snap: 30,
  layers: "XX",
  cutBeam: 3.5,
  cut: 2,
  lang: "de",
};

export const searchPayloads = () => ({
  baseValid: BASE_VALID,
  baseInvalid: BASE_INVALID,
  geometryValid: { ...BASE_VALID, family: "IPE", tab: "nodes", dock: 1 },
  geometryInvalid: { ...BASE_INVALID, family: "WIDE", tab: "loads", dock: 5 },
  loadsValid: { ...BASE_VALID, case: "Wind", loadTab: "nodal" },
  loadsInvalid: { ...BASE_INVALID, case: "Fire", loadTab: "walls" },
  resultsValid: {
    ...BASE_VALID,
    combo: "ELU-1",
    scale: "auto",
    sls: 250,
    diagrams: 1,
    modal: "optim",
  },
  resultsInvalid: {
    ...BASE_INVALID,
    combo: "x".repeat(41),
    scale: "huge",
    sls: 999,
    diagrams: 3,
    modal: "secret",
  },
});

/** CalcTrace graph DTO as the worker emits it after `handle_solve`. */
export function traceGraphDto() {
  const kinds = ["input", "value", "formula", "clause", "check"];
  const node = (i) => {
    const kind = kinds[i % 5];
    const base = { kind, id: `n${i}`, key: `kpi.${i}` };
    if (kind === "input") {
      return {
        ...base,
        label: `Grandeur ${i}`,
        value: i * 1.25,
        unit: "kN",
        source: {
          pack: "eurocode-en1993",
          version: "1.4.0",
          annex: "FR",
          hash: "a1b2c3",
          draft: false,
        },
      };
    }
    if (kind === "value") {
      return {
        ...base,
        label: `Valeur ${i}`,
        value: i * 0.9,
        unit: "kN",
        origin: i % 2 === 0 ? "EN 1993-1-1 §6.2.5" : null,
      };
    }
    if (kind === "formula") {
      return {
        ...base,
        latex: `M_{Rd,${i}} = W_{pl} \\cdot f_y`,
        substituted: `M_Rd,${i} = 1.30e5 × 3.55e8`,
        result: `${4.6 + i * 0.1}e4`,
        operands: ["W_pl", "f_y"],
        clause: "EN 1993-1-1 §6.2.5",
      };
    }
    if (kind === "clause") {
      return {
        ...base,
        reference: `EN 1993-1-1 §6.${i}`,
        title: "Résistance en flexion",
        source: {
          pack: "eurocode-en1993",
          version: "1.4.0",
          annex: null,
          hash: null,
          draft: false,
        },
      };
    }
    return {
      ...base,
      label: `Vérif ${i}`,
      eta: 0.62 + i * 0.01,
      limit: 1,
      unit: "—",
      passed: i % 4 !== 0,
      formula: "eta = M_Ed / M_Rd",
      clause: "6.2.5(2)",
    };
  };
  const record = {};
  for (let i = 0; i < 40; i++) record[`n${i}`] = node(i);
  return {
    nodes: record,
    roots: ["n0", "n3", "n6"],
    meta: { model_hash: "deadbeef01", stamp: "2026-12-04T18:00:00Z" },
  };
}

export function g9Violations() {
  return Array.from({ length: 25 }, (_, i) => ({
    chapter: "Résistances EN 1993-1-1",
    block_index: i % 5,
    row: i % 3 === 0 ? null : i,
    column: i % 3 === 0 ? null : i * 2,
    reason: "Taux de travail 0.97 > 1.0",
  }));
}

export function invalidDtos() {
  const graph = traceGraphDto();
  const badKind = JSON.parse(JSON.stringify(graph));
  badKind.nodes.n0.kind = "mystery";
  const badRoot = JSON.parse(JSON.stringify(graph));
  badRoot.roots.push(42);
  const badViolation = g9Violations()[0];
  badViolation.chapter = 42;
  return [
    badKind,
    badRoot,
    { nodes: {}, roots: "none", meta: { model_hash: "x", stamp: "y" } },
    [badViolation],
    [{ chapter: "a", block_index: "0", row: 1, column: 1, reason: "r" }],
  ];
}

/** `POST /api/beta-telemetry` body with MAX_EVENTS_PER_REQUEST = 200 events. */
export function telemetryBody() {
  return {
    session_id: "0123456789abcdef0123456789abcdef",
    app_version: "3.4.0",
    user_agent_short: "Chrome 141 Win64",
    events: Array.from({ length: 200 }, (_, i) => ({
      ts: 1_733_300_000_000 + i * 250,
      kind: i % 2 === 0 ? "pick_probe" : "solve_telemetry",
      props: { beam: i % 3, stage: "geometry", ms: i * 3 },
    })),
    utm_source: "linkedin",
    utm_campaign: "pre-beta-bet-fr-2026",
  };
}

export function invalidTelemetryBodies() {
  const body = telemetryBody();
  const unknownKey = JSON.parse(JSON.stringify(body));
  unknownKey.mystery = true;
  const longUtm = JSON.parse(JSON.stringify(body));
  longUtm.utm_campaign = "c".repeat(129);
  const missingSession = JSON.parse(JSON.stringify(body));
  delete missingSession.session_id;
  const badFeedback = {
    ...body,
    feedback: { id: "f1", category: "bug", comment: "x", include_model: "yes" },
  };
  const badEvent = JSON.parse(JSON.stringify(body));
  badEvent.events[0] = { ts: "now", kind: 4 };
  return [unknownKey, longUtm, missingSession, badFeedback, badEvent];
}
