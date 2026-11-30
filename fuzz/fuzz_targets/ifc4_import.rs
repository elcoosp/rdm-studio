//! M17.08 — fuzz the IFC4 structural import (`rdm-cad::bim_interop`).

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = rdm_cad::import_ifc4_structural(text);
    }
});
