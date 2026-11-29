//! `rdm-dyn` — Linear time-history dynamics for RDM Studio (milestone
//! M16 part A).
//!
//! Strict SI units (`m`, `s`, `N`, `kg`, `m/s²`) throughout. The crate is
//! single-threaded and WASM-safe: no panics in library code (typed
//! [`error::TimeHistoryError`] everywhere), no `getrandom`, no rayon —
//! the sparse `LLᵀ` factorizations come from `faer` compiled with
//! `std + sparse-linalg` only, and the FFTs from `realfft`.
//!
//! # Module map
//!
//! * [`mass`] (M16.01) — ψ₂ quasi-permanent load masses (EN 1990 Table
//!   A.1), consistent/lumped mass options and the [`mass::DynamicsModel`]
//!   builder.
//! * [`damping`] (M16.02) — Rayleigh damping calibrated on two target
//!   pairs.
//! * [`newmark`] (M16.03–M16.06) — Newmark direct integration with the
//!   effective operator factored once (sparse `LLᵀ`), support
//!   condensation, force and base-excitation solutions with probe-only
//!   histories, reactions and per-DOF envelopes.
//! * [`pulses`] (M16.07) — idealised force pulses with dynamic load
//!   factors verified by SDOF analyses.
//! * [`modal`] (M16.08) — generalized (K, M) eigensolve via the diagonal
//!   Cholesky transform + faer self-adjoint EVD, exact piecewise-linear
//!   (Nigam–Jennings) per-mode integration and modal superposition.
//! * [`record`] (M16.09) — acceleration records with CSV, PEER `.at2` and
//!   ESM parsers (total functions, typed parse errors).
//! * [`processing`] (M16.10) — baseline correction, PGA scaling,
//!   Newmark-AA velocity/displacement integration, Arias intensity and
//!   the 5 % response spectrum.
//! * [`synthesis`] (M16.11) — EN 1998-1 Type 1 elastic spectrum, seeded
//!   SplitMix64 random-phase synthesis with SIMQKE-style iterative
//!   spectral matching, and §3.2.3.1.2 acceptance checking.
//! * [`sets`] (M16.12) — record-set compliance through the geometric-mean
//!   spectrum.

pub mod damping;
pub mod error;
pub mod mass;
pub mod modal;
pub mod newmark;
pub mod processing;
pub mod pulses;
pub mod record;
pub mod sets;
pub mod synthesis;

pub use damping::RayleighDamping;
pub use error::{Result, TimeHistoryError};
pub use mass::{DynamicsModel, G_STANDARD, LoadCategory, MassOptions, StiffnessTriplet};
pub use modal::{
    ModalAnalysis, SdfResponse, generalized_eigen, modal_superposition_base,
    modal_superposition_forces, sdf_piecewise_linear_response,
};
pub use newmark::{
    Envelope, InitialState, NewmarkConfig, TimeHistoryProblem, TimeHistoryProblemBuilder,
    TimeHistorySolution, solve_base_excitation, solve_base_excitation_with_initial, solve_forces,
    solve_forces_with_initial,
};
pub use processing::{ProcessedRecord, ProcessingOptions, process_record};
pub use pulses::ForcePulse;
pub use record::{
    AccelerationRecord, RecordParseError, RecordUnit, parse_csv, parse_esm, parse_peer_at2,
};
pub use sets::{RecordSet, SpectrumComplianceReport, geometric_mean};
pub use synthesis::{
    AcceptanceRange, AcceptanceReport, En1998GroundType, En1998Spectrum, SplitMix64, Synthesizer,
    check_acceptance, raised_cosine_envelope, significant_duration_d5_75, spectrum_of_samples,
};
