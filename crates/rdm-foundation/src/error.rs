//! Typed domain errors of the footing design engine (M16.x).
//!
//! Library code never panics: every failure mode surfaces as a
//! [`DesignError`] variant so WASM and batch callers can handle it.

use serde::{Deserialize, Serialize};

/// All typed failures of `rdm-foundation`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
pub enum DesignError {
    /// The soil cannot carry the design actions (inclination factor bracket
    /// exhausted, zero friction/adhesion under a horizontal load, ...).
    #[error("no bearing capacity: {0}")]
    NoBearingCapacity(String),
    /// The resultant leaves the compression kern — net uplift at the base.
    #[error("resultant outside the kern: net uplift at the foundation base")]
    UpliftOutsideKern,
    /// Geometrically impossible input (non-positive dimension, column larger
    /// than the footing, eccentricity at or beyond the footing edge, ...).
    #[error("invalid geometry: {reason}")]
    InvalidGeometry {
        /// Human-readable explanation of the violated condition.
        reason: String,
    },
    /// The concrete section cannot reach the required resistance (negative
    /// stress-block discriminant, neutral axis beyond the ductility limit,
    /// `As,max` exceeded, ...).
    #[error("concrete section too weak: {0}")]
    ConcreteTooWeak(String),
    /// No bar of the embedded `data/rebar.json` catalogue satisfies both the
    /// required steel area and the spacing limits.
    #[error("no rebar selection satisfies As and spacing constraints")]
    RebarNotAvailable,
    /// Two dimensions that must agree do not (strip width vs. column, profile
    /// shorter than the foundation depth, ...).
    #[error("dimension mismatch: {0}")]
    DimensionMismatch(String),
}
