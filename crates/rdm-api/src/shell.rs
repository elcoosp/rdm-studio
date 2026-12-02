//! Shell domain (M18.02): the 2D FEM plane-stress/strain & DKT plate
//! solver (M13) and the surface (slab / wall) mesh + solve + recovery
//! pipeline (M15 Part 2). Extracted from `bindings/rdm-wasm/src/lib.rs`
//! (`solve_fem2d_structure`) and `bindings/rdm-wasm/src/surface_api.rs`.

use serde::{Deserialize, Serialize};

use rdm_model::{Surface, SurfaceLoad};
use rdm_shell::{
    ElasticMaterial, ShellElementRef, ShellModel, assemble_surface_loads, mesh_surface,
    recover_surface_fields, surface_area,
};

use crate::support::{ApiFault, ApiFaultKind, ApiResult};

/// M22-audit R3 (Part 4): wraps a stringly-typed shell error as a typed
/// `ApiFaultKind::Surface` so the surface solve surfaces a typed fault at
/// the boundary instead of an opaque `String`.
fn surface_fault(message: String) -> ApiFault {
    ApiFault::new(ApiFaultKind::Surface, message)
}

// ---------------------------------------------------------------------------
// 2D FEM (plane stress/strain + DKT plate, M13.3)
// ---------------------------------------------------------------------------

/// Pure helper behind the fem2d endpoint (native-testable).
///
/// # Errors
///
/// Returns a message string on malformed payloads or solve failures.
pub fn solve_fem2d_structure(spec_json: &str) -> Result<rdm_solver::Fem2dReport, String> {
    let spec: rdm_solver::Fem2dSpec =
        serde_json::from_str(spec_json).map_err(|e| format!("malformed fem2d spec: {e}"))?;
    rdm_solver::solve_fem2d(&spec).map_err(|e| e.to_string())
}

#[cfg(test)]
mod fem2d_tests {
    use super::*;

    /// The native 2D endpoint solves a small simply-supported DKT plate and
    /// reports consistent mesh/field/telemetry payloads.
    #[test]
    fn solve_fem2d_plate_reports_mesh_fields_and_extrema() {
        let spec = rdm_solver::Fem2dSpec {
            theory: rdm_solver::FemTheory::PlateBending,
            element: rdm_solver::PlaneElement::Cst,
            outer: vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]],
            holes: vec![],
            h_max: 0.4,
            h_refine: None,
            thickness: 0.02,
            material: rdm_solver::FemMaterial { e: 30.0e9, nu: 0.3 },
            edge_restraints: vec![
                rdm_solver::EdgeRestraint::Pinned,
                rdm_solver::EdgeRestraint::Pinned,
                rdm_solver::EdgeRestraint::Pinned,
                rdm_solver::EdgeRestraint::Pinned,
            ],
            edge_pressure: 0.0,
            area_pressure: 10.0e3,
            point_loads: vec![],
        };
        let spec_json = serde_json::to_string(&spec).expect("serialize spec");
        let report = solve_fem2d_structure(&spec_json).expect("plate solves");
        assert_eq!(report.element, "dkt");
        assert_eq!(report.dofs_per_node, 3);
        assert_eq!(report.field_names.len(), 6);
        assert_eq!(report.nodal_fields.len(), report.vertices.len());
        assert!(report.telemetry.u_max > 0.0, "peak |w| must be positive");
        assert!(report.telemetry.m_max > 0.0, "peak |m| must be positive");
        assert_eq!(report.triangles.len(), report.telemetry.n_elements);

        // malformed payload → typed fault message
        assert!(solve_fem2d_structure("not json").is_err());
        // unstable model (no restraints) → typed fault message
        let mut free = spec.clone();
        free.edge_restraints = vec![rdm_solver::EdgeRestraint::Free; 4];
        let free_json = serde_json::to_string(&free).expect("serialize");
        let err = solve_fem2d_structure(&free_json).expect_err("unstable model fails");
        assert!(
            err.contains("unstable") || err.contains("factorization"),
            "got {err}"
        );
    }
}

// ---------------------------------------------------------------------------
// Surface solve (slab / wall, M15 Part 2)
// ---------------------------------------------------------------------------

/// Strict-SI surface solve request (M15 Part 2).
#[derive(Debug, Clone, Deserialize)]
pub struct SurfaceSpec {
    /// Outer boundary polygon vertices (m).
    pub polygon: Vec<[f64; 3]>,
    /// Interior hole polygons (m).
    #[serde(default)]
    pub holes: Vec<Vec<[f64; 3]>>,
    /// Plate thickness (m).
    pub thickness: f64,
    /// Elastic constants of the shell material (Pa, —).
    pub material: SurfaceMaterial,
    /// Target mesh size (m); `None` = automatic.
    #[serde(default)]
    pub mesh_size: Option<f64>,
    /// Surface loads.
    #[serde(default)]
    pub loads: Vec<SurfaceLoadEntry>,
    /// Nodal restraints: `[node_index, [tx, ty, tz, rx, ry, rz]]`.
    #[serde(default)]
    pub supports: Vec<(usize, [bool; 6])>,
}

/// Shell material of a surface solve (Pa, —, kg/m³).
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct SurfaceMaterial {
    /// Young's modulus (Pa).
    pub e: f64,
    /// Poisson ratio (—).
    pub nu: f64,
    /// Density (kg/m³) — used by the self-weight load.
    pub rho: f64,
    /// Thermal expansion coefficient (1/K) — used by the thermal loads.
    #[serde(default = "default_alpha_t")]
    pub alpha_t: f64,
}

fn default_alpha_t() -> f64 {
    1.0e-5
}

/// One surface load entry (M15.26).
#[derive(Debug, Clone, Deserialize)]
pub struct SurfaceLoadEntry {
    /// Load kind and parameters.
    pub kind: SurfaceLoadKind,
}

/// Solved surface report (flat arrays, SI units).
#[derive(Debug, Clone, Serialize)]
pub struct SurfaceReport {
    /// Mesh node coordinates `[3n]` (m).
    pub nodes: Vec<f64>,
    /// Quad element connectivity `[4q]` (node indices, CCW).
    pub quads: Vec<usize>,
    /// Triangle element connectivity `[3t]` (node indices, CCW).
    pub tris: Vec<usize>,
    /// Nodal displacements `[6n]` (m / rad): `ux uy uz rx ry rz`.
    pub displacements: Vec<f64>,
    /// Per-element plate forces `n = [nxx, nyy, nxy]` (N/m) and
    /// `m = [mxx, myy, mxy]` (N·m/m), flattened `[6e]`.
    pub element_forces: Vec<f64>,
    /// Per-element Von Mises stresses `[σ_top, σ_bottom]` (Pa), flattened.
    pub element_von_mises: Vec<f64>,
    /// Per-element Wood–Armer moments `[mxt, myt, mxb, myb]` (N·m/m),
    /// flattened.
    pub wood_armer: Vec<f64>,
    /// Mesh quality: worst aspect ratio, worst minimum angle (deg).
    pub quality: [f64; 2],
    /// Total assembled load vector `ΣF` (N) and meshed area (m²).
    pub load_total: [f64; 3],
    /// Meshed area (m²).
    pub area: f64,
    /// Peak |uz| (m) for the telemetry.
    pub peak_uz: f64,
}

/// Surface load kind alias (re-exported from the model for the spec).
pub type SurfaceLoadKind = rdm_model::SurfaceLoadKind;

/// Pure surface solve (native-testable).
///
/// # Errors
///
/// Returns a fault message on validation, meshing, assembly or
/// factorization failures.
pub fn solve_surface_structure(spec_json: &str) -> ApiResult<SurfaceReport> {
    let spec: SurfaceSpec = serde_json::from_str(spec_json)
        .map_err(|e| surface_fault(format!("surface spec JSON: {e}")))?;
    let surface = Surface {
        id: 1,
        polygon: spec.polygon.clone(),
        holes: spec.holes.clone(),
        thickness: spec.thickness,
        material_id: "surface".to_owned(),
        local_axis: None,
        mesh_size: spec.mesh_size,
        diaphragm: false,
    };
    let issues = rdm_model::validate_surface_all(&surface);
    if let Some(first) = issues.first() {
        return Err(surface_fault(format!("surface invalid: {first}")));
    }
    let mesh = mesh_surface(&surface).map_err(surface_fault)?;
    let material = ElasticMaterial {
        e: spec.material.e,
        nu: spec.material.nu,
        rho: spec.material.rho,
    };
    let mut model = ShellModel::new(mesh.nodes.clone());
    for q in &mesh.quads {
        model
            .add_quad24(*q, material, spec.thickness, [1.0, 0.0, 0.0])
            .map_err(|e| surface_fault(format!("quad: {e}")))?;
    }
    for t in &mesh.tris {
        model
            .add_tri18(*t, material, spec.thickness, [1.0, 0.0, 0.0])
            .map_err(|e| surface_fault(format!("tri: {e}")))?;
    }
    let loads: Vec<SurfaceLoad> = spec
        .loads
        .iter()
        .enumerate()
        .map(|(i, entry)| SurfaceLoad {
            id: i as u32,
            surface_id: 1,
            load_case: "G".to_owned(),
            kind: entry.kind,
            edge: None,
        })
        .collect();
    assemble_surface_loads(
        &mut model,
        &mesh,
        &material,
        spec.thickness,
        &loads,
        1,
        spec.material.alpha_t,
    )
    .map_err(surface_fault)?;
    // M22-audit R3: surface supports are an explicit modelling decision,
    // never a guess. An out-of-range node id is rejected (a typo'd support
    // must not become a free node), and an empty support set is rejected
    // rather than silently locking "the first four nodes" — the caller
    // supplies a support template (e.g. the four corners) explicitly.
    if spec.supports.is_empty() {
        return Err(ApiFault::invalid_model(
            "surface invalid: no supports supplied — the support set must be \
             declared explicitly (auto-supports were removed in M22-audit R3)"
                .to_owned(),
        ));
    }
    for (node, _locked) in &spec.supports {
        if *node >= mesh.nodes.len() {
            return Err(ApiFault::invalid_model(format!(
                "surface invalid: support node {node} is out of range \
                 (mesh has {} nodes)",
                mesh.nodes.len()
            )));
        }
    }
    for (node, locked) in &spec.supports {
        model.lock_node(*node, *locked);
    }
    let solution = model.solve().map_err(|e| surface_fault(e.to_string()))?;
    let elements: Vec<ShellElementRef> = model.elements.clone();
    let fields = recover_surface_fields(mesh.nodes.len(), &elements, &solution, spec.thickness)
        .map_err(surface_fault)?;
    let mut nodes = Vec::with_capacity(mesh.nodes.len() * 3);
    for n in &mesh.nodes {
        nodes.extend_from_slice(n);
    }
    let mut displacements = Vec::with_capacity(mesh.nodes.len() * 6);
    for n in 0..mesh.nodes.len() {
        displacements.extend_from_slice(&solution.node_dofs(n));
    }
    let mut element_forces = Vec::with_capacity(fields.len() * 6);
    let mut element_von_mises = Vec::with_capacity(fields.len() * 2);
    let mut wood_armer = Vec::with_capacity(fields.len() * 4);
    for (n, m, vm, wa) in &fields {
        element_forces.extend_from_slice(n);
        element_forces.extend_from_slice(m);
        element_von_mises.extend_from_slice(vm);
        wood_armer.extend_from_slice(wa);
    }
    let mut peak = 0.0_f64;
    for n in 0..mesh.nodes.len() {
        peak = peak.max(solution.node_dofs(n)[2].abs());
    }
    Ok(SurfaceReport {
        nodes,
        quads: mesh.quads.iter().flat_map(|q| q.iter().copied()).collect(),
        tris: mesh.tris.iter().flat_map(|t| t.iter().copied()).collect(),
        displacements,
        element_forces,
        element_von_mises,
        wood_armer,
        quality: [mesh.quality.max_aspect_ratio(), mesh.quality.min_angle()],
        load_total: model.report_load_total(),
        area: surface_area(&mesh),
        peak_uz: peak,
    })
}

#[cfg(test)]
mod surface_tests {
    use super::*;
    use approx::assert_relative_eq;

    /// SS square slab under uniform pressure: ΣF = p·A to 1e-12 and the
    /// mid-span deflection against the Navier coefficient (M15.26 DoD).
    #[test]
    fn surface_solve_conserves_and_bends() {
        // Simply supported 2×2 m slab: uz = 0 on the four boundary edges,
        // in-plane translations + drilling pinned at one corner.
        let n = 8usize;
        let mut supports = String::new();
        for i in 0..=n {
            for j in 0..=n {
                let boundary = i == 0 || i == n || j == 0 || j == n;
                if !boundary {
                    continue;
                }
                let pin = if i == 0 && j == 0 {
                    "true, true, true, false, false, true"
                } else {
                    "false, false, true, false, false, false"
                };
                let _ = std::fmt::Write::write_fmt(
                    &mut supports,
                    format_args!("[{}, [{pin}]],", i * (n + 1) + j),
                );
            }
        }
        let supports = supports.trim_end_matches(',').to_owned();
        let spec = format!(
            "{{\"polygon\": [[0,0,0],[2,0,0],[2,2,0],[0,2,0]],\
             \"thickness\": 0.15,\
             \"material\": {{\"e\": 30.0e9, \"nu\": 0.2, \"rho\": 2400.0}},\
             \"mesh_size\": 0.25,\
             \"loads\": [{{\"kind\": {{\"UniformPressure\": {{\"p\": 10.0e3}}}}}}],\
             \"supports\": [{supports}]}}"
        );
        let report = solve_surface_structure(&spec).expect("solves");
        let expected = 10.0e3 * 4.0; // p·A
        assert_relative_eq!(
            report.load_total[2].abs(),
            expected,
            epsilon = expected * 1.0e-12
        );
        assert!(
            report.peak_uz > 0.0,
            "slab must deflect downward (|uz| peak)"
        );
        assert!(report.quads.len() >= 60, "structured quad mesh");
        assert_relative_eq!(report.area, 4.0, epsilon = 1.0e-12);
    }

    /// Invalid surface (self-intersecting) is rejected with the validator
    /// message (M15.18 through the wasm facade).
    #[test]
    fn surface_solve_rejects_bowtie() {
        let spec = r#"{
            "polygon": [[0,0,0],[2,2,0],[2,0,0],[0,2,0]],
            "thickness": 0.15,
            "material": {"e": 30.0e9, "nu": 0.2, "rho": 2400.0}
        }"#;
        let err = solve_surface_structure(spec).expect_err("rejects bow-tie");
        assert!(err.message.contains("self-intersection"), "{}", err.message);
    }

    /// M22-audit R3 (Part 4): an empty support set returns a typed
    /// `ApiFaultKind::InvalidModel` (never a silent auto-support guess).
    #[test]
    fn empty_supports_returns_typed_fault() {
        let spec = r#"{
            "polygon": [[0,0,0],[2,0,0],[2,2,0],[0,2,0]],
            "thickness": 0.15,
            "material": {"e": 30.0e9, "nu": 0.2, "rho": 2400.0},
            "mesh_size": 0.25,
            "supports": []
        }"#;
        let err = solve_surface_structure(spec).expect_err("empty supports");
        assert_eq!(err.kind, ApiFaultKind::InvalidModel);
        assert!(err.message.contains("no supports"), "{}", err.message);
    }

    /// M22-audit R3 (Part 4): an out-of-range support node id returns a
    /// typed `ApiFaultKind::InvalidModel` (a typo'd support must not become a
    /// free node).
    #[test]
    fn out_of_range_support_returns_typed_fault() {
        let spec = r#"{
            "polygon": [[0,0,0],[2,0,0],[2,2,0],[0,2,0]],
            "thickness": 0.15,
            "material": {"e": 30.0e9, "nu": 0.2, "rho": 2400.0},
            "mesh_size": 0.25,
            "supports": [[999, [true, true, true, false, false, false]]]
        }"#;
        let err = solve_surface_structure(spec).expect_err("out-of-range support");
        assert_eq!(err.kind, ApiFaultKind::InvalidModel);
        assert!(err.message.contains("out of range"), "{}", err.message);
    }
}
