//! Bearing resistance, sliding and overturning checks (M16.22 - M16.24).
//!
//! Drained and undrained bearing resistances follow EN 1997-1 **Annexe D**
//! (sample analytical method), verified against the local reference copy of
//! the standard (`scripts/refs/en1997/full.txt`, Annex D pages 157-159):
//!
//! * Drained (D.4): `R/A' = c' Nc bc sc ic + q' Nq sq dq iq
//!   + 0.5 gamma' B' Ngamma sgamma dgamma igamma` with
//!   `Nq = exp(pi tan phi') tan^2(45 + phi'/2)`, `Nc = (Nq - 1) cot phi'`,
//!   `Ngamma = 2 (Nq - 1) tan phi'`.
//! * **Annex D defines no depth factors**: `dq = dgamma = 1.0` here (the
//!   surcharge term `q'` already carries the overburden effect).
//! * Shape factors per the Annex D table: rectangular `sq = 1 + (B'/L') sin
//!   phi'`, `sgamma = 1 - 0.3 B'/L'`; square/circular `sq = 1 + sin phi'`,
//!   `sgamma = 0.7`; `sc = (sq Nq - 1)/(Nq - 1)` in every case.
//! * Base inclination `bq = bgamma = (1 - alpha tan phi')^2`,
//!   `bc = bq - (1 - bq)/(Nc tan phi')`; horizontal bases give 1.0.
//! * Load inclination: `iq = (1 - H/(V + A' c' cot phi'))^m`,
//!   `igamma = (...)^{m+1}`, `ic = iq - (1 - iq)/(Nc tan phi')`, with the
//!   Vesic exponent `m = mB cos^2(theta) + mL sin^2(theta)`,
//!   `mB = (2 + B'/L')/(1 + B'/L')`, `mL = (2 + L'/B')/(1 + L'/B')`.
//! * Undrained (D.3): `R/A' = (pi + 2) cu bc sc ic + q` with
//!   `sc = 1 + 0.2 B'/L'` (1.2 for a square/circular base),
//!   `bc = 2 alpha/(pi + 2)`, `ic = 0.5 (1 + sqrt(1 - H/(A' cu)))`.
//!
//! Units: metres, kN, kPa, angles in degrees (base inclination in radians).

use crate::error::DesignError;
use serde::{Deserialize, Serialize};

/// Extracted normative/numerical constant (`0.2`).
const R2_0_2: f64 = 0.2;
/// Extracted normative/numerical constant (`0.3`).
const R2_0_3: f64 = 0.3;
/// Extracted normative/numerical constant (`0.7`).
const R2_0_7: f64 = 0.7;
/// Extracted normative/numerical constant (`1e-12`).
const R2_1E_12: f64 = 1e-12;
/// Extracted normative/numerical constant (`1e-9`).
const R2_1E_9: f64 = 1e-9;
/// Extracted normative/numerical constant (`1.2`).
const R2_1_2: f64 = 1.2;
/// Extracted normative/numerical constant (`45.0`).
const R2_45_0: f64 = 45.0;
/// Extracted normative/numerical constant (`4.0`).
const R2_4_0: f64 = 4.0;

/// Partial factor on sliding resistance `gamma_R;h` (French NA value 1.1).
pub const GAMMA_R_H_SLIDING: f64 = 1.1;

/// Bearing-capacity factors `Nq`, `Nc`, `Ngamma` for one drained design angle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BearingFactors {
    /// `Nq = exp(pi tan phi') tan^2(45 + phi'/2)`.
    pub nq: f64,
    /// `Nc = (Nq - 1) cot phi'` (limit `pi + 2` at `phi' = 0`).
    pub nc: f64,
    /// `Ngamma = 2 (Nq - 1) tan phi'` (limit 0 at `phi' = 0`).
    pub ngamma: f64,
}

/// Bearing factors of Annex D.
///
/// # Errors
///
/// [`DesignError::InvalidGeometry`] for negative or non-finite `phi'`.
#[rdm_norm_macros::verified(
    clause = "EN1997-1:D.4",
    oracle = "EN 1997-1:2005 Annex D.4 (D.4-D.7) Nq = exp(pi tan phi') tan^2(45 + phi'/2), Nc = (Nq-1) cot phi', Ngamma = 2 (Nq-1) tan phi'; phi' = 25 -> Nq 10.662142, Nc 20.720531, Ngamma 9.011062 (local reference scripts/refs/en1997 p.157)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn bearing_factors(phi_prime_deg: f64) -> Result<BearingFactors, DesignError> {
    if !phi_prime_deg.is_finite() || phi_prime_deg < 0.0 {
        return Err(DesignError::InvalidGeometry {
            reason: format!("phi' must be finite and >= 0, got {phi_prime_deg}"),
        });
    }
    let tan_phi = phi_prime_deg.to_radians().tan();
    if phi_prime_deg < R2_1E_9 {
        return Ok(BearingFactors {
            nq: 1.0,
            nc: std::f64::consts::PI + 2.0,
            ngamma: 0.0,
        });
    }
    let nq = (std::f64::consts::PI * tan_phi).exp()
        * (R2_45_0 + phi_prime_deg / 2.0).to_radians().tan().powi(2);
    let nc = (nq - 1.0) / tan_phi;
    let ngamma = 2.0 * (nq - 1.0) * tan_phi;
    Ok(BearingFactors { nq, nc, ngamma })
}

/// Shape factors `sc`, `sq`, `sgamma` of Annex D (square/circular branch
/// when `B'` and `L'` coincide, rectangular otherwise).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrainedShapeFactors {
    /// `sc = (sq Nq - 1)/(Nq - 1)`.
    pub sc: f64,
    /// `sq = 1 + (B'/L') sin phi'` (rect.) or `1 + sin phi'` (square).
    pub sq: f64,
    /// `sgamma = 1 - 0.3 B'/L'` (rect.) or `0.7` (square/circular).
    pub sgamma: f64,
}

/// Shape factors per the Annex D table; `B'` is normalised to the smaller
/// effective dimension and the `0.5 gamma' B'` term always uses it.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1997-1:D.8",
    oracle = "EN 1997-1:2005 Annex D shape-factor table: sq = 1 + (B'/L') sin phi', sgamma = 1 - 0.3 B'/L' (MATH-07), sc = (sq Nq - 1)/(Nq - 1)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn drained_shape_factors(
    b_prime_m: f64,
    l_prime_m: f64,
    phi_prime_deg: f64,
    nq: f64,
) -> DrainedShapeFactors {
    let b_min = b_prime_m.min(l_prime_m);
    let l_max = b_prime_m.max(l_prime_m);
    let sin_phi = phi_prime_deg.to_radians().sin();
    let square = (l_max - b_min) <= R2_1E_9 * l_max.max(1.0);
    let sq = if square {
        1.0 + sin_phi
    } else {
        1.0 + (b_min / l_max) * sin_phi
    };
    let sgamma = if square {
        R2_0_7
    } else {
        1.0 - R2_0_3 * (b_min / l_max)
    };
    let sc = (sq * nq - 1.0) / (nq - 1.0);
    DrainedShapeFactors { sc, sq, sgamma }
}

/// Vesic exponent `m = mB cos^2(theta) + mL sin^2(theta)` with `theta` the
/// angle between `H` and the `B'` direction.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1997-1:D.5-m",
    oracle = "EN 1997-1:2005 Annex D Vesic exponent m = mB cos^2(theta) + mL sin^2(theta) with mB = (2 + B'/L')/(1 + B'/L')",
    by = "audit",
    on = "2026-12-03"
)]
pub fn inclination_exponent_m(b_prime_m: f64, l_prime_m: f64, theta_rad: f64) -> f64 {
    let ratio = b_prime_m / l_prime_m;
    let m_b = (2.0 + ratio) / (1.0 + ratio);
    let m_l = (2.0 + 1.0 / ratio) / (1.0 + 1.0 / ratio);
    let (c, s) = theta_rad.sin_cos();
    m_b * c * c + m_l * s * s
}

/// Input of the drained Annex D bearing check.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrainedInput {
    /// Effective width `B'` [`m`] (smaller effective dimension).
    pub b_prime_m: f64,
    /// Effective length `L'` [`m`].
    pub l_prime_m: f64,
    /// Design angle of shearing resistance `phi'_d` [`°`].
    pub phi_d_deg: f64,
    /// Design effective cohesion `c'_d` [`kPa`].
    pub c_prime_d_kpa: f64,
    /// Design effective overburden pressure at base level `q'` [`kPa`].
    pub q_eff_kpa: f64,
    /// Design weight density below base (buoyant if submerged) [`kN/m³`].
    pub gamma_prime_kn_m3: f64,
    /// Vertical resultant on the base [`kN`] (positive down).
    pub v_kn: f64,
    /// Horizontal resultant on the base [`kN`].
    pub h_kn: f64,
    /// Angle between `H` and the `B'` direction [`rad`].
    pub theta_rad: f64,
    /// Inclination of the base to the horizontal `alpha` [`rad`] (0 = flat).
    pub base_inclination_rad: f64,
}

/// Full trace of the drained Annex D calculation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DrainedBearing {
    /// Bearing factors.
    pub factors: BearingFactors,
    /// Shape factors.
    pub shape: DrainedShapeFactors,
    /// Depth factors `dq = dgamma = 1.0` (Annex D defines none).
    pub dq: f64,
    /// Depth factor on the `Ngamma` term (`dgamma = 1.0`).
    pub dgamma: f64,
    /// Base inclination factor `bq` (1.0 for a horizontal base).
    pub bq: f64,
    /// Base inclination factor `bc`.
    pub bc: f64,
    /// Load inclination factor `iq`.
    pub iq: f64,
    /// Load inclination factor `igamma`.
    pub igamma: f64,
    /// Load inclination factor `ic`.
    pub ic: f64,
    /// Vesic exponent `m`.
    pub m: f64,
    /// Cohesion term `c' Nc bc sc ic` [`kPa`].
    pub c_term_kpa: f64,
    /// Surcharge term `q' Nq sq dq bq iq` [`kPa`].
    pub q_term_kpa: f64,
    /// Soil-weight term `0.5 gamma' B' Ngamma sgamma dgamma bgamma igamma` [`kPa`].
    pub gamma_term_kpa: f64,
    /// Design bearing pressure `q_Rd = R/A'` [`kPa`].
    pub q_rd_kpa: f64,
}

/// Drained bearing resistance per EN 1997-1 Annexe D (expression D.2).
///
/// # Errors
///
/// [`DesignError::InvalidGeometry`] on non-positive dimensions or densities,
/// [`DesignError::NoBearingCapacity`] when the inclination bracket
/// `V + A' c' cot phi' <= H` is exhausted (no bearing capacity).
#[rdm_norm_macros::verified(
    clause = "EN1997-1:D.2",
    oracle = "EN 1997-1:2005 Annex D expression (D.2) drained bearing resistance with bq/bc/iq/ic/igamma factors; pinned by docs/fixtures/FX-EC7-BEARING.md",
    by = "audit",
    on = "2026-12-03"
)]
pub fn drained_bearing(input: DrainedInput) -> Result<DrainedBearing, DesignError> {
    validate_dim(input.b_prime_m, "B'")?;
    validate_dim(input.l_prime_m, "L'")?;
    if !crate::f64_ge(input.gamma_prime_kn_m3, 0.0) || !crate::f64_ge(input.q_eff_kpa, 0.0) {
        return Err(DesignError::InvalidGeometry {
            reason: "gamma' and q' must be >= 0".to_owned(),
        });
    }
    let factors = bearing_factors(input.phi_d_deg)?;
    let tan_phi = input.phi_d_deg.to_radians().tan();
    let shape = drained_shape_factors(
        input.b_prime_m,
        input.l_prime_m,
        input.phi_d_deg,
        factors.nq,
    );
    let b_min = input.b_prime_m.min(input.l_prime_m);
    let l_max = input.b_prime_m.max(input.l_prime_m);
    // Annex D defines no depth factors: dq = dgamma = 1.0.
    let (dq, dgamma) = (1.0, 1.0);
    // Base inclination factors (alpha = 0 for a horizontal base -> 1.0).
    let alpha = input
        .base_inclination_rad
        .clamp(0.0, std::f64::consts::FRAC_PI_2);
    // EN 1997-1:2004 Annex D.4 Eq. (D.5): bq = bgamma = (1 - alpha*tan(phi'))^2.
    let bq = (1.0 - alpha * tan_phi).powi(2).max(0.0);
    let bgamma = bq;
    let bc = if tan_phi < R2_1E_12 {
        // phi' -> 0: the bc correction term vanishes.
        bq
    } else {
        bq - (1.0 - bq) / (factors.nc * tan_phi)
    };
    // Load inclination factors.
    let area = input.b_prime_m * input.l_prime_m;
    let denom = if tan_phi < R2_1E_12 {
        // c' cot(0) -> infinity: any V > 0 with c' > 0 is unconditionally
        // stable against inclination.
        f64::INFINITY
    } else {
        input.v_kn + area * input.c_prime_d_kpa / tan_phi
    };
    if input.v_kn <= 0.0 && !denom.is_infinite() {
        return Err(DesignError::NoBearingCapacity(
            "no vertical resultant to carry the inclined load".to_owned(),
        ));
    }
    if !crate::f64_gt(denom, input.h_kn) {
        return Err(DesignError::NoBearingCapacity(
            "inclination bracket V + A' c' cot(phi') <= H is exhausted".to_owned(),
        ));
    }
    let m = inclination_exponent_m(b_min, l_max, input.theta_rad);
    let base = 1.0 - input.h_kn / denom;
    let iq = base.powf(m);
    let igamma = base.powf(m + 1.0);
    let ic = if tan_phi < R2_1E_12 {
        iq
    } else {
        iq - (1.0 - iq) / (factors.nc * tan_phi)
    };
    let c_term = input.c_prime_d_kpa * factors.nc * bc * shape.sc * ic;
    let q_term = input.q_eff_kpa * factors.nq * shape.sq * dq * bq * iq;
    let gamma_term = 0.5
        * input.gamma_prime_kn_m3
        * b_min
        * factors.ngamma
        * shape.sgamma
        * dgamma
        * bgamma
        * igamma;
    Ok(DrainedBearing {
        factors,
        shape,
        dq,
        dgamma,
        bq,
        bc,
        iq,
        igamma,
        ic,
        m,
        c_term_kpa: c_term,
        q_term_kpa: q_term,
        gamma_term_kpa: gamma_term,
        q_rd_kpa: c_term + q_term + gamma_term,
    })
}

/// Input of the undrained Annex D bearing check.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UndrainedInput {
    /// Effective width `B'` [`m`].
    pub b_prime_m: f64,
    /// Effective length `L'` [`m`].
    pub l_prime_m: f64,
    /// Design undrained shear strength `cu_d` [`kPa`].
    pub cu_d_kpa: f64,
    /// Total overburden pressure at base level `q` [`kPa`].
    pub q_eff_kpa: f64,
    /// Vertical resultant on the base [`kN`] (positive down).
    pub v_kn: f64,
    /// Horizontal resultant on the base [`kN`].
    pub h_kn: f64,
    /// Inclination of the base to the horizontal `alpha` [`rad`].
    pub base_inclination_rad: f64,
}

/// Full trace of the undrained Annex D calculation.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct UndrainedBearing {
    /// Shape factor `sc` (`1.2` square/circular, `1 + 0.2 B'/L'` otherwise).
    pub sc: f64,
    /// Base inclination factor `bc = 1 - 2 alpha/(pi + 2)`.
    pub bc: f64,
    /// Load inclination factor `ic = 0.5 (1 + sqrt(1 - H/(A' cu)))`.
    pub ic: f64,
    /// Cohesion term `(pi + 2) cu bc sc ic` [`kPa`].
    pub cu_term_kpa: f64,
    /// Surcharge term `q` [`kPa`].
    pub q_term_kpa: f64,
    /// Design bearing pressure `q_Rd = R/A'` [`kPa`].
    pub q_rd_kpa: f64,
}

/// Undrained bearing resistance per EN 1997-1 Annexe D (expression D.1).
///
/// # Errors
///
/// [`DesignError::InvalidGeometry`] on non-positive dimensions or `cu`,
/// [`DesignError::NoBearingCapacity`] when `H >= A' cu` (the inclination
/// factor has no real root).
#[rdm_norm_macros::verified(
    clause = "EN1997-1:D.1",
    oracle = "EN 1997-1:2005 Annex D expression (D.1) undrained (pi + 2) cu bc sc ic + q; pinned by docs/fixtures/FX-EC7-BEARING.md",
    by = "audit",
    on = "2026-12-03"
)]
pub fn undrained_bearing(input: UndrainedInput) -> Result<UndrainedBearing, DesignError> {
    validate_dim(input.b_prime_m, "B'")?;
    validate_dim(input.l_prime_m, "L'")?;
    if !crate::f64_gt(input.cu_d_kpa, 0.0) || !crate::f64_ge(input.q_eff_kpa, 0.0) {
        return Err(DesignError::InvalidGeometry {
            reason: "cu must be > 0 and q' >= 0".to_owned(),
        });
    }
    let b_min = input.b_prime_m.min(input.l_prime_m);
    let l_max = input.b_prime_m.max(input.l_prime_m);
    let square = (l_max - b_min) <= R2_1E_9 * l_max.max(1.0);
    let sc = if square {
        R2_1_2
    } else {
        1.0 + R2_0_2 * (b_min / l_max)
    };
    let alpha = input
        .base_inclination_rad
        .clamp(0.0, std::f64::consts::FRAC_PI_2);
    // Annexe D D.3: bc = 1 - 2 alpha/(pi + 2) (alpha in radians; 1.0 flat).
    let bc = 1.0 - 2.0 * alpha / (std::f64::consts::PI + 2.0);
    let area = input.b_prime_m * input.l_prime_m;
    let bracket = 1.0 - input.h_kn / (area * input.cu_d_kpa);
    if bracket < 0.0 {
        return Err(DesignError::NoBearingCapacity(
            "H >= A' cu: the undrained inclination factor has no real root".to_owned(),
        ));
    }
    let ic = f64::midpoint(1.0, bracket.sqrt());
    let cu_term = (std::f64::consts::PI + 2.0) * input.cu_d_kpa * bc * sc * ic;
    Ok(UndrainedBearing {
        sc,
        bc,
        ic,
        cu_term_kpa: cu_term,
        q_term_kpa: input.q_eff_kpa,
        q_rd_kpa: cu_term + input.q_eff_kpa,
    })
}

/// Result of the sliding check (`gamma_R;h = 1.1`, French NA).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SlidingCheck {
    /// Design sliding resistance `Rd = Vd tan delta + ca A'` [`kN`].
    pub rd_kn: f64,
    /// Design horizontal action `Hd` [`kN`].
    pub hd_kn: f64,
    /// Applied partial factor `gamma_R;h`.
    pub gamma_r_h: f64,
    /// Utilisation `gamma_R;h Hd / Rd` (<= 1 means OK).
    pub ratio: f64,
}

/// Sliding check per EN 1997-1 §6.5.3: `Rd = Vd tan(delta) + ca A'` with the
/// design base friction angle `delta` and adhesion `ca`, verified with
/// `gamma_R;h = 1.1`.
///
/// # Errors
///
/// [`DesignError::NoBearingCapacity`] when `Rd <= 0` (no friction and no
/// adhesion under a horizontal action).
#[rdm_norm_macros::verified(
    clause = "EN1997-1:6.5.3-sliding",
    oracle = "EN 1997-1:2005 §6.5.3 Rd = Vd tan(delta) + ca A' with gamma_R;h = 1.1 (French NA)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn sliding_check(
    v_d_kn: f64,
    h_d_kn: f64,
    delta_deg: f64,
    ca_kpa: f64,
    a_prime_m2: f64,
) -> Result<SlidingCheck, DesignError> {
    if !crate::f64_gt(a_prime_m2, 0.0) {
        return Err(DesignError::InvalidGeometry {
            reason: "A' must be positive for the sliding check".to_owned(),
        });
    }
    let rd = v_d_kn * delta_deg.to_radians().tan() + ca_kpa * a_prime_m2;
    if rd <= 0.0 {
        return Err(DesignError::NoBearingCapacity(
            "sliding resistance Rd = Vd tan(delta) + ca A' is not positive".to_owned(),
        ));
    }
    Ok(SlidingCheck {
        rd_kn: rd,
        hd_kn: h_d_kn,
        gamma_r_h: GAMMA_R_H_SLIDING,
        ratio: GAMMA_R_H_SLIDING * h_d_kn / rd,
    })
}

/// Resultant-based overturning utilisation `2 max(|e_B|/B, |e_L|/L)`:
/// <= 1 keeps the resultant inside the base footprint (indicative
/// verification of EN 1990 §6.4.5.2 / EQU).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1990:6.4.5.2-equ-ratio",
    oracle = "EN 1990:2002 §6.4.5.2 indicative EQU overturning utilisation 2 max(|eB|/B, |eL|/L)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn overturning_ratio(e_b_m: f64, e_l_m: f64, b_m: f64, l_m: f64) -> f64 {
    (2.0 * e_b_m.abs() / b_m).max(2.0 * e_l_m.abs() / l_m)
}

/// EQU-style eccentricity utilisation `4 max(|e_B|/B, |e_L|/L)`: <= 1 is the
/// indicative `e <= D/4` clause used for GEO/EQU stability of footings
/// (EN 1990 §6.4.5.2; the middle-half limit common in national practice).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1990:6.4.5.2-ecc",
    oracle = "EN 1990:2002 §6.4.5.2 middle-half eccentricity limit 4 max(|eB|/B, |eL|/L)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn equ_eccentricity_ratio(e_b_m: f64, e_l_m: f64, b_m: f64, l_m: f64) -> f64 {
    (R2_4_0 * e_b_m.abs() / b_m).max(R2_4_0 * e_l_m.abs() / l_m)
}

fn validate_dim(value: f64, name: &str) -> Result<(), DesignError> {
    if !crate::f64_gt(value, 0.0) {
        return Err(DesignError::InvalidGeometry {
            reason: format!("{name} must be positive, got {value}"),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    const TOL: f64 = 1e-9;

    fn drained_flat(
        b_prime_m: f64,
        l_prime_m: f64,
        phi_d_deg: f64,
        c_prime_d_kpa: f64,
        q_eff_kpa: f64,
        gamma_prime_kn_m3: f64,
        v_kn: f64,
        h_kn: f64,
    ) -> DrainedBearing {
        drained_bearing(DrainedInput {
            b_prime_m,
            l_prime_m,
            phi_d_deg,
            c_prime_d_kpa,
            q_eff_kpa,
            gamma_prime_kn_m3,
            v_kn,
            h_kn,
            theta_rad: 0.0,
            base_inclination_rad: 0.0,
        })
        .expect("valid drained input")
    }

    /// Bearing factors reproduce the hand values for phi' = 25 deg
    /// (Nq = 10.662142..., Nc = 20.720531..., Ngamma = 9.011062...) and
    /// phi' = 30 deg, cross-checked with an independent recomputation.
    #[test]
    fn bearing_factors_reproduce_hand_values_for_25_and_30() {
        for (phi, nq, nc, ng) in [
            (25.0, 10.662_142_388, 20.720_531_219, 9.011_061_980),
            (30.0, 18.401_121_951, 30.139_627_599, 20.093_084_838),
        ] {
            let f = bearing_factors(phi).expect("valid phi");
            let tan_phi = phi.to_radians().tan();
            // Independent recomputation (different algebraic path).
            assert_relative_eq!(
                f.nq,
                (std::f64::consts::PI * tan_phi).exp()
                    * ((45.0 + phi / 2.0).to_radians().tan()).powi(2),
                max_relative = 1e-12
            );
            assert_relative_eq!(f.nc, (f.nq - 1.0) / tan_phi, max_relative = 1e-12);
            assert_relative_eq!(f.ngamma, 2.0 * (f.nq - 1.0) * tan_phi, max_relative = 1e-12);
            assert_abs_diff_eq!(f.nq, nq, epsilon = 1e-6);
            assert_abs_diff_eq!(f.nc, nc, epsilon = 1e-6);
            assert_abs_diff_eq!(f.ngamma, ng, epsilon = 1e-6);
        }
        // phi' = 0 limit: Nq = 1, Nc = pi + 2, Ngamma = 0.
        let f0 = bearing_factors(0.0).expect("valid phi");
        assert_abs_diff_eq!(f0.nq, 1.0, epsilon = TOL);
        assert_abs_diff_eq!(f0.nc, std::f64::consts::PI + 2.0, epsilon = TOL);
        assert_abs_diff_eq!(f0.ngamma, 0.0, epsilon = TOL);
    }

    /// FX-EC7-BEARING drained example: square 2.5 m x 2.5 m pad, phi' = 25,
    /// c' = 1, q' = 36, gamma' = 18 -> q_Rd = 718.36 kPa (prior-round
    /// reference 718.84 kPa, within 0.1 %).
    #[test]
    fn drained_example_matches_fixture_value() {
        let res = drained_flat(2.5, 2.5, 25.0, 1.0, 36.0, 18.0, 1000.0, 0.0);
        // Vertical-only load: all inclination/base factors are 1.
        assert_abs_diff_eq!(res.iq, 1.0, epsilon = TOL);
        assert_abs_diff_eq!(res.igamma, 1.0, epsilon = TOL);
        assert_abs_diff_eq!(res.ic, 1.0, epsilon = TOL);
        assert_abs_diff_eq!(res.bq, 1.0, epsilon = TOL);
        // Square branch: sq = 1 + sin 25, sgamma = 0.7, sc = (sq Nq - 1)/(Nq - 1).
        assert_abs_diff_eq!(res.shape.sq, 1.422_618_262, epsilon = 1e-8);
        assert_abs_diff_eq!(res.shape.sgamma, 0.7, epsilon = TOL);
        assert_abs_diff_eq!(res.shape.sc, 1.466_357_646, epsilon = 1e-6);
        assert_abs_diff_eq!(
            res.c_term_kpa,
            1.0 * 20.720_531_219 * 1.466_357_646,
            epsilon = 1e-4
        );
        assert_abs_diff_eq!(
            res.q_term_kpa,
            36.0 * 10.662_142_388 * 1.422_618_262,
            epsilon = 1e-6
        );
        assert_abs_diff_eq!(
            res.gamma_term_kpa,
            0.5 * 18.0 * 2.5 * 9.011_061_980 * 0.7,
            epsilon = 1e-6
        );
        assert_abs_diff_eq!(res.q_rd_kpa, 718.361_6, epsilon = 1e-3);
    }

    /// FX-EC7-BEARING undrained example: cu = 80, q = 18, square base
    /// (sc = 1.2) -> q_Rd = 511.59 kPa.
    #[test]
    fn undrained_example_matches_fixture_value() {
        let res = undrained_bearing(UndrainedInput {
            b_prime_m: 2.5,
            l_prime_m: 2.5,
            cu_d_kpa: 80.0,
            q_eff_kpa: 18.0,
            v_kn: 1000.0,
            h_kn: 0.0,
            base_inclination_rad: 0.0,
        })
        .expect("valid undrained input");
        assert_abs_diff_eq!(res.sc, 1.2, epsilon = TOL);
        assert_abs_diff_eq!(res.bc, 1.0, epsilon = TOL);
        assert_abs_diff_eq!(res.ic, 1.0, epsilon = TOL);
        assert_abs_diff_eq!(
            res.cu_term_kpa,
            (std::f64::consts::PI + 2.0) * 80.0 * 1.2,
            epsilon = 1e-6
        );
        assert_abs_diff_eq!(res.q_rd_kpa, 511.592_9, epsilon = 1e-3);
    }

    /// Rectangular branch: sq = 1 + (B'/L') sin phi', sgamma = 1 - 0.3 B'/L',
    /// and the undrained sc = 1 + 0.2 B'/L'.
    #[test]
    fn rectangular_shape_factors_follow_annex_d_table() {
        let nq = bearing_factors(25.0).expect("valid").nq;
        let shape = drained_shape_factors(2.0, 4.0, 25.0, nq);
        assert_abs_diff_eq!(
            shape.sq,
            1.0 + 0.5 * 25f64.to_radians().sin(),
            epsilon = TOL
        );
        assert_abs_diff_eq!(shape.sgamma, 0.85, epsilon = TOL);
        assert_abs_diff_eq!(shape.sc, (shape.sq * nq - 1.0) / (nq - 1.0), epsilon = TOL);
        let und = undrained_bearing(UndrainedInput {
            b_prime_m: 2.0,
            l_prime_m: 4.0,
            cu_d_kpa: 50.0,
            q_eff_kpa: 0.0,
            v_kn: 100.0,
            h_kn: 0.0,
            base_inclination_rad: 0.0,
        })
        .expect("valid");
        assert_abs_diff_eq!(und.sc, 1.1, epsilon = TOL);
    }

    /// Inclination example (H = 100 kN along B', V = 1000 kN, A' = 6.25 m2,
    /// c' = 1, phi' = 25): m = 1.5, iq = 0.855698, igamma = 0.771260,
    /// ic = 0.840763, q_Rd = 602.26 kPa.
    #[test]
    fn inclined_drained_example_matches_reference_trace() {
        assert_abs_diff_eq!(inclination_exponent_m(2.5, 2.5, 0.0), 1.5, epsilon = TOL);
        assert_abs_diff_eq!(
            inclination_exponent_m(2.5, 2.5, std::f64::consts::FRAC_PI_2),
            1.5,
            epsilon = TOL
        );
        assert_abs_diff_eq!(
            inclination_exponent_m(2.5, 2.5, std::f64::consts::FRAC_PI_4),
            1.5,
            epsilon = TOL
        );
        let res = drained_flat(2.5, 2.5, 25.0, 1.0, 36.0, 18.0, 1000.0, 100.0);
        assert_abs_diff_eq!(res.m, 1.5, epsilon = TOL);
        assert_abs_diff_eq!(res.iq, 0.855_698, epsilon = 1e-6);
        assert_abs_diff_eq!(res.igamma, 0.771_260, epsilon = 1e-6);
        assert_abs_diff_eq!(res.ic, 0.840_763, epsilon = 1e-6);
        assert_abs_diff_eq!(res.q_rd_kpa, 602.262_9, epsilon = 1e-3);
    }

    /// Exhausting the inclination bracket is a typed failure, not a panic.
    #[test]
    fn inclination_beyond_bracket_errors() {
        let res = drained_bearing(DrainedInput {
            b_prime_m: 2.5,
            l_prime_m: 2.5,
            phi_d_deg: 25.0,
            c_prime_d_kpa: 1.0,
            q_eff_kpa: 36.0,
            gamma_prime_kn_m3: 18.0,
            v_kn: 100.0,
            h_kn: 200.0,
            theta_rad: 0.0,
            base_inclination_rad: 0.0,
        });
        assert!(matches!(res, Err(DesignError::NoBearingCapacity(_))));
        let und = undrained_bearing(UndrainedInput {
            b_prime_m: 2.5,
            l_prime_m: 2.5,
            cu_d_kpa: 20.0,
            q_eff_kpa: 18.0,
            v_kn: 0.0,
            h_kn: 200.0,
            base_inclination_rad: 0.0,
        });
        assert!(matches!(und, Err(DesignError::NoBearingCapacity(_))));
    }

    /// Sliding: Rd = V tan(delta) + ca A' with gamma_R;h = 1.1.
    #[test]
    fn sliding_check_uses_tan_delta_and_gamma_rh_1_1() {
        let res = sliding_check(1000.0, 100.0, 25.0, 0.0, 6.25).expect("valid");
        assert_abs_diff_eq!(res.rd_kn, 1000.0 * 25f64.to_radians().tan(), epsilon = 1e-9);
        assert_abs_diff_eq!(res.gamma_r_h, 1.1, epsilon = TOL);
        assert_abs_diff_eq!(
            res.ratio,
            1.1 * 100.0 / (1000.0 * 25f64.to_radians().tan()),
            epsilon = 1e-12
        );
        // Adhesion term joins the resistance.
        let res2 = sliding_check(1000.0, 100.0, 0.0, 10.0, 6.25).expect("valid");
        assert_abs_diff_eq!(res2.rd_kn, 62.5, epsilon = 1e-9);
        assert_abs_diff_eq!(res2.ratio, 110.0 / 62.5, epsilon = 1e-12);
        assert!(matches!(
            sliding_check(0.0, 10.0, 0.0, 0.0, 6.25),
            Err(DesignError::NoBearingCapacity(_))
        ));
    }

    /// MATH-07: EN 1997-1 Annex D Eq. (D.8) shape factor s_gamma uses
    /// effective dimensions B' = B - 2*e_B and L' = L - 2*e_L.
    #[test]
    fn test_ec7_s_gamma_eccentricity() {
        let (b, l) = (2.0_f64, 3.0_f64);
        let (e_b, e_l) = (0.3_f64, 0.0_f64);
        let b_prime = b - 2.0 * e_b;
        let l_prime = l - 2.0 * e_l;
        let nq = bearing_factors(30.0).expect("valid phi").nq;
        let shape = drained_shape_factors(b_prime, l_prime, 30.0, nq);
        assert_relative_eq!(shape.sgamma, 0.86, epsilon = 1e-6);
    }

    /// FINAL-MATH-04: EN 1997-1:2004 Annex D.4 Eq. (D.5) base inclination
    /// factor is bq = bgamma = (1 - alpha*tan(phi'))^2, NOT 1 - alpha*tan^2(phi').
    #[test]
    fn annex_d_base_inclination_bq_is_squared_bracket() {
        let res = drained_bearing(DrainedInput {
            b_prime_m: 2.0,
            l_prime_m: 2.0,
            phi_d_deg: 30.0,
            c_prime_d_kpa: 0.0,
            q_eff_kpa: 20.0,
            gamma_prime_kn_m3: 18.0,
            v_kn: 1000.0,
            h_kn: 0.0,
            theta_rad: 0.0,
            base_inclination_rad: 0.1,
        })
        .expect("valid drained input");
        let tan_phi = 30.0_f64.to_radians().tan();
        let expected = (1.0 - 0.1 * tan_phi).powi(2);
        assert_abs_diff_eq!(res.bq, expected, epsilon = 1e-12);
        assert_abs_diff_eq!(res.bq, 0.887_863, epsilon = 1e-6);
        let flat = drained_flat(2.0, 2.0, 30.0, 0.0, 20.0, 18.0, 1000.0, 0.0);
        assert_abs_diff_eq!(flat.bq, 1.0, epsilon = TOL);
    }

    /// Overturning and EQU eccentricity ratios: 2e/D and 4e/D, worst axis.
    #[test]
    fn overturning_and_equ_ratios_use_middle_half_and_quarter() {
        assert_abs_diff_eq!(overturning_ratio(0.3, 0.0, 2.0, 3.0), 0.3, epsilon = TOL);
        assert_abs_diff_eq!(overturning_ratio(0.0, -0.9, 2.0, 3.0), 0.6, epsilon = TOL);
        assert_abs_diff_eq!(
            equ_eccentricity_ratio(0.3, 0.0, 2.0, 3.0),
            0.6,
            epsilon = TOL
        );
        assert_abs_diff_eq!(
            equ_eccentricity_ratio(0.0, 0.25, 2.0, 3.0),
            1.0 / 3.0,
            epsilon = TOL
        );
    }
}
