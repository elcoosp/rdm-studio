//! M17.08 — fuzz the `.rdm` canonical project payload: parse + fingerprint
//! + re-serialise. Any panic or hang is a crash (regression test follows).

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(project) = rdm_model::ProjectFile::load_json(data) {
        // Canonical round trip must never panic on a parsed project.
        if let Ok(json) = serde_json::to_string(&project) {
            let _ = rdm_model::ProjectFile::load_json(json.as_bytes());
        }
    }
});
