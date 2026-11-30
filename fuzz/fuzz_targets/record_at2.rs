//! M17.08 — fuzz the PEER AT2 strong-motion record parser (`rdm-dyn`).

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    if let Ok(text) = std::str::from_utf8(data) {
        let _ = rdm_dyn::record::parse_peer_at2(text);
    }
});
