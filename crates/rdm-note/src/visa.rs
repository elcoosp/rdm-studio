//! M20.16 — the checker visa: a local Ed25519 signature over the note
//! identity (reference + indice + model hash + content digest). Keys are
//! derived from a 32-byte seed supplied by the caller (OS entropy on
//! desktop, `crypto.getRandomValues` in the web app), so the crate needs
//! no RNG and stays wasm-clean. A tampered note verifies as
//! « visa invalide ».

use ed25519_dalek::{
    SECRET_KEY_LENGTH, SIGNATURE_LENGTH, Signature, Signer, Verifier, VerifyingKey,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;

use crate::{NoteError, NoteResult};

/// The signed note identity — exactly what the visa covers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VisaPayload {
    /// Note reference (`BET-2026-0142-NA`).
    pub reference: String,
    /// Revision indice (`B`).
    pub indice: String,
    /// Frozen model hash of the index.
    pub model_hash: String,
    /// SHA-256 of the rendered document bytes (docx or pdf).
    pub content_hash: String,
    /// The checker identity (verificateur).
    pub checker: String,
    /// ISO-8601 signing date.
    pub date: String,
}

impl VisaPayload {
    /// The canonical byte string that gets signed (key-order-stable).
    #[must_use]
    pub fn message_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::new();
        for field in [
            &self.reference,
            &self.indice,
            &self.model_hash,
            &self.content_hash,
            &self.checker,
            &self.date,
        ] {
            bytes.extend_from_slice(field.as_bytes());
            bytes.push(0x1f); // unit separator
        }
        bytes
    }
}

/// A signed visa: payload + Ed25519 signature + public key.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Visa {
    /// The signed payload.
    pub payload: VisaPayload,
    /// 64-byte compact Ed25519 signature (hex).
    pub signature_hex: String,
    /// 32-byte public key (hex) for third-party verification.
    pub public_key_hex: String,
}

/// Derives a signing keypair from a 32-byte seed and returns the
/// (public, secret) hex pair — the secret stays in the vault, only the
/// public key ships with the note.
#[must_use]
pub fn keypair_from_seed(seed: &[u8; 32]) -> (String, String) {
    let signing = ed25519_dalek::SigningKey::from_bytes(seed);
    let public = signing.verifying_key();
    let public_hex = hex_encode(&public.to_bytes());
    let secret_hex = hex_encode(seed.as_ref());
    (public_hex, secret_hex)
}

/// Signs a payload with the seed-derived key (RFC 8032 — deterministic,
/// no RNG needed at signing time).
#[must_use]
pub fn sign(payload: &VisaPayload, seed: &[u8; 32]) -> Visa {
    let signing = ed25519_dalek::SigningKey::from_bytes(seed);
    let signature = signing.sign(&payload.message_bytes());
    Visa {
        payload: payload.clone(),
        signature_hex: hex_encode(&signature.to_bytes()),
        public_key_hex: hex_encode(&signing.verifying_key().to_bytes()),
    }
}

/// Verifies a visa against the document content hash. `Ok(())` means the
/// note is intact; anything else renders « visa invalide ».
///
/// # Errors
///
/// [`NoteError::InvalidVisa`] on malformed signature/key or a mismatch —
/// tampered reference, indice, model hash or document bytes.
pub fn verify(visa: &Visa, content_hash: &str) -> NoteResult<()> {
    if visa.payload.content_hash != content_hash {
        return Err(NoteError::InvalidVisa);
    }
    let public_bytes = hex_decode(&visa.public_key_hex).ok_or(NoteError::InvalidVisa)?;
    let public_key = VerifyingKey::from_bytes(
        public_bytes
            .as_slice()
            .try_into()
            .map_err(|_| NoteError::InvalidVisa)?,
    )
    .map_err(|_| NoteError::InvalidVisa)?;
    let signature_bytes = hex_decode(&visa.signature_hex).ok_or(NoteError::InvalidVisa)?;
    if signature_bytes.len() != SIGNATURE_LENGTH {
        return Err(NoteError::InvalidVisa);
    }
    let mut compact = [0u8; SIGNATURE_LENGTH];
    compact.copy_from_slice(&signature_bytes);
    let signature = Signature::from_bytes(&compact);
    public_key
        .verify(&visa.payload.message_bytes(), &signature)
        .map_err(|_| NoteError::InvalidVisa)
}

/// SHA-256 hex of arbitrary document bytes (the content hash the visa covers).
#[must_use]
pub fn content_hash(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex_encode(&hasher.finalize())
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

fn hex_decode(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok())
        .collect()
}

/// Compile-time guard that the wire types keep their byte lengths.
const _: () = {
    assert!(SECRET_KEY_LENGTH == 32);
};

#[cfg(test)]
mod tests {
    use super::*;

    fn payload(content: &str) -> VisaPayload {
        VisaPayload {
            reference: "BET-2026-0142-NA".to_owned(),
            indice: "B".to_owned(),
            model_hash: "f17e".to_owned(),
            content_hash: content_hash(content.as_bytes()),
            checker: "A. Diallo".to_owned(),
            date: "2026-12-01".to_owned(),
        }
    }

    /// M20.16: sign → verify round-trips on an intact note.
    #[test]
    fn sign_and_verify_round_trip() {
        let seed = [42u8; 32];
        let (public_hex, secret_hex) = keypair_from_seed(&seed);
        let visa = sign(&payload("note-bytes-v1"), &seed);
        assert_eq!(visa.public_key_hex, public_hex);
        assert_eq!(hex_decode(&secret_hex).as_deref(), Some(&[42u8; 32][..]));
        assert_eq!(visa.signature_hex.len(), SIGNATURE_LENGTH * 2);
        verify(&visa, &content_hash(b"note-bytes-v1")).expect("intact note verifies");
    }

    /// M20.16 DoD: a tampered note shows « visa invalide ».
    #[test]
    fn tampered_note_shows_visa_invalide() {
        let seed = [7u8; 32];
        let visa = sign(&payload("note-bytes-v1"), &seed);
        // Document bytes edited after signing.
        let err = verify(&visa, &content_hash(b"note-bytes-v2-tampered"))
            .expect_err("tampered document must fail");
        assert_eq!(err.to_string(), "visa invalide");
        // Reference edited after signing.
        let mut tampered = visa.clone();
        tampered.payload.reference = "BET-2026-9999".to_owned();
        assert!(verify(&tampered, &content_hash(b"note-bytes-v1")).is_err());
        // Wrong key.
        let mut wrong_key = visa.clone();
        wrong_key.public_key_hex = keypair_from_seed(&[9u8; 32]).0;
        assert!(verify(&wrong_key, &content_hash(b"note-bytes-v1")).is_err());
    }

    /// Malformed signatures are rejected as invalid visas (no panics).
    #[test]
    fn malformed_visa_is_rejected_without_panic() {
        let seed = [3u8; 32];
        let mut visa = sign(&payload("x"), &seed);
        visa.signature_hex = "zz".to_owned();
        assert!(verify(&visa, &content_hash(b"x")).is_err());
        visa.signature_hex = "abcd".to_owned();
        assert!(verify(&visa, &content_hash(b"x")).is_err());
    }

    /// Payload serialization is stable (the visa rides in the document).
    #[test]
    fn payload_serde_round_trip() {
        let p = payload("x");
        let json = serde_json::to_string(&p).expect("payload serializes");
        let back: VisaPayload = serde_json::from_str(&json).expect("payload deserializes");
        assert_eq!(p.message_bytes(), back.message_bytes());
    }
}
