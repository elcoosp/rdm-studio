//! M17.08 — fuzz the share payload path: the `.rdmshare` blob wraps a
//! canonical project JSON, so the boundary is `load_json` + the
//! structure-level fingerprint used when restoring a shared view.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(project) = rdm_model::ProjectFile::load_json(data) {
        let _ = project.fingerprint();
    }
});
