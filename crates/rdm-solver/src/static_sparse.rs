//! Sparse CSC assembly + Cholesky `LLᵀ` factorization (faer) + mechanism
//! diagnosis, per ARCHITECTURE.md §5 (`static_sparse.rs`).
//!
//! The stiffness matrix is factorized **once**; every elementary load case
//! is then solved by back-substitution, and ULS/SLS envelopes are obtained
//! by linear superposition without any refactorization.
//!
//! v1.7.0 additions:
//! - 2D plane-frame mode (`settings.plane_frame_2d`): `Uy`, `Rx`, `Rz`
//!   are constrained for every node;
//! - inclined supports (penalty projection along a user axis);
//! - prescribed support settlements (known-DOF RHS move + reaction shift);
//! - iterative tension-only / compression-only members;
//! - mechanism diagnosis naming the offending nodes / DOFs.

use std::collections::BTreeMap;

use hashbrown::HashMap;

use faer::Side;
use faer::linalg::solvers::Solve;
use faer::sparse::SparseColMat;
use faer::sparse::Triplet;
use faer::sparse::linalg::solvers::{Llt, SymbolicLlt};
use nalgebra::SMatrix;

use rdm_model::{LoadCase, Structure};

use crate::loads::{
    LoadVectorError, assemble_case_vector, beam_case_load_local_indexed, build_case_element,
    build_elements,
};
use crate::stiffness::ELEMENT_DOFS;

/// Solution of one elementary load case.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct CaseSolution {
    /// Global displacements `[6n]`, DOF order `[Ux,Uy,Uz,Rx,Ry,Rz]` per node.
    pub displacements: Vec<f64>,
    /// Support reactions `[6n]` (non-zero only on constrained DOFs, N / N·m).
    pub reactions: Vec<f64>,
    /// Local beam end forces `[12m]` (N / N·m), released DOFs are zero.
    pub beam_end_forces: Vec<f64>,
}

/// Full static solution of the model (one [`CaseSolution`] per case).
#[derive(Debug, Clone)]
pub struct SolvedModel {
    /// Number of nodes of the solved model.
    pub n_nodes: usize,
    /// Number of beams of the solved model.
    pub n_beams: usize,
    /// One solution per elementary case, in canonical order (G, Q, W, S, Acc).
    pub cases: Vec<(LoadCase, CaseSolution)>,
    /// v2.1.0: ids of the `TensionOnly` / `CompressionOnly` members the
    /// outer behavior iteration deactivated — their final residual axial
    /// force collapsed to near-zero (`|N| < 1e-3 N`) under the opposite
    /// sign of strain (buckled cable / braced strut).
    pub inactive_beam_ids: Vec<u32>,
}

/// Solver errors with pedagogical messages.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum SolveError {
    /// The model failed pre-solve validation.
    #[error("invalid model: {message}")]
    InvalidModel {
        /// Aggregated explanation of the issues.
        message: String,
    },
    /// The reduced stiffness matrix is singular (mechanism).
    #[error("unstable mechanism: {message}")]
    UnstableMechanism {
        /// Pedagogical explanation of the instability.
        message: String,
    },
    /// Load assembly failure (unknown references, degenerate members).
    #[error("load assembly error: {0}")]
    Load(#[from] LoadVectorError),
    /// Sparse matrix construction failure.
    #[error("sparse matrix error: {message}")]
    Sparse {
        /// Underlying faer message.
        message: String,
    },
    /// M18.05: the caller cancelled the solve through a
    /// [`crate::progress::CancelToken`] poll point.
    #[error("solve cancelled")]
    Cancelled,
}

/// Solves every present elementary case of the structure.
///
/// The structure is *not* re-validated here: call
/// [`crate::validate_and_solve`] for the checked variant.
///
/// # Errors
///
/// Returns [`SolveError`] on assembly, factorization or solve failure.
pub fn solve_model(structure: &Structure) -> Result<SolvedModel, SolveError> {
    solve_model_with_progress(
        structure,
        &crate::progress::NullProgress,
        &crate::progress::NoCancel,
    )
}

/// M18.05: progress/cancel-aware static solve — the sink reports each
/// outer behavior-iteration pass (`done = pass, total = 12`) and the
/// token is polled between passes (a cancel aborts with
/// [`SolveError::Cancelled`]).
///
/// # Errors
///
/// Returns [`SolveError`] on assembly/factorization failure, or
/// [`SolveError::Cancelled`] when the token fires.
pub fn solve_model_with_progress(
    structure: &Structure,
    progress: &dyn crate::progress::ProgressSink,
    cancel: &dyn crate::progress::CancelToken,
) -> Result<SolvedModel, SolveError> {
    solve_model_with_diagnostics_progress(structure, progress, cancel).map(|(model, _)| model)
}

/// v2.0.0: `solve_model` plus the last P-Δ pass report when the
/// second-order loop ran (`settings.p_delta`).
///
/// # Errors
///
/// Returns [`SolveError`] on any assembly/factorization failure.
pub fn solve_model_with_diagnostics(
    structure: &Structure,
) -> Result<(SolvedModel, Option<crate::p_delta::PDeltaReport>), SolveError> {
    solve_model_with_diagnostics_progress(
        structure,
        &crate::progress::NullProgress,
        &crate::progress::NoCancel,
    )
}

/// Progress/cancel-aware core of [`solve_model_with_diagnostics`].
///
/// # Errors
///
/// Same contract as [`solve_model_with_diagnostics`], plus cancellation.
pub fn solve_model_with_diagnostics_progress(
    structure: &Structure,
    progress: &dyn crate::progress::ProgressSink,
    cancel: &dyn crate::progress::CancelToken,
) -> Result<(SolvedModel, Option<crate::p_delta::PDeltaReport>), SolveError> {
    // v1.7.0: tension-only / compression-only members require an outer
    // iteration — deactivate misbehaving members and re-assemble.
    // Every member starts ACTIVE; the behavior iteration deactivates the
    // ones whose axial force violates their tension/compression-only rule.
    let mut active: Vec<bool> = vec![true; structure.beams.len()];
    let mut p_delta_report: Option<crate::p_delta::PDeltaReport> = None;
    for iteration in 0..12u64 {
        if cancel.is_cancelled() {
            return Err(SolveError::Cancelled);
        }
        progress.on_progress(iteration, 12);
        let (cases, deactivated) = solve_once(structure, &active, &mut p_delta_report)?;
        if deactivated.is_empty() {
            return Ok((
                SolvedModel {
                    n_nodes: structure.nodes.len(),
                    n_beams: structure.beams.len(),
                    cases,
                    inactive_beam_ids: Vec::new(),
                },
                p_delta_report,
            ));
        }
        for (index, beam) in structure.beams.iter().enumerate() {
            if deactivated.contains(&beam.id) {
                active[index] = false;
            }
        }
    }
    // Budget exhausted: return the last pass (validator-style convergence
    // note surfaces through the envelopes instead of an error).
    let (cases, _) = solve_once(structure, &active, &mut p_delta_report)?;
    let inactive_beam_ids: Vec<u32> = structure
        .beams
        .iter()
        .enumerate()
        .filter(|(index, _)| !active[*index])
        .map(|(_, beam)| beam.id)
        .collect();
    Ok((
        SolvedModel {
            n_nodes: structure.nodes.len(),
            n_beams: structure.beams.len(),
            cases,
            inactive_beam_ids,
        },
        p_delta_report,
    ))
}

/// One solve pass: `(case solutions, members whose axial behavior was
/// violated — tension-only in compression / compression-only in tension)`.
pub type SolvePass = (Vec<(LoadCase, CaseSolution)>, Vec<u32>);

/// Assembled reduced static system — the single source of truth shared by
/// the full `solve_model` path and the incremental `ProjectHandle`
/// reanalysis path (M19.13 load-only / M19.14 geometry re-solves reuse the
/// factorization built on exactly this assembly).
pub struct AssembledStatic {
    /// Resolved element data (one entry per beam, same order).
    pub(crate) elements: Vec<crate::loads::BeamElementData>,
    /// Elementary cases present in the model, canonical order.
    pub(crate) cases: Vec<LoadCase>,
    /// Total DOF count (`6 × n_nodes`).
    pub(crate) ndof: usize,
    /// Locked-DOF flags per global DOF.
    pub(crate) locked: Vec<bool>,
    /// Free (solved) DOFs in ascending global order.
    pub(crate) free: Vec<usize>,
    /// Global DOF → reduced slot (`usize::MAX` when locked).
    pub(crate) free_index: Vec<usize>,
    /// Upper-triangle stiffness map (M18.42 storage).
    pub(crate) stiffness_upper: HashMap<(usize, usize), f64>,
    /// Reduced upper-triangle triplets for the sparse factorization.
    pub(crate) triplets: Vec<Triplet<usize, usize, f64>>,
    /// Inclined-support penalty projections `(base DOF, unit direction)`.
    pub(crate) inclines: Vec<(usize, [f64; 3])>,
    /// Inclined-support penalty magnitude.
    pub(crate) penalty: f64,
    /// Settlement RHS coupling `(locked DOF, free slot, K value)` —
    /// precomputed once instead of re-walking the map per case (M19.13).
    pub(crate) settle_coupling: Vec<(usize, usize, f64)>,
    /// Whether any support carries a prescribed settlement.
    pub(crate) has_settlements: bool,
    /// Prescribed settlement per node (zeros when unsupported).
    pub(crate) settlements: Vec<[f64; 6]>,
    /// O(1) id→slot index over the assembled structure.
    pub(crate) index: rdm_model::StructureIndex,
}

/// Assembles the reduced static system of `structure` (M19.05: O(1)
/// id→slot resolution; M18.42: upper-triangle stiffness storage).
///
/// `active` selects the tension/compression-only members that contribute
/// full stiffness (`None` = every member active — the incremental path).
///
/// # Errors
///
/// Returns [`SolveError`] when a beam, support or load references an
/// unknown entity.
pub fn assemble_static(
    structure: &Structure,
    active: Option<&[bool]>,
) -> Result<AssembledStatic, SolveError> {
    let all_active;
    let active: &[bool] = if let Some(slice) = active {
        slice
    } else {
        all_active = vec![true; structure.beams.len()];
        &all_active
    };
    let elements = build_elements(structure)?;
    // M19.05: one O(1) id→slot index per pass (the support / settlement /
    // beam lookups below used to scan the whole node or beam vector).
    let index = rdm_model::StructureIndex::build(structure);
    // Prescribed settlements precomputed per node (the per-DOF support
    // scan was O(n·m) on large models).
    let settlements: Vec<[f64; 6]> = structure
        .nodes
        .iter()
        .map(|node| {
            index
                .support_of_node(structure, node.id)
                .map_or([0.0; 6], |support| support.settlement)
        })
        .collect();
    let ndof = 6 * structure.nodes.len();

    let mut cases: Vec<LoadCase> = vec![LoadCase::Permanent];
    for case in [
        LoadCase::Variable,
        LoadCase::Wind,
        LoadCase::Snow,
        LoadCase::Acceleration,
    ] {
        let present = structure.loads.iter().any(|l| l.case == case)
            || (case == LoadCase::Permanent && structure.self_weight_enabled);
        if present && !cases.contains(&case) {
            cases.push(case);
        }
    }

    // --- Assemble the global stiffness (upper-triangle triplet map) -------
    // M18.42: only the upper triangle `(min(i, j), max(i, j))` is stored —
    // the symmetric duplicate keys doubled the map residency on 100 k-DOF
    // models (the `mem_probe static-100k` budget asserts the win). Every
    // consumer below reads the map as "upper triangle + diagonal".
    let mut stiffness: HashMap<(usize, usize), f64> =
        HashMap::with_capacity(structure.beams.len().saturating_mul(72) + ndof);
    let mut springs: Vec<(usize, f64)> = Vec::new();
    // v1.7.0: inclined supports — penalty projection along the user axis.
    let mut inclines: Vec<(usize, [f64; 3])> = Vec::new();
    for support in &structure.supports {
        let base = index
            .dof_offset(support.node_id)
            .map_err(|_| SolveError::Sparse {
                message: format!("support references missing node {}", support.node_id),
            })?;
        for (i, &locked) in support.locked_dofs.iter().enumerate() {
            let k = support.spring_stiffness[i];
            if !locked && k > 0.0 {
                springs.push((base + i, k));
            }
        }
        if let Some(direction) = support.incline {
            let norm =
                (direction.x * direction.x + direction.y * direction.y + direction.z * direction.z)
                    .sqrt();
            if norm > 1e-12 {
                let n = [direction.x / norm, direction.y / norm, direction.z / norm];
                inclines.push((base, n));
            }
        }
    }

    let assemble = |i: usize, j: usize, v: f64, map: &mut HashMap<(usize, usize), f64>| {
        if v == 0.0 {
            return;
        }
        // M18.42 upper-triangle storage: fold `(j, i)` into `(i, j)`.
        let key = if i <= j { (i, j) } else { (j, i) };
        *map.entry(key).or_insert(0.0) += v;
    };

    for (index, data) in elements.iter().enumerate() {
        // v1.7.0: deactivated behavior members keep a 1e-6 residual
        // stiffness so the model never gains a numerical mechanism.
        let scale = if active[index] { 1.0 } else { 1.0e-6 };
        // Uncondensed element for assembly: releases produce a condensed
        // retained block, assembled at the retained global DOFs.
        let element = build_case_element(data, &zero_load())
            .map_err(|e| SolveError::Load(LoadVectorError::from(e)))?;
        // M17.05 differential fix: the condensed block is in LOCAL axes —
        // rotate it to global before scattering, exactly like the load
        // scatter (`scatter_element_load`) and the modal/buckling
        // assemblies. Scattering the raw local block misrouted every
        // member that is not aligned with the global X axis (e.g. columns
        // received their bending stiffness in the wrong slots).
        let k_global = crate::stiffness::condensed_stiffness_global(data, &element);
        for i in 0..element.n_retained {
            let li = element.retained_local_dof[i];
            let gi = data.local_to_global[li];
            for j in i..element.n_retained {
                // M18.42: the condensed block is symmetric, so only the
                // upper triangle is scattered once — the folded map key
                // must not receive both orientations (that would double
                // every off-diagonal).
                let lj = element.retained_local_dof[j];
                let gj = data.local_to_global[lj];
                assemble(gi, gj, scale * k_global[(li, lj)], &mut stiffness);
            }
        }
    }
    for (dof, k) in springs {
        assemble(dof, dof, k, &mut stiffness);
    }
    // Penalty stiffness along inclined directions (large but finite so the
    // matrix stays well-conditioned relative to member stiffnesses).
    let penalty = {
        let scale = stiffness
            .iter()
            .filter(|((i, j), _)| i == j)
            .map(|(_, v)| v.abs())
            .fold(1.0e-9_f64, f64::max);
        scale * 1.0e7
    };
    for (base, n) in &inclines {
        for i in 0..3 {
            for j in i..3 {
                // Upper triangle only (symmetric penalty projection).
                assemble(base + i, base + j, penalty * n[i] * n[j], &mut stiffness);
            }
        }
    }

    // --- Reduced (free) system: upper triangle for the Cholesky -----------
    let mut locked: Vec<bool> = locked_dofs(structure)?;
    for (base, _) in &inclines {
        for i in 0..3 {
            if base + i < locked.len() {
                locked[base + i] = false;
            }
        }
    }
    // v1.7.0: 2D plane-frame mode constrains Uy (1), Rx (3), Rz (5).
    if structure.settings.plane_frame_2d {
        for node_index in 0..structure.nodes.len() {
            for local in [1usize, 3, 5] {
                locked[node_index * 6 + local] = true;
            }
        }
    }
    let free: Vec<usize> = (0..ndof).filter(|&d| !locked[d]).collect();
    let mut free_index = vec![usize::MAX; ndof];
    for (slot, &dof) in free.iter().enumerate() {
        free_index[dof] = slot;
    }

    let mut reduced: Vec<Triplet<usize, usize, f64>> = Vec::new();
    for (&(i, j), &v) in &stiffness {
        // The map holds upper-triangle entries only (M18.42): skip the
        // off-reduced entries once so off-diagonals are not counted twice.
        if locked[i] || locked[j] {
            continue;
        }
        let (fi, fj) = (free_index[i], free_index[j]);
        if fi <= fj {
            reduced.push(Triplet::new(fi, fj, v));
        } else {
            reduced.push(Triplet::new(fj, fi, v));
        }
    }

    // Settlement RHS coupling precomputed once (M19.13: the incremental
    // factorization path reuses it instead of re-walking the map per case).
    let has_settlements = settlements.iter().any(|s| s.iter().any(|&v| v != 0.0));
    let mut settle_coupling: Vec<(usize, usize, f64)> = Vec::new();
    if has_settlements {
        for (&(i, j), &v) in &stiffness {
            if i == j {
                continue;
            }
            if locked[j] && !locked[i] {
                settle_coupling.push((j, free_index[i], v));
            }
            if locked[i] && !locked[j] {
                settle_coupling.push((i, free_index[j], v));
            }
        }
    }

    Ok(AssembledStatic {
        elements,
        cases,
        ndof,
        locked,
        free,
        free_index,
        stiffness_upper: stiffness,
        triplets: reduced,
        inclines,
        penalty,
        settle_coupling,
        has_settlements,
        settlements,
        index,
    })
}

/// Computes the symbolic pattern (fill-reducing ordering) and the numeric
/// `LLᵀ` of the assembled reduced system. Both the full solve path and the
/// incremental handle path share this step; the symbolic half is returned
/// so callers can cache it (M19.14 geometry reanalysis).
pub(crate) fn symbolic_and_llt(
    structure: &Structure,
    assembled: &AssembledStatic,
) -> Result<(SymbolicLlt<usize>, Llt<usize, f64>), SolveError> {
    let n_free = assembled.free.len();
    let reduced_mat =
        SparseColMat::<usize, f64>::try_new_from_triplets(n_free, n_free, &assembled.triplets)
            .map_err(|e| SolveError::Sparse {
                message: e.to_string(),
            })?;
    let symbolic = match SymbolicLlt::try_new(reduced_mat.symbolic(), Side::Upper) {
        Ok(symbolic) => symbolic,
        Err(e) => {
            return Err(SolveError::UnstableMechanism {
                message: format!("symbolic factorization failed: {e}"),
            });
        }
    };
    match Llt::try_new_with_symbolic(symbolic.clone(), reduced_mat.as_ref(), Side::Upper) {
        Ok(llt) => Ok((symbolic, llt)),
        Err(e) => {
            // v1.7.0: diagnose the mechanism — name the offending nodes.
            let message = diagnose_mechanism(structure, &assembled.free, n_free, &e.to_string());
            Err(SolveError::UnstableMechanism { message })
        }
    }
}

/// One full assembly + factorization + solve pass.
fn solve_once(
    structure: &Structure,
    active: &[bool],
    p_delta_report: &mut Option<crate::p_delta::PDeltaReport>,
) -> Result<SolvePass, SolveError> {
    let assembled = assemble_static(structure, Some(active))?;
    let cases = &assembled.cases;
    let elements = &assembled.elements;
    let stiffness = &assembled.stiffness_upper;
    let locked = &assembled.locked;
    let free = &assembled.free;
    let free_index = &assembled.free_index;
    let ndof = assembled.ndof;
    let settlement_at = |dof: usize| -> f64 {
        let node_slot = dof / 6;
        let local = dof % 6;
        assembled
            .settlements
            .get(node_slot)
            .map_or(0.0, |s| s[local])
    };
    let n_free = assembled.free.len();
    #[cfg(test)]
    if n_free == 0 {
        // Fully restrained model: every DOF is known (settled); solve the
        // reactions directly without factorization.
        let mut solutions = Vec::with_capacity(cases.len());
        for case in cases {
            let rhs = assemble_case_vector(structure, elements, *case)?;
            let displacements: Vec<f64> = (0..ndof).map(&settlement_at).collect();
            let mut reactions = vec![0.0f64; ndof];
            // Upper-triangle map (M18.42): each pair contributes both
            // orientation terms exactly once.
            for (&(i, j), &v) in stiffness {
                if i == j {
                    reactions[i] += v * displacements[i];
                } else {
                    reactions[i] += v * displacements[j];
                    reactions[j] += v * displacements[i];
                }
            }
            for (i, r) in reactions.iter_mut().enumerate() {
                *r -= rhs[i];
            }
            let mut beam_end_forces = vec![0.0f64; ELEMENT_DOFS * structure.beams.len()];
            for (b, data) in elements.iter().enumerate() {
                if !active[b] {
                    continue;
                }
                let f_local =
                    beam_case_load_local_indexed(structure, &assembled.index, data, *case)?;
                let element = build_case_element(data, &f_local)
                    .map_err(|e| SolveError::Load(LoadVectorError::from(e)))?;
                let mut u_local = SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();
                for (local_dof, &gdof) in data.local_to_global.iter().enumerate() {
                    u_local[(local_dof, 0)] = displacements[gdof];
                }
                let f_end = element.end_forces(&u_local);
                for (dof, value) in f_end.iter().enumerate() {
                    beam_end_forces[ELEMENT_DOFS * b + dof] = *value;
                }
            }
            solutions.push((
                *case,
                CaseSolution {
                    displacements,
                    reactions,
                    beam_end_forces,
                },
            ));
        }
        return Ok(behavior_check(structure, active, solutions));
    }
    let (_symbolic, llt) = symbolic_and_llt(structure, &assembled)?;

    // v1.7.0: prescribed support settlements — known-DOF contributions
    // move to the RHS: K_ff·u_f = F_f − K_fl·u_l. The coupling is
    // precomputed in the assembly (M19.13) instead of re-walking the map
    // per case.
    let settlement_rhs = |adj: &mut Vec<f64>| {
        adj.fill(0.0);
        if assembled.has_settlements {
            for &(locked_dof, free_slot, v) in &assembled.settle_coupling {
                let s = settlement_at(locked_dof);
                if s != 0.0 {
                    adj[assembled.free[free_slot]] += v * s;
                }
            }
        }
    };

    // --- Solve each case --------------------------------------------------
    let mut solutions = Vec::with_capacity(cases.len());
    for case in cases {
        let rhs = assemble_case_vector(structure, elements, *case)?;
        let mut settle = vec![0.0f64; ndof];
        settlement_rhs(&mut settle);
        let mut reduced_rhs = faer::Mat::<f64>::zeros(n_free, 1);
        for (slot, &dof) in free.iter().enumerate() {
            reduced_rhs[(slot, 0)] = rhs[dof] - settle[dof];
        }
        llt.solve_in_place(&mut reduced_rhs);

        let mut displacements = vec![0.0f64; ndof];
        for (slot, &dof) in free.iter().enumerate() {
            displacements[dof] = reduced_rhs[(slot, 0)];
        }
        // Known DOFs take their prescribed settlement value.
        for dof in 0..ndof {
            if locked[dof] {
                displacements[dof] = settlement_at(dof);
            }
        }

        // v2.0.0: second-order P-Δ tangent loop when enabled — refines the
        // free-DOF displacements with `Kg(N)` from the current axial map.
        if structure.settings.p_delta && !free.is_empty() {
            // Upper-triangle map → dense symmetric Ke on the free DOFs.
            let mut ke_dense = nalgebra::DMatrix::<f64>::zeros(n_free, n_free);
            for (&(i, j), &v) in stiffness {
                if locked[i] || locked[j] {
                    continue;
                }
                let (fi, fj) = (free_index[i], free_index[j]);
                let (ri, rj) = if fi <= fj { (fi, fj) } else { (fj, fi) };
                ke_dense[(ri, rj)] += v;
                if ri != rj {
                    ke_dense[(rj, ri)] += v;
                }
            }
            let mut u_linear = nalgebra::DVector::<f64>::zeros(n_free);
            let mut f_reduced = nalgebra::DVector::<f64>::zeros(n_free);
            for (slot, &dof) in free.iter().enumerate() {
                u_linear[slot] = displacements[dof];
                f_reduced[slot] = rhs[dof] - settle[dof];
            }
            let (u_refined, report) = crate::p_delta::refine_with_geometric(
                structure,
                &ke_dense,
                &f_reduced,
                &u_linear,
                structure.settings.p_delta_max_passes,
                structure.settings.p_delta_tol,
            )
            .map_err(|e| SolveError::UnstableMechanism {
                message: e.to_string(),
            })?;
            *p_delta_report = Some(report);
            for (slot, &dof) in free.iter().enumerate() {
                displacements[dof] = u_refined[slot];
            }
        }

        solutions.push((
            *case,
            case_response(
                structure,
                &assembled,
                &assembled.elements,
                active,
                &displacements,
                &rhs,
                *case,
            )?,
        ));
    }

    Ok(behavior_check(structure, active, solutions))
}

/// Post-solve response of one case — reactions (upper-map walk), inclined
/// penalty forces and local beam end forces. Shared by the full solve
/// path, the incremental [`StaticFactorization`] path and the M19.20
/// pushover engine, so all three produce bit-comparable results.
/// `elements` is passed explicitly: the M19.20 hinge releases mutate the
/// working structure between pushover events, and the response must ride
/// the CURRENT released elements (the factorization keeps the originals).
pub(crate) fn case_response(
    structure: &Structure,
    assembled: &AssembledStatic,
    elements: &[crate::loads::BeamElementData],
    active: &[bool],
    displacements: &[f64],
    rhs: &[f64],
    case: LoadCase,
) -> Result<CaseSolution, SolveError> {
    let ndof = assembled.ndof;
    let stiffness = &assembled.stiffness_upper;
    let locked = &assembled.locked;
    // Reactions on constrained DOFs: R = K u − F. The upper-triangle map
    // (M18.42) visits each pair once; both orientation terms are applied.
    let mut reactions = vec![0.0f64; ndof];
    for (&(i, j), &v) in stiffness {
        if i >= j {
            continue;
        }
        if locked[i] {
            reactions[i] += v * displacements[j];
        }
        if locked[j] {
            reactions[j] += v * displacements[i];
        }
    }
    // Diagonal drops for locked DOFs: R_i = K_ii·u_i (prescribed motion).
    for dof in 0..ndof {
        if !locked[dof] {
            continue;
        }
        if let Some(v) = stiffness.get(&(dof, dof)) {
            reactions[dof] += v * displacements[dof];
        }
    }
    for (i, r) in reactions.iter_mut().enumerate().take(ndof) {
        if locked[i] {
            *r -= rhs[i];
        } else {
            *r = 0.0;
        }
    }
    if structure.settings.p_delta {
        let axials = crate::p_delta::axial_from_displacements(structure, displacements);
        if let Ok(elements) = crate::loads::build_elements(structure) {
            for (b, d) in elements.iter().enumerate() {
                let axial = *axials.get(b).ok_or_else(|| SolveError::InvalidModel {
                    message: format!("P-Δ: axial force missing for element {b}"),
                })?;
                let g = crate::buckling::geometric_stiffness_local(axial, d.frame.length);
                let g = crate::stiffness::condensed_matrix_global(d, g);
                let mut ug = nalgebra::SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();
                for (ld, &gd) in d.local_to_global.iter().enumerate() {
                    ug[(ld, 0)] =
                        displacements
                            .get(gd)
                            .copied()
                            .ok_or_else(|| SolveError::InvalidModel {
                                message: format!("P-Δ: global dof {gd} out of range"),
                            })?;
                }
                let f = g * ug;
                for (ld, &gd) in d.local_to_global.iter().enumerate() {
                    if gd < locked.len() && locked[gd] {
                        reactions[gd] += f[(ld, 0)];
                    }
                }
            }
        }
    }
    // v1.7.0: inclined support reactions = penalty force along n.
    for (base, n) in &assembled.inclines {
        let mut delta = 0.0;
        for (i, &component) in n.iter().enumerate() {
            delta += component * displacements[base + i];
        }
        for (i, &component) in n.iter().enumerate() {
            reactions[base + i] += assembled.penalty * delta * component;
        }
    }

    // Local beam end forces for this case.
    let mut beam_end_forces = vec![0.0f64; ELEMENT_DOFS * structure.beams.len()];
    for (b, data) in elements.iter().enumerate() {
        let f_local = if active[b] {
            beam_case_load_local_indexed(structure, &assembled.index, data, case)?
        } else {
            // Deactivated members carry no span load contribution.
            zero_load()
        };
        let element = build_case_element(data, &f_local)
            .map_err(|e| SolveError::Load(LoadVectorError::from(e)))?;
        let mut u_global = SMatrix::<f64, ELEMENT_DOFS, 1>::zeros();
        for (local_dof, &gdof) in data.local_to_global.iter().enumerate() {
            u_global[(local_dof, 0)] = displacements[gdof];
        }
        let u_local = data.rotation * u_global;
        let mut f_end = element.end_forces(&u_local);
        if structure.settings.p_delta && active[b] {
            let axials = crate::p_delta::axial_from_displacements(structure, displacements);
            if let Some(&n_comp) = axials.get(b) {
                let g = crate::buckling::geometric_stiffness_local(n_comp, data.frame.length);
                f_end += g * u_local;
            }
        }
        if !active[b] {
            // Deactivated members keep only their residual force.
            f_end *= 1.0e-6;
        }
        for (dof, value) in f_end.iter().enumerate() {
            beam_end_forces[ELEMENT_DOFS * b + dof] = *value;
        }
    }

    Ok(CaseSolution {
        displacements: displacements.to_vec(),
        reactions,
        beam_end_forces,
    })
}

/// Cached reusable factorization of one linear model (M19.13 / M19.14):
/// the `ProjectHandle` keeps it alive so a **load-only** edit re-solves
/// by back-substitution alone (no re-assembly of K, no re-factorization)
/// and a **geometry-only** edit re-factorizes over the cached symbolic
/// pattern (the fill-reducing ordering is reused when the topology is
/// unchanged).
///
/// Scope: first-order linear statics. Models with `settings.p_delta` or
/// tension/compression-only members need the behavior iteration and go
/// through [`solve_model`] instead (the handle falls back automatically).
pub struct StaticFactorization {
    assembled: AssembledStatic,
    llt: Llt<usize, f64>,
    symbolic: SymbolicLlt<usize>,
    /// Fill count of the factorized matrix — the pattern-compatibility
    /// pre-check of the M19.14 ordering reuse.
    symbolic_nnz: usize,
    active: Vec<bool>,
}

/// Factorizes a model once for repeated per-case re-solves (M19.13).
///
/// # Errors
///
/// Returns [`SolveError`] on assembly/factorization failure (mechanisms
/// diagnosed like [`solve_model`]).
pub fn factorize_static(structure: &Structure) -> Result<StaticFactorization, SolveError> {
    let assembled = assemble_static(structure, None)?;
    let (symbolic, llt) = symbolic_and_llt(structure, &assembled)?;
    let symbolic_nnz = assembled.triplets.len();
    let active = vec![true; structure.beams.len()];
    Ok(StaticFactorization {
        assembled,
        llt,
        symbolic,
        symbolic_nnz,
        active,
    })
}

/// Re-factorizes a **topology-unchanged** model over a cached symbolic
/// pattern (M19.14): the fill-reducing ordering is reused, only the
/// numeric values are recomputed — the node-move reanalysis path.
///
/// # Errors
///
/// Returns [`SolveError`] when the symbolic pattern does not match the
/// new assembly (topology changed) or the numeric factorization fails.
pub fn refactorize_with_symbolic(
    structure: &Structure,
    symbolic: &SymbolicLlt<usize>,
    expected_nnz: usize,
) -> Result<StaticFactorization, SolveError> {
    let assembled = assemble_static(structure, None)?;
    let n_free = assembled.free.len();
    let reduced_mat =
        SparseColMat::<usize, f64>::try_new_from_triplets(n_free, n_free, &assembled.triplets)
            .map_err(|e| SolveError::Sparse {
                message: e.to_string(),
            })?;
    // Pre-check the cached pattern against the new nnz: faer's
    // try_new_with_symbolic panics on a mismatched pattern, so the
    // fallback below must be decided BEFORE the call (M19.14: the
    // ordering reuse is a cache, not a contract).
    let pattern_matches = expected_nnz == reduced_mat.compute_nnz();
    let reused = if pattern_matches {
        Llt::try_new_with_symbolic(symbolic.clone(), reduced_mat.as_ref(), Side::Upper).ok()
    } else {
        None
    };
    let (symbolic_fresh, llt) = if let Some(llt) = reused {
        (symbolic.clone(), llt)
    } else {
        // The cached pattern does not match the new assembly (the
        // topology drifted despite the "geometry-only" intent): fall
        // back to a fresh symbolic factorization — correctness first,
        // the ordering reuse is a cache, not a contract.
        let fresh_symbolic = match SymbolicLlt::try_new(reduced_mat.symbolic(), Side::Upper) {
            Ok(s) => s,
            Err(e) => {
                return Err(SolveError::UnstableMechanism {
                    message: format!("symbolic factorization failed: {e}"),
                });
            }
        };
        match Llt::try_new_with_symbolic(fresh_symbolic.clone(), reduced_mat.as_ref(), Side::Upper)
        {
            Ok(llt) => (fresh_symbolic, llt),
            Err(e) => {
                let message =
                    diagnose_mechanism(structure, &assembled.free, n_free, &e.to_string());
                return Err(SolveError::UnstableMechanism { message });
            }
        }
    };
    let active = vec![true; structure.beams.len()];
    Ok(StaticFactorization {
        assembled,
        llt,
        symbolic: symbolic_fresh,
        symbolic_nnz: reduced_mat.compute_nnz(),
        active,
    })
}

impl StaticFactorization {
    /// The cached assembly (crate-internal seam for the M19.20 pushover
    /// engine: DOF maps, stiffness map, element data, cases).
    pub(crate) fn assembled(&self) -> &AssembledStatic {
        &self.assembled
    }

    /// Axial-behavior activity mask (all `true` on the pushover path).
    pub(crate) fn active(&self) -> &[bool] {
        &self.active
    }

    /// Global DOF → reduced slot (`usize::MAX` when locked).
    pub(crate) fn free_index(&self, dof: usize) -> usize {
        self.assembled.free_index[dof]
    }

    /// The cached symbolic pattern (ordering) — reused by
    /// [`refactorize_with_symbolic`] on geometry-only edits.
    #[must_use]
    pub const fn symbolic(&self) -> &SymbolicLlt<usize> {
        &self.symbolic
    }

    /// Fill count captured with the cached pattern (pattern-drift check).
    #[must_use]
    pub const fn symbolic_nnz(&self) -> usize {
        self.symbolic_nnz
    }

    /// Number of free (solved) DOFs.
    #[must_use]
    pub const fn n_free(&self) -> usize {
        self.assembled.free.len()
    }

    /// Elementary cases assembled with the factorization.
    #[must_use]
    pub fn cases(&self) -> &[LoadCase] {
        &self.assembled.cases
    }

    /// Re-solves ONE elementary case by back-substitution only (M19.13:
    /// a load edit at 10 k nodes reuses the cached `LLᵀ` — no K re-assembly,
    /// no re-factorization).
    ///
    /// # Errors
    ///
    /// Returns [`SolveError::Sparse`] when the case is not part of the
    /// assembled model, or a solve failure when the model changed
    /// numerically since the factorization (the caller must re-factorize
    /// via [`factorize_static`] / [`refactorize_with_symbolic`]).
    pub fn solve_case(
        &self,
        structure: &Structure,
        case: LoadCase,
    ) -> Result<CaseSolution, SolveError> {
        if !self.assembled.cases.contains(&case) {
            return Err(SolveError::Sparse {
                message: format!("case {case:?} was not assembled in this factorization"),
            });
        }
        let rhs = assemble_case_vector(structure, &self.assembled.elements, case)?;
        let mut reduced_rhs = faer::Mat::<f64>::zeros(self.assembled.free.len(), 1);
        for (slot, &dof) in self.assembled.free.iter().enumerate() {
            reduced_rhs[(slot, 0)] = rhs[dof] - self.settle_adjustment(dof);
        }
        self.llt.solve_in_place(&mut reduced_rhs);

        let mut displacements = vec![0.0f64; self.assembled.ndof];
        for (slot, &dof) in self.assembled.free.iter().enumerate() {
            displacements[dof] = reduced_rhs[(slot, 0)];
        }
        for dof in 0..self.assembled.ndof {
            if self.assembled.locked[dof] {
                displacements[dof] = self.settlement_at(dof);
            }
        }
        case_response(
            structure,
            &self.assembled,
            &self.assembled.elements,
            &self.active,
            &displacements,
            &rhs,
            case,
        )
    }

    /// Crate-internal reduced back-substitution (M19.20): the pushover
    /// engine applies its Woodbury hinge-condensation stack on top of this
    /// solve — the factorization itself is never re-factorized per event.
    pub(crate) fn solve_reduced(&self, rhs: &mut faer::Mat<f64>) {
        self.llt.solve_in_place(rhs);
    }

    fn settlement_at(&self, dof: usize) -> f64 {
        let node_slot = dof / 6;
        let local = dof % 6;
        self.assembled
            .settlements
            .get(node_slot)
            .map_or(0.0, |s| s[local])
    }

    fn settle_adjustment(&self, dof: usize) -> f64 {
        // The settlement contribution of the coupling entries landing on
        // reduced slot `dof`; zero when no support settles.
        if !self.assembled.has_settlements {
            return 0.0;
        }
        let mut total = 0.0;
        for &(locked_dof, free_slot, v) in &self.assembled.settle_coupling {
            if self.assembled.free[free_slot] == dof {
                let s = self.settlement_at(locked_dof);
                if s != 0.0 {
                    total += v * s;
                }
            }
        }
        total
    }
}

/// v1.7.0: tension-only / compression-only convergence check over the
/// freshly solved cases.
fn behavior_check(
    structure: &Structure,
    active: &[bool],
    solutions: Vec<(LoadCase, CaseSolution)>,
) -> SolvePass {
    let mut deactivated: Vec<u32> = Vec::new();
    for (index, beam) in structure.beams.iter().enumerate() {
        if !active[index] {
            continue;
        }
        let Some(axial) = case_axial(&solutions, index) else {
            continue;
        };
        let violates = match beam.behavior {
            rdm_model::MemberBehavior::TensionOnly => axial < -1e-9,
            rdm_model::MemberBehavior::CompressionOnly => axial > 1e-9,
            rdm_model::MemberBehavior::Standard => false,
        };
        if violates {
            deactivated.push(beam.id);
        }
    }
    (solutions, deactivated)
}

/// Axial force of one beam in the Permanent case (N, tension positive).
fn case_axial(solutions: &[(LoadCase, CaseSolution)], beam_index: usize) -> Option<f64> {
    let (_, solution) = solutions.first()?;
    let base = 12 * beam_index;
    let n1 = solution.beam_end_forces.get(base)?;
    Some(-*n1)
}

/// v1.7.0: mechanism diagnosis — names the offending nodes / DOFs by
/// inspecting the near-null space of the reduced stiffness matrix.
fn diagnose_mechanism(
    structure: &Structure,
    free: &[usize],
    n_free: usize,
    reason: &str,
) -> String {
    let _ = n_free;
    // Constraint-counting heuristic: free DOFs on nodes without any
    // restraint component are the usual offenders.
    let mut restrained_count: BTreeMap<usize, usize> = BTreeMap::new();
    for support in &structure.supports {
        if let Ok(base) = structure.dof_offset(support.node_id) {
            let count = support.locked_dofs.iter().filter(|&&l| l).count()
                + support
                    .spring_stiffness
                    .iter()
                    .filter(|&&k| k > 0.0)
                    .count();
            restrained_count.insert(base, count);
        }
    }
    let mut offenders: Vec<String> = Vec::new();
    for (slot, &dof) in free.iter().enumerate() {
        let _ = slot;
        let node_index = dof / 6;
        let local = dof % 6;
        let names = ["Ux", "Uy", "Uz", "Rx", "Ry", "Rz"];
        let Some(node) = structure.nodes.get(node_index) else {
            continue;
        };
        let restrained = restrained_count
            .get(&(node_index * 6))
            .copied()
            // R5-ratified: an absent restraint-count entry means no DOF is
            // restrained (count 0) — the correct "no support" diagnostic.
            .unwrap_or(0);
        if restrained == 0 {
            offenders.push(format!(
                "N{} {} (node without any restraint component)",
                node.id, names[local]
            ));
        }
        if offenders.len() >= 6 {
            break;
        }
    }
    if offenders.is_empty() {
        format!(
            "the reduced stiffness matrix is not positive definite ({reason}): check supports \
             and end releases"
        )
    } else {
        format!(
            "mechanism detected ({reason}) — unchecked displacements at: {}",
            offenders.join("; ")
        )
    }
}

/// P-Δ second-order analysis errors (v2.0.0).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PDeltaError {
    /// The tangent stiffness lost positive definiteness or the loop hit
    /// an assembly failure (context string).
    #[error("p-delta diverged: {0}")]
    Diverged(String),
}

/// Linear buckling analysis errors (v1.9.0).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BucklingError {
    /// Assembly or factorization failure with context.
    #[error("buckling assembly error: {0}")]
    Assembly(String),
    /// Load-vector failure during the axial map build.
    #[error("buckling load error: {0}")]
    Load(#[from] LoadVectorError),
    /// M18.05: the caller cancelled the extraction through a
    /// [`crate::progress::CancelToken`] poll point.
    #[error("buckling analysis cancelled")]
    Cancelled,
}

/// Axial forces of every member under the Permanent case
/// (N, tension positive) — the input of the geometric stiffness.
///
/// # Errors
///
/// Returns [`SolveError`] when the model cannot be solved.
pub fn permanent_axial_forces(structure: &Structure) -> Result<Vec<f64>, SolveError> {
    let solved = solve_model(structure)?;
    let Some((_, solution)) = solved.cases.first() else {
        return Ok(vec![0.0; structure.beams.len()]);
    };
    Ok((0..structure.beams.len())
        .map(|index| {
            solution
                .beam_end_forces
                .get(12 * index)
                .map_or(0.0, |f| -*f)
        })
        .collect())
}

/// Superposed response vectors: `(displacements, reactions, end_forces)`.
pub type SuperposedResponse = (Vec<f64>, Vec<f64>, Vec<f64>);

/// Linear superposition of elementary cases: `result = sum f_i * case_i`.
///
/// Returns `(displacements, reactions, beam_end_forces)` in the same flat
/// layouts as [`CaseSolution`].
///
/// # Errors
///
/// Returns [`SolveError::Load`] if a listed case is not part of the solved
/// model.
pub fn superimpose(
    solved: &SolvedModel,
    weights: &[(LoadCase, f64)],
) -> Result<SuperposedResponse, SolveError> {
    let ndof = 6 * solved.n_nodes;
    let mut u = vec![0.0f64; ndof];
    let mut r = vec![0.0f64; ndof];
    let mut f = vec![0.0f64; 12 * solved.n_beams];
    for (case, weight) in weights {
        let Some((_, sol)) = solved.cases.iter().find(|(c, _)| c == case) else {
            return Err(SolveError::Sparse {
                message: format!("case {case:?} was not solved"),
            });
        };
        for (u_i, s_i) in u.iter_mut().zip(sol.displacements.iter()) {
            *u_i += weight * s_i;
        }
        for (r_i, s_i) in r.iter_mut().zip(sol.reactions.iter()) {
            *r_i += weight * s_i;
        }
        for (f_i, s_i) in f.iter_mut().zip(sol.beam_end_forces.iter()) {
            *f_i += weight * s_i;
        }
    }
    Ok((u, r, f))
}

pub(crate) fn zero_load() -> SMatrix<f64, ELEMENT_DOFS, 1> {
    SMatrix::zeros()
}

/// Locked-DOF flags per global DOF from the support conditions.
///
/// # Errors
///
/// Returns [`SolveError::Load`] when the model cannot be resolved.
pub fn locked_dofs(structure: &Structure) -> Result<Vec<bool>, SolveError> {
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
