//! M16.10 — Signal processing of acceleration records: polynomial baseline
//! correction, PGA scaling, Newmark average-acceleration velocity and
//! displacement integration, Arias intensity and the 5 % elastic response
//! spectrum computed with the exact piecewise-linear (Nigam–Jennings)
//! oscillator solution of [`crate::modal`].

use serde::{Deserialize, Serialize};

use crate::error::{Result, TimeHistoryError};
use crate::modal::sdf_piecewise_linear_response;
use crate::record::AccelerationRecord;

/// Standard gravity used by the Arias-intensity normalisation (m/s²).
const G_ARIAS: f64 = 9.80665;

/// Options of [`process_record`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessingOptions {
    /// Degree of the least-squares polynomial subtracted from the
    /// acceleration for baseline correction (0 = offset, 1 = linear
    /// drift, 2 = quadratic, 3 = cubic).
    pub baseline_order: usize,
    /// When set, the corrected acceleration is scaled so its PGA equals
    /// this value in m/s².
    pub scale_to_pga: Option<f64>,
    /// Damping ratio of the response spectrum (fraction of critical).
    pub spectrum_xi: f64,
    /// Periods (s) at which the spectrum is evaluated.
    pub spectrum_periods: Vec<f64>,
}

impl Default for ProcessingOptions {
    /// Degree-2 baseline, no scaling, 5 % damping, 60 log-spaced periods
    /// from 0.05 s to 4.0 s.
    fn default() -> Self {
        Self {
            baseline_order: 2,
            scale_to_pga: None,
            spectrum_xi: 0.05,
            spectrum_periods: default_periods(0.05, 4.0, 60),
        }
    }
}

impl ProcessingOptions {
    /// Replaces the spectrum periods with `n` linearly spaced values on
    /// `[t_min, t_max]` (s).
    #[must_use]
    pub fn with_spectrum_range(mut self, t_min: f64, t_max: f64, n: usize) -> Self {
        self.spectrum_periods = default_periods_linear(t_min, t_max, n);
        self
    }
}

/// `n` logarithmically spaced periods on `[t_min, t_max]` (s).
#[must_use]
pub fn default_periods(t_min: f64, t_max: f64, n: usize) -> Vec<f64> {
    default_periods_linear(t_min.ln(), t_max.ln(), n)
        .into_iter()
        .map(f64::exp)
        .collect()
}

/// `n` linearly spaced periods on `[t_min, t_max]` (s).
#[must_use]
pub fn default_periods_linear(t_min: f64, t_max: f64, n: usize) -> Vec<f64> {
    if n == 0 {
        return Vec::new();
    }
    if n == 1 {
        return vec![t_min];
    }
    (0..n)
        .map(|i| t_min + (t_max - t_min) * i as f64 / (n - 1) as f64)
        .collect()
}

/// Result of [`process_record`] (all quantities in SI: m/s², m/s, m).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProcessedRecord {
    /// Record name.
    pub name: String,
    /// Sampling interval (s).
    pub dt: f64,
    /// Baseline-corrected (and scaled) acceleration in m/s².
    pub accelerations: Vec<f64>,
    /// Velocity obtained with the Newmark average-acceleration scheme
    /// (m/s).
    pub velocity: Vec<f64>,
    /// Displacement obtained with the Newmark average-acceleration scheme
    /// (m).
    pub displacement: Vec<f64>,
    /// Peak ground acceleration of the processed signal (m/s²).
    pub pga: f64,
    /// Arias intensity `Ia = π/(2g)·∫a²dt` (m/s).
    pub arias_intensity: f64,
    /// Spectrum periods (s).
    pub periods: Vec<f64>,
    /// Spectral accelerations `Sa = ω²·max|Sd|` (m/s²).
    pub sa: Vec<f64>,
    /// Spectral displacements `Sd = max|u_rel|` (m).
    pub sd: Vec<f64>,
}

/// Least-squares polynomial fit of degree `order` over a normalised time
/// variable in `[−1, 1]`, solved with Gaussian elimination and partial
/// pivoting on the small normal-equation system. Returns the polynomial
/// coefficients over the normalised variable.
fn fit_baseline(times: &[f64], values: &[f64], order: usize) -> Option<Vec<f64>> {
    let n_coef = order + 1;
    let mut normal = vec![0.0; n_coef * n_coef];
    let mut rhs = vec![0.0; n_coef];
    for (t, y) in times.iter().zip(values.iter()) {
        let mut powers = vec![1.0; n_coef];
        for p in 1..n_coef {
            powers[p] = powers[p - 1] * t;
        }
        for j in 0..n_coef {
            for k in 0..n_coef {
                normal[j * n_coef + k] += powers[j] * powers[k];
            }
            rhs[j] += powers[j] * y;
        }
    }
    // Gaussian elimination with partial pivoting.
    for col in 0..n_coef {
        let pivot = (col..n_coef)
            .max_by(|&a, &b| {
                normal[a * n_coef + col]
                    .abs()
                    .total_cmp(&normal[b * n_coef + col].abs())
            })
            .unwrap_or(col);
        if normal[pivot * n_coef + col].abs() < 1e-12 {
            return None;
        }
        for k in 0..n_coef {
            normal.swap(col * n_coef + k, pivot * n_coef + k);
        }
        rhs.swap(col, pivot);
        for row in (col + 1)..n_coef {
            let factor = normal[row * n_coef + col] / normal[col * n_coef + col];
            for k in col..n_coef {
                normal[row * n_coef + k] -= factor * normal[col * n_coef + k];
            }
            rhs[row] -= factor * rhs[col];
        }
    }
    let mut coeffs = vec![0.0; n_coef];
    for row in (0..n_coef).rev() {
        let mut sum = rhs[row];
        for k in (row + 1)..n_coef {
            sum -= normal[row * n_coef + k] * coeffs[k];
        }
        coeffs[row] = sum / normal[row * n_coef + row];
    }
    Some(coeffs)
}

/// Newmark average-acceleration integration of the acceleration samples:
/// `v_{n+1} = v_n + Δt(a_n + a_{n+1})/2`,
/// `u_{n+1} = u_n + Δt·v_n + Δt²(a_n + a_{n+1})/4`, starting from rest.
fn integrate_newmark_aa(accel: &[f64], dt: f64) -> (Vec<f64>, Vec<f64>) {
    let n = accel.len();
    let mut velocity = vec![0.0; n];
    let mut displacement = vec![0.0; n];
    for i in 0..n.saturating_sub(1) {
        velocity[i + 1] = velocity[i] + dt * (accel[i] + accel[i + 1]) / 2.0;
        displacement[i + 1] =
            displacement[i] + dt * velocity[i] + dt * dt * (accel[i] + accel[i + 1]) / 4.0;
    }
    (velocity, displacement)
}

/// Processes a record into the corrected/scaled acceleration, integrated
/// velocity and displacement, Arias intensity and the 5 % response
/// spectrum.
///
/// Pipeline: convert to m/s² → subtract the least-squares polynomial
/// baseline (degree `options.baseline_order`, fitted over normalised
/// time) → optionally scale to the target PGA → integrate with the
/// Newmark average-acceleration scheme → Arias intensity → per-period
/// Nigam–Jennings response spectrum.
///
/// # Errors
///
/// Returns [`TimeHistoryError::EmptyRecord`] for records with fewer than
/// 2 samples, [`TimeHistoryError::InvalidParameter`] for a bad baseline
/// order/damping/period or a zero-amplitude record when scaling, and
/// propagates [`sdf_piecewise_linear_response`] errors.
pub fn process_record(
    record: &AccelerationRecord,
    options: &ProcessingOptions,
) -> Result<ProcessedRecord> {
    if record.accelerations.len() < 2 {
        return Err(TimeHistoryError::EmptyRecord);
    }
    if options.baseline_order > 3 {
        return Err(TimeHistoryError::InvalidParameter(format!(
            "baseline_order must be ≤ 3, got {}",
            options.baseline_order
        )));
    }
    if !(options.spectrum_xi.is_finite() && options.spectrum_xi >= 0.0 && options.spectrum_xi < 1.0)
    {
        return Err(TimeHistoryError::InvalidParameter(format!(
            "spectrum_xi must be finite and in [0, 1), got {}",
            options.spectrum_xi
        )));
    }
    if options
        .spectrum_periods
        .iter()
        .any(|t| !t.is_finite() || *t <= 0.0)
    {
        return Err(TimeHistoryError::InvalidParameter(
            "spectrum periods must be finite and positive".to_string(),
        ));
    }
    let converted = record.to_m_per_s2();
    let dt = converted.dt;
    let n = converted.accelerations.len();
    let total = converted.duration().max(dt);
    // Normalised time variable in [−1, 1] keeps the normal equations
    // well conditioned for cubic fits.
    let times: Vec<f64> = (0..n).map(|i| 2.0 * i as f64 * dt / total - 1.0).collect();
    let corrected: Vec<f64> =
        match fit_baseline(&times, &converted.accelerations, options.baseline_order) {
            Some(coeffs) => {
                let mut out = Vec::with_capacity(n);
                for (t, a) in times.iter().zip(converted.accelerations.iter()) {
                    let mut value = 0.0;
                    let mut power = 1.0;
                    for c in &coeffs {
                        value += c * power;
                        power *= t;
                    }
                    out.push(a - value);
                }
                out
            }
            None => converted.accelerations.clone(),
        };
    // Optional PGA scaling.
    let pga_raw = corrected.iter().fold(0.0_f64, |acc, a| acc.max(a.abs()));
    let accelerations: Vec<f64> = match options.scale_to_pga {
        Some(target) => {
            if !(target.is_finite() && target > 0.0) {
                return Err(TimeHistoryError::InvalidParameter(format!(
                    "scale target PGA must be finite and positive, got {target}"
                )));
            }
            if pga_raw <= 0.0 {
                return Err(TimeHistoryError::InvalidParameter(
                    "cannot scale a zero-amplitude record".to_string(),
                ));
            }
            let factor = target / pga_raw;
            corrected.iter().map(|a| a * factor).collect()
        }
        None => corrected,
    };
    let pga = accelerations
        .iter()
        .fold(0.0_f64, |acc, a| acc.max(a.abs()));
    let (velocity, displacement) = integrate_newmark_aa(&accelerations, dt);
    // Arias intensity Ia = π/(2g)·∫a²dt (trapezoidal).
    let mut arias = 0.0;
    for i in 0..n - 1 {
        arias += f64::midpoint(
            accelerations[i] * accelerations[i],
            accelerations[i + 1] * accelerations[i + 1],
        ) * dt;
    }
    let arias_intensity = std::f64::consts::PI / (2.0 * G_ARIAS) * arias;
    // Response spectrum via the exact piecewise-linear oscillator solution.
    let mut sa = Vec::with_capacity(options.spectrum_periods.len());
    let mut sd = Vec::with_capacity(options.spectrum_periods.len());
    for period in &options.spectrum_periods {
        let omega = 2.0 * std::f64::consts::PI / period;
        let response =
            sdf_piecewise_linear_response(&accelerations, dt, omega, options.spectrum_xi)?;
        // The spectral ordinate uses the CONTINUOUS peak (refined inside
        // every step) — node samples alone underestimate it by up to
        // (ω·Δt)²/8.
        let max_u = response.peak_abs_displacement;
        sd.push(max_u);
        sa.push(max_u * omega * omega);
    }
    Ok(ProcessedRecord {
        name: record.name.clone(),
        dt,
        accelerations,
        velocity,
        displacement,
        pga,
        arias_intensity,
        periods: options.spectrum_periods.clone(),
        sa,
        sd,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// PASS4-MATH-02: partial pivoting must swap whole rows. Exact linear
    /// fit y = 2 + 3t on asymmetric nodes t = [1, 2, 3] forces pivot != col.
    #[test]
    fn fit_baseline_swaps_full_rows_on_partial_pivot() {
        let times = [1.0_f64, 2.0, 3.0];
        let values = [5.0_f64, 8.0, 11.0];
        let coeffs = fit_baseline(&times, &values, 1).expect("well-posed fit");
        assert!((coeffs[0] - 2.0).abs() < 1e-9, "a0 = {}", coeffs[0]);
        assert!((coeffs[1] - 3.0).abs() < 1e-9, "a1 = {}", coeffs[1]);
    }
}
