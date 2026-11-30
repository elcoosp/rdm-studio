//! FX-CRYPTO-VECTORS known-answer generator (M18.19).
//!
//! Prints the pinned RDMX1 ciphertext hex for `crates/rdm-vault/src/lib.rs`
//! (`vectors_kat::RDMX1_CIPHERTEXT_HEX`). Deterministic: fixed salt +
//! nonce + KDF parameters, so re-running only changes output when the
//! format intentionally changes.

use rdm_vault::seal_with_entropy;
use rdm_vault::vectors;

fn main() {
    let container = seal_with_entropy(
        vectors::KAT_PASSPHRASE,
        vectors::KAT_PLAINTEXT,
        vectors::KAT_PARAMS,
        false,
        &vectors::KAT_SALT,
        &vectors::KAT_NONCE,
    )
    .expect("deterministic seal must not fail");
    let header = rdm_vault::read_header(&container).expect("header");
    let body = &container[rdm_vault::HEADER_LEN..];
    println!("RDMX1_HEADER_LEN={}", rdm_vault::HEADER_LEN);
    println!("RDMX1_VERSION={}", header.version);
    println!("RDMX1_MEMORY_KIB={}", header.memory_kib);
    println!("RDMX1_ITERATIONS={}", header.iterations);
    println!("RDMX1_PARALLELISM={}", header.parallelism);
    println!("RDMX1_CIPHERTEXT_HEX={}", to_hex(body));
    println!("RDMX1_CIPHERTEXT_BYTES={}", body.len());
}

/// Lowercase hex without a dependency (the bin cannot see dev-deps).
fn to_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0x0F) as usize] as char);
    }
    out
}
