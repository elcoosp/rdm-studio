//! Pad & strip footing design to EC2 / EC7 for the studio (milestone M16
//! part B).
//!
//! The crate assembles the full GEO/STR design chain of a shallow
//! foundation:
//!
//! * [`combinations`] — GEO Design Approach 1 sets C1 (A1+M1+R1) and C2
//!   (A2+M2+R1) re-exported from `rdm-eurocode::en1990`, plus the SLS
//!   characteristic / quasi-permanent pairs;
//! * [`geometry`] — pad/strip kinds, signed eccentricities (`e_B = My/V`),
//!   Meyerhof effective area with kern and half-dimension rules;
//! * [`soil`] — layered profiles, Archimedes buoyancy (`gamma' = gamma_sat
//!   - 9.81`), EC7 partial factors applied on `tan phi'` (never on `phi'`);
//! * [`bearing`] — EN 1997-1 Annexe D drained/undrained bearing resistance
//!   (no depth factors, `Ngamma = 2(Nq-1) tan phi'`), sliding
//!   (`gamma_R;h = 1.1`), overturning and the EQU `e <= D/4` clause;
//! * [`ec2`] — EN 1992-1-1 material chains, exact stress-block flexure,
//!   anchorage & cover, one-way shear, punching (u1 at 2d, beta eq 6.43
//!   with the k table 6.1, W1 eq 6.41, vRd,max, eq 6.52 reinforcement) and
//!   the indicative Das Table 9.2 settlement;
//! * [`rebar`] — embedded HA catalogue (repo-root `data/rebar.json`) with
//!   deterministic minimal-oversupply bar selection;
//! * [`design`] — the end-to-end [`design::design_footing`] pipeline with
//!   typed errors and utilisation pills;
//! * [`batch`] — 20-support batch design under one second (M16.34).
//!
//! Units: metres, kN, kN·m, kPa, MPa, mm, mm²; every field documents its
//! unit. Library code never panics — failures are typed
//! [`DesignError`](crate::error::DesignError)s.

pub mod batch;
pub mod bearing;
pub mod boundary;
pub mod combinations;
pub mod constants;
pub mod design;
pub mod ec2;
pub mod error;
pub mod geometry;
pub mod rebar;
pub mod soil;

pub use combinations::{
    BaseActions, CharacteristicActions, DEFAULT_PSI2, FootingCombination, FootingCombinationKind,
    GeoDa1Combination, GeoNationalAnnex, LoadKind, geo_da1_combinations,
};
pub use design::{
    AnchorageResultDir, BearingResult, CombinationResult, FlexureResultDir, FootingDesign,
    FootingInput, FootingLoad, PunchingResult, ShearResultDir, SlsResult, Utilisation,
    design_footing,
};
pub use error::DesignError;
pub use geometry::{EffectiveArea, FootingKind, STRIP_LENGTH_M};
pub use rebar::{Bar, RebarCatalog, RebarSelection};

/// Crate version (kept in sync with the workspace manifest).
pub const CRATE_VERSION: &str = env!("CARGO_PKG_VERSION");

// --- partial-order comparison helpers ----------------------------------------

/// Strictly-greater test on [`f64`] that reproduces `a > b` exactly for every
/// input (a `NaN` operand yields `false`). Input validators use it so the
/// negated guards stay readable without `!(a > b)`.
pub(crate) fn f64_gt(a: f64, b: f64) -> bool {
    a.partial_cmp(&b) == Some(std::cmp::Ordering::Greater)
}

/// Greater-or-equal test on [`f64`] that reproduces `a >= b` exactly for every
/// input (a `NaN` operand yields `false`).
pub(crate) fn f64_ge(a: f64, b: f64) -> bool {
    matches!(
        a.partial_cmp(&b),
        Some(std::cmp::Ordering::Greater | std::cmp::Ordering::Equal)
    )
}
