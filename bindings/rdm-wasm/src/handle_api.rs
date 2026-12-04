//! M19.10 — the worker owns a `ProjectHandle`: parse once on the Rust
//! side of the boundary, edit through typed reversible patches, query
//! summaries / case solutions. No whole-project JSON crosses the boundary
//! after `open`: an edit sends a patch (~hundreds of bytes) and receives
//! the small [`ProjectSummary`] + [`PatchOutcome`] payloads (the < 2 KB
//! boundary-traffic budget, pinned by the worker test).
//!
//! Handles live in a process-wide registry (`handle_id` = slot). The
//! undo/redo history stays on the JS side (zundo stores the patches, the
//! worker replays `apply_patch` / the exact inverse).

use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use wasm_bindgen::prelude::*;

use rdm_api::handle::ProjectHandle;
use rdm_api::handle::ProjectSummary;

/// Registry slot map type.
type HandleMap = std::collections::BTreeMap<u32, ProjectHandle>;

/// Registry of open handles (single-threaded wasm runtime — a plain
/// `Mutex` suffices and keeps the exports static).
static HANDLES: Mutex<Option<HandleMap>> = Mutex::new(None);
static NEXT_HANDLE: AtomicU32 = AtomicU32::new(1);

fn with_registry<T>(f: impl FnOnce(&mut HandleMap) -> Result<T, JsValue>) -> Result<T, JsValue> {
    let mut guard = HANDLES
        .lock()
        // R5-ratified: PoisonError recovery — a poisoned mutex still yields its
        // inner handle map; the std idiom keeps the registry usable.
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let map = guard.get_or_insert_with(std::collections::BTreeMap::new);
    f(map)
}

fn handle_fault<T>(error: T) -> JsValue
where
    T: std::fmt::Display,
{
    let fault = rdm_api::ApiFault::new("invalid_model", error.to_string());
    // R5-ratified: serialization of a well-formed ApiFault cannot fail; the
    // fallback JsValue is unreachable defensive cover for the JS boundary.
    serde_wasm_bindgen::to_value(&fault).unwrap_or_else(|_| JsValue::from_str("fault"))
}

/// Opens a project (any schema version — v1/v2 migrate to v3 on load) and
/// returns `{ handleId, summary }`.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn handle_open(project_json: &str) -> Result<JsValue, JsValue> {
    let handle = ProjectHandle::open_json(project_json).map_err(|fault| {
        // R5-ratified: serialization of a well-formed ApiFault cannot fail (JS-boundary defensive cover).
        serde_wasm_bindgen::to_value(&fault).unwrap_or_else(|_| JsValue::from_str("fault"))
    })?;
    let summary = handle.summary();
    let id = NEXT_HANDLE.fetch_add(1, Ordering::Relaxed);
    with_registry(|map| {
        map.insert(id, handle);
        Ok(())
    })?;
    let payload = serde_json::json!({ "handleId": id, "summary": summary });
    serde_wasm_bindgen::to_value(&payload).map_err(Into::into)
}

/// Applies one typed reversible patch to an open handle. Returns the
/// [`PatchOutcome`] (applied patch, exact inverse, dirty kind, allocated
/// load id) plus the post-mutation canonical `model_hash` (`post_hash`) —
/// the undo history on the JS side stores `inverse`, the flight recorder
/// stores `(applied, dirty, post_hash)`.
///
/// The payload accepts BOTH the serde-tagged internal shape
/// (`{ "kind": "move_node", ... }`) and the store's externally-tagged
/// envelope (`{ "MoveNode": { ... } }`) — one owner of the coercion in
/// `rdm_api::recorder::coerce_store_patch_json`.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` when the patch is rejected (the
/// handle state is untouched — atomic apply, M19.09).
#[wasm_bindgen]
pub fn handle_apply_patch(handle_id: u32, patch_json: &str) -> Result<JsValue, JsValue> {
    let patch = rdm_api::recorder::coerce_store_patch_json(patch_json)
        .map_err(|fault| handle_fault(fault.message))?;
    let (outcome, post_hash) = with_registry(|map| {
        let handle = map
            .get_mut(&handle_id)
            .ok_or_else(|| handle_fault(format!("unknown handle {handle_id}")))?;
        let outcome = handle.apply_patch(patch).map_err(handle_fault)?;
        Ok((outcome, handle.model_hash().to_owned()))
    })?;
    outcome_with_post_hash(&outcome, post_hash)
}

/// Applies an inverse patch (undo path — same atomicity and cache rules).
/// The returned outcome carries the same `post_hash` extension as
/// [`handle_apply_patch`].
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` when the inverse is rejected.
#[wasm_bindgen]
pub fn handle_undo(handle_id: u32, inverse_json: &str) -> Result<JsValue, JsValue> {
    let inverse = rdm_api::recorder::coerce_store_patch_json(inverse_json)
        .map_err(|fault| handle_fault(fault.message))?;
    let (outcome, post_hash) = with_registry(|map| {
        let handle = map
            .get_mut(&handle_id)
            .ok_or_else(|| handle_fault(format!("unknown handle {handle_id}")))?;
        let outcome = handle.undo(inverse).map_err(handle_fault)?;
        Ok((outcome, handle.model_hash().to_owned()))
    })?;
    outcome_with_post_hash(&outcome, post_hash)
}

/// Serializes a [`rdm_api::patch::PatchOutcome`] with the `post_hash`
/// extension field merged in (the recorder's replay-assertion input —
/// computed by the same `ProjectHandle` that applied the patch).
fn outcome_with_post_hash(
    outcome: &rdm_api::patch::PatchOutcome,
    post_hash: String,
) -> Result<JsValue, JsValue> {
    let mut payload = serde_json::to_value(outcome)
        // R5-ratified: serialization of a well-formed PatchOutcome cannot
        // fail; the fallback is unreachable defensive cover.
        .unwrap_or_else(|_| serde_json::Value::Object(serde_json::Map::new()));
    if let serde_json::Value::Object(ref mut map) = payload {
        map.insert("post_hash".to_owned(), serde_json::Value::String(post_hash));
    }
    serde_wasm_bindgen::to_value(&payload).map_err(Into::into)
}

/// Small summary payload (counts, model hash, next ids) — the < 2 KB
/// query the UI polls after edits.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` for unknown handles.
#[wasm_bindgen]
pub fn handle_query_summary(handle_id: u32) -> Result<JsValue, JsValue> {
    let summary: ProjectSummary = with_registry(|map| {
        let handle = map
            .get(&handle_id)
            .ok_or_else(|| handle_fault(format!("unknown handle {handle_id}")))?;
        Ok(handle.summary())
    })?;
    serde_wasm_bindgen::to_value(&summary).map_err(Into::into)
}

/// Solution of one elementary case from the content-addressed cache
/// (M19.15) — full case payload (large on big models: this is a *query*,
/// the < 2 KB budget applies to edits).
///
/// `case_code` is one of `G | Q | W | S | Acc` (the elementary codes).
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on unknown handles / cases / solves.
#[wasm_bindgen]
pub fn handle_query_case(handle_id: u32, case_code: &str) -> Result<JsValue, JsValue> {
    let case = rdm_model::LoadCase::from_code(case_code)
        .ok_or_else(|| handle_fault(format!("unknown elementary case code {case_code}")))?;
    let solution = with_registry(|map| {
        let handle = map
            .get_mut(&handle_id)
            .ok_or_else(|| handle_fault(format!("unknown handle {handle_id}")))?;
        handle.query_case_solution(case).map_err(|fault| {
            // R5-ratified: serialization of a well-formed ApiFault cannot fail (JS-boundary defensive cover).
            serde_wasm_bindgen::to_value(&fault).unwrap_or_else(|_| JsValue::from_str("fault"))
        })
    })?;
    serde_wasm_bindgen::to_value(&*solution).map_err(Into::into)
}

/// Cache counters (`k_assemblies`, `factorizations`, `solves`,
/// `cache_hits`) — the M19.12 counter-test evidence over the boundary.
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` for unknown handles.
#[wasm_bindgen]
pub fn handle_query_stats(handle_id: u32) -> Result<JsValue, JsValue> {
    let stats = with_registry(|map| {
        let handle = map
            .get(&handle_id)
            .ok_or_else(|| handle_fault(format!("unknown handle {handle_id}")))?;
        Ok(handle.stats())
    })?;
    serde_wasm_bindgen::to_value(&stats).map_err(Into::into)
}

/// The M19.16 result stamp (`solver_version`, `pack_hashes`,
/// `model_hash`).
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` for unknown handles.
#[wasm_bindgen]
pub fn handle_query_repro_stamp(handle_id: u32) -> Result<JsValue, JsValue> {
    let stamp = with_registry(|map| {
        let handle = map
            .get(&handle_id)
            .ok_or_else(|| handle_fault(format!("unknown handle {handle_id}")))?;
        Ok(handle.repro_stamp())
    })?;
    serde_wasm_bindgen::to_value(&stamp).map_err(Into::into)
}

/// Exports the current project JSON (save path — the only whole-project
/// payload and it is caller-initiated).
///
/// # Errors
///
/// Returns a fault-shaped `JsValue` on unknown handles.
#[wasm_bindgen]
pub fn handle_export_json(handle_id: u32) -> Result<String, JsValue> {
    with_registry(|map| -> Result<String, JsValue> {
        let handle = map
            .get(&handle_id)
            .ok_or_else(|| handle_fault(format!("unknown handle {handle_id}")))?;
        handle.export_json().map_err(|fault| {
            // R5-ratified: serialization of a well-formed ApiFault cannot fail (JS-boundary defensive cover).
            serde_wasm_bindgen::to_value(&fault).unwrap_or_else(|_| JsValue::from_str("fault"))
        })
    })
}

/// Closes a handle (drops the parsed model + caches).
#[wasm_bindgen]
pub fn handle_close(handle_id: u32) {
    with_registry(|map| {
        map.remove(&handle_id);
        Ok(())
    })
    .ok();
}
