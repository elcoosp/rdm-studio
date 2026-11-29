//! M16.02 — Rayleigh (proportional) damping: `C = α·M + β·K` calibrated on
//! two target frequency/damping-ratio pairs.
//!
//! The damping ratio implied at circular frequency ω is
//! `ξ(ω) = (α + β·ω²)/(2ω)`.

use serde::{Deserialize, Serialize};

use crate::error::{Result, TimeHistoryError};

/// Rayleigh damping coefficients with `C = α·M + β·K`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RayleighDamping {
    /// Mass-proportional coefficient α (1/s).
    pub alpha: f64,
    /// Stiffness-proportional coefficient β (s).
    pub beta: f64,
}

impl RayleighDamping {
    /// Direct construction from the coefficients.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::UnstableConfig`] when a coefficient is
    /// negative or not finite.
    pub fn new(alpha: f64, beta: f64) -> Result<Self> {
        for (value, name) in [(alpha, "alpha"), (beta, "beta")] {
            if !value.is_finite() || value < 0.0 {
                return Err(TimeHistoryError::UnstableConfig(format!(
                    "{name} must be finite and non-negative, got {value}"
                )));
            }
        }
        Ok(Self { alpha, beta })
    }

    /// Calibrates `α` and `β` so that `ξ(ω₁) = ξ₁` and `ξ(ω₂) = ξ₂`.
    ///
    /// Solving the two linear relations
    /// `α/(2ωᵢ) + βωᵢ/2 = ξᵢ` gives
    ///
    /// ```text
    /// α = 2·ω₁·ω₂·(ξ₁·ω₂ − ξ₂·ω₁)/(ω₂² − ω₁²)
    /// β = 2·(ξ₂·ω₂ − ξ₁·ω₁)/(ω₂² − ω₁²)
    /// ```
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::UnstableConfig`] when the frequencies
    /// are not finite with `0 < ω₁ < ω₂`, a damping ratio is negative, or
    /// both ratios are zero (which would make α and β non-negative zeros —
    /// that case is accepted as the trivial undamped choice only when
    /// solving yields finite coefficients; a degenerate ω₁ = ω₂ is rejected).
    pub fn from_targets(omega1: f64, xi1: f64, omega2: f64, xi2: f64) -> Result<Self> {
        if !omega1.is_finite() || !omega2.is_finite() || omega1 <= 0.0 || omega2 <= omega1 {
            return Err(TimeHistoryError::UnstableConfig(format!(
                "targets need finite 0 < ω₁ < ω₂, got ω₁ = {omega1}, ω₂ = {omega2}"
            )));
        }
        if !xi1.is_finite() || !xi2.is_finite() || xi1 < 0.0 || xi2 < 0.0 {
            return Err(TimeHistoryError::UnstableConfig(format!(
                "damping ratios must be finite and non-negative, got ξ₁ = {xi1}, ξ₂ = {xi2}"
            )));
        }
        let denom = omega2 * omega2 - omega1 * omega1;
        let alpha = 2.0 * omega1 * omega2 * (xi1 * omega2 - xi2 * omega1) / denom;
        let beta = 2.0 * (xi2 * omega2 - xi1 * omega1) / denom;
        // Non-negativity of both coefficients is not guaranteed for
        // arbitrary target pairs; reject combinations that would produce
        // negative damping at one of the calibration frequencies.
        if alpha < 0.0 || beta < 0.0 {
            return Err(TimeHistoryError::UnstableConfig(format!(
                "targets {xi1}/{xi2} at {omega1}/{omega2} rad/s imply negative Rayleigh \
                 coefficients (α = {alpha}, β = {beta})"
            )));
        }
        Self::new(alpha, beta)
    }

    /// Damping ratio implied at circular frequency `omega` (rad/s):
    /// `ξ(ω) = (α + β·ω²)/(2ω)`.
    ///
    /// For `omega <= 0` or non-finite input the mass-proportional branch is
    /// used through the limit: returns `α/(2ω)` for positive ω and 0 for
    /// ω = 0 (ξ is undefined at ω = 0; the half value of the static limit
    /// α/(2ω) diverges, so 0 is reported as the finite convention).
    #[must_use]
    pub fn xi_at(&self, omega: f64) -> f64 {
        if !omega.is_finite() || omega <= 0.0 {
            return 0.0;
        }
        (self.alpha + self.beta * omega * omega) / (2.0 * omega)
    }

    /// Assembles the dense damping matrix `C = α·M + β·K` from a diagonal
    /// mass vector and a dense stiffness matrix.
    ///
    /// The mass vector must have one entry per stiffness row/column.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::DimensionMismatch`] when
    /// `mass.len() != stiffness.nrows()` or the stiffness matrix is not
    /// square.
    pub fn damping_matrix(
        &self,
        mass_diag: &[f64],
        stiffness: &faer::Mat<f64>,
    ) -> Result<faer::Mat<f64>> {
        let n = stiffness.nrows();
        if stiffness.ncols() != n {
            return Err(TimeHistoryError::DimensionMismatch(format!(
                "stiffness matrix must be square, got {}x{}",
                stiffness.nrows(),
                stiffness.ncols()
            )));
        }
        if mass_diag.len() != n {
            return Err(TimeHistoryError::DimensionMismatch(format!(
                "mass vector length {} does not match {} DOFs",
                mass_diag.len(),
                n
            )));
        }
        let mut c = faer::Mat::zeros(n, n);
        for j in 0..n {
            for i in 0..n {
                // αM is diagonal; βK follows the stiffness pattern.
                c[(i, j)] = if i == j {
                    self.alpha * mass_diag[i]
                } else {
                    0.0
                } + self.beta * stiffness[(i, j)];
            }
        }
        Ok(c)
    }
}
