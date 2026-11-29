//! M16.12 — Record sets: EN 1998-1 §3.2.3.1.2(4)(b) compliance of a set of
//! acceleration records through the geometric-mean 5 % spectrum.

use serde::{Deserialize, Serialize};

use crate::error::{Result, TimeHistoryError};
use crate::record::AccelerationRecord;
use crate::synthesis::{
    AcceptanceRange, AcceptanceReport, En1998Spectrum, check_acceptance, spectrum_of_samples,
};

/// Geometric mean of a non-empty slice; `None` when empty or when any
/// value is not positive.
#[must_use]
pub fn geometric_mean(values: &[f64]) -> Option<f64> {
    if values.is_empty() || values.iter().any(|v| !v.is_finite() || *v <= 0.0) {
        return None;
    }
    let log_sum: f64 = values.iter().map(|v| v.ln()).sum();
    Some((log_sum / values.len() as f64).exp())
}

/// Compliance report of a [`RecordSet`] against a target spectrum.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpectrumComplianceReport {
    /// Number of records in the set.
    pub n_records: usize,
    /// Check periods (s).
    pub periods: Vec<f64>,
    /// Geometric-mean spectrum of the set (m/s²).
    pub gm_spectrum: Vec<f64>,
    /// Target spectrum at the same periods (m/s²).
    pub target_spectrum: Vec<f64>,
    /// Geometric-mean / target ratio at each period.
    pub gm_ratios: Vec<f64>,
    /// Minimum geometric-mean ratio across the range.
    pub min_gm_ratio: f64,
    /// Mean PGA of the set / target PGA.
    pub mean_pga_ratio: f64,
    /// Individual per-record acceptance reports.
    pub per_record: Vec<AcceptanceReport>,
    /// Overall verdict: the geometric-mean spectrum covers the target in
    /// the range and the mean PGA reaches the EN floor.
    pub pass: bool,
}

/// A named set of acceleration records.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecordSet {
    /// Set name.
    pub name: String,
    /// Records of the set.
    pub records: Vec<AccelerationRecord>,
}

impl RecordSet {
    /// Creates a set from records.
    #[must_use]
    pub fn new(name: &str, records: Vec<AccelerationRecord>) -> Self {
        Self {
            name: name.to_string(),
            records,
        }
    }

    /// Number of records.
    #[must_use]
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// Whether the set has no records.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// Checks the set against `target_spectrum` over `range` following EN
    /// 1998-1 §3.2.3.1.2: the geometric mean of the individual 5 %
    /// spectra must cover 0.9 × target across the range and the mean PGA
    /// must reach 0.9 × `ag·S`. Individual acceptance reports are
    /// included for diagnostics (EN additionally requires three or more
    /// records; that is left to the caller to enforce).
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::EmptyRecord`] for an empty set and
    /// propagates [`check_acceptance`] / [`spectrum_of_samples`] errors.
    pub fn check(
        &self,
        target_spectrum: &En1998Spectrum,
        range: &AcceptanceRange,
    ) -> Result<SpectrumComplianceReport> {
        if self.records.is_empty() {
            return Err(TimeHistoryError::EmptyRecord);
        }
        let periods = range.periods();
        let per_record: Vec<AcceptanceReport> = self
            .records
            .iter()
            .map(|record| check_acceptance(record, target_spectrum, range))
            .collect::<Result<Vec<_>>>()?;
        // Geometric-mean spectrum over the records at each period.
        let mut gm_spectrum = Vec::with_capacity(periods.len());
        for period in &periods {
            let mut values = Vec::with_capacity(self.records.len());
            for record in &self.records {
                let converted = record.to_m_per_s2();
                let sa = spectrum_of_samples(
                    &converted.accelerations,
                    converted.dt,
                    std::slice::from_ref(period),
                    target_spectrum.xi,
                )?;
                values.push(sa[0]);
            }
            let gm = geometric_mean(&values).ok_or_else(|| {
                TimeHistoryError::InvalidParameter(
                    "non-positive spectral value in the geometric mean".to_string(),
                )
            })?;
            gm_spectrum.push(gm);
        }
        let target_values: Vec<f64> = periods.iter().map(|t| target_spectrum.value(*t)).collect();
        let gm_ratios: Vec<f64> = gm_spectrum
            .iter()
            .zip(target_values.iter())
            .map(|(gm, target)| gm / target)
            .collect();
        let min_gm_ratio = gm_ratios.iter().copied().fold(f64::INFINITY, f64::min);
        let mean_pga: f64 = self
            .records
            .iter()
            .map(|r| r.to_m_per_s2().pga())
            .sum::<f64>()
            / self.records.len() as f64;
        let mean_pga_ratio = mean_pga / target_spectrum.target_pga();
        let pass = min_gm_ratio >= crate::synthesis::SPECTRUM_RATIO_MIN
            && mean_pga_ratio >= crate::synthesis::PGA_RATIO_MIN;
        Ok(SpectrumComplianceReport {
            n_records: self.records.len(),
            periods,
            gm_spectrum,
            target_spectrum: target_values,
            gm_ratios,
            min_gm_ratio,
            mean_pga_ratio,
            per_record,
            pass,
        })
    }
}
