//! 2D finite-element continuum & plate solver (M13.2, M15.05 rewire).
//!
//! Pure Rust, strict SI units (`m`, `Pa`, `N`), no web dependencies, zero
//! panics. Three theories over the [`rdm_mesh`] constrained Delaunay
//! triangulation, all driven by the extracted `rdm-shell` kernels (M15.01,
//! `docs/adr/0002-shell-kernels.md` — moves, not rewrites):
//!
//! - **Plane stress / plane strain** (CST 3-node and LST 6-node triangles
//!   via `rdm_shell::CstPlaneKernel` / `rdm_shell::LstPlaneKernel`):
//!   nodal displacements `(ux, uy)`, element & smoothed nodal stresses
//!   `(σxx, σyy, τxy)`, principal stresses `(σ1, σ2, θp)` and the Von Mises
//!   equivalent stress `σvM` (replaces RDM 7 – Élasticité plane).
//! - **Kirchhoff plate bending** (DKT discrete Kirchhoff triangle via
//!   `rdm_shell::DktKernel`, Batoz–Bathe–Ho): nodal deflection `w` and
//!   rotations `(θx, θy)` under area pressure `q` and point loads, with
//!   smoothed bending moments `(mx, my, mxy)` and equilibrium transverse
//!   shears `(vx, vy)` (replaces RDM 7 – Flexion des plaques).
//!
//! Restraints and normal tractions attach to boundary edges through the
//! mesher's source-edge tags; point loads attach to the nearest mesh node.

use std::collections::BTreeMap;

use faer::Side;
use faer::linalg::solvers::Solve;
use faer::sparse::SparseColMat;
use faer::sparse::Triplet;
use faer::sparse::linalg::solvers::{Llt, SymbolicLlt};
use rdm_mesh::{MeshParams, MeshRegion, TriMesh, triangulate};
use rdm_shell::{CstPlaneKernel, DktKernel, ElementKernel, LstPlaneKernel};
use serde::{Deserialize, Serialize};

/// Plane elasticity theory selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FemTheory {
    /// Plane stress (`σzz = 0`) — thin plates in their own plane.
    #[serde(rename = "plane_stress")]
    PlaneStress,
    /// Plane strain (`εzz = 0`) — long prismatic bodies.
    #[serde(rename = "plane_strain")]
    PlaneStrain,
    /// Kirchhoff plate bending (DKT discrete Kirchhoff triangle).
    #[serde(rename = "plate_bending")]
    PlateBending,
}
/// Plane continuum element technology.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaneElement {
    /// Constant-strain triangle (3 nodes, linear displacement).
    #[serde(rename = "cst")]
    Cst,
    /// Linear-strain triangle (6 nodes incl. deduplicated mid-sides).
    #[serde(rename = "lst")]
    Lst,
}

/// Boundary restraint applied to one input polygon edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EdgeRestraint {
    /// Free edge (no restraint).
    #[serde(rename = "free")]
    Free,
    /// Fully fixed edge (plane: `ux = uy = 0`; plate: clamped `w = θx = θy = 0`).
    #[serde(rename = "fixed")]
    Fixed,
    /// Pinned edge (plane: `ux = uy = 0`; plate: simply supported `w = 0`).
    #[serde(rename = "pinned")]
    Pinned,
    /// Roller sliding along x (plane: `uy = 0`; plate: supported `w = 0`).
    #[serde(rename = "roller_x")]
    RollerX,
    /// Roller sliding along y (plane: `ux = 0`; plate: supported `w = 0`).
    #[serde(rename = "roller_y")]
    RollerY,
    /// Pressure edge: uniform normal traction `edge_pressure` (Pa,
    /// positive = compression pushing on the domain, negative = tension).
    #[serde(rename = "pressure")]
    Pressure,
}

/// Isotropic linear-elastic material (strict SI).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FemMaterial {
    /// Young's modulus (Pa).
    pub e: f64,
    /// Poisson's ratio (–).
    pub nu: f64,
}

/// Concentrated load applied at the nearest mesh node (strict SI).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FemPointLoad {
    /// Attachment abscissa (m).
    pub x: f64,
    /// Attachment ordinate (m).
    pub y: f64,
    /// Force along x (N).
    pub fx: f64,
    /// Force along y (N).
    pub fy: f64,
    /// Force along z (N, plate bending only).
    pub fz: f64,
}

/// Full 2D FEM analysis specification (strict SI).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Fem2dSpec {
    /// Plane stress / plane strain / plate bending.
    pub theory: FemTheory,
    /// Plane continuum element technology (ignored for plates).
    pub element: PlaneElement,
    /// Outer contour (m, simple polygon; winding normalized internally).
    pub outer: Vec<[f64; 2]>,
    /// Interior hole contours (m).
    #[serde(default)]
    pub holes: Vec<Vec<[f64; 2]>>,
    /// Target mesh size (m).
    pub h_max: f64,
    /// Optional finer size around hole contours (m) — used for stress
    /// concentrators such as the Kirsch perforated plate.
    #[serde(default)]
    pub h_refine: Option<f64>,
    /// Out-of-plane thickness (m).
    pub thickness: f64,
    /// Isotropic material (Pa, –).
    pub material: FemMaterial,
    /// Restraint per outer contour edge (same length as `outer`).
    pub edge_restraints: Vec<EdgeRestraint>,
    /// Normal traction on edges tagged [`EdgeRestraint::Pressure`] (Pa).
    #[serde(default)]
    pub edge_pressure: f64,
    /// Area pressure for plate bending (Pa, positive acts downward −z).
    #[serde(default)]
    pub area_pressure: f64,
    /// Concentrated loads (N).
    #[serde(default)]
    pub point_loads: Vec<FemPointLoad>,
}

/// Solver telemetry & peak extrema.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fem2dTelemetry {
    /// Peak resultant displacement (m, plane) or peak |w| (m, plate).
    pub u_max: f64,
    /// Peak Von Mises equivalent stress (Pa, plane theories only, else 0).
    pub sigma_vm_max: f64,
    /// Peak major principal stress (Pa, plane theories only, else 0).
    pub sigma_1_max: f64,
    /// Peak bending-moment magnitude (N·m/m, plate only, else 0).
    pub m_max: f64,
    /// Stress-concentration ratio `σ1_max / |edge_pressure|` when a
    /// pressure traction drives the plane model (else `None`).
    pub kt: Option<f64>,
    /// Mesh node count.
    pub n_nodes: usize,
    /// Mesh element count.
    pub n_elements: usize,
    /// Smallest triangle angle (degrees).
    pub min_angle_deg: f64,
    /// Meshed domain area (m²).
    pub area: f64,
}

/// Full 2D FEM result payload (strict SI).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Fem2dReport {
    /// Echo of the solved theory.
    pub theory: FemTheory,
    /// Echo of the element technology used (`cst` / `lst` / `dkt`).
    pub element: String,
    /// Mesh vertex coordinates (m).
    pub vertices: Vec<[f64; 2]>,
    /// Mesh triangles (counter-clockwise vertex indices).
    pub triangles: Vec<[usize; 3]>,
    /// DOFs per node (2 plane, 3 plate).
    pub dofs_per_node: usize,
    /// Nodal DOF values, `dofs_per_node` entries per node
    /// (plane: `ux, uy`; plate: `w, θx, θy`).
    pub dof_values: Vec<f64>,
    /// Smoothed nodal field names (see the `nodal_fields` field).
    pub field_names: Vec<String>,
    /// Smoothed nodal fields, `field_names.len()` entries per node
    /// (plane: `sigma_vm, sigma_1, sigma_2, theta_p`;
    /// plate: `w, m_x, m_y, m_xy, v_x, v_y`).
    pub nodal_fields: Vec<Vec<f64>>,
    /// Telemetry & peak extrema.
    pub telemetry: Fem2dTelemetry,
}

/// 2D FEM solving errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum Fem2dError {
    /// Meshing or spec validation failure.
    #[error("invalid fem2d spec: {message}")]
    InvalidSpec {
        /// Explanation.
        message: String,
    },
    /// The restraint/load pattern leaves a mechanism (singular system).
    #[error("unstable fem2d mechanism: {message}")]
    Unstable {
        /// Explanation.
        message: String,
    },
    /// Sparse factorization failure.
    #[error("fem2d sparse error: {message}")]
    Sparse {
        /// Underlying faer message.
        message: String,
    },
    /// Extracted kernel construction failure (degenerate element).
    #[error("fem2d kernel error: {message}")]
    Kernel {
        /// Explanation.
        message: String,
    },
}

/// Solves the 2D FEM spec end-to-end (mesh → assemble → factorize → post).
///
/// # Errors
///
/// Returns [`Fem2dError`] on invalid specs, degenerate geometry or
/// unstable (insufficiently restrained) models.
pub fn solve_fem2d(spec: &Fem2dSpec) -> Result<Fem2dReport, Fem2dError> {
    validate_spec(spec)?;
    let mesh = triangulate(
        &MeshRegion {
            outer: spec.outer.clone(),
            holes: spec.holes.clone(),
        },
        &MeshParams {
            h_max: spec.h_max,
            h_refine: spec.h_refine,
            ..MeshParams::default()
        },
    )
    .map_err(|e| Fem2dError::InvalidSpec {
        message: e.to_string(),
    })?;
    match spec.theory {
        FemTheory::PlaneStress | FemTheory::PlaneStrain => solve_plane(spec, &mesh),
        FemTheory::PlateBending => solve_plate(spec, &mesh),
    }
}

/// Validates the caller-facing parts of the spec.
fn validate_spec(spec: &Fem2dSpec) -> Result<(), Fem2dError> {
    if spec.outer.len() < 3 {
        return Err(Fem2dError::InvalidSpec {
            message: "outer contour needs at least 3 points".to_owned(),
        });
    }
    if spec.edge_restraints.len() != spec.outer.len() {
        return Err(Fem2dError::InvalidSpec {
            message: format!(
                "edge_restraints ({}) must match outer contour edges ({})",
                spec.edge_restraints.len(),
                spec.outer.len()
            ),
        });
    }
    if !(spec.thickness.is_finite() && spec.thickness > 0.0) {
        return Err(Fem2dError::InvalidSpec {
            message: "thickness must be a positive finite length".to_owned(),
        });
    }
    if !(spec.material.e.is_finite() && spec.material.e > 0.0) {
        return Err(Fem2dError::InvalidSpec {
            message: "material.e must be a positive finite modulus".to_owned(),
        });
    }
    if !(-0.49..0.49).contains(&spec.material.nu) {
        return Err(Fem2dError::InvalidSpec {
            message: "material.nu must lie in (-0.49, 0.49)".to_owned(),
        });
    }
    Ok(())
}

/// One plane element backed by an extracted `rdm-shell` kernel.
enum PlaneKernel {
    /// Constant-strain triangle (6 DOF).
    Cst(Box<CstPlaneKernel>),
    /// Linear-strain triangle (12 DOF).
    Lst(Box<LstPlaneKernel>),
}

impl PlaneKernel {
    /// Scatters the kernel stiffness into the global triplets.
    fn scatter_stiffness(
        &self,
        local_dofs: &[usize],
        triplets: &mut Vec<Triplet<usize, usize, f64>>,
    ) {
        match self {
            Self::Cst(kernel) => {
                let mut k_e = [[0.0_f64; 6]; 6];
                kernel.stiffness(&mut k_e);
                scatter_block(&k_e, local_dofs, triplets);
            }
            Self::Lst(kernel) => {
                let mut k_e = [[0.0_f64; 12]; 12];
                kernel.stiffness(&mut k_e);
                scatter_block(&k_e, local_dofs, triplets);
            }
        }
    }

    /// Plane stresses `(σxx, σyy, τxy)` at the centroid from the element
    /// DOF vector (plane theory orders `(ux, uy)` per node).
    fn centroid_stress(&self, u_e: &[f64]) -> [f64; 3] {
        match self {
            Self::Cst(kernel) => {
                let mut u = [0.0_f64; 6];
                u.copy_from_slice(u_e);
                kernel.recover_stress(&u).sigma
            }
            Self::Lst(kernel) => {
                let mut u = [0.0_f64; 12];
                u.copy_from_slice(u_e);
                kernel.recover_stress(&u).sigma
            }
        }
    }
}

/// Pushes a full `N×N` element block into the triplet list.
fn scatter_block<const N: usize>(
    k_e: &[[f64; N]; N],
    local_dofs: &[usize],
    triplets: &mut Vec<Triplet<usize, usize, f64>>,
) {
    for (i, gi) in local_dofs.iter().enumerate() {
        for (j, gj) in local_dofs.iter().enumerate() {
            triplets.push(Triplet::new(*gi, *gj, k_e[i][j]));
        }
    }
}

/// Solves the plane stress / plane strain problem.
fn solve_plane(spec: &Fem2dSpec, mesh: &TriMesh) -> Result<Fem2dReport, Fem2dError> {
    let use_lst = spec.element == PlaneElement::Lst;
    // Element node table: CST reuses the mesh triangles; LST appends
    // deduplicated mid-side nodes per triangle edge.
    let mut vertices = mesh.vertices.clone();
    let mut elements: Vec<Vec<usize>> = Vec::new();
    if use_lst {
        let mut mid_index: BTreeMap<(usize, usize), usize> = BTreeMap::new();
        for t in &mesh.triangles {
            let mut nodes = vec![t[0], t[1], t[2]];
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let key = if a < b { (a, b) } else { (b, a) };
                let mid = *mid_index.entry(key).or_insert_with(|| {
                    vertices.push([
                        f64::midpoint(vertices[key.0][0], vertices[key.1][0]),
                        f64::midpoint(vertices[key.0][1], vertices[key.1][1]),
                    ]);
                    vertices.len() - 1
                });
                nodes.push(mid);
            }
            elements.push(nodes);
        }
    } else {
        for t in &mesh.triangles {
            elements.push(t.to_vec());
        }
    }
    let dofs_per_node = 2usize;
    let ndof = dofs_per_node * vertices.len();
    let (d_matrix, sigma_z_factor) = plane_d_matrix(spec);

    let mut triplets: Vec<Triplet<usize, usize, f64>> = Vec::with_capacity(ndof * 8);
    // Per element: (corner node ids, all DOF ids, extracted kernel).
    let mut element_data: Vec<(Vec<usize>, Vec<usize>, PlaneKernel)> =
        Vec::with_capacity(mesh.triangles.len());
    for nodes in &elements {
        let coords: Vec<[f64; 2]> = nodes.iter().map(|&n| vertices[n]).collect();
        let local_dofs: Vec<usize> = nodes
            .iter()
            .flat_map(|&n| [dofs_per_node * n, dofs_per_node * n + 1])
            .collect();
        let kernel = if use_lst {
            let mut quad = [[0.0_f64; 2]; 6];
            for (slot, coord) in quad.iter_mut().zip(coords.iter()) {
                *slot = *coord;
            }
            PlaneKernel::Lst(Box::new(
                LstPlaneKernel::new(quad, d_matrix, spec.thickness, 0.0).map_err(|e| {
                    Fem2dError::Kernel {
                        message: e.to_string(),
                    }
                })?,
            ))
        } else {
            let mut tri = [[0.0_f64; 2]; 3];
            for (slot, coord) in tri.iter_mut().zip(coords.iter()) {
                *slot = *coord;
            }
            PlaneKernel::Cst(Box::new(
                CstPlaneKernel::new(tri, d_matrix, spec.thickness, 0.0).map_err(|e| {
                    Fem2dError::Kernel {
                        message: e.to_string(),
                    }
                })?,
            ))
        };
        kernel.scatter_stiffness(&local_dofs, &mut triplets);
        element_data.push((nodes[..3].to_vec(), local_dofs, kernel));
    }

    // Loads: pressure tractions + point loads. Quadratic (LST) edges take
    // the consistent corner L/6 + mid-side 2L/3 split instead of L/2+L/2.
    let mut force = vec![0.0_f64; ndof];
    let mut mid_of_edge: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    if use_lst {
        for nodes in &elements {
            for k in 0..3 {
                let (a, b) = (nodes[k], nodes[(k + 1) % 3]);
                let key = if a < b { (a, b) } else { (b, a) };
                mid_of_edge.insert(key, nodes[3 + k]);
            }
        }
    }
    let mut distribute = |a: usize, b: usize, total: (f64, f64), force: &mut [f64]| {
        let push = |node: usize, share: f64, fx: f64, fy: f64, force: &mut [f64]| {
            force[dofs_per_node * node] += share * fx;
            force[dofs_per_node * node + 1] += share * fy;
        };
        if use_lst {
            let key = if a < b { (a, b) } else { (b, a) };
            push(a, 1.0 / 6.0, total.0, total.1, force);
            push(b, 1.0 / 6.0, total.0, total.1, force);
            if let Some(&mid) = mid_of_edge.get(&key) {
                push(mid, 2.0 / 3.0, total.0, total.1, force);
            }
        } else {
            push(a, 0.5, total.0, total.1, force);
            push(b, 0.5, total.0, total.1, force);
        }
    };
    apply_pressure_edges(spec, mesh, &vertices, &mut distribute, &mut force);
    apply_point_loads_plane(spec, &vertices, &mut force, dofs_per_node);

    let dof_values = solve_system(
        &triplets,
        &force,
        &locked_dofs_plane(spec, mesh, dofs_per_node, ndof),
        ndof,
    )?;

    // Element stresses + area-weighted nodal smoothing.
    let mut nodal_sum = vec![[0.0_f64; 3]; vertices.len()];
    let mut nodal_weight = vec![0.0_f64; vertices.len()];
    for (corner_nodes, local_dofs, kernel) in &element_data {
        let u_e: Vec<f64> = local_dofs.iter().map(|&g| dof_values[g]).collect();
        let sigma = kernel.centroid_stress(&u_e);
        let weight = rdm_shell::triangle_area(
            vertices[corner_nodes[0]],
            vertices[corner_nodes[1]],
            vertices[corner_nodes[2]],
        );
        for &node in corner_nodes {
            nodal_weight[node] += weight / 3.0;
            for (slot, value) in nodal_sum[node].iter_mut().zip(sigma.iter()) {
                *slot += value * weight / 3.0;
            }
        }
    }
    let field_names = vec![
        "sigma_vm".to_owned(),
        "sigma_1".to_owned(),
        "sigma_2".to_owned(),
        "theta_p".to_owned(),
    ];
    let mut nodal_fields = vec![vec![0.0_f64; 4]; vertices.len()];
    let mut u_max = 0.0_f64;
    let mut svm_max = 0.0_f64;
    let mut s1_max = 0.0_f64;
    for node in 0..vertices.len() {
        let w = nodal_weight[node].max(f64::EPSILON);
        let sx = nodal_sum[node][0] / w;
        let sy = nodal_sum[node][1] / w;
        let txy = nodal_sum[node][2] / w;
        let (s1, s2, theta_p) = principal_2d(sx, sy, txy);
        let svm = von_mises_plane(sx, sy, txy, sigma_z_factor);
        nodal_fields[node] = vec![svm, s1, s2, theta_p];
        let ux = dof_values[dofs_per_node * node];
        let uy = dof_values[dofs_per_node * node + 1];
        u_max = u_max.max((ux * ux + uy * uy).sqrt());
        svm_max = svm_max.max(svm.abs());
        s1_max = s1_max.max(s1);
    }
    let kt = (spec.edge_pressure.abs() > f64::EPSILON).then(|| s1_max / spec.edge_pressure.abs());
    Ok(Fem2dReport {
        theory: spec.theory,
        element: if use_lst { "lst" } else { "cst" }.to_owned(),
        vertices,
        triangles: mesh.triangles.clone(),
        dofs_per_node,
        dof_values,
        field_names,
        nodal_fields,
        telemetry: Fem2dTelemetry {
            u_max,
            sigma_vm_max: svm_max,
            sigma_1_max: s1_max,
            m_max: 0.0,
            kt,
            n_nodes: mesh.vertices.len(),
            n_elements: mesh.triangles.len(),
            min_angle_deg: mesh.quality.min_angle_deg,
            area: mesh.quality.area,
        },
    })
}

/// Plane constitutive matrix + the plane-strain `σzz` coupling factor
/// (`σzz = factor·(σxx + σyy)`; 0 for plane stress).
fn plane_d_matrix(spec: &Fem2dSpec) -> ([[f64; 3]; 3], f64) {
    if let FemTheory::PlaneStress = spec.theory {
        let material = rdm_shell::ElasticMaterial {
            e: spec.material.e,
            nu: spec.material.nu,
            rho: 0.0,
        };
        (material.plane_stress_matrix(), 0.0)
    } else {
        // Plane strain (εzz = 0): λ = E·ν/((1+ν)(1−2ν)), μ = E/(2(1+ν)).
        let e_modulus = spec.material.e;
        let nu = spec.material.nu;
        let lambda = e_modulus * nu / ((1.0 + nu) * (1.0 - 2.0 * nu));
        let shear = e_modulus / (2.0 * (1.0 + nu));
        (
            [
                [lambda + 2.0 * shear, lambda, 0.0],
                [lambda, lambda + 2.0 * shear, 0.0],
                [0.0, 0.0, shear],
            ],
            nu,
        )
    }
}

/// Solves the Kirchhoff plate problem with the extracted DKT kernel
/// (Batoz–Bathe–Ho): exact bending integration, no shear stiffness.
fn solve_plate(spec: &Fem2dSpec, mesh: &TriMesh) -> Result<Fem2dReport, Fem2dError> {
    let dofs_per_node = 3usize;
    let ndof = dofs_per_node * mesh.vertices.len();
    let material = rdm_shell::ElasticMaterial {
        e: spec.material.e,
        nu: spec.material.nu,
        rho: 0.0,
    };

    let mut triplets: Vec<Triplet<usize, usize, f64>> = Vec::with_capacity(ndof * 10);
    let mut element_kernels: Vec<DktKernel> = Vec::with_capacity(mesh.triangles.len());
    for t in &mesh.triangles {
        let mut coords = [[0.0_f64; 2]; 3];
        for (slot, &n) in coords.iter_mut().zip(t.iter()) {
            *slot = mesh.vertices[n];
        }
        let kernel =
            DktKernel::new(coords, material, spec.thickness).map_err(|e| Fem2dError::Kernel {
                message: e.to_string(),
            })?;
        let local_dofs: Vec<usize> = t
            .iter()
            .flat_map(|&n| [3 * n, 3 * n + 1, 3 * n + 2])
            .collect();
        let mut k_e = [[0.0_f64; 9]; 9];
        kernel.stiffness(&mut k_e);
        scatter_block(&k_e, &local_dofs, &mut triplets);
        element_kernels.push(kernel);
    }

    let mut force = vec![0.0_f64; ndof];
    if spec.area_pressure.abs() > f64::EPSILON {
        for t in &mesh.triangles {
            let area = rdm_shell::triangle_area(
                mesh.vertices[t[0]],
                mesh.vertices[t[1]],
                mesh.vertices[t[2]],
            );
            for &n in t {
                force[3 * n] -= spec.area_pressure * area / 3.0;
            }
        }
    }
    for load in &spec.point_loads {
        if let Some(node) = nearest_node(&mesh.vertices, [load.x, load.y]) {
            force[3 * node] += load.fz;
        }
    }

    let dof_values = solve_system(
        &triplets,
        &force,
        &locked_dofs_plate(spec, mesh, dofs_per_node),
        ndof,
    )?;

    let mut nodal_sum = vec![[0.0_f64; 6]; mesh.vertices.len()];
    let mut nodal_weight = vec![0.0_f64; mesh.vertices.len()];
    for (t, kernel) in mesh.triangles.iter().zip(element_kernels.iter()) {
        let mut u_e = [0.0_f64; 9];
        for (slot, &n) in t.iter().enumerate() {
            u_e[3 * slot] = dof_values[3 * n];
            u_e[3 * slot + 1] = dof_values[3 * n + 1];
            u_e[3 * slot + 2] = dof_values[3 * n + 2];
        }
        let stress = kernel.recover_stress(&u_e);
        let coords: Vec<[f64; 2]> = t.iter().map(|&n| mesh.vertices[n]).collect();
        let weight = rdm_shell::triangle_area(coords[0], coords[1], coords[2]);
        for &n in t {
            nodal_weight[n] += weight / 3.0;
            let slots = &mut nodal_sum[n];
            slots[0] += dof_values[3 * n] * weight / 3.0;
            slots[1] += stress.m[0] * weight / 3.0;
            slots[2] += stress.m[1] * weight / 3.0;
            slots[3] += stress.m[2] * weight / 3.0;
            slots[4] += stress.v[0] * weight / 3.0;
            slots[5] += stress.v[1] * weight / 3.0;
        }
    }
    let field_names = vec![
        "w".to_owned(),
        "m_x".to_owned(),
        "m_y".to_owned(),
        "m_xy".to_owned(),
        "v_x".to_owned(),
        "v_y".to_owned(),
    ];
    let mut nodal_fields = vec![vec![0.0_f64; 6]; mesh.vertices.len()];
    let mut w_max = 0.0_f64;
    let mut m_max = 0.0_f64;
    for node in 0..mesh.vertices.len() {
        let w = nodal_weight[node].max(f64::EPSILON);
        let vals: Vec<f64> = nodal_sum[node].iter().map(|v| v / w).collect();
        w_max = w_max.max(vals[0].abs());
        m_max = m_max
            .max(vals[1].abs())
            .max(vals[2].abs())
            .max(vals[3].abs());
        nodal_fields[node] = vals;
    }
    Ok(Fem2dReport {
        theory: spec.theory,
        element: "dkt".to_owned(),
        vertices: mesh.vertices.clone(),
        triangles: mesh.triangles.clone(),
        dofs_per_node,
        dof_values,
        field_names,
        nodal_fields,
        telemetry: Fem2dTelemetry {
            u_max: w_max,
            sigma_vm_max: 0.0,
            sigma_1_max: 0.0,
            m_max,
            kt: None,
            n_nodes: mesh.vertices.len(),
            n_elements: mesh.triangles.len(),
            min_angle_deg: mesh.quality.min_angle_deg,
            area: mesh.quality.area,
        },
    })
}

// --- Assembly & solve ------------------------------------------------------

/// Locked global DOFs for the plane problem from the tagged edges.
fn locked_dofs_plane(
    spec: &Fem2dSpec,
    mesh: &TriMesh,
    dofs_per_node: usize,
    ndof: usize,
) -> Vec<bool> {
    let mut locked = vec![false; ndof];
    for edge in &mesh.boundary_edges {
        let Some(restraint) = spec.edge_restraints.get(edge.source) else {
            continue;
        };
        let lock_x = matches!(
            restraint,
            EdgeRestraint::Fixed | EdgeRestraint::Pinned | EdgeRestraint::RollerY
        );
        let lock_y = matches!(
            restraint,
            EdgeRestraint::Fixed | EdgeRestraint::Pinned | EdgeRestraint::RollerX
        );
        if lock_x {
            locked[dofs_per_node * edge.a] = true;
            locked[dofs_per_node * edge.b] = true;
        }
        if lock_y {
            locked[dofs_per_node * edge.a + 1] = true;
            locked[dofs_per_node * edge.b + 1] = true;
        }
    }
    locked
}

/// Locked global DOFs for the plate problem from the tagged edges.
fn locked_dofs_plate(spec: &Fem2dSpec, mesh: &TriMesh, dofs_per_node: usize) -> Vec<bool> {
    let mut locked = vec![false; dofs_per_node * mesh.vertices.len()];
    for edge in &mesh.boundary_edges {
        let Some(restraint) = spec.edge_restraints.get(edge.source) else {
            continue;
        };
        match restraint {
            EdgeRestraint::Fixed => {
                for node in [edge.a, edge.b] {
                    for d in 0..3 {
                        locked[dofs_per_node * node + d] = true;
                    }
                }
            }
            EdgeRestraint::Pinned | EdgeRestraint::RollerX | EdgeRestraint::RollerY => {
                locked[dofs_per_node * edge.a] = true;
                locked[dofs_per_node * edge.b] = true;
            }
            EdgeRestraint::Free | EdgeRestraint::Pressure => {}
        }
    }
    locked
}

/// Consistent edge-load distributor: `(node_a, node_b, (fx, fy), force)`.
type EdgeDistribute<'a> = &'a mut dyn FnMut(usize, usize, (f64, f64), &mut [f64]);

/// Computes the pressure-traction totals per tagged boundary edge and
/// hands `(a, b, (fx, fy))` to the caller's distributor (consistent nodal
/// loads along the outward normal; `p > 0` pushes inward).
fn apply_pressure_edges(
    spec: &Fem2dSpec,
    mesh: &TriMesh,
    vertices: &[[f64; 2]],
    distribute: EdgeDistribute<'_>,
    force: &mut [f64],
) {
    if spec.edge_pressure.abs() <= f64::EPSILON {
        return;
    }
    let mut adjacent: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            let key = rdm_mesh::cdt::edge_key(t[k], t[(k + 1) % 3]);
            adjacent.entry(key).or_insert(t[(k + 2) % 3]);
        }
    }
    for edge in &mesh.boundary_edges {
        let Some(restraint) = spec.edge_restraints.get(edge.source) else {
            continue;
        };
        if *restraint != EdgeRestraint::Pressure {
            continue;
        }
        let (a, b) = (vertices[edge.a], vertices[edge.b]);
        let length = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
        if length <= f64::EPSILON {
            continue;
        }
        let mut nx = (b[1] - a[1]) / length;
        let mut ny = -(b[0] - a[0]) / length;
        if let Some(c) = adjacent
            .get(&rdm_mesh::cdt::edge_key(edge.a, edge.b))
            .copied()
        {
            let mid_to_c = [
                vertices[c][0] - f64::midpoint(a[0], b[0]),
                vertices[c][1] - f64::midpoint(a[1], b[1]),
            ];
            if nx * mid_to_c[0] + ny * mid_to_c[1] > 0.0 {
                nx = -nx;
                ny = -ny;
            }
        }
        // Outward unit normal (n). p > 0 pushes inward: −p·t·L·n is the
        // total edge force (the distributor splits it consistently).
        let fx = -spec.edge_pressure * spec.thickness * length * nx;
        let fy = -spec.edge_pressure * spec.thickness * length * ny;
        distribute(edge.a, edge.b, (fx, fy), force);
    }
}

/// Point loads attached to the nearest mesh node (plane DOFs).
fn apply_point_loads_plane(
    spec: &Fem2dSpec,
    vertices: &[[f64; 2]],
    force: &mut [f64],
    dofs_per_node: usize,
) {
    for load in &spec.point_loads {
        if let Some(node) = nearest_node(vertices, [load.x, load.y]) {
            force[dofs_per_node * node] += load.fx;
            force[dofs_per_node * node + 1] += load.fy;
        }
    }
}

/// Nearest vertex index to `p`.
fn nearest_node(vertices: &[[f64; 2]], p: [f64; 2]) -> Option<usize> {
    let mut best = None;
    let mut best_d2 = f64::INFINITY;
    for (i, v) in vertices.iter().enumerate() {
        let d2 = (v[0] - p[0]).powi(2) + (v[1] - p[1]).powi(2);
        if d2 < best_d2 {
            best_d2 = d2;
            best = Some(i);
        }
    }
    best
}

/// Reduces, factorizes (sparse `LLᵀ`) and solves the global system.
fn solve_system(
    triplets: &[Triplet<usize, usize, f64>],
    force: &[f64],
    locked: &[bool],
    ndof: usize,
) -> Result<Vec<f64>, Fem2dError> {
    let free: Vec<usize> = (0..ndof).filter(|&d| !locked[d]).collect();
    let mut free_index = vec![usize::MAX; ndof];
    for (slot, &dof) in free.iter().enumerate() {
        free_index[dof] = slot;
    }
    let mut reduced: Vec<Triplet<usize, usize, f64>> = Vec::new();
    for t in triplets {
        let (i, j, v) = (t.row, t.col, t.val);
        if locked[i] || locked[j] || i > j {
            continue;
        }
        let (fi, fj) = (free_index[i], free_index[j]);
        if fi == usize::MAX || fj == usize::MAX || fi > fj {
            continue;
        }
        reduced.push(Triplet::new(fi, fj, v));
    }
    let n_free = free.len();
    if n_free == 0 {
        return Err(Fem2dError::Unstable {
            message: "every DOF is restrained — no free system to solve".to_owned(),
        });
    }
    let matrix = SparseColMat::<usize, f64>::try_new_from_triplets(n_free, n_free, &reduced)
        .map_err(|e| Fem2dError::Sparse {
            message: e.to_string(),
        })?;
    let symbolic =
        SymbolicLlt::try_new(matrix.symbolic(), Side::Upper).map_err(|e| Fem2dError::Unstable {
            message: format!("symbolic factorization failed: {e}"),
        })?;
    let llt = Llt::try_new_with_symbolic(symbolic, matrix.as_ref(), Side::Upper).map_err(|e| {
        Fem2dError::Unstable {
            message: format!("the restrained model is unstable ({e})"),
        }
    })?;
    let mut rhs = faer::Mat::<f64>::zeros(n_free, 1);
    for (slot, &dof) in free.iter().enumerate() {
        rhs[(slot, 0)] = force[dof];
    }
    llt.solve_in_place(&mut rhs);
    let mut dof_values = vec![0.0_f64; ndof];
    for (slot, &dof) in free.iter().enumerate() {
        dof_values[dof] = rhs[(slot, 0)];
    }
    Ok(dof_values)
}

/// Principal stresses `(σ1, σ2, θp rad)` in 2D.
fn principal_2d(sx: f64, sy: f64, txy: f64) -> (f64, f64, f64) {
    let mean = f64::midpoint(sx, sy);
    let radius = (((sx - sy) / 2.0).powi(2) + txy * txy).sqrt();
    // tan(2θp) = 2τxy/(σxx−σyy): the atan2 numerator carries the factor 2.
    let theta = 0.5 * (2.0 * txy).atan2(sx - sy);
    (mean + radius, mean - radius, theta)
}

/// Von Mises equivalent stress with optional plane-strain `σzz` coupling.
fn von_mises_plane(sx: f64, sy: f64, txy: f64, sigma_z_factor: f64) -> f64 {
    let sz = sigma_z_factor * (sx + sy);
    (((sx - sy).powi(2) + (sy - sz).powi(2) + (sz - sx).powi(2) + 6.0 * txy * txy) / 2.0).sqrt()
}

#[cfg(test)]
mod tests {
    use super::principal_2d;

    #[test]
    fn principal_angle_carries_two_tau() {
        // σxx=100, σyy=0, τxy=50 MPa -> tan2θp=100/100=1 -> θp=22.5°=π/8.
        let (s1, s2, th) = principal_2d(100e6, 0.0, 50e6);
        approx::assert_abs_diff_eq!(s1, 120.710_678e6, epsilon = 1.0);
        approx::assert_abs_diff_eq!(s2, -20.710_678e6, epsilon = 1.0);
        approx::assert_abs_diff_eq!(th, std::f64::consts::FRAC_PI_8, epsilon = 1e-12);
        // Pure shear stays at 45° (regression guard for the coincident case).
        let (_, _, th_shear) = principal_2d(0.0, 0.0, 40e6);
        approx::assert_abs_diff_eq!(th_shear, std::f64::consts::FRAC_PI_4, epsilon = 1e-12);
    }
}
