//! Time-history dynamics WASM facade (M18.02): thin `#[wasm_bindgen]`
//! wrappers over `rdm_api::dynamics` — the chunked [`DynamicsJob`] poll
//! protocol, the one-shot solve and the record tools (M16.09–M16.15).
//! Every line of engine logic lives in `crates/rdm-api/src/dynamics.rs`
//! so the desktop shell calls the identical code natively (ADR
//! `docs/adr/0004-desktop.md`).
//!
//! Worker contract (M16.13, unchanged): the worker builds
//! `new DynamicsJob(requestJson)`, polls `job.poll()` after every
//! macrotask yield, posts `DYN_PROGRESS`, and settles with
//! `DYN_RESULT` / `DYN_FAULT` / `DYN_CANCELLED`.

use wasm_bindgen::prelude::*;

use rdm_api::dynamics::{
    DynEngine, DynPollStatusDto, DynStep, parse_record_text, process_record_text,
    record_set_compliance, run_time_history, synthesize_record,
};

/// Chunked time-history job handle (M16.13): the worker constructs it,
/// polls it window-by-window and cancels it from the `CANCEL_DYN` handler.
#[wasm_bindgen]
pub struct DynamicsJob {
    engine: DynEngine,
    finished: bool,
}

#[wasm_bindgen]
impl DynamicsJob {
    /// Builds the job from a `DYN_TIME_HISTORY` request JSON.
    ///
    /// # Errors
    ///
    /// Returns a `JsError` on malformed JSON or problem validation
    /// failures — nothing is integrated before the first poll.
    #[wasm_bindgen(constructor)]
    pub fn new(request_json: &str) -> Result<DynamicsJob, JsError> {
        let engine = DynEngine::from_json(request_json).map_err(|m| JsError::new(&m))?;
        Ok(Self {
            engine,
            finished: false,
        })
    }

    /// Integrates the next window and returns the poll status JSON.
    ///
    /// # Errors
    ///
    /// Returns a `JsError` when the job is already finished.
    pub fn poll(&mut self) -> Result<JsValue, JsError> {
        if self.finished {
            return Err(JsError::new("dynamics job is already finished"));
        }
        let status = match self.engine.advance() {
            DynStep::Progress { step, total_steps } => {
                DynPollStatusDto::Progress { step, total_steps }
            }
            DynStep::Done { result } => {
                self.finished = true;
                DynPollStatusDto::Done {
                    step: result.n_steps,
                    total_steps: result.n_steps,
                    result,
                }
            }
            DynStep::Fault { message } => {
                self.finished = true;
                DynPollStatusDto::Fault {
                    step: self.engine.steps_done(),
                    total_steps: self.engine.total_steps(),
                    message,
                }
            }
            DynStep::Cancelled => {
                self.finished = true;
                DynPollStatusDto::Cancelled {
                    step: self.engine.steps_done(),
                    total_steps: self.engine.total_steps(),
                }
            }
        };
        serde_wasm_bindgen::to_value(&status).map_err(Into::into)
    }

    /// Marks the job cancelled; the next poll returns `kind: "cancelled"`.
    pub fn cancel(&mut self) {
        if !self.finished && !self.engine.is_aborted() {
            self.engine.cancel();
        }
    }

    /// True once the job returned a `done` / `fault` / `cancelled` status.
    #[wasm_bindgen(js_name = isFinished, getter)]
    pub fn is_finished(&self) -> bool {
        self.finished
    }
}

/// One-shot time-history solve (small problems): same engine and result
/// contract as [`DynamicsJob`], integrated to completion in one call.
///
/// # Errors
///
/// Returns a `JsError` on malformed JSON, validation or solve failures.
#[wasm_bindgen]
pub fn dyn_solve_time_history(request_json: &str) -> Result<JsValue, JsError> {
    let result = run_time_history(request_json).map_err(|m| JsError::new(&m))?;
    serde_wasm_bindgen::to_value(&result).map_err(Into::into)
}

/// Imports an acceleration record (`format`: `"csv"`, `"peer_at2"`,
/// `"esm"` or `""` for auto-detect).
///
/// # Errors
///
/// Returns a `JsError` carrying the typed parser message.
#[wasm_bindgen]
pub fn dyn_import_record(text: &str, format: &str) -> Result<JsValue, JsError> {
    let record = parse_record_text(text, format).map_err(|m| JsError::new(&m))?;
    serde_wasm_bindgen::to_value(&record).map_err(Into::into)
}

/// Processes a record (baseline, PGA scale, velocity/displacement, Arias,
/// response spectrum). `options_json` may be `""` for the defaults.
///
/// # Errors
///
/// Returns a `JsError` on parse / options / processing failures.
#[wasm_bindgen]
pub fn dyn_process_record(
    text: &str,
    format: &str,
    options_json: &str,
) -> Result<JsValue, JsError> {
    let processed =
        process_record_text(text, format, options_json).map_err(|m| JsError::new(&m))?;
    serde_wasm_bindgen::to_value(&processed).map_err(Into::into)
}

/// Synthesizes an EN 1998-1 spectrum-matched record (seeded) and returns
/// the record plus its §3.2.3.1.2 acceptance report.
///
/// # Errors
///
/// Returns a `JsError` on spec / synthesis / acceptance failures.
#[wasm_bindgen]
pub fn dyn_synthesize_record(spec_json: &str) -> Result<JsValue, JsError> {
    let dto = synthesize_record(spec_json).map_err(|m| JsError::new(&m))?;
    serde_wasm_bindgen::to_value(&dto).map_err(Into::into)
}

/// Checks a record-set compliance against the target spectrum
/// (geometric mean + mean PGA, EN 1998-1 §3.2.3.1.2).
///
/// # Errors
///
/// Returns a `JsError` on request / parse / compliance failures.
#[wasm_bindgen]
pub fn dyn_record_set_compliance(request_json: &str) -> Result<JsValue, JsError> {
    let report = record_set_compliance(request_json).map_err(|m| JsError::new(&m))?;
    serde_wasm_bindgen::to_value(&report).map_err(Into::into)
}

/// Canonical SHA-256 hex fingerprint of a `.rdm` payload (M16.44) — the
/// exact value `project_fingerprint` returns, so review events and the
/// printed sheet bind to the same model hash.
///
/// # Errors
///
/// Returns a `JsError` on malformed payloads or canonicalization failures.
#[wasm_bindgen]
pub fn model_hash(project_json: &str) -> Result<String, JsError> {
    rdm_api::export::project_fingerprint_structure(project_json).map_err(|m| JsError::new(&m))
}
