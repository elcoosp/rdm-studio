//! 3D finite-element static solver for RDM Studio.
//!
//! Pure Rust, strict SI units, no web dependencies. The public API solves
//! each elementary load case once through a sparse Cholesky `LLᵀ`
//! factorization (faer, CSC assembly) and returns per-case displacements,
//! reactions and local beam end forces; ULS/SLS superposition is delegated
//! to `rdm-eurocode` (linear superposition, ARCHITECTURE.md §4).

// M22-audit R1: panic-hygiene carve-out — `unwrap`/`expect`/`panic` are denied
// in this crate's lib code; the test module may still use them.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod buckling;
pub mod drift;
pub mod eigen_sparse;
pub mod envelopes;
pub mod equilibrium;
pub mod error_catalogue;
pub mod fem2d;
pub mod internal_forces;
pub mod loads;
pub mod modal;
pub mod moving_loads;
pub mod p_delta;
pub mod progress;
pub mod pushover;
pub mod results;
pub mod second_order;
pub mod section_cut;
pub mod seismic;
pub mod semi_rigid;
pub mod static_sparse;

/// Cached symbolic `LLᵀ` ordering re-exported for the handle layer (M19.14).
pub use faer::sparse::linalg::solvers::SymbolicLlt;
pub mod stiffness;
pub mod validation;
pub mod validation_book;

pub use buckling::{
    BucklingMode, BucklingReport, ColumnBucklingLengths, SwayClass, buckling_analysis,
    buckling_analysis_with, column_buckling_lengths, geometric_stiffness_local,
};
pub use drift::{LevelDrift, StoreyDriftReport, interstorey_drift};
pub use envelopes::{BeamEnvelope, compute_envelopes};
pub use fem2d::{
    EdgeRestraint, Fem2dError, Fem2dReport, Fem2dSpec, Fem2dTelemetry, FemMaterial, FemPointLoad,
    FemTheory, PlaneElement, solve_fem2d,
};
pub use internal_forces::{
    STATIONS, StationForces, member_stations, station_envelope, station_forces,
};
pub use loads::{
    BeamElementData, LoadVectorError, assemble_case_vector, beam_case_load_local,
    build_case_element, build_elements, scatter_element_load,
};
pub use modal::{
    ModalError, ModalReport, ModeShape, modal_analysis, modal_analysis_dense,
    modal_analysis_dense_with, modal_analysis_with,
};
pub use moving_loads::{
    AxleTrain, Lm1Loads, ResponseKind, TrainEnvelope, influence_line, lm1_deck_loads,
    tandem_envelope, train_envelope,
};
pub use p_delta::{PDeltaReport, p_delta_solve};
pub use progress::{
    AtomicCancel, CancelAfterReports, CancelToken, CountingSink, NoCancel, NullProgress,
    ProgressSink, SharedCancel,
};
pub use pushover::{
    PushoverHingeEvent, PushoverParams, PushoverPoint, PushoverReport, pushover_analysis,
    pushover_analysis_with,
};
pub use results::{SpanLoads, beam_deflection_at, midspan_deflection_metric, span_loads_local};
pub use section_cut::{
    BeamState, StressGrid, StressPoint, beam_forces_at, superimposed_beam_state, von_mises_grid,
};
pub use seismic::{
    GroundType, ModalResponse, SpectrumType, combine_cqc, combine_cqc_damping,
    combine_cqc_modal_damping, combine_srss, correlation_unequal_damping,
    cumulative_mass_ratio, damping_correction, elastic_spectrum, elastic_spectrum_with_damping,
    spectrum_parameters,
};
pub use static_sparse::{
    BucklingError, CaseSolution, SolveError, SolvedModel, permanent_axial_forces, solve_model,
    solve_model_with_diagnostics, solve_model_with_diagnostics_progress, solve_model_with_progress,
    superimpose,
};
pub use stiffness::{LocalFrame, beam_local_frame, local_stiffness_matrix};
pub use validation::{BenchResult, run_validation_suite};

use rdm_model::Structure;

/// Convenience: validate + solve in one call.
///
/// # Errors
///
/// Returns [`SolveError::InvalidModel`] when `rdm_model::validate_model`
/// rejects the structure, or the factorization/solve errors otherwise.
pub fn validate_and_solve(structure: &Structure) -> Result<SolvedModel, SolveError> {
    rdm_model::validate_model(structure).map_err(|issues| SolveError::InvalidModel {
        message: issues
            .iter()
            .map(|issue| issue.message.clone())
            .collect::<Vec<_>>()
            .join("; "),
    })?;
    solve_model(structure)
}

/// M18.05: validate + solve with progress/cancel hooks — the desktop
/// command layer streams the outer behavior-iteration passes and honours
/// the cancel command between passes.
///
/// # Errors
///
/// Same contract as [`validate_and_solve`], plus
/// [`SolveError::Cancelled`] when the token fires.
pub fn validate_and_solve_with_progress(
    structure: &Structure,
    progress: &dyn ProgressSink,
    cancel: &dyn CancelToken,
) -> Result<SolvedModel, SolveError> {
    rdm_model::validate_model(structure).map_err(|issues| SolveError::InvalidModel {
        message: issues
            .iter()
            .map(|issue| issue.message.clone())
            .collect::<Vec<_>>()
            .join("; "),
    })?;
    solve_model_with_progress(structure, progress, cancel)
}
