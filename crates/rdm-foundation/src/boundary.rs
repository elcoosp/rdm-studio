//! Typed SI boundary for the EN 1997-1 Annex D owners (AGENTS.md R6, Gate
//! G2). Every function **delegates** to the verified `f64` owner of its
//! clause and converts only at the boundary (`constants::KN_TO_N`,
//! `constants::KPA_TO_PA`) — no normative expression is re-derived
//! (AGENTS.md R1). The bare-`f64` owners stay public so existing callers are
//! untouched. The foundation crate keeps its documented `kN`/`kPa` internal
//! convention; typed quantities cross the boundary in strict SI
//! (`Force` in N, `Stress` in Pa).

use rdm_model::units::{Area, Dimensionless, Force, Length, Stress};

use crate::bearing::{self, BearingFactors, DrainedShapeFactors, SlidingCheck};
use crate::error::DesignError;

/// Bearing-capacity factors `Nq`, `Nc`, `Ngamma` of EN 1997-1 Annex D
/// (clause owner `EN1997-1:D.4`) for a design angle `phi'` carried as a
/// dimensionless degree value.
///
/// # Errors
///
/// Forwards [`DesignError::InvalidGeometry`] from the owner.
pub fn bearing_factors(phi_prime_deg: Dimensionless) -> Result<BearingFactors, DesignError> {
    bearing::bearing_factors(phi_prime_deg.get())
}

/// Drained shape factors of EN 1997-1 Annex D (clause owner
/// `EN1997-1:D.8`) with typed effective dimensions.
#[must_use]
pub fn drained_shape_factors(
    b_prime: Length,
    l_prime: Length,
    phi_prime_deg: Dimensionless,
    nq: Dimensionless,
) -> DrainedShapeFactors {
    bearing::drained_shape_factors(b_prime.get(), l_prime.get(), phi_prime_deg.get(), nq.get())
}

/// Resultant-based overturning utilisation (clause owner
/// `EN1990:6.4.5.2-equ-ratio`) with typed eccentricities and base
/// dimensions.
#[must_use]
pub fn overturning_ratio(e_b: Length, e_l: Length, b: Length, l: Length) -> Dimensionless {
    Dimensionless::new(bearing::overturning_ratio(
        e_b.get(),
        e_l.get(),
        b.get(),
        l.get(),
    ))
}

/// EQU-style middle-half eccentricity utilisation (clause owner
/// `EN1990:6.4.5.2-ecc`) with typed dimensions.
#[must_use]
pub fn equ_eccentricity_ratio(e_b: Length, e_l: Length, b: Length, l: Length) -> Dimensionless {
    Dimensionless::new(bearing::equ_eccentricity_ratio(
        e_b.get(),
        e_l.get(),
        b.get(),
        l.get(),
    ))
}

/// Sliding check of EN 1997-1 §6.5.3 (clause owner `EN1997-1:6.5.3-sliding`)
/// with typed SI inputs; the returned [`SlidingCheck`] keeps the crate's
/// documented `kN` convention.
///
/// # Errors
///
/// Forwards [`DesignError`] from the owner.
pub fn sliding_check(
    v_d: Force,
    h_d: Force,
    delta_deg: Dimensionless,
    ca: Stress,
    a_prime: Area,
) -> Result<SlidingCheck, DesignError> {
    bearing::sliding_check(
        v_d.get() / crate::constants::KN_TO_N,
        h_d.get() / crate::constants::KN_TO_N,
        delta_deg.get(),
        ca.get() / crate::constants::KPA_TO_PA,
        a_prime.get(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    // oracle: EN 1997-1:2005 Annex D closed forms + §6.5.3 (registry G4)
    #[test]
    fn typed_boundary_matches_f64_owners() {
        let phi_deg = Dimensionless::new(25.0);
        let factors = bearing_factors(phi_deg).expect("factors");
        let f64_factors = bearing::bearing_factors(25.0).expect("factors");
        assert!((factors.nq - f64_factors.nq).abs() < 1e-15);
        assert!((factors.nq - 10.662_142_388_498_45).abs() < 1e-9);

        let shape = drained_shape_factors(
            Length::new(2.0),
            Length::new(4.0),
            phi_deg,
            Dimensionless::new(factors.nq),
        );
        assert!((shape.sgamma - 0.85).abs() < 1e-12);

        let ratio = overturning_ratio(
            Length::new(0.3),
            Length::new(0.0),
            Length::new(2.0),
            Length::new(3.0),
        );
        assert!((ratio.get() - 0.3).abs() < 1e-12);
        let equ = equ_eccentricity_ratio(
            Length::new(0.3),
            Length::new(0.0),
            Length::new(2.0),
            Length::new(3.0),
        );
        assert!((equ.get() - 0.6).abs() < 1e-12);

        // Sliding: 1000 kN vertical (1e6 N), 100 kN horizontal (1e5 N),
        // delta = 25 deg, no adhesion, A' = 6.25 m2 — identical to the
        // f64 owner result in kN.
        let typed = sliding_check(
            Force::new(1.0e6),
            Force::new(1.0e5),
            Dimensionless::new(25.0),
            Stress::new(0.0),
            Area::new(6.25),
        )
        .expect("sliding");
        let bare = bearing::sliding_check(1000.0, 100.0, 25.0, 0.0, 6.25).expect("sliding");
        assert!((typed.rd_kn - bare.rd_kn).abs() < 1e-9);
        assert!((typed.ratio - bare.ratio).abs() < 1e-15);
    }
}
