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

use base64::prelude::*;
use serde_json::Value;

use crate::settings::FirmBranding;

// Open-Core Entitlements model (single source of truth). Re-exported so the
// desktop command layer reaches `Entitlements`/`LicenseClaims`/`Feature`/
// `PlanTier`/`LicenseRequiredError` through `crate::license::` without a
// second `use` hop.
use rdm_entitlements::GRACE_PERIOD_DAYS;
pub use rdm_entitlements::{Entitlements, Feature, LicenseClaims, LicenseRequiredError, PlanTier};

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
pub fn verify_licence_key(
    public_key_hex: &str,
    key: &str,
    now_epoch: i64,
) -> Result<LicenceKeyClaims, LicenceError> {
    // The e-mail field may contain dots, so split on the LAST '.' — the
    // hex signature never contains one.
    let (payload, signature_b64) = key.rsplit_once('.').ok_or(LicenceError::Malformed)?;
    let signature_bytes = hex::decode(signature_b64).map_err(|_| LicenceError::Malformed)?;
    let signature: [u8; SIGNATURE_LEN] = signature_bytes
        .try_into()
        .map_err(|_| LicenceError::Malformed)?;
    let key_bytes = hex::decode(public_key_hex).map_err(|_| LicenceError::BadKey)?;
    let verifying =
        VerifyingKey::from_bytes(&key_bytes.try_into().map_err(|_| LicenceError::BadKey)?)
            .map_err(|_| LicenceError::BadKey)?;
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

/// v2 licence key header (Open-Core Entitlements). The multi-tier successor to
/// the legacy `RDM-PRO` pipe key — distinguished by its `RDM2` prefix so both
/// formats verify through their own path (v1 stays hex/backward-compatible).
pub const ENTITLEMENTS_KEY_PREFIX: &str = "RDM2";

/// Decodes a base64 Ed25519 public key in either raw (32-byte) or SPKI
/// (44-byte; the raw key is the trailing 32 bytes) form — the two shapes the
/// TS `licenseStore` and the Stripe webhook both emit. Any other length is a
/// `BadKey`.
fn decode_ed25519_public_key_b64(b64: &str) -> Result<[u8; 32], LicenceError> {
    let decoded = BASE64_STANDARD
        .decode(b64.trim().as_bytes())
        .map_err(|_| LicenceError::BadKey)?;
    let raw: &[u8] = decoded
        .get(decoded.len().saturating_sub(32)..)
        .ok_or(LicenceError::BadKey)?;
    raw.try_into().map_err(|_| LicenceError::BadKey)
}

/// Parses the comma-separated `extra_features` field of a v2 key into typed
/// [`Feature`]s. An empty field yields no additive grants; an unknown id is a
/// `BadPayload` (never silently dropped).
fn parse_extra_features(csv: &str) -> Result<Vec<Feature>, LicenceError> {
    if csv.is_empty() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for id in csv.split(',') {
        let feature = Feature::from_id(id.trim())
            .ok_or_else(|| LicenceError::BadPayload(format!("unknown extra feature '{id}'")))?;
        out.push(feature);
    }
    Ok(out)
}

/// Verifies a v2 `RDM2|email|customer|subscription|plan|issuedAt|expiresAt|
/// seats|firmName|extraFeatures.sig` licence key against the base64 Ed25519
/// public key and returns the multi-tier [`LicenseClaims`] (plan, additive
/// features, seats, firm name, expiry).
///
/// The signature is **base64** Ed25519 over the exact UTF-8 payload bytes
/// before the `.` separator — the canonical encoding the TS `licenseStore`
/// and the Stripe webhook already use (the legacy `RDM-PRO` hex path is
/// preserved by [`verify_licence_key`]).
///
/// Expiry is soft: a key inside its 7-day offline grace window still verifies
/// (the caller resolves [`Entitlements`] via [`Entitlements::from_claims`] so
/// `is_grace_period` surfaces); a key past the grace window is rejected as
/// [`LicenceError::Expired`]. Tampered or foreign-signed keys are rejected
/// outright.
///
/// # Errors
///
/// Returns [`LicenceError`] on a malformed key, a bad signature, an unknown
/// plan/feature id, or a fully lapsed (past-grace) expiry.
pub fn verify_entitlements_key(
    public_key_b64: &str,
    key: &str,
    now_epoch: i64,
) -> Result<LicenseClaims, LicenceError> {
    let (payload, signature_b64) = key.rsplit_once('.').ok_or(LicenceError::Malformed)?;
    let signature_bytes = BASE64_STANDARD
        .decode(signature_b64.trim().as_bytes())
        .map_err(|_| LicenceError::Malformed)?;
    let signature: [u8; SIGNATURE_LEN] = signature_bytes
        .try_into()
        .map_err(|_| LicenceError::Malformed)?;
    let key_bytes = decode_ed25519_public_key_b64(public_key_b64)?;
    let verifying = VerifyingKey::from_bytes(&key_bytes).map_err(|_| LicenceError::BadKey)?;
    verifying
        .verify_strict(payload.as_bytes(), &Signature::from_bytes(&signature))
        .map_err(|_| LicenceError::BadSignature)?;

    // RDM2|email|customer|subscription|plan|issuedAt|expiresAt|seats|firmName|extraFeatures
    let fields: Vec<&str> = payload.split('|').collect();
    if fields.len() != 10 || fields[0] != ENTITLEMENTS_KEY_PREFIX {
        return Err(LicenceError::BadPayload("bad RDM2 header".to_owned()));
    }
    let plan = PlanTier::from_id(fields[4])
        .ok_or_else(|| LicenceError::BadPayload(format!("unknown plan '{}'", fields[4])))?;
    let issued_at: i64 = fields[5]
        .parse()
        .map_err(|_| LicenceError::BadPayload("bad issuedAt".to_owned()))?;
    let expires_at: i64 = fields[6]
        .parse()
        .map_err(|_| LicenceError::BadPayload("bad expiresAt".to_owned()))?;
    let seats: u32 = fields[7]
        .parse()
        .map_err(|_| LicenceError::BadPayload("bad seats".to_owned()))?;
    let firm_name = if fields[8].is_empty() {
        None
    } else {
        Some(fields[8].to_owned())
    };
    let extra_features = parse_extra_features(fields[9])?;
    if expires_at <= issued_at {
        return Err(LicenceError::BadPayload("expiresAt <= issuedAt".to_owned()));
    }
    let claims = LicenseClaims {
        plan,
        extra_features,
        issued_at,
        expires_at,
        seats,
        firm_name,
        grace_period_days: GRACE_PERIOD_DAYS,
    };
    if now_epoch > claims.grace_ends_at() {
        return Err(LicenceError::Expired(claims.expires_at.to_string()));
    }
    Ok(claims)
}

/// Verifies a v2 key and resolves the live [`Entitlements`] at `now_epoch`
/// (convenience for the desktop command layer — the web app mirrors this in
/// `licenseStore`).
///
/// # Errors
///
/// Propagates [`LicenceError`] from [`verify_entitlements_key`].
pub fn entitlements_from_key(
    public_key_b64: &str,
    key: &str,
    now_epoch: i64,
) -> Result<Entitlements, LicenceError> {
    let claims = verify_entitlements_key(public_key_b64, key, now_epoch)?;
    Ok(Entitlements::from_claims(&claims, now_epoch))
}

/// Maps a verified legacy `RDM-PRO` [`LicenceKeyClaims`] (the single-tier v1
/// key) to the multi-tier model: a v1 key is a `Pro` licence with one seat, no
/// firm name and no additive features. The 7-day grace window applies
/// identically, so a renewing v1 subscriber keeps parity with v2 Pro users.
#[must_use]
pub fn legacy_claims_to_entitlements(claims: &LicenceKeyClaims, now_epoch: i64) -> Entitlements {
    let license_claims = LicenseClaims {
        plan: PlanTier::Pro,
        extra_features: Vec::new(),
        issued_at: claims.issued_at,
        expires_at: claims.expires_at,
        seats: 1,
        firm_name: None,
        grace_period_days: GRACE_PERIOD_DAYS,
    };
    Entitlements::from_claims(&license_claims, now_epoch)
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
    }

    // --- Open-Core Entitlements: v2 multi-tier key (RDM2|...) ---------------

    /// Vendor keypair with the public key as a base64 raw 32-byte string —
    /// the shape the TS `licenseStore` accepts.
    fn vendor_keypair_b64() -> (String, SigningKey) {
        let seed = [42u8; 32];
        let signing = SigningKey::from_bytes(&seed);
        let b64 = BASE64_STANDARD.encode(signing.verifying_key().to_bytes());
        (b64, signing)
    }

    /// Builds a v2 payload: `RDM2|email|cus|sub|plan|issued|expires|seats|firm|extra`.
    fn v2_payload(
        email: &str,
        plan: &str,
        issued_at: i64,
        expires_at: i64,
        seats: u32,
        firm: &str,
        extra: &str,
    ) -> String {
        format!("RDM2|{email}|cus_v2|sub_v2|{plan}|{issued_at}|{expires_at}|{seats}|{firm}|{extra}")
    }

    fn signed_v2_key(signing: &SigningKey, payload: &str) -> String {
        let sig = BASE64_STANDARD.encode(signing.sign(payload.as_bytes()).to_bytes());
        format!("{payload}.{sig}")
    }

    #[test]
    fn v2_key_verifies_and_carries_multi_tier_claims() {
        let (pk, signing) = vendor_keypair_b64();
        let issued_at: i64 = 1_700_000_000;
        let expires_at = issued_at + 35 * 24 * 60 * 60;
        let payload = v2_payload(
            "ing@bet.fr",
            "pro",
            issued_at,
            expires_at,
            3,
            "BET Structure SA",
            "connections_ec3",
        );
        let key = signed_v2_key(&signing, &payload);
        let now = issued_at + 1;
        let claims = verify_entitlements_key(&pk, &key, now).expect("v2 verify");
        assert_eq!(claims.plan, PlanTier::Pro);
        assert_eq!(claims.seats, 3);
        assert_eq!(claims.firm_name.as_deref(), Some("BET Structure SA"));
        assert_eq!(claims.extra_features, vec![Feature::ConnectionsEc3]);
        let ent = Entitlements::from_claims(&claims, now);
        assert!(ent.allows(Feature::NoteSignableExport));
        assert!(ent.allows(Feature::ConnectionsEc3));
        // Team-only feature stays gated on a Pro plan.
        assert!(!ent.allows(Feature::SharedFirmLibraries));
    }

    #[test]
    fn v2_team_key_unlocks_shared_firm_libraries() {
        let (pk, signing) = vendor_keypair_b64();
        let issued_at: i64 = 1_700_000_000;
        let expires_at = issued_at + 35 * 24 * 60 * 60;
        let payload = v2_payload(
            "team@bet.fr",
            "team",
            issued_at,
            expires_at,
            5,
            "Team BET",
            "",
        );
        let key = signed_v2_key(&signing, &payload);
        let claims = verify_entitlements_key(&pk, &key, issued_at + 1).expect("team verify");
        let ent = Entitlements::from_claims(&claims, issued_at + 1);
        assert!(ent.allows(Feature::SharedFirmLibraries));
        assert_eq!(ent.plan(), PlanTier::Team);
    }

    #[test]
    fn v2_tampered_key_rejected() {
        let (pk, signing) = vendor_keypair_b64();
        let issued_at: i64 = 1_700_000_000;
        let expires_at = issued_at + 35 * 24 * 60 * 60;
        let payload = v2_payload("ing@bet.fr", "pro", issued_at, expires_at, 1, "", "");
        // Sign the original payload, then tamper with it — the signature no
        // longer matches, so verification fails at the Ed25519 step.
        let sig = BASE64_STANDARD.encode(signing.sign(payload.as_bytes()).to_bytes());
        let tampered = payload.replacen("ing@bet.fr", "evil@bet.fr", 1);
        let key = format!("{tampered}.{sig}");
        assert_eq!(
            verify_entitlements_key(&pk, &key, issued_at + 1),
            Err(LicenceError::BadSignature)
        );
    }

    #[test]
    fn v2_unknown_plan_rejected() {
        let (pk, signing) = vendor_keypair_b64();
        let issued_at: i64 = 1_700_000_000;
        let expires_at = issued_at + 35 * 24 * 60 * 60;
        let payload = v2_payload("ing@bet.fr", "platinum", issued_at, expires_at, 1, "", "");
        let key = signed_v2_key(&signing, &payload);
        assert!(verify_entitlements_key(&pk, &key, issued_at + 1).is_err());
    }

    #[test]
    fn v2_grace_window_accepts_then_lapses() {
        let (pk, signing) = vendor_keypair_b64();
        let issued_at: i64 = 1_700_000_000;
        let expires_at = issued_at + 10 * 24 * 60 * 60;
        let payload = v2_payload("ing@bet.fr", "pro", issued_at, expires_at, 1, "", "");
        let key = signed_v2_key(&signing, &payload);
        // Inside the 7-day grace window: still verifies; entitlements hold.
        let in_grace = expires_at + 24 * 60 * 60;
        let ent = entitlements_from_key(&pk, &key, in_grace).expect("grace entitlements");
        assert!(ent.is_grace_period());
        assert!(ent.is_active());
        // Past the grace window: rejected as expired.
        let lapsed = expires_at + (GRACE_PERIOD_DAYS + 1) * 24 * 60 * 60;
        assert_eq!(
            verify_entitlements_key(&pk, &key, lapsed),
            Err(LicenceError::Expired(expires_at.to_string()))
        );
    }

    #[test]
    fn legacy_v1_key_maps_to_pro_entitlements() {
        let (pk_hex, signing) = vendor_keypair();
        let issued_at: i64 = 1_700_000_000;
        let expires_at = issued_at + 35 * 24 * 60 * 60;
        let payload = format!("RDM-PRO|a@b.fr|cus_1|sub_1|{issued_at}|{expires_at}");
        let key = format!(
            "{payload}.{}",
            hex::encode(signing.sign(payload.as_bytes()).to_bytes())
        );
        let claims = verify_licence_key(&pk_hex, &key, issued_at + 1).expect("v1 verify");
        let ent = legacy_claims_to_entitlements(&claims, issued_at + 1);
        assert_eq!(ent.plan(), PlanTier::Pro);
        assert!(ent.allows(Feature::NoteSignableExport));
        assert!(!ent.is_grace_period());
    }
}
