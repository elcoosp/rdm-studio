//! The `.rdmrec` flight-recorder bridge (M24): three thin wasm exports
//! over `rdm_api::recorder` — encode, decode and determinism-verify — so
//! both the worker telemetry hooks and the Studio Replay tab stay on the
//! exact same Rust implementation the desktop shell calls.
//!
//! Binary payloads cross the boundary as [`js_sys::Uint8Array`] (encode)
//! and `&[u8]` (decode / verify); session payloads ride JSON strings.

use wasm_bindgen::prelude::*;

use rdm_api::recorder::{
    RecordingSession, decode_recording, encode_recording, scrub_recording,
    verify_recording_determinism,
};

/// Faults a Rust error into the structured `SolveFault`-shaped `JsValue`.
fn recorder_fault(message: impl std::fmt::Display) -> JsValue {
    let fault = rdm_api::ApiFault::new("invalid_payload", message.to_string());
    // R5-ratified: serialization of a well-formed ApiFault cannot fail; the
    // fallback JsValue is unreachable defensive cover for the JS boundary.
    serde_wasm_bindgen::to_value(&fault).unwrap_or_else(|_| JsValue::from_str("fault"))
}

/// Encodes one recording session JSON into the binary `.rdmrec` container.
///
/// `scrub` runs the PII scrubber first (project/group/level labels redacted
/// + log paths sanitized); `strip_geometry` additionally zeroes node
/// coordinates, load magnitudes, surface polygons, spring stiffnesses and
/// settlements (automatic background beta telemetry). The payload is
/// DEFLATE-compressed.
///
/// # Errors
///
/// Returns a [`JsValue`] fault when the session JSON is malformed or the
/// plaintext exceeds the 16 MiB guard.
#[wasm_bindgen]
pub fn recorder_encode_rdmrec(
    session_json: &str,
    scrub: bool,
    strip_geometry: bool,
) -> Result<js_sys::Uint8Array, JsValue> {
    let mut session: RecordingSession = serde_json::from_str(session_json)
        .map_err(|e| recorder_fault(format!("invalid session payload: {e}")))?;
    if scrub {
        session = scrub_recording(&session, strip_geometry)
            .map_err(|fault| recorder_fault(fault.message))?;
    }
    let bytes = encode_recording(&session, true).map_err(|fault| recorder_fault(fault.message))?;
    Ok(js_sys::Uint8Array::from(bytes.as_slice()))
}

/// Decodes a `.rdmrec` container back into the recording session JSON
/// (fail-closed: magic, version, header length, zip-bomb guard and SHA-256
/// digest are verified before the payload reaches the JSON parser).
///
/// # Errors
///
/// Returns a [`JsValue`] fault on every malformed or tampered container.
#[wasm_bindgen]
pub fn recorder_decode_rdmrec(bytes: &[u8]) -> Result<String, JsValue> {
    let session = decode_recording(bytes).map_err(|fault| recorder_fault(fault.message))?;
    serde_json::to_string(&session)
        .map_err(|e| recorder_fault(format!("session serialization failed: {e}")))
}

/// Verifies the deterministic replay of a `.rdmrec` container and returns
/// the [`rdm_api::recorder::ReplayAuditReport`] JSON (total frames,
/// patches replayed, keyframes loaded, deterministic flag, first
/// divergence frame).
///
/// # Errors
///
/// Returns a [`JsValue`] fault on malformed containers; a non-deterministic
/// replay is a report, not a fault.
#[wasm_bindgen]
pub fn recorder_verify_determinism(bytes: &[u8]) -> Result<String, JsValue> {
    let session = decode_recording(bytes).map_err(|fault| recorder_fault(fault.message))?;
    let report =
        verify_recording_determinism(&session).map_err(|fault| recorder_fault(fault.message))?;
    serde_json::to_string(&report)
        .map_err(|e| recorder_fault(format!("report serialization failed: {e}")))
}

/// Helper kept for the desktop shell parity tests: the encoded container
/// always starts with the `RDMR` magic (exposed so a JS-side sanity check
/// never needs its own byte constants).
///
/// # Errors
///
/// Returns a [`JsValue`] fault when the input is not a `Uint8Array`.
#[wasm_bindgen]
pub fn recorder_magic_bytes() -> Result<js_sys::Uint8Array, JsValue> {
    let magic = rdm_api::recorder::RDMREC_MAGIC;
    Ok(js_sys::Uint8Array::from(magic.as_slice()))
}

/// True when the passed value is a `Uint8Array` whose first four bytes are
/// the `RDMR` magic (the serverless relay performs the same check before
/// uploading to R2 — this export keeps one owner of the constant).
///
/// # Errors
///
/// Never fails; returns the boolean as the `Ok` value.
#[wasm_bindgen]
pub fn recorder_looks_like_rdmrec(value: &JsValue) -> Result<bool, JsValue> {
    let Some(array) = value.dyn_ref::<js_sys::Uint8Array>() else {
        return Ok(false);
    };
    let magic = rdm_api::recorder::RDMREC_MAGIC;
    let head = array.subarray(0, 4).to_vec();
    if head.len() < magic.len() {
        return Ok(false);
    }
    for (index, byte) in magic.iter().enumerate() {
        if head[index] != *byte {
            return Ok(false);
        }
    }
    Ok(true)
}
