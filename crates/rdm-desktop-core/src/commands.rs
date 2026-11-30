//! Desktop command layer (M18.09–M18.10): one dispatch entry per
//! `rdm-api` endpoint, mirroring the wasm export names 1:1 so the
//! `TauriTransport` (M18.11) and the `WasmWorkerTransport` speak the
//! same engine protocol.
//!
//! The Tauri command layer (`apps/desktop/src-tauri/src/main.rs`) is a
//! thin adapter: `engine_call` parses the JSON args, routes through
//! [`DesktopEngine::call`], streams progress through a `Channel`
//! ([`DesktopEngine::call_with_progress`]) and returns large payloads as
//! a raw `tauri::ipc::Response` built from [`CallOutput::Binary`] — no
//! JSON-string copy in the ≥ 10 MB lane.
//!
//! Everything here is pure Rust: unit-testable on every OS (no webkit2gtk
//! in the sandbox, so the shell crate stays outside the workspace
//! members while this crate carries all the logic).

use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::atomic::Ordering::Relaxed;

use rdm_api::support::{ApiFault, ApiResult};
use rdm_solver::progress::CancelToken;
use rdm_solver::progress::ProgressSink;
use serde_json::Value;

/// Every engine endpoint the desktop shell exposes (M18.10) — the exact
/// wasm export name set (`bindings/rdm-wasm`), the allowlist the
/// command router and the capability tests enumerate.
pub const ENDPOINTS: &[&str] = &[
    // catalog
    "catalog_sections",
    "catalog_materials",
    "catalog_section_shapes",
    "catalog_section_properties",
    "custom_section_preview",
    "compute_composite_section",
    // static solve family
    "solve",
    "beam_span_forces",
    "section_stress_grid",
    "validate_model_issues",
    "build_combinations_v2_json",
    "member_calc_trace",
    "compute_envelopes_json",
    "ec3_connection_check",
    "influence_line_json",
    "moving_load_train_json",
    "pattern_loads_envelope_json",
    "storey_drift_json",
    "moving_loads_envelope_json",
    "optimize_sections_json",
    // analyses
    "modal_analysis",
    "buckling_analysis_json",
    "auto_buckling_lengths_json",
    "seismic_spectrum_json",
    "seismic_modal_combine_json",
    "generate_climatic_loads_json",
    "generate_env_loads_json",
    "pushover_analysis_json",
    "run_validation_suite",
    "multi_material_check_json",
    // export / import / cad / fem2d / surface / footing
    "migrate_project_json",
    "project_fingerprint",
    "generate_parametric_structure",
    "import_dxf",
    "import_cad",
    "solve_fem2d_json",
    "export_bim",
    "import_bim",
    "solve_surface_json",
    "design_footing",
    // dynamics records
    "dyn_import_record",
    "dyn_process_record",
    "dyn_synthesize_record",
    // M19.10/M19.11 — the shell-owned ProjectHandle (typed reversible
    // patches; the same registry contract as the wasm `handle_api`).
    "handle_open",
    "handle_apply_patch",
    "handle_undo",
    "handle_query_summary",
    "handle_query_case",
    "handle_query_stats",
    "handle_query_repro_stamp",
    "handle_export_json",
    "handle_close",
];

/// Output of one engine call. The desktop shell sends `Json` through the
/// regular IPC lane and `Binary` (e.g. multi-MB exports) through the raw
/// binary `tauri::ipc::Response` lane without a JSON string round-trip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallOutput {
    /// UTF-8 JSON payload (the default lane).
    Json(String),
    /// Raw bytes (the ≥ 10 MB binary lane; UTF-8 JSON bytes for exports).
    Binary(Vec<u8>),
}

impl CallOutput {
    /// Payload bytes of either lane (tests + size accounting).
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        match self {
            Self::Json(s) => s.as_bytes(),
            Self::Binary(b) => b.as_slice(),
        }
    }
}

/// Shared cancel flag backing the desktop `cancel` command (M18.05):
/// `engine_cancel` flips it, long endpoints poll it between iterations
/// and return a cancelled fault — target latency < 100 ms.
#[derive(Debug, Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    /// Creates a cleared flag.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the flag (idempotent).
    pub fn cancel(&self) {
        self.0.store(true, Relaxed);
    }

    /// Reads and clears the flag (a cancelled call must not poison the
    /// next one).
    #[must_use]
    pub fn take(&self) -> bool {
        self.0.swap(false, Relaxed)
    }
}

impl CancelToken for CancelFlag {
    fn is_cancelled(&self) -> bool {
        self.0.load(Relaxed)
    }
}

/// `ProgressSink` adapter over a caller closure — the Tauri command maps
/// this to `Channel::send(ProgressEvent)`. The closure sits behind a
/// mutex so the adapter satisfies the `Send + Sync` `ProgressSink`
/// bounds (the solve loop polls it from its own thread).
pub struct CallbackProgress<'a> {
    /// Receives `(done, total)` ticks.
    pub on_tick: &'a Mutex<dyn FnMut(u64, u64) + Send>,
}

impl ProgressSink for CallbackProgress<'_> {
    fn on_progress(&self, done: u64, total: u64) {
        let mut sink = self
            .on_tick
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        sink(done, total);
    }
}

/// Desktop engine: the cancel flag shared with the `cancel` command.
#[derive(Debug, Clone, Default)]
pub struct DesktopEngine {
    cancel: CancelFlag,
}

impl DesktopEngine {
    /// Creates an engine with a fresh cancel flag.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The shared cancel flag (the `cancel` command flips it).
    #[must_use]
    pub fn cancel_flag(&self) -> &CancelFlag {
        &self.cancel
    }

    /// One engine call — the M18.10 seam. `args` are the positional
    /// arguments the wasm bridge feeds (`fea.worker.ts` conventions).
    ///
    /// # Errors
    ///
    /// Returns the engine [`ApiFault`] (unknown endpoint, malformed args
    /// or domain failure) — never panics.
    pub fn call(&self, endpoint: &str, args: &[Value]) -> ApiResult<CallOutput> {
        self.call_with_progress(
            endpoint,
            args,
            &rdm_solver::progress::NullProgress,
            &self.cancel,
        )
    }

    /// Progress/cancel-aware variant: long endpoints report ticks through
    /// `progress` and abort through `cancel`.
    ///
    /// # Errors
    ///
    /// Same as [`DesktopEngine::call`], plus the cancelled fault.
    pub fn call_with_progress(
        &self,
        endpoint: &str,
        args: &[Value],
        progress: &dyn ProgressSink,
        cancel: &dyn CancelToken,
    ) -> ApiResult<CallOutput> {
        if cancel.is_cancelled() {
            return Err(ApiFault::new("cancelled", "engine call cancelled"));
        }
        dispatch(endpoint, args, progress, cancel)
    }
}

// --- positional-argument accessors -----------------------------------------

fn fault_args(endpoint: &str, index: usize, want: &str) -> ApiFault {
    ApiFault::invalid_model(format!(
        "endpoint {endpoint}: argument {index} must be {want}"
    ))
}

fn arg_str<'a>(endpoint: &str, args: &'a [Value], index: usize) -> ApiResult<&'a str> {
    args.get(index)
        .and_then(Value::as_str)
        .ok_or_else(|| fault_args(endpoint, index, "a string"))
}

fn arg_json(endpoint: &str, args: &[Value], index: usize) -> ApiResult<String> {
    // A JSON string value IS the raw payload (the worker lane passes the
    // project JSON as `args[0]`); any other value serializes to JSON.
    match args.get(index) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(v) => Ok(v.to_string()),
        None => Err(fault_args(endpoint, index, "json")),
    }
}

fn arg_f64(endpoint: &str, args: &[Value], index: usize) -> ApiResult<f64> {
    args.get(index)
        .and_then(Value::as_f64)
        .ok_or_else(|| fault_args(endpoint, index, "a number"))
}

fn arg_u32(endpoint: &str, args: &[Value], index: usize) -> ApiResult<u32> {
    let raw = arg_f64(endpoint, args, index)?;
    if raw < 0.0 || raw > f64::from(u32::MAX) || raw.fract() != 0.0 {
        return Err(fault_args(endpoint, index, "a u32"));
    }
    Ok(raw as u32)
}

fn arg_usize(endpoint: &str, args: &[Value], index: usize) -> ApiResult<usize> {
    let raw = arg_f64(endpoint, args, index)?;
    if raw < 0.0 || raw.fract() != 0.0 {
        return Err(fault_args(endpoint, index, "a usize"));
    }
    Ok(raw as usize)
}

fn serialize<T: serde::Serialize>(value: &T) -> ApiResult<CallOutput> {
    serde_json::to_string(value)
        .map(CallOutput::Json)
        .map_err(|e| ApiFault::new("internal", format!("serialize endpoint result: {e}")))
}

fn serialize_from_str(result: ApiResult<String>) -> ApiResult<CallOutput> {
    result.map(CallOutput::Json)
}

/// Wraps a `Result<T, String>`-shaped endpoint into the fault contract
/// (the `Cad` / `Fem2d` / dynamic record fault kinds mirror the wasm
/// `faulted()` adapter).
fn faulted_str<T: serde::Serialize>(
    result: Result<T, String>,
    kind: &str,
) -> ApiResult<CallOutput> {
    match result {
        Ok(value) => serialize(&value),
        Err(message) => Err(ApiFault::new(kind, message)),
    }
}

// --- M19.10/M19.11 — shell-owned ProjectHandle registry ----------------------

/// Registry of open handles (the desktop shell is single-user; a plain
/// `Mutex` mirrors the wasm `handle_api` contract — same slot ids, same
/// patch vocabulary, so the UI code is transport-blind).
static HANDLE_REGISTRY: Mutex<
    Option<std::collections::BTreeMap<u32, rdm_api::handle::ProjectHandle>>,
> = Mutex::new(None);
static NEXT_HANDLE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);

fn with_handle_registry<T>(
    f: impl FnOnce(&mut std::collections::BTreeMap<u32, rdm_api::handle::ProjectHandle>) -> ApiResult<T>,
) -> ApiResult<T> {
    let mut guard = HANDLE_REGISTRY
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let map = guard.get_or_insert_with(std::collections::BTreeMap::new);
    f(map)
}

// --- dispatch ---------------------------------------------------------------

fn dispatch(
    endpoint: &str,
    args: &[Value],
    progress: &dyn ProgressSink,
    cancel: &dyn CancelToken,
) -> ApiResult<CallOutput> {
    match endpoint {
        // --- catalog --------------------------------------------------------
        "catalog_sections" => serialize(&rdm_api::catalog::catalog_sections()),
        "catalog_materials" => serialize(&rdm_api::catalog::catalog_materials()),
        "catalog_section_shapes" => serialize(&rdm_api::catalog::catalog_section_shapes()),
        "catalog_section_properties" => serialize(&rdm_api::catalog::catalog_section_properties(
            arg_str(endpoint, args, 0)?,
        )),
        "custom_section_preview" => serialize(&rdm_api::catalog::custom_section_preview(
            arg_str(endpoint, args, 0)?,
            arg_f64(endpoint, args, 1)?,
            arg_f64(endpoint, args, 2)?,
            arg_f64(endpoint, args, 3)?,
            arg_f64(endpoint, args, 4)?,
        )),
        "compute_composite_section" => {
            let def_json = arg_json(endpoint, args, 0)?;
            serialize_from_str(rdm_api::catalog::compute_composite_section_json(&def_json))
        }

        // --- static solve family ---------------------------------------------
        "solve" => serialize(&rdm_api::static_solve::build_solve_report_with_progress(
            &arg_json(endpoint, args, 0)?,
            progress,
            cancel,
        )),
        "beam_span_forces" => serialize(&rdm_api::static_solve::beam_span_forces(
            &arg_json(endpoint, args, 0)?,
            arg_u32(endpoint, args, 1)?,
            arg_str(endpoint, args, 2)?,
            arg_usize(endpoint, args, 3)?,
        )),
        "section_stress_grid" => serialize(&rdm_api::static_solve::section_stress_grid(
            &arg_json(endpoint, args, 0)?,
            arg_u32(endpoint, args, 1)?,
            arg_str(endpoint, args, 2)?,
            arg_f64(endpoint, args, 3)?,
            arg_usize(endpoint, args, 4)?,
        )),
        "validate_model_issues" => serialize(&rdm_api::static_solve::validate_model_issues(
            &arg_json(endpoint, args, 0)?,
        )),
        "build_combinations_v2_json" => serialize(&rdm_api::static_solve::build_combinations_v2(
            &arg_json(endpoint, args, 0)?,
        )),
        "member_calc_trace" => serialize(&rdm_api::static_solve::member_calc_trace(
            &arg_json(endpoint, args, 0)?,
            arg_usize(endpoint, args, 1)?,
        )),
        "compute_envelopes_json" => serialize(&rdm_api::static_solve::compute_envelopes(
            &arg_json(endpoint, args, 0)?,
        )),
        "ec3_connection_check" => serialize(&rdm_api::static_solve::ec3_connection_check(
            &arg_json(endpoint, args, 0)?,
        )),
        "influence_line_json" => serialize(&rdm_api::static_solve::influence_line(
            &arg_json(endpoint, args, 0)?,
            arg_u32(endpoint, args, 1)?,
            arg_f64(endpoint, args, 2)?,
            arg_str(endpoint, args, 3)?,
        )),
        "moving_load_train_json" => serialize(&rdm_api::static_solve::moving_load_train(
            &arg_json(endpoint, args, 0)?,
            arg_u32(endpoint, args, 1)?,
            &arg_json(endpoint, args, 2)?,
            arg_usize(endpoint, args, 3)?,
        )),
        "pattern_loads_envelope_json" => serialize(&rdm_api::static_solve::pattern_loads_envelope(
            &arg_json(endpoint, args, 0)?,
        )),
        "storey_drift_json" => serialize(&rdm_api::static_solve::storey_drift(
            &arg_json(endpoint, args, 0)?,
            arg_u32(endpoint, args, 1)?,
        )),
        "moving_loads_envelope_json" => serialize(&rdm_api::static_solve::moving_loads_envelope(
            &arg_json(endpoint, args, 0)?,
            arg_usize(endpoint, args, 1)?,
            arg_usize(endpoint, args, 2)?,
        )),
        "optimize_sections_json" => {
            let report = rdm_api::catalog::optimize_sections(
                &arg_json(endpoint, args, 0)?,
                &arg_json(endpoint, args, 1)?,
            )?;
            // The wire shape stays the `[rows, totals]` tuple (v2.3.0).
            serialize(&(report.groups, report.totals))
        }

        // --- analyses ---------------------------------------------------------
        "modal_analysis" => serialize(&rdm_api::modal::modal_analysis(
            &arg_json(endpoint, args, 0)?,
            arg_usize(endpoint, args, 1)?,
        )),
        "buckling_analysis_json" => serialize(&rdm_api::buckling::buckling_analysis(
            &arg_json(endpoint, args, 0)?,
            arg_usize(endpoint, args, 1)?,
        )),
        "auto_buckling_lengths_json" => {
            let project_json = arg_json(endpoint, args, 0)?;
            serialize_from_str(rdm_api::buckling::auto_buckling_lengths_json(&project_json))
        }
        "seismic_spectrum_json" => serialize(&rdm_api::seismic::seismic_spectrum(
            arg_f64(endpoint, args, 0)?,
            arg_str(endpoint, args, 1)?,
            arg_str(endpoint, args, 2)?,
            &arg_json(endpoint, args, 3)?,
        )),
        "seismic_modal_combine_json" => serialize(&rdm_api::seismic::seismic_modal_combine(
            &arg_json(endpoint, args, 0)?,
            arg_f64(endpoint, args, 1)?,
            arg_str(endpoint, args, 2)?,
            arg_str(endpoint, args, 3)?,
            arg_str(endpoint, args, 4)?,
            arg_str(endpoint, args, 5)?,
        )),
        "generate_climatic_loads_json" => {
            let project_json = arg_json(endpoint, args, 0)?;
            let params_json = arg_json(endpoint, args, 1)?;
            serialize_from_str(rdm_api::climate::generate_climatic_loads_json(
                &project_json,
                &params_json,
            ))
        }
        "generate_env_loads_json" => {
            let loads = rdm_api::climate::generate_env_loads(
                arg_str(endpoint, args, 0)?,
                arg_u32(endpoint, args, 1)?,
                arg_f64(endpoint, args, 2)?,
                arg_f64(endpoint, args, 3)?,
            )?;
            serialize(&loads)
        }
        "pushover_analysis_json" => {
            let project_json = arg_json(endpoint, args, 0)?;
            let params_json = arg_json(endpoint, args, 1)?;
            serialize_from_str(rdm_api::pushover::pushover_analysis_json(
                &project_json,
                &params_json,
            ))
        }
        // --- M19.10/M19.11 ProjectHandle family ---------------------------
        "handle_open" => {
            let project_json = arg_str(endpoint, args, 0)?;
            let handle = rdm_api::handle::ProjectHandle::open_json(project_json)
                .map_err(|fault| ApiFault::new("invalid_model", fault.message))?;
            let summary = handle.summary();
            let id = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
            with_handle_registry(|map| {
                map.insert(id, handle);
                Ok(())
            })?;
            serialize(&serde_json::json!({ "handleId": id, "summary": summary }))
        }
        "handle_apply_patch" => {
            let handle_id = arg_u32(endpoint, args, 0)?;
            let patch_json = arg_str(endpoint, args, 1)?;
            let patch: rdm_api::patch::Patch = serde_json::from_str(patch_json).map_err(|e| {
                ApiFault::new("invalid_model", format!("invalid patch payload: {e}"))
            })?;
            let outcome = with_handle_registry(|map| {
                let handle = map.get_mut(&handle_id).ok_or_else(|| {
                    ApiFault::new("invalid_model", format!("unknown handle {handle_id}"))
                })?;
                handle
                    .apply_patch(patch)
                    .map_err(|e| ApiFault::new("invalid_model", e.to_string()))
            })?;
            serialize(&outcome)
        }
        "handle_undo" => {
            let handle_id = arg_u32(endpoint, args, 0)?;
            let inverse_json = arg_str(endpoint, args, 1)?;
            let inverse: rdm_api::patch::Patch =
                serde_json::from_str(inverse_json).map_err(|e| {
                    ApiFault::new("invalid_model", format!("invalid inverse payload: {e}"))
                })?;
            let outcome = with_handle_registry(|map| {
                let handle = map.get_mut(&handle_id).ok_or_else(|| {
                    ApiFault::new("invalid_model", format!("unknown handle {handle_id}"))
                })?;
                handle
                    .undo(inverse)
                    .map_err(|e| ApiFault::new("invalid_model", e.to_string()))
            })?;
            serialize(&outcome)
        }
        "handle_query_summary" => {
            let handle_id = arg_u32(endpoint, args, 0)?;
            let summary = with_handle_registry(|map| {
                let handle = map.get(&handle_id).ok_or_else(|| {
                    ApiFault::new("invalid_model", format!("unknown handle {handle_id}"))
                })?;
                Ok(handle.summary())
            })?;
            serialize(&summary)
        }
        "handle_query_case" => {
            let handle_id = arg_u32(endpoint, args, 0)?;
            let case_code = arg_str(endpoint, args, 1)?;
            let case = rdm_model::LoadCase::from_code(case_code).ok_or_else(|| {
                ApiFault::new(
                    "invalid_model",
                    format!("unknown elementary case code {case_code}"),
                )
            })?;
            let solution = with_handle_registry(|map| {
                let handle = map.get_mut(&handle_id).ok_or_else(|| {
                    ApiFault::new("invalid_model", format!("unknown handle {handle_id}"))
                })?;
                handle.query_case_solution(case)
            })?;
            serialize(&*solution)
        }
        "handle_query_stats" => {
            let handle_id = arg_u32(endpoint, args, 0)?;
            let stats = with_handle_registry(|map| {
                let handle = map.get(&handle_id).ok_or_else(|| {
                    ApiFault::new("invalid_model", format!("unknown handle {handle_id}"))
                })?;
                Ok(handle.stats())
            })?;
            serialize(&stats)
        }
        "handle_query_repro_stamp" => {
            let handle_id = arg_u32(endpoint, args, 0)?;
            let stamp = with_handle_registry(|map| {
                let handle = map.get(&handle_id).ok_or_else(|| {
                    ApiFault::new("invalid_model", format!("unknown handle {handle_id}"))
                })?;
                Ok(handle.repro_stamp())
            })?;
            serialize(&stamp)
        }
        "handle_export_json" => {
            let handle_id = arg_u32(endpoint, args, 0)?;
            let json = with_handle_registry(|map| {
                let handle = map.get(&handle_id).ok_or_else(|| {
                    ApiFault::new("invalid_model", format!("unknown handle {handle_id}"))
                })?;
                handle.export_json()
            })?;
            serialize(&json)
        }
        "handle_close" => {
            let handle_id = arg_u32(endpoint, args, 0)?;
            with_handle_registry(|map| {
                map.remove(&handle_id);
                Ok(())
            })?;
            serialize(&serde_json::json!({ "closed": true }))
        }
        "run_validation_suite" => serialize(&rdm_api::export::run_validation_suite()),
        "multi_material_check_json" => serialize(&rdm_api::checks::multi_material_check(
            arg_str(endpoint, args, 0)?,
            &arg_json(endpoint, args, 1)?,
        )),

        // --- export / import / cad / fem2d / surface / footing ---------------
        "migrate_project_json" => {
            let project_json = arg_json(endpoint, args, 0)?;
            serialize_from_str(rdm_api::export::migrate_project_json(&project_json))
        }
        "project_fingerprint" => serialize(&rdm_api::export::project_fingerprint(&arg_json(
            endpoint, args, 0,
        )?)),
        "generate_parametric_structure" => {
            serialize(&rdm_api::export::generate_parametric_structure(
                &arg_json(endpoint, args, 0)?,
                arg_str(endpoint, args, 1)?,
            ))
        }
        "import_dxf" => faulted_str(
            rdm_api::export::import_cad_structure(
                &arg_bytes(endpoint, args, 0)?,
                "import.dxf",
                arg_str(endpoint, args, 1)?,
            ),
            "Cad",
        ),
        "import_cad" => faulted_str(
            rdm_api::export::import_cad_structure(
                &arg_bytes(endpoint, args, 0)?,
                arg_str(endpoint, args, 1)?,
                arg_str(endpoint, args, 2)?,
            ),
            "Cad",
        ),
        "solve_fem2d_json" => faulted_str(
            rdm_api::shell::solve_fem2d_structure(&arg_json(endpoint, args, 0)?),
            "Fem2d",
        ),
        "export_bim" => {
            // Large exports (IFC text of a big model) ride the binary lane.
            let text = rdm_api::bim::export_bim(
                &arg_json(endpoint, args, 0)?,
                arg_str(endpoint, args, 1)?,
            )?;
            Ok(CallOutput::Binary(text.into_bytes()))
        }
        "import_bim" => serialize_from_str(rdm_api::bim::import_bim(
            arg_str(endpoint, args, 0)?,
            arg_str(endpoint, args, 1)?,
            arg_str(endpoint, args, 2)?,
        )),
        "solve_surface_json" => faulted_str(
            rdm_api::shell::solve_surface_structure(&arg_json(endpoint, args, 0)?),
            "surface",
        ),
        "design_footing" => faulted_str(
            rdm_api::footing::design_footing_from_reactions(
                &arg_json(endpoint, args, 0)?,
                &arg_json(endpoint, args, 1)?,
            ),
            "footing",
        ),

        // --- dynamics records -------------------------------------------------
        "dyn_import_record" => {
            let record = rdm_api::dynamics::parse_record_text(
                arg_str(endpoint, args, 0)?,
                arg_str(endpoint, args, 1)?,
            )
            .map_err(|m| ApiFault::new("dynamics", m))?;
            serialize(&record)
        }
        "dyn_process_record" => {
            let processed = rdm_api::dynamics::process_record_text(
                arg_str(endpoint, args, 0)?,
                arg_str(endpoint, args, 1)?,
                arg_str(endpoint, args, 2)?,
            )
            .map_err(|m| ApiFault::new("dynamics", m))?;
            serialize(&processed)
        }
        "dyn_synthesize_record" => {
            let synthesized = rdm_api::dynamics::synthesize_record(&arg_json(endpoint, args, 0)?)
                .map_err(|m| ApiFault::new("dynamics", m))?;
            serialize(&synthesized)
        }

        other => Err(ApiFault::invalid_model(format!(
            "unknown engine endpoint {other:?} — see desktop_core::ENDPOINTS"
        ))),
    }
}

/// Binary argument accessor (CAD imports ride raw bytes both lanes).
fn arg_bytes(endpoint: &str, args: &[Value], index: usize) -> ApiResult<Vec<u8>> {
    match args.get(index) {
        Some(Value::Array(items)) => {
            let mut bytes = Vec::with_capacity(items.len());
            for item in items {
                let raw = item
                    .as_u64()
                    .ok_or_else(|| fault_args(endpoint, index, "a byte array"))?;
                let byte =
                    u8::try_from(raw).map_err(|_| fault_args(endpoint, index, "a byte array"))?;
                bytes.push(byte);
            }
            Ok(bytes)
        }
        Some(Value::String(s)) => Ok(s.as_bytes().to_vec()),
        _ => Err(fault_args(endpoint, index, "a byte array")),
    }
}

/// vCPU / OS summary of the host (the desktop "system" panel and the
/// thread-count setting default). Dependency-free on purpose: no sysinfo
/// crate, `/proc/meminfo` on Linux, `None` elsewhere.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct SystemInfo {
    /// OS (`std::env::consts::OS`).
    pub os: &'static str,
    /// Architecture (`std::env::consts::ARCH`).
    pub arch: &'static str,
    /// Logical cores (`available_parallelism`).
    pub cpu_cores: usize,
    /// Total physical memory in MiB when the OS exposes it.
    pub total_memory_mib: Option<u64>,
}

/// Reads the host summary.
#[must_use]
pub fn desktop_system_info() -> SystemInfo {
    SystemInfo {
        os: std::env::consts::OS,
        arch: std::env::consts::ARCH,
        cpu_cores: std::thread::available_parallelism().map_or(1, usize::from),
        total_memory_mib: total_memory_mib(),
    }
}

#[cfg(target_os = "linux")]
fn total_memory_mib() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kib: u64 = line
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse().ok())?;
    Some(kib / 1024)
}

#[cfg(not(target_os = "linux"))]
fn total_memory_mib() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_project() -> String {
        // Built programmatically and serialized — the canonical JSON shapes
        // (LoadKind PascalCase tag, LoadCase codes) come from serde itself.
        use rdm_model::Beam;
        use rdm_model::Load;
        use rdm_model::LoadCase;
        use rdm_model::LoadKind;
        use rdm_model::MaterialProperties;
        use rdm_model::Node;
        use rdm_model::SectionProperties;
        use rdm_model::SectionShape;
        use rdm_model::Structure;
        use rdm_model::Support;

        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.supports.push(Support::fixed(1));
        s.loads.push(Load {
            case: LoadCase::Permanent,
            kind: LoadKind::Nodal {
                node_id: 2,
                forces: rdm_model::GlobalForces {
                    fx: 0.0,
                    fy: 0.0,
                    fz: -10_000.0,
                    mx: 0.0,
                    my: 0.0,
                    mz: 0.0,
                },
            },
        });
        s.sections.insert(
            "IPE 200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 2.85e-3,
                iy: 1.943e-5,
                iz: 1.424e-6,
                it: 6.846e-8,
                iw: Some(1.2746e-8),
                wel_y: 1.943e-4,
                wel_z: 2.847e-5,
                wpl_y: Some(2.206e-4),
                wpl_z: Some(4.461e-5),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.0056),
                tf: Some(0.0085),
                r: Some(0.012),
            },
        );
        s.materials.insert(
            "S235JR".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 81e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
            },
        );
        s.self_weight_enabled = false;
        let bytes = rdm_model::ProjectFile::new("Dispatch probe", s)
            .to_canonical_json()
            .expect("serialize sample");
        String::from_utf8(bytes).expect("utf8 project json")
    }

    /// M18.10: the ENDPOINTS allowlist enumerates every dispatch arm.
    #[test]
    fn dispatch_covers_every_listed_endpoint() {
        const ZERO_ARG_ENDPOINTS: &[&str] = &[
            "catalog_sections",
            "catalog_materials",
            "catalog_section_shapes",
            "run_validation_suite",
        ];
        for endpoint in ENDPOINTS {
            // A wrong-arity call must fail as an *argument* fault, not the
            // "unknown engine endpoint" fault — proving the arm exists.
            // The four zero-argument catalog/suite endpoints answer
            // directly.
            let result = DesktopEngine::new().call(endpoint, &[]);
            match result {
                Err(fault) => {
                    assert!(
                        !fault.message.contains("unknown engine endpoint"),
                        "endpoint {endpoint} has no dispatch arm"
                    );
                }
                Ok(_) => assert!(
                    ZERO_ARG_ENDPOINTS.contains(endpoint),
                    "endpoint {endpoint} accepted zero arguments"
                ),
            }
        }
    }

    #[test]
    fn unknown_endpoint_is_rejected() {
        let fault = DesktopEngine::new().call("rm_rf_home", &[]).unwrap_err();
        assert!(fault.message.contains("unknown engine endpoint"));
    }

    #[test]
    fn catalog_endpoints_answer() {
        let engine = DesktopEngine::new();
        let sections = engine.call("catalog_sections", &[]).expect("sections");
        let CallOutput::Json(json) = &sections else {
            panic!("expected json lane for catalog_sections");
        };
        let json = json.clone();
        assert!(json.contains("IPE"), "the EN 10365 catalog must ship IPE");
        let shapes = engine.call("catalog_section_shapes", &[]).expect("shapes");
        assert!(matches!(shapes, CallOutput::Json(_)));
    }

    #[test]
    fn solve_endpoint_solves_a_frame_and_reports_cases() {
        let engine = DesktopEngine::new();
        let output = engine
            .call("solve", &[json!(sample_project())])
            .expect("solve");
        let text = String::from_utf8(output.as_bytes().to_vec()).expect("utf8");
        assert!(text.contains("\"cases\""), "report shape: {text:.200}");
        assert!(text.contains('G'), "permanent case code present");
    }

    #[test]
    fn solve_honours_cancel_before_starting() {
        let engine = DesktopEngine::new();
        engine.cancel_flag().cancel();
        let cancel = CancelFlagHolder(engine.cancel_flag().clone());
        let fault = engine
            .call_with_progress(
                "solve",
                &[json!(sample_project())],
                &rdm_solver::progress::NullProgress,
                &cancel,
            )
            .unwrap_err();
        assert_eq!(fault.kind, "cancelled");
    }

    /// Wrapper so the test satisfies the `&dyn CancelToken` seam.
    struct CancelFlagHolder(CancelFlag);
    impl CancelToken for CancelFlagHolder {
        fn is_cancelled(&self) -> bool {
            self.0.is_cancelled()
        }
    }

    #[test]
    fn cancel_flag_take_resets() {
        let flag = CancelFlag::new();
        assert!(!flag.is_cancelled());
        flag.cancel();
        assert!(flag.is_cancelled());
        assert!(flag.take());
        assert!(!flag.take(), "take() must clear the flag");
    }

    #[test]
    fn progress_ticks_reach_the_sink() {
        let engine = DesktopEngine::new();
        let project = sample_project();
        let (tick_tx, tick_rx) = std::sync::mpsc::channel();
        {
            let on_tick = Mutex::new(move |done: u64, total: u64| {
                let _ = tick_tx.send((done, total));
            });
            let sink = CallbackProgress { on_tick: &on_tick };
            engine
                .call_with_progress("solve", &[json!(project)], &sink, &CancelFlag::new())
                .expect("solve with progress");
        }
        let ticks: Vec<(u64, u64)> = tick_rx.try_iter().collect();
        assert!(!ticks.is_empty(), "the behavior loop must tick progress");
    }

    #[test]
    fn system_info_reports_host() {
        let info = desktop_system_info();
        assert!(info.cpu_cores >= 1);
        assert_ne!(info.os, "", "os must always be reported");
        let _ = info.arch;
    }

    #[test]
    fn export_bim_rides_the_binary_lane() {
        let engine = DesktopEngine::new();
        let project = sample_project();
        let output = engine
            .call("export_bim", &[json!(project), json!("gltf")])
            .expect("export");
        assert!(matches!(output, CallOutput::Binary(_)));
        let text = String::from_utf8(output.as_bytes().to_vec()).expect("utf8");
        assert!(
            text.starts_with('{') || text.contains("glTF"),
            "structured export expected, got: {text:.120}"
        );
    }
}
