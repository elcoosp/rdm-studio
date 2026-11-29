//! Typed error types for the linear time-history dynamics crate.

/// Domain errors raised anywhere in `rdm-dyn`.
///
/// Every fallible library routine propagates one of these variants; no
/// library code panics (the crate is later compiled to `wasm32` where
/// unwinding across the boundary is forbidden).
#[derive(Debug, thiserror::Error)]
pub enum TimeHistoryError {
    /// The effective Newmark operator `K̂ = K + γ/(βΔt)·C + 1/(βΔt²)·M`
    /// (or a generalized eigen transform matrix) is singular or not
    /// positive definite.
    #[error("effective operator matrix is singular or not positive definite")]
    SingularEffectiveMatrix,
    /// The integration configuration cannot produce a stable or physically
    /// meaningful solution (e.g. Newmark parameters outside the stability
    /// wedge, negative mass, non-positive time step).
    #[error("unstable or invalid configuration: {0}")]
    UnstableConfig(String),
    /// A vector or matrix has the wrong length or shape for the problem.
    #[error("dimension mismatch: {0}")]
    DimensionMismatch(String),
    /// A record or force history contains no samples.
    #[error("record is empty")]
    EmptyRecord,
    /// A sparse or dense factorization failed for an implementation reason
    /// that is not a singularity diagnosis.
    #[error("factorization failed: {0}")]
    Factorization(String),
    /// A (generalized) eigendecomposition failed to converge.
    #[error("eigendecomposition failed: {0}")]
    EigenDecomposition(String),
    /// Sparse assembly from triplets failed (duplicate handling, allocation).
    #[error("sparse assembly failed: {0}")]
    Assembly(String),
    /// A parameter is outside its documented domain (bad damping ratio,
    /// invalid resampling step, non-finite value, ...).
    #[error("invalid parameter: {0}")]
    InvalidParameter(String),
}

/// Convenience alias used throughout the crate.
pub type Result<T> = std::result::Result<T, TimeHistoryError>;
