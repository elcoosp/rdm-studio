//! Stateful model session (M18.02): caches the parsed model + solved
//! cases so follow-up case superpositions (`solve_case_rhs`) skip the
//! factorization entirely (< 2 ms) and model deltas re-solve on demand.
//! The wasm `ModelSession` handle is a thin `#[wasm_bindgen]` wrapper
//! over this pure struct (the desktop shell holds it directly).

use serde_json::json;

use rdm_model::ProjectFile;
use rdm_solver::{SolvedModel, superimpose};

use crate::support::{ApiFault, ApiResult};

/// v1.8.0 stateful session (pure core).
#[derive(Debug, Default)]
pub struct Session {
    project: Option<ProjectFile>,
    solved: Option<SolvedModel>,
    canceled: bool,
}

impl Session {
    /// Creates an empty session.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Opens (and migrates to schema v2) a `.rdm` payload.
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] on malformed payloads.
    pub fn open_model(&mut self, project_json: &str) -> ApiResult<()> {
        self.canceled = false;
        match rdm_model::ProjectFile::load_json(project_json.as_bytes()) {
            Ok(project) => {
                self.project = Some(project);
                self.solved = None;
                Ok(())
            }
            Err(message) => Err(ApiFault::invalid_model(format!(
                "invalid .rdm payload: {message}"
            ))),
        }
    }

    /// Applies a full model replacement (latest-wins semantics live in
    /// the worker client; the session simply swaps the model).
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] on malformed payloads.
    pub fn apply_delta(&mut self, project_json: &str) -> ApiResult<()> {
        self.open_model(project_json)
    }

    /// Solves every elementary case and caches the result.
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] on solve failure or when no model is open.
    pub fn solve_session(&mut self) -> ApiResult<bool> {
        if self.canceled {
            return Ok(false);
        }
        let Some(project) = self.project.as_ref() else {
            return Err(ApiFault::invalid_model("no model open"));
        };
        match rdm_solver::solve_model(&project.structure) {
            Ok(solved) => {
                self.solved = Some(solved);
                Ok(true)
            }
            Err(e) => Err(ApiFault::new(e.fault_kind(), e.to_string())),
        }
    }

    /// Superposed response for `(case, weight)` pairs from the cached
    /// solve — no refactorization, the < 2 ms hot path. Returns the
    /// `(displacements, reactions, end forces)` triple.
    ///
    /// # Errors
    ///
    /// Returns an [`ApiFault`] when nothing is cached or a case is
    /// missing.
    pub fn solve_case_rhs(&self, weights_json: &str) -> ApiResult<(Vec<f64>, Vec<f64>, Vec<f64>)> {
        let Some(solved) = self.solved.as_ref() else {
            return Err(ApiFault::invalid_model(
                "no cached solve — call solve_session",
            ));
        };
        let weights: Vec<(rdm_model::LoadCase, f64)> = serde_json::from_str(weights_json)
            .map_err(|e| ApiFault::invalid_model(format!("bad weights: {e}")))?;
        superimpose(solved, &weights).map_err(ApiFault::from)
    }

    /// Canonical JSON of the superposed triple (flat arrays).
    ///
    /// # Errors
    ///
    /// Same contract as [`Session::solve_case_rhs`].
    pub fn solve_case_rhs_json(&self, weights_json: &str) -> ApiResult<String> {
        let (u, r, f) = self.solve_case_rhs(weights_json)?;
        serde_json::to_string(&json!({ "u": u, "r": r, "f": f }))
            .map_err(|e| ApiFault::new("internal", e.to_string()))
    }

    /// Cancels any pending work (the worker client polls this flag).
    pub fn cancel(&mut self) {
        self.canceled = true;
    }

    /// Whether the session holds a cached factorization.
    #[must_use]
    pub fn has_cached_solve(&self) -> bool {
        self.solved.is_some()
    }

    /// The cached solve, when present (desktop seams reuse the
    /// factorization without a second pass).
    #[must_use]
    pub fn cached(&self) -> Option<&SolvedModel> {
        self.solved.as_ref()
    }

    /// The open project, when present.
    #[must_use]
    pub fn project(&self) -> Option<&ProjectFile> {
        self.project.as_ref()
    }
}
