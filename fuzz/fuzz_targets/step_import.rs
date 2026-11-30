//! M17.08 — fuzz the STEP import pipeline (`rdm-cad`).

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let _ = rdm_cad::import_cad(data, "fuzz.step");
});
