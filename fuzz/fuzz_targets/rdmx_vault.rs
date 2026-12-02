//! Medium fuzz gap: exercise the rdm-vault container header parser and the
//! AEAD open/decrypt path on arbitrary bytes. Any panic or hang is a crash.
//! The untrusted-KDF ceiling inside `open` bounds the Argon2id cost so random
//! inputs fail fast at header parsing or the KDF guard.

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // Header parsing must never panic on arbitrary bytes.
    let _ = rdm_vault::VaultHeader::parse(data);
    // Decrypt/open must return a typed error (never panic) on hostile input.
    let _ = rdm_vault::open(b"fuzz-passphrase", data);
});