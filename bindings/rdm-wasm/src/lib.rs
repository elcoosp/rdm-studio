//! WASM facade of the studio core (ARCHITECTURE.md §5, `bindings/rdm-wasm`).
//!
//! **M18.02 (ADR `docs/adr/0004-desktop.md`):** every pure endpoint moved
//! to `crates/rdm-api` — one module per domain (`static_solve`, `modal`,
//! `buckling`, `seismic`, `climate`, `pushover`, `shell`, `dynamics`,
//! `footing`, `export`, `bim`, catalog + checks + session). This file is a
//! thin shell: each exported function forwards to the same typed
//! `rdm-api` endpoint the Tauri desktop command layer (M18.10) calls, and
//! only serializes. The wire contract (function names, argument shapes,
//! fault payloads, JSON-string payloads) is unchanged, so the worker,
//! workerClient and every locked E2E selector keep working untouched.
//!
//! Zero-copy buffers live in [`buffers`]; chunked dynamics in [`dynamics`];
//! footing + surface facades in [`footings`] / [`surface_api`].

// M22-audit R1: panic-hygiene carve-out — `unwrap`/`expect`/`panic` are denied
// in this crate's lib code; the test module may still use them.
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

pub mod buffers;
pub mod dynamics;
pub mod footings;
pub mod handle_api;
pub mod note_api;
pub mod recorder_api;
pub mod surface_api;
pub mod vault_api;

use wasm_bindgen::prelude::*;

use rdm_api::ApiFault;

/// Serialized fault payload (`kind` + `message`) the worker maps to
/// rejections — re-exported unchanged from `rdm-api` (M18.02).
pub use rdm_api::ApiFault as SolveFault;

type ApiResult<T> = Result<T, ApiFault>;

// ---------------------------------------------------------------------------
// Serialization helpers (the ONLY wasm-specific code left in this crate)
// ---------------------------------------------------------------------------

/// Ok → structured payload; Err(fault) → structured fault object
/// (the exact pre-M18.02 wire shapes).
fn to_js<T: serde::Serialize>(outcome: ApiResult<T>) -> Result<JsValue, JsValue> {
    match outcome {
        Ok(value) => serde_wasm_bindgen::to_value(&value).map_err(Into::into),
        Err(fault) => serde_wasm_bindgen::to_value(&fault).map_err(Into::into),
    }
}

/// String-returning endpoints: Ok keeps the Rust `String` return type,
/// Err(fault) serializes the fault object as the `Err` value (the
/// `fault_err` shape).
fn to_js_string(outcome: ApiResult<String>) -> Result<String, JsValue> {
    match outcome {
        Ok(value) => Ok(value),
        Err(fault) => Err(fault_js(&fault)),
    }
}

/// Serializes a fault as the `Err` value (the pre-M18.02 `fault_err`
/// helper: falls back to a bare string when serialization itself fails).
fn fault_js(fault: &ApiFault) -> JsValue {
    // R5-ratified: serialization of a well-formed ApiFault cannot fail; the
    // fallback JsValue is unreachable defensive cover for the JS boundary.
    serde_wasm_bindgen::to_value(fault).unwrap_or_else(|_| JsValue::from_str("fault"))
}

/// JSON-string payloads: Ok → `JsValue::from_str(json)` (the worker
/// `JSON.parse`s), Err(fault) → structured fault object.
fn to_js_from_str(outcome: ApiResult<String>) -> Result<JsValue, JsValue> {
    match outcome {
        Ok(json) => Ok(JsValue::from_str(&json)),
        Err(fault) => serde_wasm_bindgen::to_value(&fault).map_err(Into::into),
    }
}

/// Adapts a message-string helper (`Result<T, String>`) into the fault
/// contract.
fn faulted<T>(outcome: Result<T, String>, kind: &str) -> ApiResult<T> {
    outcome.map_err(|message| ApiFault::new(kind, message))
}

// ---------------------------------------------------------------------------
// Catalogs & sections (rdm_api::catalog)
// ---------------------------------------------------------------------------

/// Lists every profile designation of the embedded catalogs.
///
/// # Errors
///
/// Returns a [`JsValue`] fault when serialization fails.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn catalog_sections() -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(&rdm_api::catalog::catalog_sections()).map_err(Into::into)
}

/// Lists every material designation of the embedded catalog.
///
/// # Errors
///
/// Returns a [`JsValue`] fault when serialization fails.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn catalog_materials() -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(&rdm_api::catalog::catalog_materials()).map_err(Into::into)
}

/// Lists every profile with its true SI outline dimensions (bug 2).
///
/// # Errors
///
/// Returns a [`JsValue`] fault when serialization fails.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn catalog_section_shapes() -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(&rdm_api::catalog::catalog_section_shapes()).map_err(Into::into)
}

/// Full catalog properties of one designation (EN 10365 inspector row).
///
/// # Errors
///
/// Returns a serialized [`SolveFault`] when the designation is unknown.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn catalog_section_properties(designation: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::catalog::catalog_section_properties(designation))
}

/// v1.8.0: custom parametric section preview (`WeldedI|Rhs|Chs|...`).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` on unknown kinds.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn custom_section_preview(
    kind: &str,
    h: f64,
    b: f64,
    tw: f64,
    tf: f64,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::catalog::custom_section_preview(kind, h, b, tw, tf))
}

/// M11.1: exact analytical preview of a composite cross-section
/// (canonical JSON STRING the CAD dialog `JSON.parse`s).
///
/// # Errors
///
/// Returns a serialized [`SolveFault`] on malformed payloads.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn compute_composite_section(def_json: &str) -> Result<String, JsValue> {
    to_js_string(rdm_api::catalog::compute_composite_section_json(def_json))
}

// ---------------------------------------------------------------------------
// Static solve family (rdm_api::static_solve)
// ---------------------------------------------------------------------------

/// Solves the `.rdm` JSON project and returns the typed report.
///
/// # Errors
///
/// Returns a serialized [`SolveFault`] on any model, solve or check failure.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn solve(project_json: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::build_solve_report(project_json))
}

/// n-point internal-force sampling of one member (Step 4 docked diagrams).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` on invalid inputs.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn beam_span_forces(
    project_json: &str,
    beam_id: u32,
    combo_kind: &str,
    n_ratios: usize,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::beam_span_forces(
        project_json,
        beam_id,
        combo_kind,
        n_ratios,
    ))
}

/// `sigma_vM(y, z)` cross-section grid at one span station (Step 4 heatmap).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` on invalid inputs.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn section_stress_grid(
    project_json: &str,
    beam_id: u32,
    combo_kind: &str,
    ratio: f64,
    grid_n: usize,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::section_stress_grid(
        project_json,
        beam_id,
        combo_kind,
        ratio,
        grid_n,
    ))
}

/// Structured pre-solve validation of the `.rdm` JSON (v1.6.0).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn validate_model_issues(project_json: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::validate_model_issues(project_json))
}

/// v1.8.0: EN 1990 combination set for the schema-v2 ψ table.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn build_combinations_v2_json(project_json: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::build_combinations_v2(project_json))
}

/// v1.8.0: KaTeX `CalcTrace` tree of one member — the worst-case
/// biaxial interaction (6.61/6.62) with substituted numbers.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn member_calc_trace(project_json: &str, beam_index: usize) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::member_calc_trace(
        project_json,
        beam_index,
    ))
}

/// v1.8.0: min/max envelopes of N/My/Mz/Vz/T across the ULS combinations.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn compute_envelopes_json(project_json: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::compute_envelopes(project_json))
}

/// M12.1: complete EN 1993-1-8 steel-connection check.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn ec3_connection_check(input_json: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::ec3_connection_check(input_json))
}

/// M12.2: influence line `η(x)` of one response along a member.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn influence_line_json(
    project_json: &str,
    beam_id: u32,
    station_ratio: f64,
    response_kind: &str,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::influence_line(
        project_json,
        beam_id,
        station_ratio,
        response_kind,
    ))
}

/// M12.2: moving-load envelope of an axle-train crossing.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn moving_load_train_json(
    project_json: &str,
    beam_id: u32,
    train_json: &str,
    n_positions: usize,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::moving_load_train(
        project_json,
        beam_id,
        train_json,
        n_positions,
    ))
}

/// M12.4: EN 1990 checkerboard pattern sub-case envelope.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn pattern_loads_envelope_json(project_json: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::pattern_loads_envelope(project_json))
}

/// M12.3: SLS inter-storey drift check.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn storey_drift_json(project_json: &str, limit_denominator: u32) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::storey_drift(
        project_json,
        limit_denominator,
    ))
}

/// v2.0.0: EN 1991-2 LM1 moving-load envelope of one deck beam.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn moving_loads_envelope_json(
    project_json: &str,
    beam_index: usize,
    n_positions: usize,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::static_solve::moving_loads_envelope(
        project_json,
        beam_index,
        n_positions,
    ))
}

/// M12.3: group-wise EC3 optimizer — the wire shape stays the
/// `[rows, totals]` tuple the OptimizerModal destructures.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn optimize_sections_json(
    project_json: &str,
    candidates_json: &str,
) -> Result<JsValue, JsValue> {
    to_js(
        rdm_api::catalog::optimize_sections(project_json, candidates_json)
            .map(|report| (report.groups, report.totals)),
    )
}

// ---------------------------------------------------------------------------
// Analyses: modal, buckling, seismic, climate, pushover, validation suite
// ---------------------------------------------------------------------------

/// Natural frequencies and mode shapes (Step 4 KPI 4 + modal table).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn modal_analysis(project_json: &str, n_modes: usize) -> Result<JsValue, JsValue> {
    to_js(rdm_api::modal::modal_analysis(project_json, n_modes))
}

/// v1.9.0: linear buckling — top `n_modes` critical load factors.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn buckling_analysis_json(project_json: &str, n_modes: usize) -> Result<JsValue, JsValue> {
    to_js(rdm_api::buckling::buckling_analysis(project_json, n_modes))
}

/// M22.19: semi-rigid two-spring sway stiffness of the portal (N/m).
///
/// # Errors
///
/// Never — pure computation.
#[wasm_bindgen]
pub fn semi_rigid_sway_stiffness_json(e_i: f64, h: f64, sj: f64) -> Result<JsValue, JsValue> {
    to_js(Ok(rdm_api::charpente::semi_rigid_sway_stiffness(
        e_i, h, sj,
    )))
}

/// M22.23: second-order workflow decision (alpha_cr classification,
/// imperfection forces, no-double-counting trace), as JSON.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` for a non-positive `alpha_cr`.
#[wasm_bindgen]
pub fn second_order_workflow_json(
    alpha_cr: f64,
    phi: f64,
    n_ed_total: f64,
    h_other_ed: f64,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::charpente::second_order_workflow(
        alpha_cr, phi, n_ed_total, h_other_ed,
    ))
}

/// M22.27: fire check at the R30/R60/R90 checkpoints, as JSON.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` when the heating cannot be integrated.
#[wasm_bindgen]
pub fn fire_check_json(a_m_over_v: f64, a_m_over_v_box: f64, mu0: f64) -> Result<JsValue, JsValue> {
    to_js(rdm_api::charpente::fire_check(
        a_m_over_v,
        a_m_over_v_box,
        mu0,
    ))
}

/// M22.35: complete industrial hall template skeleton, as JSON.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` for non-positive dimensions.
#[wasm_bindgen]
pub fn hall_template_json(
    span: f64,
    height: f64,
    bay: f64,
    n_bays: usize,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::charpente::hall_template(span, height, bay, n_bays))
}

/// M22.34: charpente family tree (poteaux / traverses / pannes /
/// contreventements) from the project JSON + named member groups.
///
/// `group_ids` and `group_names` are parallel arrays (wasm-bindgen cannot
/// cross the boundary with a `Vec<(u32, String)>`); they are zipped in
/// Rust so the typed `&[(u32, String)]` contract of
/// [`rdm_api::charpente::family_tree`] is preserved.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on a malformed project payload.
#[wasm_bindgen]
pub fn family_tree_json(
    project_json: &str,
    group_ids: Vec<u32>,
    group_names: Vec<String>,
) -> Result<JsValue, JsValue> {
    let groups: Vec<(u32, String)> = group_ids.into_iter().zip(group_names).collect();
    to_js(rdm_api::charpente::family_tree(project_json, &groups))
}

/// M22.29: purlin selection from the manufacturer pack, as JSON.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` when no section carries the demand.
#[wasm_bindgen]
pub fn select_purlin_json(w_ed: f64, span: f64, lu: f64) -> Result<JsValue, JsValue> {
    to_js(rdm_api::charpente::select_purlin(w_ed, span, lu))
}

/// M14.2: sway classifier + auto buckling lengths, as a JSON string.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn auto_buckling_lengths_json(project_json: &str) -> Result<JsValue, JsValue> {
    to_js_from_str(rdm_api::buckling::auto_buckling_lengths_json(project_json))
}

/// v1.9.0: EN 1998-1 elastic spectrum on the given periods (s).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn seismic_spectrum_json(
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    periods_json: &str,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::seismic::seismic_spectrum(
        ag_g,
        ground,
        spectrum,
        periods_json,
    ))
}

/// M14.0: SRSS / CQC modal combination of the seismic response.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn seismic_modal_combine_json(
    project_json: &str,
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    method: &str,
    direction: &str,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::seismic::seismic_modal_combine(
        project_json,
        ag_g,
        ground,
        spectrum,
        method,
        direction,
    ))
}

/// M14.1: wind & snow climatic generator — the report rides as a JSON
/// STRING (`Vec<Load>` collapses to `{}` under `serde_wasm_bindgen`).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn generate_climatic_loads_json(
    project_json: &str,
    params_json: &str,
) -> Result<JsValue, JsValue> {
    to_js_from_str(rdm_api::climate::generate_climatic_loads_json(
        project_json,
        params_json,
    ))
}

/// v1.8.0: EN 1991 action generators (`imposed|snow|wind`); the loads
/// serialize through serde_json as a STRING (AGENTS §2.4).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn generate_env_loads_json(
    kind: &str,
    beam_id: u32,
    value: f64,
    tributary_m: f64,
) -> Result<JsValue, JsValue> {
    match rdm_api::climate::generate_env_loads(kind, beam_id, value, tributary_m) {
        Ok(loads) => match serde_json::to_string(&loads) {
            Ok(json) => Ok(JsValue::from_str(&json)),
            Err(e) => Err(fault_js(&ApiFault::invalid_model(format!(
                "serialize loads: {e}"
            )))),
        },
        Err(fault) => Err(fault_js(&fault)),
    }
}

/// M14.3: plastic-hinge pushover, returned as a JSON string.
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn pushover_analysis_json(project_json: &str, params_json: &str) -> Result<JsValue, JsValue> {
    to_js_from_str(rdm_api::pushover::pushover_analysis_json(
        project_json,
        params_json,
    ))
}

/// v1.8.0: the 41 closed-form benchmarks (Validation modal).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn run_validation_suite() -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(&rdm_api::export::run_validation_suite()).map_err(Into::into)
}

/// v2.0.0: multi-material check dispatcher (EC2/EC5/EC3/EC9).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn multi_material_check_json(kind: &str, params_json: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::checks::multi_material_check(kind, params_json))
}

// ---------------------------------------------------------------------------
// Export / import: migration, fingerprint, CAD, parametric, BIM, 2D FEM
// ---------------------------------------------------------------------------

/// v2.0.2: migrates a legacy `.rdm` payload to the canonical v2 JSON.
///
/// # Errors
///
/// Returns a serialized [`SolveFault`] on malformed payloads.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn migrate_project_json(project_json: &str) -> Result<String, JsValue> {
    to_js_string(rdm_api::export::migrate_project_json(project_json))
}

/// Deterministic SHA-256 fingerprint of the canonical `.rdm` (v1.4.0).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn project_fingerprint(project_json: &str) -> Result<JsValue, JsValue> {
    to_js(rdm_api::export::project_fingerprint(project_json))
}

/// Parametric structure generator (v1.6.0 Step 1 configurator).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn generate_parametric_structure(
    params_json: &str,
    project_name: &str,
) -> Result<JsValue, JsValue> {
    to_js(rdm_api::export::generate_parametric_structure(
        params_json,
        project_name,
    ))
}

/// Imports a DXF drawing as a fresh `.rdm` model (Step 1 CAD modal).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn import_dxf(bytes: &[u8], project_name: &str) -> Result<JsValue, JsValue> {
    to_js(faulted(
        rdm_api::export::import_cad_structure(bytes, "import.dxf", project_name),
        "Cad",
    ))
}

/// Imports a `.dxf`/`.step`/`.iges` wireframe as `.rdm` JSON (v1.3.0).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn import_cad(bytes: &[u8], filename: &str, project_name: &str) -> Result<JsValue, JsValue> {
    to_js(faulted(
        rdm_api::export::import_cad_structure(bytes, filename, project_name),
        "Cad",
    ))
}

/// Solves a 2D FEM spec (CST/LST plane or DKT plate, M13.3).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn solve_fem2d_json(spec_json: &str) -> Result<JsValue, JsValue> {
    to_js(faulted(
        rdm_api::shell::solve_fem2d_structure(spec_json),
        "Fem2d",
    ))
}

/// v1.9.0: BIM exports (`ifc4|saf|opensees|solver|gltf`).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn export_bim(project_json: &str, format: &str) -> Result<String, JsValue> {
    to_js_string(rdm_api::bim::export_bim(project_json, format))
}

/// M12.5: BIM import — the payload rides as a STRING exactly like
/// [`import_cad`] (the CAD dialog `JSON.parse`s it, v2.5.0 contract).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
#[wasm_bindgen]
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` fault.
pub fn import_bim(text: &str, format: &str, name: &str) -> Result<JsValue, JsValue> {
    to_js_from_str(rdm_api::bim::import_bim(text, format, name))
}

// ---------------------------------------------------------------------------
// Stateful session (rdm_api::session — desktop shell reuses it directly)
// ---------------------------------------------------------------------------

/// v1.8.0 stateful session: case superpositions skip the factorization
/// (< 2 ms); the pure core lives in `rdm_api::session`.
impl Default for ModelSession {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
pub struct ModelSession {
    inner: rdm_api::session::Session,
}

#[wasm_bindgen]
impl ModelSession {
    /// Creates an empty session.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            inner: rdm_api::session::Session::new(),
        }
    }

    /// Opens (and migrates to schema v2) a `.rdm` payload.
    ///
    /// # Errors
    ///
    /// Returns a [`SolveFault`]-shaped `JsValue` on malformed payloads.
    #[wasm_bindgen]
    pub fn open_model(&mut self, project_json: &str) -> Result<(), JsValue> {
        self.inner
            .open_model(project_json)
            .map_err(|fault| fault_js(&fault))
    }

    /// Applies a full model replacement (latest-wins semantics live in
    /// the worker client).
    ///
    /// # Errors
    ///
    /// Returns a [`SolveFault`]-shaped `JsValue` on malformed payloads.
    #[wasm_bindgen]
    pub fn apply_delta(&mut self, project_json: &str) -> Result<(), JsValue> {
        self.open_model(project_json)
    }

    /// Solves every elementary case and caches the result.
    ///
    /// # Errors
    ///
    /// Returns a [`SolveFault`]-shaped `JsValue` on solve failure.
    #[wasm_bindgen]
    pub fn solve_session(&mut self) -> Result<bool, JsValue> {
        self.inner.solve_session().map_err(|fault| fault_js(&fault))
    }

    /// Superposed response `(u, r, f)` from the cached solve (tuple wire
    /// shape preserved).
    ///
    /// # Errors
    ///
    /// Returns a [`SolveFault`]-shaped `JsValue` when nothing is cached.
    #[wasm_bindgen]
    pub fn solve_case_rhs(&self, weights_json: &str) -> Result<JsValue, JsValue> {
        to_js(self.inner.solve_case_rhs(weights_json))
    }

    /// Cancels any pending work (the worker client polls this flag).
    #[wasm_bindgen]
    pub fn cancel(&mut self) {
        self.inner.cancel();
    }

    /// Whether the session holds a cached factorization.
    #[wasm_bindgen]
    pub fn has_cached_solve(&self) -> bool {
        self.inner.has_cached_solve()
    }
}

/// M21.21 — imports a DXF drawing through the v2 pipeline (units,
/// layers, arcs/chords, blocks) and returns the full import report
/// (segments, skipped entities, detected units) as JSON.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn import_dxf_v2_report(bytes: &[u8]) -> Result<JsValue, JsValue> {
    if bytes.len() > rdm_api::bim::MAX_CAD_BYTES {
        return Err(
            serde_wasm_bindgen::to_value(&rdm_api::support::ApiFault::new(
                "cad_parse",
                format!(
                    "DXF payload exceeds {} byte import ceiling",
                    rdm_api::bim::MAX_CAD_BYTES
                ),
            ))
            // R5-ratified: serialization of a well-formed ApiFault cannot fail (JS-boundary defensive cover).
            .unwrap_or_else(|_| JsValue::from_str("cad fault")),
        );
    }
    let report = rdm_cad::dxf_import_v2::import_dxf_v2(bytes).map_err(|e| {
        serde_wasm_bindgen::to_value(&rdm_api::support::ApiFault::new("cad_parse", e.to_string()))
            // R5-ratified: serialization of a well-formed ApiFault cannot fail (JS-boundary defensive cover).
            .unwrap_or_else(|_| JsValue::from_str("cad fault"))
    })?;
    serde_wasm_bindgen::to_value(&report).map_err(Into::into)
}

/// M21.21 — the layer → section mapping suggestions for the wizard.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn suggest_layer_sections(layers_json: &str) -> Result<JsValue, JsValue> {
    let layers: Vec<String> = serde_json::from_str(layers_json)
        .map_err(|e| JsValue::from_str(&format!("bad layers: {e}")))?;
    let mappings = rdm_cad::dxf_import_v2::suggest_layer_sections(&layers);
    serde_wasm_bindgen::to_value(&mappings).map_err(Into::into)
}

/// M21.32 — runs the model doctor over a project JSON and returns the
/// findings (code, subjects, severity, fixable) as JSON.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn model_doctor_findings(project_json: &str) -> Result<JsValue, JsValue> {
    let project: rdm_model::ProjectFile = serde_json::from_str(project_json)
        .map_err(|e| JsValue::from_str(&format!("bad project: {e}")))?;
    let findings = rdm_cad::doctor::diagnose(&project.structure);
    serde_wasm_bindgen::to_value(&findings).map_err(Into::into)
}

/// M21.35 — builds the nomenclature rows + total mass of a project.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn nomenclature_rows(project_json: &str) -> Result<JsValue, JsValue> {
    let project: rdm_model::ProjectFile = serde_json::from_str(project_json)
        .map_err(|e| JsValue::from_str(&format!("bad project: {e}")))?;
    let rows =
        rdm_cad::schedules::nomenclature(&project.structure).map_err(|e| JsValue::from_str(&e))?;
    let total = rows.iter().map(|row| row.mass_kg).sum::<f64>();
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "rows": rows,
        "total_mass_kg": total,
        "solver_source_mass_kg":
            rdm_cad::schedules::solver_source_mass(&project.structure),
    }))
    .map_err(Into::into)
}

/// M21.35 — the nomenclature XLSX bytes (zip payload).
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn nomenclature_xlsx_bytes(project_json: &str) -> Result<Vec<u8>, JsValue> {
    let project: rdm_model::ProjectFile = serde_json::from_str(project_json)
        .map_err(|e| JsValue::from_str(&format!("bad project: {e}")))?;
    rdm_cad::schedules::nomenclature_xlsx(&project.structure).map_err(|e| JsValue::from_str(&e))
}

/// M21.36 — the paint / fire-protection schedule (`Am/V` per profile).
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn paint_schedule_rows(project_json: &str) -> Result<JsValue, JsValue> {
    let project: rdm_model::ProjectFile = serde_json::from_str(project_json)
        .map_err(|e| JsValue::from_str(&format!("bad project: {e}")))?;
    let rows = rdm_cad::schedules::paint_schedule(&project.structure)
        .map_err(|e| JsValue::from_str(&e))?;
    serde_wasm_bindgen::to_value(&rows).map_err(Into::into)
}

/// M21.37 — the weights by level + centre of gravity payload.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn weights_by_level_payload(project_json: &str) -> Result<JsValue, JsValue> {
    let project: rdm_model::ProjectFile = serde_json::from_str(project_json)
        .map_err(|e| JsValue::from_str(&format!("bad project: {e}")))?;
    let (rows, cog) = rdm_cad::schedules::weights_by_level(&project.structure)
        .map_err(|e| JsValue::from_str(&e))?;
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "levels": rows,
        "cog": cog,
    }))
    .map_err(Into::into)
}

/// M21.03 — parses one command-line coordinate (`@3,0,0`, `6<45`) and
/// resolves it against a base point; the command bar's engine call.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` with the typed parse error.
#[wasm_bindgen]
pub fn parse_command_coordinate(
    input: &str,
    base: &[f64],
    dir: &[f64],
) -> Result<JsValue, JsValue> {
    let point = rdm_cad::command_input::parse_coordinate(input)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    // R5-ratified: optional base-point offset array; a short/absent array
    // means no offset (origin), the documented default placement (rule 2).
    let base_point: [f64; 3] = [
        base.first().copied().unwrap_or(0.0),
        base.get(1).copied().unwrap_or(0.0),
        base.get(2).copied().unwrap_or(0.0),
    ];
    let running_dir: Option<[f64; 3]> = if dir.len() >= 3 {
        Some([dir[0], dir[1], dir[2]])
    } else {
        None
    };
    serde_wasm_bindgen::to_value(&point.resolve(base_point, running_dir)).map_err(Into::into)
}

/// M21.29 — the default shortcut map + conflict detection result.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` when the bindings conflict.
#[wasm_bindgen]
pub fn shortcut_conflicts(bindings_json: &str) -> Result<JsValue, JsValue> {
    let bindings: Vec<rdm_cad::studio_tools::ShortcutBinding> = serde_json::from_str(bindings_json)
        .map_err(|e| JsValue::from_str(&format!("bad bindings: {e}")))?;
    match rdm_cad::studio_tools::detect_shortcut_conflicts(&bindings) {
        Ok(()) => {
            serde_wasm_bindgen::to_value(&serde_json::json!({"ok": true})).map_err(Into::into)
        }
        Err(message) => serde_wasm_bindgen::to_value(&serde_json::json!({
            "ok": false,
            "conflict": message,
        }))
        .map_err(Into::into),
    }
}
