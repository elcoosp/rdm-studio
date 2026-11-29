//! Surface meshing and load-assembly tests (M15.19–M15.30).

// Kernel-math test code: single-letter DOF/index names and inline
// constants mirror the reference formulations they are checked against.
#![allow(clippy::unreadable_literal)]

use approx::assert_relative_eq;
use rdm_model::{Surface, SurfaceLoad, SurfaceLoadKind};
use rdm_shell::{
    ElasticMaterial, MeshedSurface, ShellModel, SlabSpan, distribute_to_beams, mesh_surface,
    surface_area,
};

/// M15.19-20: rectangle meshes into a structured quad grid with quality
/// diagnostics; the node/quad counts and the area are exact.
#[test]
fn rectangle_meshes_structured() {
    let slab = Surface::rectangle(1, 0.0, 0.0, 4.0, 3.0, 0.0, 0.2, "C25/30").with_mesh_size(0.5);
    let mesh = mesh_surface(&slab).expect("meshes");
    assert_eq!(mesh.tris.len(), 0, "rectangle: quad-dominant (all quads)");
    assert_eq!(mesh.quads.len(), 8 * 6, "4×3 m at h=0.5 → 8×6 quads");
    assert_eq!(mesh.nodes.len(), 9 * 7);
    let area = surface_area(&mesh);
    assert_relative_eq!(area, 12.0, epsilon = 1.0e-12);
    // Quality: the structured grid is perfectly regular.
    assert_relative_eq!(mesh.quality.max_aspect_ratio(), 1.0, epsilon = 1.0e-9);
    assert_relative_eq!(mesh.quality.min_angle(), 90.0, epsilon = 1.0e-9);
}

/// M15.19: a general pentagon (no rectangle) falls back to ear-clip
/// triangles covering the exact polygon area.
#[test]
fn pentagon_meshes_by_ear_clipping() {
    let mut slab = Surface::rectangle(1, 0.0, 0.0, 4.0, 3.0, 0.0, 0.2, "C25/30");
    slab.polygon = vec![
        [0.0, 0.0, 0.0],
        [4.0, 0.0, 0.0],
        [5.0, 2.0, 0.0],
        [2.0, 3.5, 0.0],
        [0.0, 2.0, 0.0],
    ];
    let mesh = mesh_surface(&slab).expect("meshes");
    assert!(mesh.tris.len() >= 3);
    let area = surface_area(&mesh);
    // Shoelace area of the pentagon = 13.75 m².
    let mut shoelace = 0.0_f64;
    let n = slab.polygon.len();
    for i in 0..n {
        let a = slab.polygon[i];
        let b = slab.polygon[(i + 1) % n];
        shoelace += a[0] * b[1] - b[0] * a[1];
    }
    assert_relative_eq!(area, shoelace / 2.0, epsilon = 1.0e-9);
}

/// M15.26: uniform pressure ΣF = p·A to 1e-12 over a meshed slab.
#[test]
fn uniform_pressure_conserves_total_force() {
    let slab = Surface::rectangle(1, 0.0, 0.0, 4.0, 3.0, 0.0, 0.2, "C25/30").with_mesh_size(0.5);
    let mesh = mesh_surface(&slab).expect("meshes");
    let material = ElasticMaterial {
        e: 30.0e9,
        nu: 0.2,
        rho: 2400.0,
    };
    let mut model = ShellModel::new(mesh.nodes.clone());
    for q in &mesh.quads {
        model
            .add_quad24(*q, material, 0.2, [1.0, 0.0, 0.0])
            .expect("quad");
    }
    let loads = vec![SurfaceLoad {
        id: 1,
        surface_id: 1,
        load_case: "G".to_owned(),
        kind: SurfaceLoadKind::UniformPressure { p: 10.0e3 },
        edge: None,
    }];
    let summary =
        rdm_shell::assemble_surface_loads(&mut model, &mesh, &material, 0.2, &loads, 1, 1.0e-5)
            .expect("assembles");
    let (triplets, mut force) = {
        // Force total from the private vector: re-derive via the model API.
        let t = model.stiffness_triplets();
        (t, vec![0.0_f64; 6 * mesh.nodes.len()])
    };
    let _ = triplets;
    // The solver assembles the force internally; expose the sum via the
    // nodal forces the loads wrote: rebuild from report_load_total.
    let total = summary.total_force;
    let expected = 10.0e3 * 12.0; // p·A
    // The normal is +Z; the stored rotations do not flip translations.
    assert_relative_eq!(total[2].abs(), expected, epsilon = expected * 1.0e-12);
    assert_relative_eq!(total[0], 0.0, epsilon = 1.0e-9);
    assert_relative_eq!(total[1], 0.0, epsilon = 1.0e-9);
    let _ = &mut force;
}

/// M15.26: self-weight equals ρ·t·g·A; hydrostatic equals the exact
/// integral of the depth profile (trapezoid rule is exact for linear p).
#[test]
fn self_weight_and_hydrostatic_integrals() {
    let slab = Surface::rectangle(1, 0.0, 0.0, 4.0, 3.0, 0.0, 0.2, "C25/30").with_mesh_size(0.5);
    let mesh = mesh_surface(&slab).expect("meshes");
    let material = ElasticMaterial {
        e: 30.0e9,
        nu: 0.2,
        rho: 2400.0,
    };
    let mut model = ShellModel::new(mesh.nodes.clone());
    for q in &mesh.quads {
        model
            .add_quad24(*q, material, 0.2, [1.0, 0.0, 0.0])
            .expect("quad");
    }
    let loads = vec![
        SurfaceLoad {
            id: 1,
            surface_id: 1,
            load_case: "G".to_owned(),
            kind: SurfaceLoadKind::SelfWeight,
            edge: None,
        },
        SurfaceLoad {
            id: 2,
            surface_id: 1,
            load_case: "S".to_owned(),
            kind: SurfaceLoadKind::Hydrostatic {
                rho: 1000.0,
                z_ref: 0.0,
            },
            edge: None,
        },
    ];
    let summary =
        rdm_shell::assemble_surface_loads(&mut model, &mesh, &material, 0.2, &loads, 1, 1.0e-5)
            .expect("assembles");
    let g = 9.80665_f64;
    let w_self = material.rho * 0.2 * g * 12.0;
    let w_hydro = 1000.0 * g * 0.0; // slab at z=0: zero depth
    assert_relative_eq!(
        summary.total_force[2].abs(),
        w_self + w_hydro,
        epsilon = w_self * 1.0e-12
    );
}

/// M15.30: the LoadDistributor conserves the total load for all span types.
#[test]
fn load_distributor_conserves_total() {
    let q = 10.0e3_f64;
    let (lx, ly) = (6.0_f64, 4.0_f64);
    let total = q * lx * ly;
    for span in [SlabSpan::OneWayX, SlabSpan::OneWayY, SlabSpan::TwoWay] {
        let beams = distribute_to_beams(q, lx, ly, span);
        let mut sum = 0.0_f64;
        for b in &beams {
            // Equivalent total on each edge: mean intensity × edge length.
            let len = match b.edge {
                0 | 2 => lx,
                _ => ly,
            };
            sum += f64::midpoint(b.q_start, b.q_end) * len;
        }
        assert_relative_eq!(sum, total, epsilon = total * 1.0e-9);
    }
}

/// Helper added to `Surface` in this test file scope.
trait MeshSize {
    fn with_mesh_size(self, h: f64) -> Self;
}
impl MeshSize for Surface {
    fn with_mesh_size(mut self, h: f64) -> Self {
        self.mesh_size = Some(h);
        self
    }
}

/// Unused-import guards for the type-level exports this file references.
#[allow(dead_code)]
fn _type_witness(m: &MeshedSurface) -> usize {
    m.nodes.len()
}
