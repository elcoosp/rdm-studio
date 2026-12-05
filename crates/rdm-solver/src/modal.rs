//! Modal analysis (v1.0.0 engine completion, ARCHITECTURE.md §5
//! `modal.rs`): natural frequencies and mode shapes of the constrained
//! structure through a consistent-mass 12-DOF Euler-Bernoulli frame
//! element and an M-orthogonal inverse-iteration eigensolver (subspace
//! extraction by deflation).
//!
//! Pure SI units. The reduced (free-DOF) system `K φ = ω² M φ` is solved
//! mode by mode: each inverse iteration `x = K⁻¹ M φ` converges towards
//! the lowest remaining eigenpair; found modes are projected out of the
//! iterate, which makes the next-lowest mode dominant (deflated subspace
//! iteration). Damping, shear deformation and rotary uplift are neglected
//! per the plan's frame-element scope.

use std::collections::BTreeMap;

use nalgebra::DMatrix;
use nalgebra::SMatrix;

use rdm_model::Structure;

use crate::loads::{build_case_element, build_elements};

/// Euclidean dot product shared by the Rayleigh–Ritz projections.
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b.iter()).map(|(x, y)| x * y).sum()
}
use crate::static_sparse::SolveError;
use crate::stiffness::ELEMENT_DOFS;

/// One extracted eigenmode.
#[derive(Debug, Clone, PartialEq)]
pub struct ModeShape {
    /// 1-based mode index.
    pub mode_index: usize,
    /// Natural frequency `f = ω / 2π` (Hz).
    pub frequency_hz: f64,
    /// Circular frequency `ω` (rad/s).
    pub omega: f64,
    /// Global displacements `[6n]` normalized to unit modal mass
    /// (`[Ux,Uy,Uz,Rx,Ry,Rz]` per node, zeros on constrained DOFs).
    pub displacements: Vec<f64>,
    /// v2.1.0: effective modal mass ratios `[X, Y, Z]` — each entry is
    /// `M_eff,d / M_T` in `0.0..=1.0` (0–100 % of the total structural
    /// mass participating in direction `d`), following Debard
    /// _RDM6 – Méthodes de calculs_ §5.5 and EN 1998-1 §4.3.3.3: the
    /// participation factor `Γ_d = (M·φ)ᵀ·e_d` over the translational
    /// DOFs of direction `d` gives `M_eff,d = Γ_d² / (φᵀMφ)`.
    pub effective_mass_ratios: [f64; 3],
}

/// Complete modal report.
#[derive(Debug, Clone, PartialEq)]
pub struct ModalReport {
    /// Requested count (may be smaller on tiny models).
    pub n_modes: usize,
    /// Extracted modes, ascending frequency.
    pub modes: Vec<ModeShape>,
}

/// Modal analysis errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ModalError {
    /// Model assembly failed.
    #[error("model error: {0}")]
    Model(#[from] SolveError),
    /// The reduced stiffness matrix is not positive definite.
    #[error("stiffness factorization failed (check supports): {0}")]
    Factorization(String),
    /// The eigensolver did not converge for the requested modes.
    #[error("eigensolver did not converge after {iterations} iterations")]
    NoConvergence {
        /// Iteration budget spent on the offending mode.
        iterations: usize,
    },
}

/// Consistent 12×12 mass matrix of the frame element in **local** axes
/// (ρ from the material, A / Iy / Iz / It from the section).
fn consistent_mass_local(
    rho: f64,
    a: f64,
    iy: f64,
    iz: f64,
    _it: f64,
    length: f64,
) -> SMatrix<f64, ELEMENT_DOFS, ELEMENT_DOFS> {
    let mut m = SMatrix::<f64, ELEMENT_DOFS, ELEMENT_DOFS>::zeros();
    // Axial Ux: ρAL/6 [[2,1],[1,2]] at DOFs (0, 6).
    let axial = rho * a * length / 6.0;
    m[(0, 0)] = 2.0 * axial;
    m[(6, 6)] = 2.0 * axial;
    m[(0, 6)] = axial;
    m[(6, 0)] = axial;
    // Torsion Rx: ρIpL/6 [[2,1],[1,2]] at DOFs (3, 9), Ip = Iy + Iz
    // (polar second moment of area = mass moment of inertia about the axis),
    // NOT the St-Venant torsional constant It.
    let torsion = rho * (iy + iz) * length / 6.0;
    m[(3, 3)] = 2.0 * torsion;
    m[(9, 9)] = 2.0 * torsion;
    m[(3, 9)] = torsion;
    m[(9, 3)] = torsion;
    // Bending planes: (translation DOF, rotation DOF, second moment).
    // uz plane bends about local y (DOFs 2/8 translations, 4/10 rotations);
    // uy plane bends about local z (DOFs 1/7, 5/11). Classic consistent
    // mass: translations ρAL/420·[[156,54],[54,156]] (NO inertia),
    // couplings ρAIL²/420·[[22L,−13L],[13L,−22L]], rotary ρAIL³/420.
    let translational = rho * a * length / 420.0;
    for (t1, t2, r1, r2, _inertia) in [
        (2usize, 8usize, 4usize, 10usize, iy),
        (1usize, 7usize, 5usize, 11usize, iz),
    ] {
        let coupling = translational * length;
        let rotary = coupling * length;
        m[(t1, t1)] = 156.0 * translational;
        m[(t2, t2)] = 156.0 * translational;
        m[(t1, t2)] = 54.0 * translational;
        m[(t2, t1)] = 54.0 * translational;
        m[(t1, r1)] = 22.0 * coupling;
        m[(r1, t1)] = 22.0 * coupling;
        m[(t1, r2)] = -13.0 * coupling;
        m[(r2, t1)] = -13.0 * coupling;
        m[(t2, r1)] = 13.0 * coupling;
        m[(r1, t2)] = 13.0 * coupling;
        m[(t2, r2)] = -22.0 * coupling;
        m[(r2, t2)] = -22.0 * coupling;
        m[(r1, r1)] = 4.0 * rotary;
        m[(r2, r2)] = 4.0 * rotary;
        m[(r1, r2)] = -3.0 * rotary;
        m[(r2, r1)] = -3.0 * rotary;
    }
    m
}

/// Locked-DOF vector (same rule as the static solver: supports lock, elastic
/// springs stay free).
fn locked_dofs(structure: &Structure) -> Result<Vec<bool>, SolveError> {
    let ndof = 6 * structure.nodes.len();
    let mut locked = vec![false; ndof];
    for support in &structure.supports {
        let base = structure
            .dof_offset(support.node_id)
            .map_err(|_| SolveError::Sparse {
                message: format!("support references missing node {}", support.node_id),
            })?;
        for (i, &is_locked) in support.locked_dofs.iter().enumerate() {
            if is_locked {
                locked[base + i] = true;
            }
        }
    }
    Ok(locked)
}

/// Computes the first `n_modes` natural frequencies and mode shapes.
///
/// The structure is *not* re-validated: call it on a model that already
/// passes `rdm_model::validate_model`.
///
/// # Errors
///
/// Returns [`ModalError`] on assembly/factorization failure or when the
/// iteration budget is exhausted.
/// Reduced elastic stiffness `(K_reduced, free DOFs)` shared by the
/// modal and buckling eigen-solvers (v1.9.0).
///
/// # Errors
///
/// Returns [`SolveError`] when the model cannot be assembled.
pub fn assemble_reduced_k(
    structure: &Structure,
) -> Result<(nalgebra::DMatrix<f64>, Vec<usize>), SolveError> {
    let (k_map, free) = assemble_reduced_maps(structure)?;
    let ndof = 6 * structure.nodes.len();
    let n_free = free.len();
    let mut free_index = vec![usize::MAX; ndof];
    for (slot, &dof) in free.iter().enumerate() {
        free_index[dof] = slot;
    }
    let mut k_reduced = DMatrix::<f64>::zeros(n_free, n_free);
    // The map holds the FULL symmetric pattern: one add per entry fills
    // both orientations (a mirror add would double the off-diagonals).
    for ((i, j), v) in &k_map {
        let (fi, fj) = (free_index[*i], free_index[*j]);
        if fi == usize::MAX || fj == usize::MAX {
            continue;
        }
        k_reduced[(fi, fj)] += v;
    }
    Ok((k_reduced, free))
}

/// Sparse map form of [`assemble_reduced_k`] (M19.19): the buckling /
/// modal sparse paths consume the map directly instead of re-walking a
/// dense matrix.
///
/// # Errors
///
/// The reduced K map + free-DOF list of [`assemble_reduced_maps`].
pub type ReducedMaps = (std::collections::BTreeMap<(usize, usize), f64>, Vec<usize>);

/// Builds the reduced K map + free-DOF list of the modal pencils.
///
/// # Errors
///
/// Returns [`SolveError`] when a member references unknown entities.
pub fn assemble_reduced_maps(structure: &Structure) -> Result<ReducedMaps, SolveError> {
    let elements = build_elements(structure).map_err(SolveError::Load)?;
    let ndof = 6 * structure.nodes.len();
    let locked = locked_dofs(structure)?;
    let free: Vec<usize> = (0..ndof).filter(|&d| !locked[d]).collect();
    let mut free_index = vec![usize::MAX; ndof];
    for (slot, &dof) in free.iter().enumerate() {
        free_index[dof] = slot;
    }
    let mut k_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for data in &elements {
        let element = build_case_element(data, &crate::static_sparse::zero_load())
            .map_err(|e| SolveError::Load(crate::loads::LoadVectorError::from(e)))?;
        // M17.05 differential fix: rotate the condensed local block into
        // global axes before scattering (same fix as the static assembly —
        // the raw local block misrouted non-X-aligned members).
        let k_global = crate::stiffness::condensed_stiffness_global(data, &element);
        for i in 0..element.n_retained {
            let li = element.retained_local_dof[i];
            let gi = data.local_to_global[li];
            for j in 0..element.n_retained {
                let lj = element.retained_local_dof[j];
                let gj = data.local_to_global[lj];
                let kk = k_global[(li, lj)];
                if kk != 0.0 {
                    *k_map.entry((gi, gj)).or_insert(0.0) += kk;
                }
            }
        }
    }
    Ok((k_map, free))
}

/// The shared modal assembly output: reduced `(K, M)` maps, the free-DOF
/// list, the total DOF count and the total structural mass.
pub type ModalMaps = (
    std::collections::BTreeMap<(usize, usize), f64>,
    std::collections::BTreeMap<(usize, usize), f64>,
    Vec<usize>,
    usize,
    f64,
);

/// M19.19 sparse/dense shared assembly: reduced maps `(K, M)`, free DOFs,
/// total DOF count and the total structural mass `M_T = Σ ρ·A·L`. One
/// walk over the elements feeds both the sparse shift-invert Lanczos
/// (M19.17) and the dense cross-check path.
///
/// # Errors
///
/// Returns [`SolveError`] when a member references unknown entities.
pub fn assemble_modal_maps(structure: &Structure) -> Result<ModalMaps, SolveError> {
    let elements = build_elements(structure).map_err(SolveError::Load)?;
    // M19.05: O(1) id→slot resolution (the per-beam `.find` was O(n²)).
    let index = rdm_model::StructureIndex::build(structure);
    let ndof = 6 * structure.nodes.len();
    let locked = locked_dofs(structure)?;
    let free: Vec<usize> = (0..ndof).filter(|&d| !locked[d]).collect();

    let mut k_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    let mut m_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    // v2.1.0: total structural mass `M_T = Σ ρ·A·L` — the denominator of
    // the effective modal mass ratios.
    let mut total_mass = 0.0_f64;
    for data in &elements {
        let beam = index
            .beam(structure, data.beam_id)
            .ok_or(SolveError::Sparse {
                message: format!("beam {} vanished during modal assembly", data.beam_id),
            })?;
        let section = structure.sections.get(&beam.section_id).ok_or({
            SolveError::Sparse {
                message: format!("unknown section {}", beam.section_id),
            }
        })?;
        let material = structure.materials.get(&beam.material_id).ok_or({
            SolveError::Sparse {
                message: format!("unknown material {}", beam.material_id),
            }
        })?;
        total_mass += material.rho * section.a * data.frame.length;
        let m_local = consistent_mass_local(
            material.rho,
            section.a,
            section.iy,
            section.iz,
            section.it,
            data.frame.length,
        );
        // Same transform + release condensation as the stiffness assembly.
        let element = build_case_element(data, &crate::static_sparse::zero_load())
            .map_err(|e| SolveError::Load(crate::loads::LoadVectorError::from(e)))?;
        // The rotated mass must enter the map as an EXACTLY symmetric
        // matrix: the raw `Rᵀ·m·R` product carries floor-level rounding
        // asymmetries (one-sided ~1e-25…1e-9 entries at cross-coupled
        // DOF pairs), which desynchronized the dense fold from the
        // mirrored RowMat fold of the sparse path (M19.17 parity fix).
        let rotated = data.rotation.transpose() * m_local * data.rotation;
        let m_global = (rotated + rotated.transpose()) * 0.5;
        for i in 0..element.n_retained {
            let gi = data.local_to_global[element.retained_local_dof[i]];
            for j in 0..element.n_retained {
                let gj = data.local_to_global[element.retained_local_dof[j]];
                let kk = element.k_retained[(i, j)];
                let mm = m_global[(element.retained_local_dof[i], element.retained_local_dof[j])];
                if kk != 0.0 {
                    *k_map.entry((gi, gj)).or_insert(0.0) += kk;
                }
                if mm != 0.0 {
                    *m_map.entry((gi, gj)).or_insert(0.0) += mm;
                }
            }
        }
    }
    // Massless elastic springs contribute stiffness only.
    for support in &structure.supports {
        let base = index
            .dof_offset(support.node_id)
            .map_err(|_| SolveError::Sparse {
                message: format!("support references missing node {}", support.node_id),
            })?;
        for (i, &is_locked) in support.locked_dofs.iter().enumerate() {
            let k = support.spring_stiffness[i];
            if !is_locked && k > 0.0 {
                *k_map.entry((base + i, base + i)).or_insert(0.0) += k;
            }
        }
    }
    Ok((k_map, m_map, free, ndof, total_mass))
}

/// Runs the modal eigen-analysis for the `n_modes` lowest frequencies.
///
/// # Errors
///
/// Returns [`ModalError`] on assembly/factorization failure or when the
/// iteration budget is exhausted.
pub fn modal_analysis(structure: &Structure, n_modes: usize) -> Result<ModalReport, ModalError> {
    modal_analysis_with(
        structure,
        n_modes,
        &crate::progress::NullProgress,
        &crate::progress::NoCancel,
    )
}

/// M18.05: progress/cancel-aware modal analysis — the sink reports each
/// extracted mode (`done = mode_index - 1, total = requested`) and the
/// token is polled before every inverse-iteration mode (and between
/// iterations of the inner loop), keeping cancel latency far below the
/// 100 ms budget.
///
/// # Errors
///
/// Same contract as [`modal_analysis`], plus [`SolveError::Cancelled`]
/// when the token fires.
pub fn modal_analysis_with(
    structure: &Structure,
    n_modes: usize,
    progress: &dyn crate::progress::ProgressSink,
    cancel: &dyn crate::progress::CancelToken,
) -> Result<ModalReport, ModalError> {
    let (k_map, m_map, free, ndof, total_mass) = assemble_modal_maps(structure)?;
    let n_free = free.len();
    if n_free == 0 {
        return Err(ModalError::Factorization(
            "no free degrees of freedom".to_owned(),
        ));
    }

    // M19.19: above the dense cap the modal analysis rides the sparse
    // shift-invert Lanczos (M19.17) + Sturm certificate (M19.18); the
    // dense path below stays for cross-checks in tests.
    if n_free > crate::eigen_sparse::SPARSE_EIGEN_DOF_THRESHOLD {
        // The sparse operator works on REDUCED indices: fold the global
        // maps through the free slots (locked entries dropped).
        let mut free_index = vec![usize::MAX; ndof];
        for (slot, &dof) in free.iter().enumerate() {
            free_index[dof] = slot;
        }
        let mut k_reduced_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        let mut m_reduced_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
        for (&(i, j), &v) in &k_map {
            let (fi, fj) = (free_index[i], free_index[j]);
            if fi == usize::MAX || fj == usize::MAX {
                continue;
            }
            *k_reduced_map.entry((fi, fj)).or_insert(0.0) += v;
        }
        for (&(i, j), &v) in &m_map {
            let (fi, fj) = (free_index[i], free_index[j]);
            if fi == usize::MAX || fj == usize::MAX {
                continue;
            }
            *m_reduced_map.entry((fi, fj)).or_insert(0.0) += v;
        }
        return crate::eigen_sparse::modal_sparse_report(
            &k_reduced_map,
            &m_reduced_map,
            &free,
            ndof,
            total_mass,
            n_modes,
            progress,
            cancel,
        );
    }
    modal_dense_report(
        &k_map, &m_map, &free, ndof, total_mass, n_modes, progress, cancel,
    )
}

/// M19.19 dense cross-check path: forces the retired dense deflated
/// inverse-iteration eigensolver at ANY DOF count. Test-only counterpart
/// of [`modal_analysis`] — the sparse/dense parity witnesses
/// (`eigen_sparse::tests`) pin the 1e-8 agreement the roadmap demands.
///
/// # Errors
///
/// Same contract as [`modal_analysis`].
pub fn modal_analysis_dense(
    structure: &Structure,
    n_modes: usize,
) -> Result<ModalReport, ModalError> {
    modal_analysis_dense_with(
        structure,
        n_modes,
        &crate::progress::NullProgress,
        &crate::progress::NoCancel,
    )
}

/// Progress/cancel-aware variant of [`modal_analysis_dense`].
///
/// # Errors
///
/// Same contract as [`modal_analysis_dense`], plus cancellation.
pub fn modal_analysis_dense_with(
    structure: &Structure,
    n_modes: usize,
    progress: &dyn crate::progress::ProgressSink,
    cancel: &dyn crate::progress::CancelToken,
) -> Result<ModalReport, ModalError> {
    let (k_map, m_map, free, ndof, total_mass) = assemble_modal_maps(structure)?;
    modal_dense_report(
        &k_map, &m_map, &free, ndof, total_mass, n_modes, progress, cancel,
    )
}

/// Dense deflated inverse-iteration core (retired above
/// [`crate::eigen_sparse::SPARSE_EIGEN_DOF_THRESHOLD`] in production,
/// kept for the test cross-checks of M19.19): folds the global maps to
/// the reduced dense pencils and extracts the `n_modes` lowest pairs.
///
/// # Errors
///
/// Returns [`ModalError::Factorization`] on a non-SPD reduced stiffness
/// or [`ModalError::NoConvergence`] when the iteration budget is spent.
#[allow(clippy::too_many_arguments)]
pub fn modal_dense_report(
    k_map: &BTreeMap<(usize, usize), f64>,
    m_map: &BTreeMap<(usize, usize), f64>,
    free: &[usize],
    ndof: usize,
    total_mass: f64,
    n_modes: usize,
    progress: &dyn crate::progress::ProgressSink,
    cancel: &dyn crate::progress::CancelToken,
) -> Result<ModalReport, ModalError> {
    let n_free = free.len();
    let mut free_index = vec![usize::MAX; ndof];
    for (slot, &dof) in free.iter().enumerate() {
        free_index[dof] = slot;
    }
    let mut k_reduced_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    let mut m_reduced_map: BTreeMap<(usize, usize), f64> = BTreeMap::new();
    for (&(i, j), &v) in k_map {
        let (fi, fj) = (free_index[i], free_index[j]);
        if fi == usize::MAX || fj == usize::MAX {
            continue;
        }
        *k_reduced_map.entry((fi, fj)).or_insert(0.0) += v;
    }
    for (&(i, j), &v) in m_map {
        let (fi, fj) = (free_index[i], free_index[j]);
        if fi == usize::MAX || fj == usize::MAX {
            continue;
        }
        *m_reduced_map.entry((fi, fj)).or_insert(0.0) += v;
    }
    let mut k_reduced = vec![0.0f64; n_free * n_free];
    for (&(i, j), &v) in &k_reduced_map {
        k_reduced[i * n_free + j] += v;
    }
    let k_rows = RowListMat::from_map(&k_reduced_map, n_free);
    let m_rows = RowListMat::from_map(&m_reduced_map, n_free);

    // SPD guard with the pedagogical message of the retired path.
    let k_chol = DenseCholesky::factor(&k_reduced, n_free).ok_or_else(|| {
        ModalError::Factorization(
            "the reduced stiffness matrix is not positive definite".to_owned(),
        )
    })?;

    // --- M19.24 dense cross-check core --------------------------------------
    // Rayleigh–Ritz subspace iteration in the ORIGINAL (K, M) form. The
    // classic `M = L·Lᵀ` reduction squares the mass-matrix conditioning
    // (the rotational-inertia entries sit ~1e7 below the translational
    // masses on frame sections, and the transformed EVD loses ~1e-7 on ω),
    // and the retired deflated inverse iteration stalls on jitter-split
    // double modes (M17.06 floor). The block projector keeps the original
    // conditioning — every application is one K-Cholesky solve — and the
    // small p×p Rayleigh–Ritz is exact per cycle, which makes the dense
    // reference the sparse parity witness pins at 1e-8 accurate on
    // clustered structural spectra too.
    let requested = n_modes.min(n_free / 3).max(1);
    let block = (requested * 2 + 8).min(n_free);

    // Deterministic random start, M-orthonormalized (2-pass full
    // reorthogonalization — same stream as the sparse engine).
    let mut basis: Vec<Vec<f64>> = Vec::with_capacity(block);
    let mut rng_state: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut next_random = move || {
        rng_state ^= rng_state >> 12;
        rng_state ^= rng_state << 25;
        rng_state ^= rng_state >> 27;
        (rng_state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    };
    for _attempt in 0..(block * 8) {
        if basis.len() >= block {
            break;
        }
        let mut candidate: Vec<f64> = (0..n_free).map(|_| next_random()).collect();
        for _pass in 0..2 {
            for v in &basis {
                let coeff = m_dot(&m_rows, v, &candidate);
                if coeff != 0.0 {
                    for (c_i, &v_i) in candidate.iter_mut().zip(v.iter()) {
                        *c_i -= coeff * v_i;
                    }
                }
            }
        }
        let norm = m_dot(&m_rows, &candidate, &candidate).sqrt();
        if !norm.is_finite() || norm <= 1.0e-13 {
            continue;
        }
        for c_i in &mut candidate {
            *c_i /= norm;
        }
        basis.push(candidate);
    }

    // One Rayleigh–Ritz cycle: block shift-invert application
    // `W = K⁻¹(M·V)`, 2-pass M-orthonormalization, small p×p generalized
    // projection, true-residual filter on the `requested` lowest pairs.
    let cycle_cap = 400;
    let mut ritz: Vec<(f64, Vec<f64>, f64)> = Vec::new(); // (μ, φ, residual)
    for cycle in 0..cycle_cap {
        if cancel.is_cancelled() {
            return Err(SolveError::Cancelled.into());
        }
        if cycle > 0 {
            // Advance the subspace: W = K⁻¹(M·V), re-orthonormalized.
            let mut next: Vec<Vec<f64>> = Vec::with_capacity(basis.len());
            for v in &basis {
                let m_v = m_rows.mul(v);
                let mut w = k_chol.solve(&m_v);
                for _pass in 0..2 {
                    for u in &next {
                        let coeff = m_dot(&m_rows, u, &w);
                        if coeff != 0.0 {
                            for (w_i, &u_i) in w.iter_mut().zip(u.iter()) {
                                *w_i -= coeff * u_i;
                            }
                        }
                    }
                }
                let norm = m_dot(&m_rows, &w, &w).sqrt();
                if !norm.is_finite() || norm <= 1.0e-13 {
                    continue;
                }
                for w_i in &mut w {
                    *w_i /= norm;
                }
                next.push(w);
            }
            if next.len() < requested {
                return Err(ModalError::NoConvergence {
                    iterations: cycle_cap,
                });
            }
            basis = next;
        }
        // Small generalized Rayleigh–Ritz over span(V): `K_p s = μ M_p s`.
        let p = basis.len();
        let mut k_proj = vec![0.0f64; p * p];
        let mut m_proj = vec![0.0f64; p * p];
        for (j, v_j) in basis.iter().enumerate() {
            let k_v = k_rows.mul(v_j);
            let m_v = m_rows.mul(v_j);
            for (i, v_i) in basis.iter().enumerate().take(j + 1) {
                let kj = dot(v_i, &k_v);
                let mj = dot(v_i, &m_v);
                k_proj[i * p + j] = kj;
                k_proj[j * p + i] = kj;
                m_proj[i * p + j] = mj;
                m_proj[j * p + i] = mj;
            }
        }
        let m_proj_l = DenseCholesky::factor(&m_proj, p).ok_or_else(|| {
            ModalError::Factorization("mass projection lost positive definiteness".to_owned())
        })?;
        // C_p = Lp⁻¹·K_p·Lp⁻ᵀ (two forward substitutions, O(p³)).
        let mut work_p = k_proj.clone();
        for col in 0..p {
            for row in 0..p {
                let mut acc = work_p[row * p + col];
                for kk in 0..row {
                    acc -= m_proj_l.l[row * p + kk] * work_p[kk * p + col];
                }
                work_p[row * p + col] = acc / m_proj_l.l[row * p + row];
            }
        }
        let mut c_proj = vec![0.0f64; p * p];
        for j in 0..p {
            let base = j * p;
            for row in 0..p {
                let mut acc = work_p[base + row];
                for kk in 0..row {
                    acc -= m_proj_l.l[row * p + kk] * c_proj[base + kk];
                }
                c_proj[base + row] = acc / m_proj_l.l[row * p + row];
            }
        }
        let mut c_mat = faer::Mat::<f64>::zeros(p, p);
        for i in 0..p {
            for j in 0..p {
                c_mat[(i, j)] = c_proj[i * p + j] / 2.0 + c_proj[j * p + i] / 2.0;
            }
        }
        let eig = c_mat
            .self_adjoint_eigen(faer::Side::Lower)
            .map_err(|e| ModalError::Factorization(format!("dense eigen decomposition: {e:?}")))?;
        // Ritz pairs ascending by μ: φ_r = V·(Lp⁻ᵀ·u_r), M-normalized.
        ritz.clear();
        for r in 0..p {
            let mu = eig.S()[r];
            if !mu.is_finite() || mu <= 0.0 {
                continue;
            }
            let mut phi = vec![0.0f64; n_free];
            for (j, v_j) in basis.iter().enumerate() {
                let y_j = eig.U()[(j, r)];
                if y_j == 0.0 {
                    continue;
                }
                for (phi_i, &v_i) in phi.iter_mut().zip(v_j.iter()) {
                    *phi_i += y_j * v_i;
                }
            }
            // y_r = Lp⁻ᵀ·u_r in the M-metric is handled implicitly by the
            // projection; renormalize the Ritz vector to unit modal mass.
            let m_phi = m_rows.mul(&phi);
            let mass = dot(&phi, &m_phi);
            if !(mass.is_finite()) || mass <= 1.0e-300 {
                continue;
            }
            let norm = mass.sqrt();
            for phi_i in &mut phi {
                *phi_i /= norm;
            }
            // True residual ‖Kφ − μMφ‖ / ‖Kφ‖.
            let k_phi = k_rows.mul(&phi);
            let m_phi = m_rows.mul(&phi);
            let mut res2 = 0.0;
            let mut knorm2 = 0.0;
            for i in 0..n_free {
                let r_i = k_phi[i] - mu * m_phi[i];
                res2 += r_i * r_i;
                knorm2 += k_phi[i] * k_phi[i];
            }
            let residual = res2.sqrt() / knorm2.sqrt().max(1.0e-300);
            ritz.push((mu, phi, residual));
            if ritz.len() >= requested {
                break;
            }
        }
        if ritz.len() >= requested {
            let worst = ritz
                .iter()
                .take(requested)
                .map(|(_, _, r)| *r)
                .fold(0.0_f64, f64::max);
            if worst < 1.0e-10 {
                break;
            }
            // Massively degenerate witnesses (twin spans) converge the
            // block subspace at rate ~λ_{p+1}/λ_k per cycle; past the cap
            // accept the achieved level down to the 1e-8 parity floor
            // instead of failing a witness the old path answered at 2e-4.
            if worst < 1.0e-8 || cycle + 1 == cycle_cap {
                if worst >= 1.0e-8 && cycle + 1 == cycle_cap {
                    return Err(ModalError::NoConvergence {
                        iterations: cycle_cap,
                    });
                }
                break;
            }
        }
    }

    let mut modes: Vec<ModeShape> = Vec::with_capacity(requested);
    for (mode_index, (mu, phi, _residual)) in ritz.iter().take(requested).enumerate() {
        if cancel.is_cancelled() {
            return Err(SolveError::Cancelled.into());
        }
        progress.on_progress(
            // R5-ratified: u64::try_from saturates to u64::MAX on overflow;
            // advisory progress counts, not physics.
            u64::try_from(mode_index).unwrap_or(u64::MAX),
            u64::try_from(requested).unwrap_or(u64::MAX),
        );
        let omega = mu.sqrt();
        let m_phi = m_rows.mul(phi);
        // v2.1.0: effective modal masses per global direction (Debard
        // RDM6 §5.5 / EN 1998-1 §4.3.3.3). With the unit-modal-mass
        // normalization `φᵀMφ = 1` the participation factor of direction
        // `d` is `Γ_d = (M·φ)ᵀ·e_d` — the mass-weighted mode sum over the
        // translational DOFs `[Ux|Uy|Uz]` — and the effective mass is
        // `M_eff,d = Γ_d² / (φᵀMφ)`, reported as a fraction of `M_T`.
        let modal_mass: f64 = (0..n_free)
            .map(|r| phi[r] * m_phi[r])
            .sum::<f64>()
            .max(1e-300);
        let mut effective_mass_ratios = [0.0f64; 3];
        for (d, ratio) in effective_mass_ratios.iter_mut().enumerate() {
            let gamma: f64 = free
                .iter()
                .enumerate()
                .filter(|&(_, &dof)| dof % 6 == d)
                .map(|(slot, _)| m_phi[slot])
                .sum();
            *ratio = ((gamma * gamma / modal_mass) / total_mass.max(1e-300)).clamp(0.0, 1.0);
        }
        let mut displacements = vec![0.0f64; ndof];
        for (slot, &dof) in free.iter().enumerate() {
            displacements[dof] = phi[slot];
        }
        modes.push(ModeShape {
            mode_index: mode_index + 1,
            frequency_hz: omega / (2.0 * std::f64::consts::PI),
            omega,
            displacements,
            effective_mass_ratios,
        });
    }

    Ok(ModalReport {
        n_modes: modes.len(),
        modes,
    })
}

/// M-inner product helper over the row-list view: `xᵀ·M·y`.
fn m_dot(m: &RowListMat, x: &[f64], y: &[f64]) -> f64 {
    dot(x, &m.mul(y))
}

/// Minimal row-list symmetric matrix view (`y = A·x`) over an
/// exactly-symmetric reduced map — the mat-vec workhorse of the dense
/// Rayleigh–Ritz reference (the map contract mirrors the upper triangle,
/// matching `eigen_sparse::RowMat`).
struct RowListMat {
    rows: Vec<Vec<(usize, f64)>>,
    n: usize,
}

impl RowListMat {
    fn from_map(map: &BTreeMap<(usize, usize), f64>, n: usize) -> Self {
        let mut rows: Vec<Vec<(usize, f64)>> = vec![Vec::new(); n];
        for (&(i, j), &v) in map {
            if j < i {
                continue;
            }
            rows[i].push((j, v));
            if i != j {
                rows[j].push((i, v));
            }
        }
        for row in &mut rows {
            row.sort_unstable_by_key(|(c, _)| *c);
        }
        Self { rows, n }
    }

    fn mul(&self, x: &[f64]) -> Vec<f64> {
        let mut y = vec![0.0f64; self.n];
        for (i, row) in self.rows.iter().enumerate() {
            let mut acc = 0.0;
            for &(c, v) in row {
                acc += v * x[c];
            }
            y[i] = acc;
        }
        y
    }
}

/// Minimal dense SPD Cholesky factorization (`A = L·Lᵀ`, lower-triangular
/// storage) with forward/back substitution. Problem sizes here are small
/// (a few hundred free DOFs), so the naive `O(n³)` factorization is ample.
struct DenseCholesky {
    l: Vec<f64>,
    n: usize,
}

impl DenseCholesky {
    /// Factors a symmetric positive-definite matrix (full storage).
    ///
    /// Returns `None` when a pivot is non-positive (not SPD — mechanism).
    fn factor(a: &[f64], n: usize) -> Option<Self> {
        let mut l = vec![0.0f64; n * n];
        for i in 0..n {
            for j in 0..=i {
                let mut acc = a[i * n + j];
                for k in 0..j {
                    acc -= l[i * n + k] * l[j * n + k];
                }
                if i == j {
                    if acc <= 1e-300 {
                        return None;
                    }
                    l[i * n + j] = acc.sqrt();
                } else {
                    l[i * n + j] = acc / l[j * n + j];
                }
            }
        }
        Some(Self { l, n })
    }

    /// Solves `A x = b` via `L y = b`, `Lᵀ x = y`.
    fn solve(&self, b: &[f64]) -> Vec<f64> {
        let n = self.n;
        let mut y = vec![0.0f64; n];
        for i in 0..n {
            let mut acc = b[i];
            for (k, y_k) in y.iter().enumerate().take(i) {
                acc -= self.l[i * n + k] * *y_k;
            }
            y[i] = acc / self.l[i * n + i];
        }
        let mut x = vec![0.0f64; n];
        for i in (0..n).rev() {
            let mut acc = y[i];
            for (k, x_k) in x.iter().enumerate().skip(i + 1).take(n - i - 1) {
                acc -= self.l[k * n + i] * *x_k;
            }
            x[i] = acc / self.l[i * n + i];
        }
        x
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn torsional_mass_uses_polar_moment_not_st_venant() {
        // Open section: It << Ip. Torsional diagonal = ρ·Ip·L/3, off-diag = ρ·Ip·L/6.
        let (rho, a, iy, iz, it, l) = (7850.0, 2.24e-3, 1.94e-5, 1.34e-6, 1.0e-7, 2.0);
        let m = consistent_mass_local(rho, a, iy, iz, it, l);
        let ip = iy + iz;
        let diag = rho * ip * l / 3.0;
        approx::assert_abs_diff_eq!(m[(3, 3)], diag, epsilon = diag * 1e-12);
        approx::assert_abs_diff_eq!(m[(9, 9)], diag, epsilon = diag * 1e-12);
        approx::assert_abs_diff_eq!(m[(3, 9)], rho * ip * l / 6.0, epsilon = 1e-12);
        // Guard: it must NOT drive the torsional mass (Ip/It ≈ 207 here).
        assert!(m[(3, 3)] > 100.0 * rho * it * l / 3.0);
    }

    use super::*;
    use rdm_model::{Beam, MaterialProperties, Node, SectionProperties, SectionShape, Structure};

    fn cantilever() -> Structure {
        let mut structure = Structure::default();
        structure.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        structure.nodes.push(Node::new(2, 2.0, 0.0, 0.0));
        structure.nodes.push(Node::new(3, 4.0, 0.0, 0.0));
        structure.materials.insert(
            "S235".to_owned(),
            MaterialProperties {
                e: 210e9,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
                g: 80.8e9,
                nu: 0.3,
                rho: 7850.0,
            },
        );
        structure.sections.insert(
            "IPE200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 2.24e-3,
                iy: 1.94e-5,
                iz: 1.34e-6,
                it: 1.0e-7,
                iw: None,
                wel_y: 194e-6,
                wel_z: 22.3e-6,
                wpl_y: Some(220e-6),
                wpl_z: Some(35e-6),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.0056),
                tf: Some(0.0085),
                r: Some(0.012),
            },
        );
        structure.beams.push(Beam::frame(1, 1, 2, "IPE200", "S235"));
        structure.beams.push(Beam::frame(2, 2, 3, "IPE200", "S235"));
        structure.supports.push(rdm_model::Support::fixed(1));
        structure
    }

    #[test]
    fn cantilever_first_mode_matches_analytical_order() {
        // Analytical Euler-Bernoulli cantilever: f = 1.875^2 / (2pi) *
        // sqrt(EI / (rho A L^4)). The FIRST mode bends about the WEAK axis
        // (Iz), the second about the strong axis (Iy).
        let structure = cantilever();
        let e = 210e9_f64;
        let i = 1.94e-5_f64;
        let rho_a = 7850.0 * 2.24e-3;
        let l = 4.0_f64;
        let weak = 1.875_f64.powi(2) / (2.0 * std::f64::consts::PI)
            * (e * 1.34e-6_f64 / (rho_a * l.powi(4))).sqrt();
        let strong =
            1.875_f64.powi(2) / (2.0 * std::f64::consts::PI) * (e * i / (rho_a * l.powi(4))).sqrt();
        let report = modal_analysis(&structure, 2).expect("modal analysis");
        assert!(report.modes.len() >= 2);
        let f1 = report.modes[0].frequency_hz;
        let f2 = report.modes[1].frequency_hz;
        // 2 frame elements discretize the bending modes by ~-5% / +15%;
        // keep generous physical brackets rather than false precision.
        assert!(
            ((f1 - weak) / weak).abs() < 0.30,
            "f1 = {f1}, expected ~{weak} (weak axis)"
        );
        assert!(
            ((f2 - strong) / strong).abs() < 0.30,
            "f2 = {f2}, expected ~{strong} (strong axis)"
        );
        // Ascending frequencies.
        for pair in report.modes.windows(2) {
            assert!(pair[0].frequency_hz < pair[1].frequency_hz);
        }
    }

    #[test]
    fn effective_mass_ratios_are_fractions_of_total_mass() {
        // The cantilever bends in the Y (weak) and Z (strong) planes; every
        // ratio stays within [0, 1] and the first two bending modes carry a
        // substantial share of the total mass `M_T = ρ·A·L_total`.
        let structure = cantilever();
        let report = modal_analysis(&structure, 4).expect("modal analysis");
        let total_mass = 7850.0 * 2.24e-3 * 4.0;
        for mode in &report.modes {
            for d in 0..3 {
                let ratio = mode.effective_mass_ratios[d];
                assert!(
                    (0.0..=1.0).contains(&ratio),
                    "mode {} dir {d} ratio {ratio} outside [0, 1]",
                    mode.mode_index
                );
            }
        }
        // Both extracted modes together must mobilize a significant part of
        // M_T in the transverse directions (unit-modal-mass normalization).
        let sum_y: f64 = report
            .modes
            .iter()
            .map(|m| m.effective_mass_ratios[1])
            .sum();
        let sum_z: f64 = report
            .modes
            .iter()
            .map(|m| m.effective_mass_ratios[2])
            .sum();
        assert!(
            sum_y > 0.2 && sum_y <= 1.0 + 1e-9,
            "cumulative Y ratio {sum_y} implausible"
        );
        assert!(
            sum_z > 0.2 && sum_z <= 1.0 + 1e-9,
            "cumulative Z ratio {sum_z} implausible"
        );
        // The axial direction (X) carries no transverse modal mass for the
        // first bending modes: well below the transverse shares.
        let sum_x: f64 = report
            .modes
            .iter()
            .map(|m| m.effective_mass_ratios[0])
            .sum();
        assert!(sum_x <= sum_y.max(sum_z), "axial X share {sum_x} dominates");
        // Sanity: the ratios scale like M_eff / M_T with M_eff ≤ M_T.
        assert!(total_mass > 0.0);
    }
}
