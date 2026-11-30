//! Pushover domain (M18.02): nonlinear plastic-hinge pushover analysis
//! (EN 1998-1, M14.3). Extracted from `bindings/rdm-wasm/src/lib.rs`.

use crate::support::{ApiFault, ApiResult};

/// M14.3 core: capacity curve `(δ, λ)` plus the hinge formation sequence
/// (native-testable helper behind the endpoint).
///
/// # Errors
///
/// Returns a fault message on malformed payloads or solve failures.
pub fn pushover_structure(
    project_json: &str,
    params_json: &str,
) -> Result<rdm_solver::PushoverReport, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    let params: rdm_solver::PushoverParams =
        serde_json::from_str(params_json).map_err(|e| format!("malformed pushover params: {e}"))?;
    let mut structure = project.structure;
    crate::support::resolve_properties(&mut structure);
    rdm_solver::pushover_analysis(&structure, &params).map_err(|e| e.to_string())
}

/// M18.05: progress/cancel-aware variant of [`pushover_structure`] — the
/// sink receives `(hinge events emitted, estimated total)` pairs and the
/// token is polled between every displacement increment (sub-100 ms
/// cancel latency, tested in `crates/rdm-solver`).
///
/// # Errors
///
/// Returns the same faults as [`pushover_structure`], plus a
/// `cancelled` fault when the token fires.
pub fn pushover_structure_with(
    project_json: &str,
    params_json: &str,
    progress: &dyn rdm_solver::ProgressSink,
    cancel: &dyn rdm_solver::CancelToken,
) -> Result<rdm_solver::PushoverReport, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    let params: rdm_solver::PushoverParams =
        serde_json::from_str(params_json).map_err(|e| format!("malformed pushover params: {e}"))?;
    let mut structure = project.structure;
    crate::support::resolve_properties(&mut structure);
    rdm_solver::pushover_analysis_with(&structure, &params, progress, cancel)
        .map_err(|e| e.to_string())
}

/// M14.3: nonlinear plastic-hinge pushover analysis endpoint.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn pushover_analysis(
    project_json: &str,
    params_json: &str,
) -> ApiResult<rdm_solver::PushoverReport> {
    pushover_structure(project_json, params_json)
        .map_err(|message| ApiFault::new("invalid_payload", message))
}

/// Canonical JSON of the pushover report (the string payload the worker
/// `JSON.parse`s).
///
/// # Errors
///
/// Propagates the analysis fault; serialization faults surface as
/// `internal`.
pub fn pushover_analysis_json(project_json: &str, params_json: &str) -> ApiResult<String> {
    let report = pushover_analysis(project_json, params_json)?;
    serde_json::to_string(&report).map_err(|e| ApiFault::new("internal", e.to_string()))
}
