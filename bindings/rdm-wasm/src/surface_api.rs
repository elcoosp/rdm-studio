//! Surface (slab / wall) solve WASM facade (M18.02): thin
//! `#[wasm_bindgen]` wrapper over `rdm_api::shell::solve_surface_structure`
//! (M15 Part 2). The mesh + solve + Wood–Armer recovery pipeline lives in
//! `crates/rdm-api/src/shell.rs` and is native-testable there.

use wasm_bindgen::prelude::*;

use crate::SolveFault;
use rdm_api::ApiFaultKind;

/// Solves a surface (slab / wall) spec (strict SI JSON) and returns the
/// mesh, displacements, recovered plate forces, Wood–Armer moments and the
/// load-conservation telemetry (M15 Part 2).
///
/// # Errors
///
/// Returns a [`SolveFault`]-shaped `JsValue` on malformed payloads or
/// invalid models.
#[wasm_bindgen]
pub fn solve_surface_json(spec_json: &str) -> Result<JsValue, JsValue> {
    match rdm_api::shell::solve_surface_structure(spec_json) {
        Ok(report) => serde_wasm_bindgen::to_value(&report).map_err(Into::into),
        Err(message) => serde_wasm_bindgen::to_value(&SolveFault {
            kind: ApiFaultKind::Surface,
            message,
        })
        .map_err(Into::into),
    }
}
