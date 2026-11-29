//! Foundation geometry: kinds, eccentricities and the effective (reduced)
//! bearing area under eccentric loading (M16.20).
//!
//! Sign conventions (all lengths in metres, moments in kN·m, forces in kN):
//! `B` is the footing dimension along the local `B` axis (width), `L` the
//! dimension along the local `L` axis (length; a strip is `L = 1 m` per
//! metre of wall). The resultant eccentricities follow EN 1997-1 Annex D
//! Figure D.1: `e_B = M_y / V` and `e_L = M_x / V`, signed so that a positive
//! eccentricity moves the resultant toward the `+B` / `+L` edge.

use crate::error::DesignError;
use serde::{Deserialize, Serialize};

/// Length (along `L`) credited to a strip footing: `1 m` per metre of wall.
pub const STRIP_LENGTH_M: f64 = 1.0;

/// Kind of foundation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum FootingKind {
    /// Isolated rectangular pad: `b` [`m`] along `B`, `l` [`m`] along `L`.
    Pad {
        /// Footing width along the `B` axis [`m`].
        b: f64,
        /// Footing length along the `L` axis [`m`].
        l: f64,
    },
    /// Continuous strip footing under a wall: `width_b` [`m`] along `B`,
    /// analysed per metre of length (`L = [`STRIP_LENGTH_M`] m`).
    Strip {
        /// Strip width along the `B` axis [`m`].
        width_b: f64,
    },
}

impl FootingKind {
    /// Returns `(b, l)` of the footing footprint [`m`].
    #[must_use]
    pub fn dims(self) -> (f64, f64) {
        match self {
            Self::Pad { b, l } => (b, l),
            Self::Strip { width_b } => (width_b, STRIP_LENGTH_M),
        }
    }

    /// Validates strictly positive footprint dimensions.
    ///
    /// # Errors
    ///
    /// [`DesignError::InvalidGeometry`] when a dimension is not finite and
    /// strictly positive.
    pub fn validate(self) -> Result<(), DesignError> {
        let (b, l) = self.dims();
        if !crate::f64_gt(b, 0.0) || !crate::f64_gt(l, 0.0) {
            return Err(DesignError::InvalidGeometry {
                reason: format!("footprint dimensions must be positive, got b = {b}, l = {l}"),
            });
        }
        Ok(())
    }
}

/// Signed eccentricities of the vertical resultant at the base.
///
/// `e_b = M_y / V` and `e_l = M_x / V` [`m`] (positive toward `+B` / `+L`).
///
/// # Errors
///
/// [`DesignError::UpliftOutsideKern`] when `V <= 0` (no compression to
/// eccentricate), [`DesignError::InvalidGeometry`] when `V` is not finite.
pub fn eccentricities(v_kn: f64, mx_knm: f64, my_knm: f64) -> Result<(f64, f64), DesignError> {
    if !v_kn.is_finite() || !mx_knm.is_finite() || !my_knm.is_finite() {
        return Err(DesignError::InvalidGeometry {
            reason: "actions must be finite".to_owned(),
        });
    }
    if v_kn <= 0.0 {
        return Err(DesignError::UpliftOutsideKern);
    }
    Ok((my_knm / v_kn, mx_knm / v_kn))
}

/// Effective (reduced) bearing area of a footing under eccentric loading.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EffectiveArea {
    /// Effective width `B' = B - 2|e_B|` [`m`].
    pub b_prime_m: f64,
    /// Effective length `L' = L - 2|e_L|` [`m`].
    pub l_prime_m: f64,
    /// Effective area `A' = B' x L'` [`m²`].
    pub area_m2: f64,
    /// True when any eccentricity exceeds the kern limit `D/6` (triangular
    /// partial uplift at the base under the EN 1997-1 Annex D notation).
    pub outside_kern: bool,
}

/// Reduces the footprint by the Meyerhof rule `B' = B - 2|e_B|`,
/// `L' = L - 2|e_L|`, keeping the resultant centred on `A'`.
///
/// * kern uplift flag: `|e| > D/6` for either axis;
/// * typed failure at `|e| >= D/2` (the effective dimension vanishes).
///
/// # Errors
///
/// [`DesignError::UpliftOutsideKern`] when an eccentricity reaches half the
/// corresponding dimension, [`DesignError::InvalidGeometry`] on non-finite
/// input.
pub fn effective_area(
    kind: FootingKind,
    e_b_m: f64,
    e_l_m: f64,
) -> Result<EffectiveArea, DesignError> {
    let (b, l) = kind.dims();
    for (e, d, axis) in [(e_b_m, b, "B"), (e_l_m, l, "L")] {
        if !e.is_finite() {
            return Err(DesignError::InvalidGeometry {
                reason: format!("eccentricity e_{axis} is not finite"),
            });
        }
        if e.abs() >= d / 2.0 {
            return Err(DesignError::UpliftOutsideKern);
        }
    }
    let b_prime = b - 2.0 * e_b_m.abs();
    let l_prime = l - 2.0 * e_l_m.abs();
    let kern = e_b_m.abs() > b / 6.0 || e_l_m.abs() > l / 6.0;
    Ok(EffectiveArea {
        b_prime_m: b_prime,
        l_prime_m: l_prime,
        area_m2: b_prime * l_prime,
        outside_kern: kern,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    /// Signed eccentricities follow Annex D: `e_B = My/V`, `e_L = Mx/V`.
    #[test]
    fn eccentricities_are_signed_moment_over_vertical() {
        let (e_b, e_l) = eccentricities(1000.0, 40.0, 100.0).expect("valid");
        assert_abs_diff_eq!(e_b, 0.1, epsilon = 1e-12);
        assert_abs_diff_eq!(e_l, 0.04, epsilon = 1e-12);
        let (e_b_neg, _) = eccentricities(1000.0, 0.0, -50.0).expect("valid");
        assert_abs_diff_eq!(e_b_neg, -0.05, epsilon = 1e-12);
    }

    /// Zero or negative vertical resultant means net uplift at the base.
    #[test]
    fn non_positive_vertical_is_uplift_error() {
        assert_eq!(
            eccentricities(0.0, 0.0, 0.0),
            Err(DesignError::UpliftOutsideKern)
        );
        assert_eq!(
            eccentricities(-5.0, 0.0, 0.0),
            Err(DesignError::UpliftOutsideKern)
        );
    }

    /// Meyerhof reduction on a 3 m x 3 m pad with `e_B = e_L = 0.25 m`.
    #[test]
    fn pad_effective_area_matches_meyerhof_rule() {
        let kind = FootingKind::Pad { b: 3.0, l: 3.0 };
        let ea = effective_area(kind, 0.25, 0.25).expect("inside footprint");
        assert_abs_diff_eq!(ea.b_prime_m, 2.5, epsilon = 1e-12);
        assert_abs_diff_eq!(ea.l_prime_m, 2.5, epsilon = 1e-12);
        assert_abs_diff_eq!(ea.area_m2, 6.25, epsilon = 1e-12);
        assert!(!ea.outside_kern, "0.25 m is inside the kern (D/6 = 0.5 m)");
    }

    /// The kern flag triggers beyond `D/6` and the typed error at `D/2`.
    #[test]
    fn kern_flag_and_half_dimension_error() {
        let kind = FootingKind::Pad { b: 3.0, l: 3.0 };
        assert!(
            !effective_area(kind, 0.5, 0.0)
                .expect("kern limit")
                .outside_kern
        );
        let ea = effective_area(kind, 0.51, 0.0).expect("inside footprint");
        assert!(ea.outside_kern, "0.51 > 3/6 = 0.5");
        assert_eq!(
            effective_area(kind, 1.5, 0.0).err(),
            Some(DesignError::UpliftOutsideKern)
        );
        assert_eq!(
            effective_area(kind, 0.0, -1.6).err(),
            Some(DesignError::UpliftOutsideKern)
        );
    }

    /// A strip is analysed per metre: `L = 1 m` and the transverse
    /// eccentricity alone drives `B'`.
    #[test]
    fn strip_uses_one_metre_length() {
        let kind = FootingKind::Strip { width_b: 2.0 };
        let (sb, sl) = kind.dims();
        assert_abs_diff_eq!(sb, 2.0, epsilon = 1e-12);
        assert_abs_diff_eq!(sl, 1.0, epsilon = 1e-12);
        let ea = effective_area(kind, 0.1, 0.0).expect("inside footprint");
        assert_abs_diff_eq!(ea.b_prime_m, 1.8, epsilon = 1e-12);
        assert_abs_diff_eq!(ea.l_prime_m, 1.0, epsilon = 1e-12);
        assert_abs_diff_eq!(ea.area_m2, 1.8, epsilon = 1e-12);
    }

    /// Non-finite eccentricities are rejected with a typed error.
    #[test]
    fn non_finite_eccentricity_is_invalid_geometry() {
        let kind = FootingKind::Pad { b: 2.0, l: 2.0 };
        let nan = f64::NAN;
        assert!(matches!(
            effective_area(kind, nan, 0.0),
            Err(DesignError::InvalidGeometry { .. })
        ));
    }
}
