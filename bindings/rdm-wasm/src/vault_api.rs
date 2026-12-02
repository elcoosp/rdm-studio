//! `.rdmx` vault WASM facade (M18.20/M18.23): thin `#[wasm_bindgen]`
//! wrappers over `rdm-vault` so the **web build opens and saves the same
//! encrypted containers as the desktop shell** — byte-identical files on
//! both transports. Zero panics: every failure surfaces as a
//! `VaultFault { kind, message }`.

use wasm_bindgen::prelude::*;

/// Vault fault shape (mirrors the `SolveFault` wire contract).
#[derive(serde::Serialize)]
pub struct VaultFault {
    /// Machine kind (`truncated` | `bad_magic` | `unsupported_version` |
    /// `authentication` | `truncated_payload` | `kdf` | `compression` |
    /// `entropy`).
    pub kind: String,
    /// Pedagogical message.
    pub message: String,
}

fn vault_fault(error: &rdm_vault::VaultError) -> JsValue {
    let kind = match error {
        rdm_vault::VaultError::Truncated { .. } => "truncated",
        rdm_vault::VaultError::BadMagic => "bad_magic",
        rdm_vault::VaultError::UnsupportedVersion(_) => "unsupported_version",
        rdm_vault::VaultError::Authentication => "authentication",
        rdm_vault::VaultError::TruncatedPayload => "truncated_payload",
        rdm_vault::VaultError::Kdf(_) => "kdf",
        rdm_vault::VaultError::Compression(_) => "compression",
        rdm_vault::VaultError::Entropy(_) => "entropy",
    };
    serde_wasm_bindgen::to_value(&VaultFault {
        kind: kind.to_owned(),
        message: error.to_string(),
    })
    // R5-ratified: serialization of a well-formed VaultFault cannot fail; the
    // fallback JsValue is unreachable defensive cover for the JS boundary.
    .unwrap_or_else(|_| JsValue::from_str("vault fault serialization failed"))
}

/// Encrypts a `.rdm` project into an `.rdmx` container (random salt +
/// nonce, default Argon2id parameters, DEFLATE payload). The passphrase
/// travels as a UTF-8 JS string.
///
/// # Errors
///
/// Returns a [`VaultFault`]-shaped `JsValue` on entropy/KDF failure.
#[wasm_bindgen]
pub fn vault_seal(passphrase: &str, project_rdm_json: &str) -> Result<Vec<u8>, JsValue> {
    rdm_vault::seal(passphrase.as_bytes(), project_rdm_json.as_bytes()).map_err(|e| vault_fault(&e))
}

/// Encrypts with explicit parameters + a compression choice — the
/// autosave path pins lighter Argon2id parameters (M18.23).
///
/// # Errors
///
/// Returns a [`VaultFault`]-shaped `JsValue` on entropy/KDF failure.
#[wasm_bindgen]
pub fn vault_seal_with_params(
    passphrase: &str,
    project_rdm_json: &str,
    memory_kib: u32,
    iterations: u32,
    parallelism: u32,
    compress: bool,
) -> Result<Vec<u8>, JsValue> {
    rdm_vault::seal_with_params(
        passphrase.as_bytes(),
        project_rdm_json.as_bytes(),
        rdm_vault::KdfParams {
            memory_kib,
            iterations,
            parallelism,
        },
        compress,
    )
    .map_err(|e| vault_fault(&e))
}

/// Decrypts an `.rdmx` container back to the `.rdm` project JSON. A wrong
/// passphrase or any tampered byte fails closed (`authentication`).
///
/// # Errors
///
/// Returns a [`VaultFault`]-shaped `JsValue` (fail closed, no partial
/// plaintext).
#[wasm_bindgen]
pub fn vault_open(passphrase: &str, container: &[u8]) -> Result<String, JsValue> {
    let plaintext =
        rdm_vault::open(passphrase.as_bytes(), container).map_err(|e| vault_fault(&e))?;
    String::from_utf8(plaintext).map_err(|e| {
        vault_fault(&rdm_vault::VaultError::Compression(format!(
            "decrypted payload is not UTF-8: {e}"
        )))
    })
}

/// Reads the container header without decrypting (the "encrypted" badge
/// and the recovery dialog read version + KDF cost first).
///
/// # Errors
///
/// Returns a [`VaultFault`]-shaped `JsValue` on a malformed container.
#[wasm_bindgen]
pub fn vault_header(container: &[u8]) -> Result<JsValue, JsValue> {
    let header = rdm_vault::read_header(container).map_err(|e| vault_fault(&e))?;
    serde_wasm_bindgen::to_value(&serde_json::json!({
        "version": header.version,
        "memory_kib": header.memory_kib,
        "iterations": header.iterations,
        "parallelism": header.parallelism,
        "deflated": header.is_deflated(),
    }))
    .map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wasm_bindgen_test::*;

    #[wasm_bindgen_test]
    fn seal_open_roundtrip() {
        let container = vault_seal("pass", "{\"version\":2}").expect("seal");
        assert_eq!(&container[0..4], b"RDMX");
        let plain = vault_open("pass", &container).expect("open");
        assert_eq!(plain, "{\"version\":2}");
    }

    #[wasm_bindgen_test]
    fn wrong_passphrase_fails_closed() {
        let container = vault_seal("right", "{}").expect("seal");
        let fault = vault_open("wrong", &container).expect_err("must fail closed");
        // R5-ratified: test-only JsValue string extraction; absent → empty
        // string feeds the assertion message below, not runtime physics.
        let text = fault.as_string().unwrap_or_default();
        assert!(text.contains("authentication"), "fault text: {text}");
    }

    #[wasm_bindgen_test]
    fn header_reads_kdf_cost() {
        let container = vault_seal("p", "{}").expect("seal");
        let header = vault_header(&container).expect("header");
        // R5-ratified: test-only JsValue string extraction; absent → empty
        // string feeds the assertion message below, not runtime physics.
        let text = header.as_string().unwrap_or_default();
        assert!(text.contains("\"memory_kib\""), "header json: {text}");
    }
}
