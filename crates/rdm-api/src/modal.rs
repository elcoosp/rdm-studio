//! Modal analysis domain (M18.02): natural frequencies, mode shapes and
//! effective modal mass ratios. Extracted from `bindings/rdm-wasm/src/lib.rs`.

use serde::Serialize;

use rdm_solver::SolveError;

use crate::support::{ApiFault, ApiResult, resolve_strict};

/// Serializable modal DTO (solver types stay serde-free).
#[derive(Debug, Clone, Serialize)]
pub struct ModeShapeDto {
    /// 1-based mode index.
    pub mode_index: usize,
    /// Natural frequency (Hz).
    pub frequency_hz: f64,
    /// Circular frequency (rad/s).
    pub omega: f64,
    /// Global modal displacements `[6n]`.
    pub displacements: Vec<f64>,
    /// v2.1.0: effective modal mass ratios `[X, Y, Z]` in `0.0..=1.0`
    /// (fraction of the total structural mass participating per direction).
    pub effective_mass_ratios: [f64; 3],
}

/// Serializable modal report.
#[derive(Debug, Clone, Serialize)]
pub struct ModalReportDto {
    /// Number of extracted modes.
    pub n_modes: usize,
    /// Modes, ascending frequency.
    pub modes: Vec<ModeShapeDto>,
}

/// Natural frequencies and mode shapes (v1.0.0 Step 4 KPI 4 + modal table).
///
/// # Errors
///
/// Returns an [`ApiFault`] on invalid models or solver failure.
pub fn modal_analysis(project_json: &str, n_modes: usize) -> ApiResult<ModalReportDto> {
    let structure = resolve_strict(project_json)?;
    let _solved = rdm_solver::validate_and_solve(&structure)?;
    // v1.3.0: clean exposure of up to 6 eigenmodes (clamp the request).
    let report = rdm_solver::modal_analysis(&structure, n_modes.clamp(1, 6)).map_err(|e| {
        ApiFault::from(SolveError::Sparse {
            message: e.to_string(),
        })
    })?;
    Ok(ModalReportDto {
        n_modes: report.n_modes,
        modes: report
            .modes
            .iter()
            .map(|m| ModeShapeDto {
                mode_index: m.mode_index,
                frequency_hz: m.frequency_hz,
                omega: m.omega,
                displacements: m.displacements.clone(),
                effective_mass_ratios: m.effective_mass_ratios,
            })
            .collect(),
    })
}
