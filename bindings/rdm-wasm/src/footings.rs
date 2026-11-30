//! Footing design WASM facade (M18.02): thin `#[wasm_bindgen]` wrapper
//! over `rdm_api::footing` — the reactions-table → EC2/EC7 pad/strip
//! design glue (M16.19–M16.20). The pure logic lives in
//! `crates/rdm-api/src/footing.rs` and is native-testable there.

use wasm_bindgen::prelude::*;

/// Designs one footing from a reactions table (M16.19–M16.20 facade).
///
/// # Errors
///
/// Returns a `JsError` carrying the mapping / design error message.
#[wasm_bindgen]
pub fn design_footing(reactions_json: &str, options_json: &str) -> Result<JsValue, JsError> {
    let design = rdm_api::footing::design_footing_from_reactions(reactions_json, options_json)
        .map_err(|m| JsError::new(&m))?;
    serde_wasm_bindgen::to_value(&design).map_err(Into::into)
}
