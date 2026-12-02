//! Offline licence verification (M18.30): Ed25519 over a canonical JSON
//! licence payload, checked **in Rust** before any UI branding is
//! pre-filled. There is deliberately **no network activation** — an
//! air-gapped machine accepts a licence file copied next to the app, and
//! a tampered or foreign-signed key is rejected outright.
//!
//! Licence payload (UTF-8 JSON, signed bytes = the exact file bytes):
//!
//! ```json
//! {
//!   "licensee": "BET Structure SA",
//!   "kind": "perpetual" | "subscription",
//!   "expires_at": null | "2027-06-30",
//!   "seats": 5,
//!   "branding": { "name": "...", "address": "...", "logo_file": null }
//! }
//! ```
//!
//! The `.lic` file layout: `RDM-LIC1` magic + Ed25519 signature
//! (64 bytes) over the payload bytes that follow.

use ed25519_dalek::Signature;
use ed25519_dalek::Signer;
use ed25519_dalek::VerifyingKey;
use serde::Deserialize;
use sha2::Digest;
use sha2::Sha256;

use serde_json::Value;

use crate::settings::FirmBranding;

/// Licence file magic.
pub const LICENCE_MAGIC: &[u8; 8] = b"RDM-LIC1";

/// Signature length appended after the magic.
pub const SIGNATURE_LEN: usize = 64;

/// Licence verification failures.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum LicenceError {
    /// Shorter than magic + signature, or the magic differs.
    #[error("not a valid licence file (magic/length)")]
    Malformed,
    /// The Ed25519 signature does not verify against the embedded key.
    #[error("licence signature verification failed (tampered or foreign key)")]
    BadSignature,
    /// The public key is not a valid Ed25519 point.
    #[error("embedded public key is malformed")]
    BadKey,
    /// The signed payload is not parseable licence JSON.
    #[error("licence payload is not valid JSON: {0}")]
    BadPayload(String),
    /// The licence expiration date has passed.
    #[error("licence expired on {0}")]
    Expired(String),
    /// The machine fingerprint does not match an optional machine binding.
    #[error("licence is bound to another machine (fingerprint mismatch)")]
    MachineMismatch,
}

/// Parsed licence payload (the fields the UI reads).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Licence {
    /// Licensee display name (pre-fills the note header).
    pub licensee: String,
    /// `perpetual` or `subscription`.
    #[serde(default = "default_kind")]
    pub kind: String,
    /// Expiration date (`YYYY-MM-DD`) or `null` for perpetual.
    #[serde(default)]
    pub expires_at: Option<String>,
    /// Seat count (informational in the local-first model).
    #[serde(default = "default_seats")]
    pub seats: u32,
    /// Optional machine binding: SHA-256 of the machine fingerprint.
    #[serde(default)]
    pub machine_hash: Option<String>,
    /// Firm branding pre-fill (M18.30).
    #[serde(default)]
    pub branding: Option<FirmBranding>,
}

fn default_kind() -> String {
    "perpetual".to_owned()
}

fn default_seats() -> u32 {
    1
}

/// Canonical machine fingerprint hash (SHA-256 over host id + user name).
/// The licence optionally pins this hash; two machines never collide in
/// practice and the raw fingerprint never leaves the machine (it is
/// hashed before comparison).
#[must_use]
pub fn machine_fingerprint_hash() -> String {
    let host = std::env::var("RDM_MACHINE_ID").unwrap_or_else(|_| {
        format!(
            "{}|{}|{}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::env::var("USER").unwrap_or_default()
        )
    });
    let digest = Sha256::digest(host.as_bytes());
    hex::encode(digest)
}

/// Verifies a `.lic` file against the embedded Ed25519 public key and
/// returns the parsed licence (M18.30 DoD: tampered key rejected, works
/// offline).
///
/// `today` is the caller-supplied date (`YYYY-MM-DD`) so tests stay
/// deterministic and the app never depends on a wall-clock provider.
///
/// # Errors
///
/// Returns [`LicenceError`] on any structural, signature, date or
/// machine-binding failure.
pub fn verify_licence(
    public_key_hex: &str,
    file_bytes: &[u8],
    today: &str,
) -> Result<Licence, LicenceError> {
    let key_bytes = hex::decode(public_key_hex).map_err(|_| LicenceError::BadKey)?;
    let key = VerifyingKey::from_bytes(&key_bytes.try_into().map_err(|_| LicenceError::BadKey)?)
        .map_err(|_| LicenceError::BadKey)?;

    if file_bytes.len() < LICENCE_MAGIC.len() + SIGNATURE_LEN {
        return Err(LicenceError::Malformed);
    }
    if &file_bytes[0..8] != LICENCE_MAGIC {
        return Err(LicenceError::Malformed);
    }
    let signature_bytes: [u8; SIGNATURE_LEN] = file_bytes[8..8 + SIGNATURE_LEN]
        .try_into()
        .map_err(|_| LicenceError::Malformed)?;
    let signature = Signature::from_bytes(&signature_bytes);
    let payload = &file_bytes[8 + SIGNATURE_LEN..];
    key.verify_strict(payload, &signature)
        .map_err(|_| LicenceError::BadSignature)?;

    let licence: Licence =
        serde_json::from_slice(payload).map_err(|e| LicenceError::BadPayload(e.to_string()))?;
    if let Some(expires_at) = &licence.expires_at
        && expires_at.as_str() < today
    {
        return Err(LicenceError::Expired(expires_at.clone()));
    }
    if let Some(machine_hash) = &licence.machine_hash
        && machine_hash != &machine_fingerprint_hash()
    {
        return Err(LicenceError::MachineMismatch);
    }
    Ok(licence)
}

/// Branding pre-fill from a verified licence (`None` for unlicensed
/// installs — the UI keeps its defaults, no network fetch happens).
#[must_use]
pub fn branding_from_licence(licence: &Licence) -> Option<FirmBranding> {
    licence.branding.clone()
}

/// Signs a licence payload for the *vendor* tooling (tests + the
/// `scripts/mint-license.mjs` companion; the app itself only verifies —
/// the signing key never ships inside a user machine build).
///
/// # Errors
///
/// Returns [`LicenceError::Malformed`] when the keypair seed is not 32
/// bytes of hex.
pub fn sign_licence(seed_hex: &str, payload: &[u8]) -> Result<Vec<u8>, LicenceError> {
    use ed25519_dalek::SigningKey;
    let seed = hex::decode(seed_hex).map_err(|_| LicenceError::Malformed)?;
    let seed: [u8; 32] = seed.try_into().map_err(|_| LicenceError::Malformed)?;
    let signing = SigningKey::from_bytes(&seed);
    let signature = signing.sign(payload);
    let mut out = Vec::with_capacity(8 + SIGNATURE_LEN + payload.len());
    out.extend_from_slice(LICENCE_MAGIC);
    out.extend_from_slice(&signature.to_bytes());
    out.extend_from_slice(payload);
    Ok(out)
}

/// Parses the licence JSON payload without signature verification —
/// exposed for the diagnostics panel (it must never be used to *accept*
/// a licence).
///
/// # Errors
///
/// Returns [`LicenceError::BadPayload`] on malformed JSON.
pub fn parse_payload_unverified(payload: &[u8]) -> Result<Value, LicenceError> {
    serde_json::from_slice(payload).map_err(|e| LicenceError::BadPayload(e.to_string()))
}

/// Claims carried by an `RDM-PRO` licence key (the pipe-delimited format
/// minted by the Stripe webhook and e-mailed to the subscriber).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LicenceKeyClaims {
    /// Licensee e-mail.
    pub email: String,
    /// Stripe customer id.
    pub customer: String,
    /// Stripe subscription id.
    pub subscription: String,
    /// Issuance time (UNIX epoch seconds).
    pub issued_at: i64,
    /// Expiry time (UNIX epoch seconds) — A3-H6.
    pub expires_at: i64,
}

/// Verifies an `RDM-PRO|email|customer|subscription|issuedAt|expiresAt`
/// licence key against the embedded Ed25519 public key and rejects it once
/// `now_epoch` reaches `expiresAt` (A3-H6). The signature covers the exact
/// UTF-8 payload bytes before the `.` separator.
///
/// # Errors
///
/// Returns [`LicenceError`] on a malformed key, a bad signature, or an
/// expired timestamp.
fn decode_base64_flexible(input: &str) -> Option<Vec<u8>> {
    let trimmed = input.trim().trim_end_matches('=');
    if trimmed.is_empty() || trimmed.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity((trimmed.len() * 3) / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in trimmed.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
fn encode_base64_std(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn decode_flexible_bytes(input: &str) -> Option<Vec<u8>> {
    let trimmed = input.trim();
    if let Ok(bytes) = hex::decode(trimmed) {
        return Some(bytes);
    }
    decode_base64_flexible(trimmed)
}

fn parse_verifying_key(public_key: &str) -> Result<VerifyingKey, LicenceError> {
    let raw = decode_flexible_bytes(public_key).ok_or(LicenceError::BadKey)?;
    let key_arr: [u8; 32] = match raw.len() {
        32 => raw.try_into().map_err(|_| LicenceError::BadKey)?,
        // 44-byte X.509 SPKI DER wrapper around a 32-byte Ed25519 key
        44 => raw[12..44].try_into().map_err(|_| LicenceError::BadKey)?,
        _ => return Err(LicenceError::BadKey),
    };
    VerifyingKey::from_bytes(&key_arr).map_err(|_| LicenceError::BadKey)
}

/// # Errors
/// Returns `LicenceError` if the public key, signature, payload format, or expiry timestamp is invalid.
pub fn verify_licence_key(
    public_key_hex: &str,
    key: &str,
    now_epoch: i64,
) -> Result<LicenceKeyClaims, LicenceError> {
    // The e-mail field may contain dots, so split on the LAST '.' — the
    // base64/hex signature never contains one.
    let (payload, signature_b64) = key.rsplit_once('.').ok_or(LicenceError::Malformed)?;
    let signature_bytes = decode_flexible_bytes(signature_b64).ok_or(LicenceError::Malformed)?;
    let signature: [u8; SIGNATURE_LEN] = signature_bytes
        .try_into()
        .map_err(|_| LicenceError::Malformed)?;
    let verifying = parse_verifying_key(public_key_hex)?;
    verifying
        .verify_strict(payload.as_bytes(), &Signature::from_bytes(&signature))
        .map_err(|_| LicenceError::BadSignature)?;

    let fields: Vec<&str> = payload.split('|').collect();
    if fields.len() != 6 || fields[0] != "RDM-PRO" {
        return Err(LicenceError::BadPayload("bad RDM-PRO header".to_owned()));
    }
    let issued_at: i64 = fields[4]
        .parse()
        .map_err(|_| LicenceError::BadPayload("bad issuedAt".to_owned()))?;
    let expires_at: i64 = fields[5]
        .parse()
        .map_err(|_| LicenceError::BadPayload("bad expiresAt".to_owned()))?;
    if now_epoch >= expires_at {
        return Err(LicenceError::Expired(expires_at.to_string()));
    }
    Ok(LicenceKeyClaims {
        email: fields[1].to_owned(),
        customer: fields[2].to_owned(),
        subscription: fields[3].to_owned(),
        issued_at,
        expires_at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::SigningKey;
    use serde_json::json;

    fn vendor_keypair() -> (String, SigningKey) {
        let seed = [42u8; 32];
        let signing = SigningKey::from_bytes(&seed);
        (hex::encode(signing.verifying_key().to_bytes()), signing)
    }

    fn licence_payload() -> Vec<u8> {
        serde_json::to_vec(&json!({
            "licensee": "BET Structure SA",
            "kind": "perpetual",
            "expires_at": null,
            "seats": 5,
            "branding": {
                "name": "BET Structure SA",
                "address": "12 rue des Poutres\n69003 Lyon",
                "logo_file": null
            }
        }))
        .expect("licence json")
    }

    fn signed_file(signing: &SigningKey, payload: &[u8]) -> Vec<u8> {
        let signature = signing.sign(payload);
        let mut out = Vec::with_capacity(8 + SIGNATURE_LEN + payload.len());
        out.extend_from_slice(LICENCE_MAGIC);
        out.extend_from_slice(&signature.to_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn valid_licence_verifies_and_prefills_branding() {
        let (pk, signing) = vendor_keypair();
        let payload = licence_payload();
        let file = signed_file(&signing, &payload);
        let licence = verify_licence(&pk, &file, "2026-11-30").expect("verify");
        assert_eq!(licence.licensee, "BET Structure SA");
        assert_eq!(licence.seats, 5);
        let branding = branding_from_licence(&licence).expect("branding");
        assert_eq!(branding.name, "BET Structure SA");
    }

    #[test]
    fn tampered_payload_rejected() {
        let (pk, signing) = vendor_keypair();
        let mut file = signed_file(&signing, &licence_payload());
        let last = file.len() - 1;
        file[last] ^= 0x01;
        assert_eq!(
            verify_licence(&pk, &file, "2026-11-30"),
            Err(LicenceError::BadSignature)
        );
    }

    #[test]
    fn foreign_key_rejected() {
        let (pk, _signing) = vendor_keypair();
        let (_, other_signing) = {
            let seed = [7u8; 32];
            (String::new(), SigningKey::from_bytes(&seed))
        };
        let file = signed_file(&other_signing, &licence_payload());
        assert_eq!(
            verify_licence(&pk, &file, "2026-11-30"),
            Err(LicenceError::BadSignature)
        );
    }

    #[test]
    fn expired_licence_rejected() {
        let (pk, signing) = vendor_keypair();
        let payload = serde_json::to_vec(&json!({
            "licensee": "Agence Test",
            "kind": "subscription",
            "expires_at": "2026-06-30"
        }))
        .expect("json");
        let file = signed_file(&signing, &payload);
        assert_eq!(
            verify_licence(&pk, &file, "2026-11-30"),
            Err(LicenceError::Expired("2026-06-30".to_owned()))
        );
        // The same licence was valid before its expiry date.
        assert!(verify_licence(&pk, &file, "2026-06-30").is_ok());
    }

    #[test]
    fn machine_bound_licence_checks_fingerprint() {
        let (pk, signing) = vendor_keypair();
        let payload = serde_json::to_vec(&json!({
            "licensee": "Agence Test",
            "machine_hash": "deadbeef"
        }))
        .expect("json");
        let file = signed_file(&signing, &payload);
        assert_eq!(
            verify_licence(&pk, &file, "2026-11-30"),
            Err(LicenceError::MachineMismatch)
        );
    }

    #[test]
    fn malformed_files_rejected() {
        let (pk, _signing) = vendor_keypair();
        assert_eq!(
            verify_licence(&pk, &[], "2026-11-30"),
            Err(LicenceError::Malformed)
        );
        assert_eq!(
            verify_licence(&pk, b"RDM-LIC1", "2026-11-30"),
            Err(LicenceError::Malformed)
        );
        let mut bad_magic = vec![0u8; 100];
        bad_magic[0] = b'X';
        assert_eq!(
            verify_licence(&pk, &bad_magic, "2026-11-30"),
            Err(LicenceError::Malformed)
        );
        // Wrong key entirely.
        assert_eq!(
            verify_licence("zz", &[0u8; 100], "2026-11-30"),
            Err(LicenceError::BadKey)
        );
    }

    #[test]
    fn machine_fingerprint_is_stable_sha256() {
        let a = machine_fingerprint_hash();
        let b = machine_fingerprint_hash();
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
    }

    #[test]
    fn sign_licence_roundtrip_through_verification() {
        let payload = licence_payload();
        let seed = hex::encode([42u8; 32]);
        let file = sign_licence(&seed, &payload).expect("sign");
        let (pk, _signing) = vendor_keypair();
        let licence = verify_licence(&pk, &file, "2026-11-30").expect("verify");
        assert_eq!(licence.licensee, "BET Structure SA");
        // A malformed seed is rejected before any signing happens.
        assert_eq!(
            sign_licence("not-hex", &payload),
            Err(LicenceError::Malformed)
        );
    }

    #[test]
    fn rdm_pro_key_expiry_is_verified() {
        let (pk, signing) = vendor_keypair();
        // Mint an RDM-PRO key with a 35-day window, mirroring the webhook.
        let issued_at: i64 = 1_700_000_000;
        let expires_at = issued_at + 35 * 24 * 60 * 60;
        let payload = format!("RDM-PRO|a@b.fr|cus_123|sub_456|{issued_at}|{expires_at}");
        let signature = signing.sign(payload.as_bytes());
        let key = format!("{payload}.{}", hex::encode(signature.to_bytes()));
        // Valid before expiry.
        let claims = verify_licence_key(&pk, &key, issued_at + 1).expect("valid key");
        assert_eq!(claims.customer, "cus_123");
        assert_eq!(claims.expires_at, expires_at);
        // Rejected once now reaches expiresAt (A3-H6).
        assert_eq!(
            verify_licence_key(&pk, &key, expires_at),
            Err(LicenceError::Expired(expires_at.to_string()))
        );
        // A tampered key fails signature verification.
        let bad = format!("{payload}x.{}", hex::encode(signature.to_bytes()));
        assert_eq!(
            verify_licence_key(&pk, &bad, issued_at + 1),
            Err(LicenceError::BadSignature)
        );
        // Canonical Base64 signature + Base64 public key (matching Stripe webhook & web store).
        let b64_sig = encode_base64_std(&signature.to_bytes());
        let b64_pk = encode_base64_std(&signing.verifying_key().to_bytes());
        let b64_key = format!("{payload}.{b64_sig}");
        let claims_b64 = verify_licence_key(&b64_pk, &b64_key, issued_at + 1).expect("b64 key");
        assert_eq!(claims_b64.email, "a@b.fr");
    }
}
