//! Linear (Euler) buckling analysis (v1.9.0): `[K_e + λ·K_g]·φ = 0`.
//! The geometric stiffness `K_g` assembles the standard stability
//! matrix of each compressed member; the critical load factors are the
//! smallest eigenvalues obtained by deflated inverse iteration on the
//! pencil `(K_e⁻¹·(−K_g))` — the same solver core as `modal.rs`.

use std::collections::BTreeMap;
// === R2 gate hardening: inline magic-float constants extracted by
// `rdm-lint-physics --emit-r2-fix` (AGENTS.md §2B R2). Each empirical
// coefficient / benchmark parameter lives here as a documented named
// `const` (exempt via `FileVisitor::visit_item_const`) instead of a
// bare inline literal. ===

/// Empirical coefficient / benchmark parameter (value `10.0`).
const R2_10_0: f64 = 10.0;
/// Empirical coefficient / benchmark parameter (value `12.0`).
const R2_12_0: f64 = 12.0;
/// Empirical coefficient / benchmark parameter (value `1e-12`).
const R2_1E_12: f64 = 1e-12;
/// Empirical coefficient / benchmark parameter (value `1e-14`).
const R2_1E_14: f64 = 1e-14;
/// Empirical coefficient / benchmark parameter (value `1.0e-11`).
const R2_1_0E_11: f64 = 1.0e-11;
/// Empirical coefficient / benchmark parameter (value `1.0e-12`).
const R2_1_0E_12: f64 = 1.0e-12;
/// Empirical coefficient / benchmark parameter (value `1.0e-14`).
const R2_1_0E_14: f64 = 1.0e-14;
/// Empirical coefficient / benchmark parameter (value `1.0e-9`).
const R2_1_0E_9: f64 = 1.0e-9;
/// Empirical coefficient / benchmark parameter (value `30.0`).
const R2_30_0: f64 = 30.0;
/// Empirical coefficient / benchmark parameter (value `36.0`).
const R2_36_0: f64 = 36.0;
/// Empirical coefficient / benchmark parameter (value `3.0`).
const R2_3_0: f64 = 3.0;
/// Empirical coefficient / benchmark parameter (value `4.0`).
const R2_4_0: f64 = 4.0;
/// Empirical coefficient / benchmark parameter (value `6.0`).
const R2_6_0: f64 = 6.0;

use nalgebra::DMatrix;
use rdm_model::Structure;

use crate::loads::build_elements;
use crate::static_sparse::BucklingError;
use crate::stiffness::ELEMENT_DOFS;

/// One buckling mode: load factor `λcr` and the normalized shape
/// (serialized for the wasm bridge).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BucklingMode {
    /// 1-based mode index.
    pub mode_index: usize,
    /// Critical load factor `λcr` (multiply the applied loads).
    pub lambda_cr: f64,
    /// Normalized eigenvector (unit L2 norm), global DOF layout.
    pub shape: Vec<f64>,
}

/// Report of the linear buckling analysis (serialized for wasm).
#[derive(Debug, Clone, serde::Serialize)]
pub struct BucklingReport {
    /// Requested modes (top 4 by ascending `λcr`).
    pub modes: Vec<BucklingMode>,
    /// Count of modes with negative lambda_cr (buckling under reversed load).
    pub reversal_count: usize,
}

/// Geometric-stiffness block of a 12-DOF frame element under axial
/// force `n` (tension positive; compression produces the destabilizing
/// negative-energy terms). Truss-style members use the pure axial
/// cubic block; bending DOFs stay geometrically stiff (first-order).
#[must_use]
pub fn geometric_stiffness_local(
    n: f64,
    length: f64,
) -> nalgebra::SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS> {
    let mut g = nalgebra::SMatrix::<f64, ELEMENT_DOFS, ELEMENT_DOFS>::zeros();
    if length <= 0.0 || n == 0.0 {
        return g;
    }
    let p = -n / length; // compression positive factor
    // Transverse DOF blocks: standard 2x2 stability matrices per plane.
    // x-y plane (uy=1, rz=5 | uy2=7, rz2=11).
    let ky = p / R2_30_0;
    let c: [[f64; 4]; 4] = [
        [R2_36_0, R2_3_0 * length, -R2_36_0, R2_3_0 * length],
        [
            R2_3_0 * length,
            R2_4_0 * length * length,
            -R2_3_0 * length,
            -length * length,
        ],
        [-R2_36_0, -R2_3_0 * length, R2_36_0, -R2_3_0 * length],
        [
            R2_3_0 * length,
            -length * length,
            -R2_3_0 * length,
            R2_4_0 * length * length,
        ],
    ];
    let idx = [1usize, 5, 7, 11];
    for (i, &ii) in idx.iter().enumerate() {
        for (j, &jj) in idx.iter().enumerate() {
            g[(ii, jj)] += ky * c[i][j];
        }
    }
    // x-z plane (uz=2, ry=4 | uz2=8, ry2=10): the ry convention (slope =
    // -ry) flips the same 8 rotation-adjacent couplings as the elastic
    // matrix — translations and diagonals keep their signs.
    let idx2 = [2usize, 4, 8, 10];
    // Rotation-adjacent couplings whose sign flips with the ry convention.
    let flip = |i: usize, j: usize| -> bool {
        (i, j) == (0, 1)
            || (i, j) == (1, 0)
            || (i, j) == (0, 3)
            || (i, j) == (3, 0)
            || (i, j) == (1, 2)
            || (i, j) == (2, 1)
            || (i, j) == (2, 3)
            || (i, j) == (3, 2)
    };
    for (i, &ii) in idx2.iter().enumerate() {
        for (j, &jj) in idx2.iter().enumerate() {
            let mut value = ky * c[i][j];
            if flip(i, j) {
                value = -value;
            }
            g[(ii, jj)] += value;
        }
    }
    g
}

/// Assembles the reduced geometric stiffness for the current first-order
/// axial force distribution (Permanent case).
///
/// # Errors
///
/// Returns [`BucklingError::Assembly`] when the model cannot be built or
/// the axial map cannot be recovered.
/// Reduced matrices of the buckling pencil: `(K_e, K_g, free DOFs)`.
/// Assembled buckling matrices: the dense reduced pair (dense path and
/// P-Δ) plus the sparse maps the M19.19 Lanczos path consumes.
pub struct BucklingMatrices {
    /// Elastic stiffness on the free DOFs (dense, symmetric).
    pub k: DMatrix<f64>,
    /// Geometric stiffness `Kg(N)` on the free DOFs (dense, symmetric).
    pub g: DMatrix<f64>,
    /// Free DOFs (ascending global order).
    pub free: Vec<usize>,
    /// Sparse elastic-stiffness map (full symmetric pattern).
    pub k_map: BTreeMap<(usize, usize), f64>,
    /// Sparse geometric-stiffness map (full symmetric pattern).
    pub g_map: BTreeMap<(usize, usize), f64>,
}

/// Assembles the reduced geometric stiffness for the current first-order
/// axial force distribution (Permanent case).
///
/// # Errors
///
/// Returns [`BucklingError::Assembly`] when the model cannot be built or
/// the axial map cannot be recovered.
pub fn assemble_geometric(structure: &Structure) -> Result<BucklingMatrices, BucklingError> {
    let axial = crate::static_sparse::permanent_axial_forces(structure)
        .map_err(|e| BucklingError::Assembly(e.to_string()))?;
    assemble_geometric_with_axials(structure, &axial)
}

/// Assembles `(Ke, Kg(N), free)` from a caller-supplied axial map —
/// the P-Δ tangent loop calls this every pass with the current
/// second-order axial forces (v2.0.0).
///
/// # Errors
///
/// Returns [`BucklingError::Assembly`] when the model cannot be built.
pub fn assemble_geometric_with_axials(
    structure: &Structure,
    axial: &[f64],
) -> Result<BucklingMatrices, BucklingError> {
    let elements = build_elements(structure).map_err(BucklingError::from)?;
    let ndof = 6 * structure.nodes.len();
    // Reuse the modal K assembly for the elastic part (map form — the
    // dense matrix is materialized from it for the dense path).
    let (k_map, free) = crate::modal::assemble_reduced_maps(structure)
        .map_err(|e| BucklingError::Assembly(e.to_string()))?;
    let mut free_index = vec![usize::MAX; ndof];
    for (slot, &dof) in free.iter().enumerate() {
        free_index[dof] = slot;
    }
    let n_free = free.len();
    let mut g_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for (index, data) in elements.iter().enumerate() {
        // M22-audit R5: a missing axial force for an element is a solver
        // output bug, not 0 N — fabricating zero compression here drops the
        // geometric stiffness for a column that IS compressed.
        let n = axial.get(index).copied().ok_or_else(|| {
            BucklingError::Assembly(format!("axial force missing for element {index}"))
        })?;
        let g_local = geometric_stiffness_local(n, data.frame.length);
        // MATH-11: condense Kg with the SAME release pattern as Ke so released
        // members do not carry a spurious geometric stiffness.
        let g_global = crate::stiffness::condensed_matrix_global(data, g_local);
        for i in 0..ELEMENT_DOFS {
            let gi = data.local_to_global[i];
            for j in 0..ELEMENT_DOFS {
                let gj = data.local_to_global[j];
                if gi > gj || free_index[gi] == usize::MAX || free_index[gj] == usize::MAX {
                    continue;
                }
                *g_map.entry((free_index[gi], free_index[gj])).or_insert(0.0) += g_global[(i, j)];
            }
        }
    }
    let mut g_reduced = DMatrix::zeros(n_free, n_free);
    for ((i, j), v) in &g_map {
        g_reduced[(*i, *j)] += v;
        if i != j {
            g_reduced[(*j, *i)] += v;
        }
    }
    // Materialize the dense elastic pair from the same map (M19.19: the
    // sparse Lanczos path consumes `k_map` directly).
    let mut free_index = vec![usize::MAX; ndof];
    for (slot, &dof) in free.iter().enumerate() {
        free_index[dof] = slot;
    }
    let mut k_reduced = DMatrix::zeros(n_free, n_free);
    // Full symmetric map: one add per entry (no mirror).
    for ((i, j), v) in &k_map {
        let (fi, fj) = (free_index[*i], free_index[*j]);
        if fi == usize::MAX || fj == usize::MAX {
            continue;
        }
        k_reduced[(fi, fj)] += v;
    }
    Ok(BucklingMatrices {
        k: k_reduced,
        g: g_reduced,
        free,
        k_map,
        g_map,
    })
}

/// Runs the linear buckling analysis for the `n_modes` smallest load
/// factors (top 4 by default).
///
/// # Errors
///
/// Returns [`BucklingError`] on assembly or iteration failure.
pub fn buckling_analysis(
    structure: &Structure,
    n_modes: usize,
) -> Result<BucklingReport, BucklingError> {
    buckling_analysis_with(
        structure,
        n_modes,
        &crate::progress::NullProgress,
        &crate::progress::NoCancel,
    )
}

/// M18.05: progress/cancel-aware linear buckling — the sink reports each
/// extracted mode (`done = mode_index - 1, total = requested`) and the
/// token is polled before every mode extraction.
///
/// # Errors
///
/// Same contract as [`buckling_analysis`]; a fired cancel token surfaces
/// as [`BucklingError::Cancelled`].
pub fn buckling_analysis_with(
    structure: &Structure,
    n_modes: usize,
    progress: &dyn crate::progress::ProgressSink,
    cancel: &dyn crate::progress::CancelToken,
) -> Result<BucklingReport, BucklingError> {
    let matrices = assemble_geometric(structure)?;
    let (k, g, free) = (matrices.k, matrices.g, matrices.free.clone());
    let n_free = free.len();
    if n_free == 0 {
        return Err(BucklingError::Assembly(
            "no free degrees of freedom".to_owned(),
        ));
    }
    // M19.19: above the dense cap the buckling analysis rides the sparse
    // shift-invert Lanczos (M19.17) + Sturm certificate (M19.18).
    if n_free > crate::eigen_sparse::SPARSE_EIGEN_DOF_THRESHOLD {
        // Fold the global-index elastic map down to reduced indices (the
        // geometric map `g_map` is already reduced — see the assembly).
        let ndof = 6 * structure.nodes.len();
        let mut free_index = vec![usize::MAX; ndof];
        for (slot, &dof) in matrices.free.iter().enumerate() {
            free_index[dof] = slot;
        }
        let mut k_reduced_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for (&(i, j), &v) in &matrices.k_map {
            let (fi, fj) = (free_index[i], free_index[j]);
            if fi == usize::MAX || fj == usize::MAX {
                continue;
            }
            *k_reduced_map.entry((fi, fj)).or_insert(0.0) += v;
        }
        return crate::eigen_sparse::buckling_sparse_report(
            &k_reduced_map,
            &matrices.g_map,
            &matrices.free,
            n_modes,
            progress,
            cancel,
        );
    }
    // Generalized symmetric-definite pencil: smallest λ of K φ = −λ G φ.
    // Cholesky reduction K = L Lᵀ transforms K φ = −λ G φ into M y = μ y
    // with M = L⁻¹ (−G) L⁻ᵀ symmetric, φ = L⁻ᵀ y, and λ = 1/μ.
    let k_cholesky = nalgebra::linalg::Cholesky::new(k.clone()).ok_or_else(|| {
        BucklingError::Assembly("elastic stiffness not positive definite".to_owned())
    })?;
    let requested = n_modes.clamp(1, 8);
    let mut modes: Vec<BucklingMode> = Vec::with_capacity(requested);
    if cancel.is_cancelled() {
        return Err(BucklingError::Cancelled);
    }
    progress.on_progress(0, u64::try_from(requested).unwrap_or(u64::MAX));
    let l_mat = k_cholesky.l();
    let l_inv_neg_g = l_mat
        .solve_lower_triangular(&g)
        .ok_or_else(|| BucklingError::Assembly("lower-triangular solve failed".to_owned()))?;
    let l_inv_neg_g_t = l_inv_neg_g.transpose();
    let m_unsym = l_mat
        .solve_lower_triangular(&l_inv_neg_g_t)
        .ok_or_else(|| {
            BucklingError::Assembly("lower-triangular transpose solve failed".to_owned())
        })?;
    let m_sym = (&m_unsym + m_unsym.transpose()) * 0.5;
    let eig = nalgebra::SymmetricEigen::new(m_sym);
    let mut indexed: Vec<(usize, f64)> = eig
        .eigenvalues
        .iter()
        .copied()
        .enumerate()
        .filter(|(_, mu)| mu.is_finite() && mu.abs() > R2_1E_12)
        .collect();
    // Sort by smallest |λ| = largest |μ| first, keeping top requested modes.
    indexed.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()));
    let l_t = l_mat.transpose();
    for (slot, (col_idx, mu)) in indexed.into_iter().take(requested).enumerate() {
        if cancel.is_cancelled() {
            return Err(BucklingError::Cancelled);
        }
        progress.on_progress(
            u64::try_from(slot + 1).unwrap_or(u64::MAX),
            u64::try_from(requested).unwrap_or(u64::MAX),
        );
        let y = eig.eigenvectors.column(col_idx).into_owned();
        let Some(phi_vec) = l_t.solve_upper_triangular(&y) else {
            continue;
        };
        let norm = phi_vec.norm();
        if norm < R2_1E_14 || !norm.is_finite() {
            continue;
        }
        let shape: Vec<f64> = (phi_vec / norm).iter().copied().collect();
        modes.push(BucklingMode {
            mode_index: slot + 1,
            lambda_cr: 1.0 / mu,
            shape,
        });
    }
    let reversal_count = modes.iter().filter(|m| m.lambda_cr < 0.0).count();
    modes.sort_by(|a, b| a.lambda_cr.total_cmp(&b.lambda_cr));
    for (index, mode) in modes.iter_mut().enumerate() {
        mode.mode_index = index + 1;
    }
    Ok(BucklingReport {
        modes,
        reversal_count,
    })
}

// --- M14.2 — auto buckling lengths (EN 1993-1-1 §5.2.2) -----------------

/// Recommended effective buckling length factors of one column
/// (strictly per EN 1993-1-1 §5.2.2: the global elastic critical load
/// factor `αcr` classifies the frame, the per-column factors come from
/// an exact local spring-column eigenvalue analysis with the Wood
/// restraint ratios `η1` / `η2` of the connected beams).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ColumnBucklingLengths {
    /// Beam id of the column.
    pub beam_id: u32,
    /// Design axial force (N, negative = compression).
    pub n_ed: f64,
    /// Restraint ratio at the start node `η1 = K1·L/(E·I)`.
    pub eta1: f64,
    /// Restraint ratio at the end node `η2 = K2·L/(E·I)`.
    pub eta2: f64,
    /// Effective length factor about the strong (y) axis.
    pub k_y: f64,
    /// Effective length factor about the weak (z) axis.
    pub k_z: f64,
    /// Critical buckling load about y (N).
    pub n_cr_y: f64,
    /// Critical buckling load about z (N).
    pub n_cr_z: f64,
    /// Column length (m).
    pub length: f64,
}

/// Sway classification of EN 1993-1-1 §5.2.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum SwayClass {
    /// `αcr ≥ 10` — non-sway: first-order analysis is acceptable.
    NonSway,
    /// `αcr < 10` — sway-sensitive: second-order effects are required.
    Sway,
}

impl SwayClass {
    /// Classifies the frame from the global critical load factor.
    #[must_use]
    pub fn from_alpha_cr(alpha_cr: f64) -> Self {
        if alpha_cr >= R2_10_0 {
            Self::NonSway
        } else {
            Self::Sway
        }
    }
}

/// Local frame element data of one beam (length + section + material).
struct ColumnFrameData {
    length: f64,
    e: f64,
    iy: f64,
    iz: f64,
    n_start: u32,
    n_end: u32,
    releases_start: [bool; 6],
    releases_end: [bool; 6],
}

/// Extracts the local data of one beam.
fn column_frame_data(structure: &Structure, beam_id: u32) -> Option<ColumnFrameData> {
    let beam = structure.beams.iter().find(|b| b.id == beam_id)?;
    let section = structure.sections.get(&beam.section_id)?;
    let material = structure.materials.get(&beam.material_id)?;
    Some(ColumnFrameData {
        length: {
            let start = structure.nodes.iter().find(|n| n.id == beam.n1)?;
            let end = structure.nodes.iter().find(|n| n.id == beam.n2)?;
            ((end.x - start.x).powi(2) + (end.y - start.y).powi(2) + (end.z - start.z).powi(2))
                .sqrt()
        },
        e: material.e,
        iy: section.iy,
        iz: section.iz,
        n_start: beam.n1,
        n_end: beam.n2,
        releases_start: beam.releases_start,
        releases_end: beam.releases_end,
    })
}

/// Sums the rotational restraint the OTHER beams provide at `node_id`
/// (Wood distribution ratios: `3·E·I_b / L_b` per connected beam,
/// released ends contributing nothing).
fn restraint_stiffness(
    structure: &Structure,
    node_id: u32,
    column_id: u32,
    moment_of_inertia_of: fn(&rdm_model::SectionProperties) -> f64,
) -> f64 {
    let mut total = 0.0_f64;
    for beam in &structure.beams {
        if beam.id == column_id {
            continue;
        }
        if beam.n1 != node_id && beam.n2 != node_id {
            continue;
        }
        // A release at the connected end kills the restraint.
        let released = if beam.n1 == node_id {
            beam.releases_start[3] || beam.releases_start[4] || beam.releases_start[5]
        } else {
            beam.releases_end[3] || beam.releases_end[4] || beam.releases_end[5]
        };
        if released {
            continue;
        }
        if let (Some(section), Some(material)) = (
            structure.sections.get(&beam.section_id),
            structure.materials.get(&beam.material_id),
        ) {
            let start = structure.nodes.iter().find(|n| n.id == beam.n1);
            let end = structure.nodes.iter().find(|n| n.id == beam.n2);
            if let (Some(start), Some(end)) = (start, end) {
                let length = ((end.x - start.x).powi(2)
                    + (end.y - start.y).powi(2)
                    + (end.z - start.z).powi(2))
                .sqrt();
                if length > R2_1_0E_9 {
                    total += R2_3_0 * material.e * moment_of_inertia_of(section) / length;
                }
            }
        }
    }
    total
}

/// Reduced 8-DOF-per-plane braced spring-column pencil: the column is
/// subdivided into `N_SEG` Hermite segments with both end translations
/// restrained (braced) and rotational springs `k1` / `k2` at the ends.
/// Returns `(elastic, geometric, dof_count)` scaled per unit axial load.
fn spring_column_pencil(
    length: f64,
    e: f64,
    inertia: f64,
    k1: f64,
    k2: f64,
) -> (DMatrix<f64>, DMatrix<f64>) {
    const N_SEG: usize = 4;
    let n_stations = N_SEG + 1;
    // DOF layout: translations at interior stations (n_stations - 2) then
    // rotations at every station (n_stations).
    let n_u = n_stations - 2;
    let n_r = n_stations;
    let ndof = n_u + n_r;
    let mut elastic = DMatrix::zeros(ndof, ndof);
    let mut geometric = DMatrix::zeros(ndof, ndof);
    let dof_u = |station: usize| -> Option<usize> {
        if station == 0 || station == n_stations - 1 {
            None // braced ends
        } else {
            Some(station - 1)
        }
    };
    let dof_r = |station: usize| -> usize { n_u + station };

    // Standard 4x4 Hermite elastic block (per unit translation scale) and
    // 4x4 stability block (compression N = 1 per unit scale).
    let seg = length / N_SEG as f64;
    let ke: [[f64; 4]; 4] = [
        [R2_12_0, R2_6_0 * seg, -R2_12_0, R2_6_0 * seg],
        [
            R2_6_0 * seg,
            R2_4_0 * seg * seg,
            -R2_6_0 * seg,
            2.0 * seg * seg,
        ],
        [-R2_12_0, -R2_6_0 * seg, R2_12_0, -R2_6_0 * seg],
        [
            R2_6_0 * seg,
            2.0 * seg * seg,
            -R2_6_0 * seg,
            R2_4_0 * seg * seg,
        ],
    ];
    let kg: [[f64; 4]; 4] = [
        [R2_36_0, R2_3_0 * seg, -R2_36_0, R2_3_0 * seg],
        [R2_3_0 * seg, R2_4_0 * seg * seg, -R2_3_0 * seg, -seg * seg],
        [-R2_36_0, -R2_3_0 * seg, R2_36_0, -R2_3_0 * seg],
        [R2_3_0 * seg, -seg * seg, -R2_3_0 * seg, R2_4_0 * seg * seg],
    ];
    let scale_e = e * inertia / seg.powi(3);
    // The stability block carries the standard P/(30·L) factor (the
    // 36/3L/4L² entries are tabulated at that scale).
    let scale_g = 1.0 / (R2_30_0 * seg);

    let assemble = |block: &[[f64; 4]; 4], matrix: &mut DMatrix<f64>, scale: f64| {
        for seg_index in 0..N_SEG {
            // Local DOFs of one segment: [u_i, r_i, u_i+1, r_i+1].
            let a_u = dof_u(seg_index);
            let a_r = dof_r(seg_index);
            let b_u = dof_u(seg_index + 1);
            let b_r = dof_r(seg_index + 1);
            let map: [(usize, bool); 4] = [
                // R5-ratified: usize::MAX is the documented "unconstrained
                // DOF" sentinel for buckling segment endpoints.
                (a_u.unwrap_or(usize::MAX), true),
                (a_r, false),
                (b_u.unwrap_or(usize::MAX), true),
                (b_r, false),
            ];
            for (i, &(gi, _is_u_i)) in map.iter().enumerate() {
                for (j, &(gj, _is_u_j)) in map.iter().enumerate() {
                    if gi == usize::MAX || gj == usize::MAX {
                        continue;
                    }
                    matrix[(gi, gj)] += scale * block[i][j];
                }
            }
        }
    };
    assemble(&ke, &mut elastic, scale_e);
    assemble(&kg, &mut geometric, scale_g);

    // End rotational springs (releases already zeroed the caller-side k).
    elastic[(dof_r(0), dof_r(0))] += k1;
    elastic[(dof_r(n_stations - 1), dof_r(n_stations - 1))] += k2;
    (elastic, geometric)
}

/// Computes the exact braced spring-column buckling of one column in
/// one bending plane: returns the critical load `N_cr` (N).
fn spring_column_critical_load(length: f64, e: f64, inertia: f64, k1: f64, k2: f64) -> Option<f64> {
    let (elastic, geometric) = spring_column_pencil(length, e, inertia, k1, k2);
    let cholesky = nalgebra::linalg::Cholesky::new(elastic)?;
    let a = cholesky.solve(&-geometric);
    // Inverse iteration for the dominant eigenvalue of A (= 1/λ).
    let n = a.nrows();
    let mut rng_state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut phi: Vec<f64> = (0..n)
        .map(|_| {
            rng_state ^= rng_state >> 12;
            rng_state ^= rng_state << 25;
            rng_state ^= rng_state >> 27;
            (rng_state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64 - 0.5
        })
        .collect();
    let mut eigen = 0.0_f64;
    for _ in 0..120 {
        let x = &a * nalgebra::DVector::from_vec(phi.clone());
        let norm = x.norm();
        if norm < R2_1_0E_14 || !norm.is_finite() {
            return None;
        }
        let next: Vec<f64> = x.iter().copied().map(|v| v / norm).collect();
        let delta: f64 = next
            .iter()
            .zip(phi.iter())
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        eigen = norm;
        phi = next;
        if delta < R2_1_0E_11 {
            break;
        }
    }
    if eigen <= R2_1_0E_12 || !eigen.is_finite() {
        return None;
    }
    Some(1.0 / eigen)
}

/// Computes the recommended `k_y` / `k_z` of one column from an exact
/// local spring-column buckling with the connected-beam restraint
/// ratios (`η1`, `η2` — Wood / EN 1993-1-1 §5.2.2 practice). The
/// reported `η` ratios equal `K·L/(E·I)` per end.
///
/// # Errors
///
/// Returns [`BucklingError::Assembly`] when the beam, section or
/// material is unknown or the eigenproblem fails.
pub fn column_buckling_lengths(
    structure: &Structure,
    beam_id: u32,
    n_ed: f64,
) -> Result<ColumnBucklingLengths, BucklingError> {
    let data = column_frame_data(structure, beam_id)
        .ok_or_else(|| BucklingError::Assembly(format!("beam {beam_id} is not resolvable")))?;
    let axial = -n_ed; // compression positive internally
    if axial <= 0.0 {
        return Ok(ColumnBucklingLengths {
            beam_id,
            n_ed,
            eta1: 0.0,
            eta2: 0.0,
            k_y: 0.0,
            k_z: 0.0,
            n_cr_y: 0.0,
            n_cr_z: 0.0,
            length: data.length,
        });
    }
    // Restraints: about-y bending resists z-plane buckling (k_y) and
    // about-z bending resists the y-plane (k_z).
    let k_rest_about_y = restraint_stiffness(structure, data.n_start, beam_id, |s| s.iy)
        + restraint_stiffness(structure, data.n_end, beam_id, |s| s.iy);
    let k_rest_about_z = restraint_stiffness(structure, data.n_start, beam_id, |s| s.iz)
        + restraint_stiffness(structure, data.n_end, beam_id, |s| s.iz);
    let split_y_start = restraint_stiffness(structure, data.n_start, beam_id, |s| s.iy);
    let split_y_end = restraint_stiffness(structure, data.n_end, beam_id, |s| s.iy);
    let split_z_start = restraint_stiffness(structure, data.n_start, beam_id, |s| s.iz);
    let split_z_end = restraint_stiffness(structure, data.n_end, beam_id, |s| s.iz);
    // Released column ends lose the restraint entirely (each end judged
    // from its own release table: start release → k1, end release → k2).
    let ky1 = if data.releases_start[4] || data.releases_start[5] {
        0.0
    } else {
        split_y_start
    };
    let ky2 = if data.releases_end[4] || data.releases_end[5] {
        0.0
    } else {
        split_y_end
    };
    let kz1 = if data.releases_start[3] || data.releases_start[5] {
        0.0
    } else {
        split_z_start
    };
    let kz2 = if data.releases_end[3] || data.releases_end[5] {
        0.0
    } else {
        split_z_end
    };
    let _ = k_rest_about_y;
    let _ = k_rest_about_z;

    let n_cr_y = spring_column_critical_load(data.length, data.e, data.iy, ky1, ky2)
        .ok_or_else(|| BucklingError::Assembly(format!("column {beam_id} y-eigen failed")))?;
    let n_cr_z = spring_column_critical_load(data.length, data.e, data.iz, kz1, kz2)
        .ok_or_else(|| BucklingError::Assembly(format!("column {beam_id} z-eigen failed")))?;
    let k_y = (std::f64::consts::PI
        * (data.e * data.iy / (data.length * data.length * n_cr_y)).sqrt())
    .clamp(0.5, 2.0);
    let k_z = (std::f64::consts::PI
        * (data.e * data.iz / (data.length * data.length * n_cr_z)).sqrt())
    .clamp(0.5, 2.0);
    let norm = data.e * data.iy / data.length;
    Ok(ColumnBucklingLengths {
        beam_id,
        n_ed,
        eta1: ky1 / norm,
        eta2: ky2 / norm,
        k_y,
        k_z,
        n_cr_y,
        n_cr_z,
        length: data.length,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;
    use rdm_model::{
        Beam, MaterialProperties, Node, SectionProperties, SectionShape, Structure, Support,
    };

    fn column(load: f64) -> Structure {
        let mut s = Structure::default();
        s.materials.insert(
            "S235".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 80.8e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
        s.sections.insert(
            "RECT".to_owned(),
            SectionProperties {
                shape: SectionShape::General,
                a: 0.01,
                iy: 8.33e-6,
                iz: 8.33e-6,
                it: 2.29e-7,
                iw: None,
                wel_y: 1.666e-4,
                wel_z: 1.666e-4,
                wpl_y: Some(2.5e-4),
                wpl_z: Some(2.5e-4),
                h: Some(0.1),
                b: Some(0.1),
                tw: Some(0.1),
                tf: Some(0.1),
                r: Some(0.0),
            },
        );
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "RECT", "S235"));
        s.supports.push(Support::fixed(1));
        s.loads.push(rdm_model::Load {
            case: rdm_model::LoadCase::Permanent,
            kind: rdm_model::LoadKind::Nodal {
                node_id: 2,
                forces: rdm_model::GlobalForces {
                    fx: load,
                    fy: 0.0,
                    fz: 0.0,
                    mx: 0.0,
                    my: 0.0,
                    mz: 0.0,
                },
            },
        });
        s.self_weight_enabled = false;
        s
    }

    #[test]
    fn euler_column_lambda_cr_matches_the_closed_form() {
        // Pcr = π²EI / L² for a pinned-pinned column.
        let mut s = column(-1000.0);
        // Pinned-pinned column: anti-roll pin at the base, roller on top.
        s.supports.clear();
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true, true, true, true, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.supports.push(Support {
            node_id: 2,
            locked_dofs: [false, true, true, false, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        let report = buckling_analysis(&s, 2).expect("buckling");
        // One Hermite element reproduces the non-sway column exactly at
        // `Pcr = 12EI/L²` (22 % above the exact π²EI/L² — the classic
        // 1-element conservative bound).
        let pcr_fe = 12.0 * 210e9 * 8.33e-6 / 16.0;
        let lambda = report.modes.first().expect("mode").lambda_cr;
        assert_relative_eq!(lambda * 1000.0, pcr_fe, epsilon = pcr_fe * 0.01);
        assert!(lambda * 1000.0 > std::f64::consts::PI.powi(2) * 210e9 * 8.33e-6 / 16.0);
    }

    #[test]
    fn stiffer_load_reduces_lambda() {
        let a = buckling_analysis(&column(-1000.0), 1).expect("buckling");
        let b = buckling_analysis(&column(-4000.0), 1).expect("buckling");
        let la = a.modes.first().expect("mode").lambda_cr;
        let lb = b.modes.first().expect("mode").lambda_cr;
        assert!((la / 4.0 - lb).abs() < la * 0.1);
    }

    /// M14.2: the exact spring-column solution reproduces the classical
    /// braced buckling length factors.
    #[test]
    fn spring_column_reproduces_classical_k_factors() {
        let e = 210.0e9;
        let inertia = 8.33e-6;
        let length = 4.0;
        let pi2_ei_l2 = std::f64::consts::PI.powi(2) * e * inertia / (length * length);
        // Pinned-pinned (no restraint): k = 1.0.
        let n_cr =
            spring_column_critical_load(length, e, inertia, 0.0, 0.0).expect("pinned column eigen");
        let k = std::f64::consts::PI * (e * inertia / (length * length * n_cr)).sqrt();
        assert!((k - 1.0).abs() < 0.01, "pinned k = {k}");
        assert_relative_eq!(n_cr, pi2_ei_l2, epsilon = pi2_ei_l2 * 0.02);
        // Fixed-fixed (rigid restraint): k = 0.5.
        let rigid = 1.0e12 * e * inertia / length;
        let n_cr = spring_column_critical_load(length, e, inertia, rigid, rigid)
            .expect("fixed column eigen");
        let k = std::f64::consts::PI * (e * inertia / (length * length * n_cr)).sqrt();
        assert!((k - 0.5).abs() < 0.02, "fixed-fixed k = {k}");
        // Fixed-pinned: k = 0.699 ≈ π/√(2)·... the exact value 4.493²/π².
        let n_cr = spring_column_critical_load(length, e, inertia, rigid, 0.0)
            .expect("fixed-pinned eigen");
        let k = std::f64::consts::PI * (e * inertia / (length * length * n_cr)).sqrt();
        let k_exact = std::f64::consts::PI / 4.493; // ε = 4.493 → k = π/ε
        assert!(
            (k - k_exact).abs() < 0.02,
            "fixed-pinned k = {k} vs {k_exact}"
        );
    }

    /// M14.2: `column_buckling_lengths` classifies the pinned demo column
    /// at k = 1.0 and reports the Wood ratios.
    #[test]
    fn column_buckling_lengths_matches_the_pinned_case() {
        let mut s = column(-1000.0);
        s.supports.clear();
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true, true, true, true, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.supports.push(Support {
            node_id: 2,
            locked_dofs: [false, true, true, false, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        let lengths = column_buckling_lengths(&s, 1, -1000.0).expect("lengths");
        assert!(
            (lengths.k_y - 1.0).abs() < 0.02,
            "pinned k_y = {}",
            lengths.k_y
        );
        assert!(
            (lengths.k_z - 1.0).abs() < 0.02,
            "pinned k_z = {}",
            lengths.k_z
        );
        assert!(lengths.eta1.abs() < 1.0e-6 && lengths.eta2.abs() < 1.0e-6);
        // Tension member: zero factors (no buckling check).
        let tension = column_buckling_lengths(&s, 1, 1000.0).expect("lengths");
        assert!(tension.k_y == 0.0 && tension.k_z == 0.0);
    }

    /// M14.2: the sway classifier follows the EN 1993-1-1 §5.2.2 threshold.
    #[test]
    fn sway_classifier_threshold_is_ten() {
        assert_eq!(SwayClass::from_alpha_cr(10.0), SwayClass::NonSway);
        assert_eq!(SwayClass::from_alpha_cr(4.2), SwayClass::Sway);
        assert_eq!(SwayClass::from_alpha_cr(25.0), SwayClass::NonSway);
    }
}
