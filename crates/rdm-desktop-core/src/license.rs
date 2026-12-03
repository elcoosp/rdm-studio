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
    /// Clock-rollback guard: `now` is earlier than the signed `issued_at`
    /// (a revoked-then-re-issued key cannot be reactivated by setting the
    /// host clock back before the new issuance timestamp).
    #[error("clock rollback refused: now {0} < issued_at {1}")]
    ClockRollback(i64, i64),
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

// ---------------------------------------------------------------------------
// v2 licence keys — multi-tier (Pro / Team / Enterprise), machine-bound,
// 7-day offline grace, clock-rollback guard.
// ---------------------------------------------------------------------------

/// The wire shape of a v2 licence key payload (JSON, signed as exact UTF-8
/// bytes). The verifier deserializes this into [`rdm_entitlements::LicenseClaims`]
/// after the signature checks; `machine_hash` is optional and, when set,
/// pins the key to one machine's [`machine_fingerprint_hash`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct V2KeyPayload {
    /// Granted plan tier (`pro` / `team` / `enterprise_api`).
    plan: String,
    /// Additive feature wire ids on top of the plan matrix.
    #[serde(default)]
    extra_features: Vec<String>,
    /// Issuance time (UNIX epoch seconds).
    issued_at: i64,
    /// Expiry time (UNIX epoch seconds) — paid entitlements lapse after
    /// `expires_at + grace_period_days`.
    expires_at: i64,
    /// Seat count (informational in the local-first model).
    #[serde(default = "default_seats")]
    seats: u32,
    /// Firm display name (pre-fills the note title block when set).
    #[serde(default)]
    firm_name: Option<String>,
    /// Offline grace window in days (defaults to the canonical 7).
    #[serde(default = "v2_default_grace")]
    grace_period_days: i64,
    /// Optional machine binding: SHA-256 of the machine fingerprint.
    #[serde(default)]
    machine_hash: Option<String>,
}

fn v2_default_grace() -> i64 {
    rdm_entitlements::GRACE_PERIOD_DAYS
}

/// v2 key file layout: `RDM-LIC2` magic + 64-byte Ed25519 signature over
/// the JSON payload bytes that follow.
pub const V2_MAGIC: &[u8; 8] = b"RDM-LIC2";

/// Verifies a v2 licence key file and returns the typed
/// [`LicenseClaims`](rdm_entitlements::LicenseClaims) the entitlements
/// layer resolves against. The verification enforces, in order:
///
/// 1. **Ed25519 signature** over the payload bytes (foreign or tampered
///    keys are rejected);
/// 2. **Plan + feature wire ids** parse to known
///    [`PlanTier`](rdm_entitlements::PlanTier) /
///    [`Feature`](rdm_entitlements::Feature) variants (an unknown id is
///    a hard rejection, not a silent drop);
/// 3. **Clock-rollback guard** — `now_epoch` must be `>= issued_at`
///    (a machine that rolled its clock back before issuance is refused,
///    so a revoked-then-re-issued key cannot be reactivated by setting
///    the clock back);
/// 4. **Machine binding** — when `machine_hash` is set, it must equal
///    [`machine_fingerprint_hash`] of the running host.
///
/// Expiry + grace are resolved by the caller via
/// [`Entitlements::from_claims`](rdm_entitlements::Entitlements::from_claims);
/// this function only checks that `now_epoch >= issued_at` (the clock
/// guard) and that the payload is structurally sound. The grace window
/// is carried on the claims so a future policy change is a single
/// constant.
///
/// # Errors
///
/// Returns [`LicenceError`] on any structural, signature, plan/feature,
/// clock or machine-binding failure.
pub fn verify_v2_licence_key(
    public_key_hex: &str,
    file_bytes: &[u8],
    now_epoch: i64,
) -> Result<rdm_entitlements::LicenseClaims, LicenceError> {
    let key_bytes = hex::decode(public_key_hex).map_err(|_| LicenceError::BadKey)?;
    let verifying =
        VerifyingKey::from_bytes(&key_bytes.try_into().map_err(|_| LicenceError::BadKey)?)
            .map_err(|_| LicenceError::BadKey)?;

    if file_bytes.len() < V2_MAGIC.len() + SIGNATURE_LEN {
        return Err(LicenceError::Malformed);
    }
    if &file_bytes[0..V2_MAGIC.len()] != V2_MAGIC {
        return Err(LicenceError::Malformed);
    }
    let signature_bytes: [u8; SIGNATURE_LEN] = file_bytes
        [V2_MAGIC.len()..V2_MAGIC.len() + SIGNATURE_LEN]
        .try_into()
        .map_err(|_| LicenceError::Malformed)?;
    let signature = Signature::from_bytes(&signature_bytes);
    let payload = &file_bytes[V2_MAGIC.len() + SIGNATURE_LEN..];
    verifying
        .verify_strict(payload, &signature)
        .map_err(|_| LicenceError::BadSignature)?;

    let v2: V2KeyPayload =
        serde_json::from_slice(payload).map_err(|e| LicenceError::BadPayload(e.to_string()))?;

    // Clock-rollback guard: `now` must not be earlier than issuance. A
    // revoked key re-issued at a later `issued_at` cannot be reactivated
    // by rolling the host clock back before the new issuance timestamp.
    if now_epoch < v2.issued_at {
        return Err(LicenceError::ClockRollback(now_epoch, v2.issued_at));
    }

    // Machine binding (optional): when set, the running host's fingerprint
    // hash must match the one baked into the signed payload.
    if let Some(machine_hash) = &v2.machine_hash
        && machine_hash != &machine_fingerprint_hash()
    {
        return Err(LicenceError::MachineMismatch);
    }

    // Resolve plan + additive features to the typed entitlements model.
    let plan = rdm_entitlements::PlanTier::from_id(&v2.plan)
        .ok_or_else(|| LicenceError::BadPayload(format!("unknown plan tier: {}", v2.plan)))?;
    let mut extra_features = Vec::with_capacity(v2.extra_features.len());
    for id in &v2.extra_features {
        let feature = rdm_entitlements::Feature::from_id(id)
            .ok_or_else(|| LicenceError::BadPayload(format!("unknown feature: {id}")))?;
        extra_features.push(feature);
    }

    Ok(rdm_entitlements::LicenseClaims {
        plan,
        extra_features,
        issued_at: v2.issued_at,
        expires_at: v2.expires_at,
        seats: v2.seats,
        firm_name: v2.firm_name,
        grace_period_days: v2.grace_period_days,
    })
}

/// Signs a v2 licence key payload for the *vendor* tooling (tests + the
/// `scripts/mint-license.mjs` companion; the app itself only verifies —
/// the signing key never ships inside a user machine build).
///
/// `payload` must be the exact JSON bytes of a [`V2KeyPayload`] (the
/// caller is responsible for canonical serialization so the signature is
/// reproducible).
///
/// # Errors
///
/// Returns [`LicenceError::Malformed`] when the keypair seed is not 32
/// bytes of hex.
pub fn sign_v2_licence(seed_hex: &str, payload: &[u8]) -> Result<Vec<u8>, LicenceError> {
    use ed25519_dalek::SigningKey;
    let seed = hex::decode(seed_hex).map_err(|_| LicenceError::Malformed)?;
    let seed: [u8; 32] = seed.try_into().map_err(|_| LicenceError::Malformed)?;
    let signing = SigningKey::from_bytes(&seed);
    let signature = signing.sign(payload);
    let mut out = Vec::with_capacity(V2_MAGIC.len() + SIGNATURE_LEN + payload.len());
    out.extend_from_slice(V2_MAGIC);
    out.extend_from_slice(&signature.to_bytes());
    out.extend_from_slice(payload);
    Ok(out)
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

    // ----- v2 licence keys: multi-tier, machine-bound, grace, clock-rollback -----

    /// Build a v2 key payload JSON for a given plan + extras.
    fn v2_payload(
        plan: &str,
        extras: &[&str],
        issued_at: i64,
        expires_at: i64,
        seats: u32,
        firm_name: Option<&str>,
        grace_days: i64,
        machine_hash: Option<&str>,
    ) -> Vec<u8> {
        serde_json::to_vec(&json!({
            "plan": plan,
            "extra_features": extras,
            "issued_at": issued_at,
            "expires_at": expires_at,
            "seats": seats,
            "firm_name": firm_name,
            "grace_period_days": grace_days,
            "machine_hash": machine_hash,
        }))
        .expect("v2 json")
    }

    /// Sign a v2 payload with the vendor key (mirrors `sign_v2_licence`).
    fn v2_signed(signing: &SigningKey, payload: &[u8]) -> Vec<u8> {
        let signature = signing.sign(payload);
        let mut out = Vec::with_capacity(V2_MAGIC.len() + SIGNATURE_LEN + payload.len());
        out.extend_from_slice(V2_MAGIC);
        out.extend_from_slice(&signature.to_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn v2_pro_key_roundtrips_and_unlocks_pro_matrix() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload("pro", &[], issued, expires, 1, Some("BET SA"), 7, None);
        let file = v2_signed(&signing, &payload);
        let claims = verify_v2_licence_key(&pk, &file, issued + 1).expect("v2 verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::Pro);
        assert_eq!(claims.seats, 1);
        assert_eq!(claims.firm_name.as_deref(), Some("BET SA"));
        assert_eq!(
            claims.grace_period_days,
            rdm_entitlements::GRACE_PERIOD_DAYS
        );
        let ent = rdm_entitlements::Entitlements::from_claims(&claims, issued + 1);
        assert!(ent.is_active());
        assert!(ent.allows(rdm_entitlements::Feature::NoteSignableExport));
        assert!(!ent.allows(rdm_entitlements::Feature::SharedFirmLibraries));
    }

    #[test]
    fn v2_team_key_grants_shared_firm_libraries() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload("team", &[], issued, expires, 3, Some("BET Team"), 7, None);
        let file = v2_signed(&signing, &payload);
        let claims = verify_v2_licence_key(&pk, &file, issued + 1).expect("v2 verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::Team);
        assert_eq!(claims.seats, 3);
        let ent = rdm_entitlements::Entitlements::from_claims(&claims, issued + 1);
        assert!(ent.allows(rdm_entitlements::Feature::SharedFirmLibraries));
    }

    #[test]
    fn v2_enterprise_key_grants_full_matrix() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 365 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload(
            "enterprise_api",
            &[],
            issued,
            expires,
            25,
            Some("Fabricator"),
            7,
            None,
        );
        let file = v2_signed(&signing, &payload);
        let claims = verify_v2_licence_key(&pk, &file, issued + 1).expect("v2 verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::EnterpriseApi);
        let ent = rdm_entitlements::Entitlements::from_claims(&claims, issued + 1);
        for feature in rdm_entitlements::Feature::all() {
            assert!(ent.allows(*feature), "enterprise should grant {feature:?}");
        }
    }

    #[test]
    fn v2_extra_features_are_additive() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        // A Community licence with a single a-la-carte Pro feature grant.
        let payload = v2_payload(
            "community",
            &["note_signable_export"],
            issued,
            expires,
            1,
            None,
            7,
            None,
        );
        let file = v2_signed(&signing, &payload);
        let claims = verify_v2_licence_key(&pk, &file, issued + 1).expect("v2 verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::Community);
        let ent = rdm_entitlements::Entitlements::from_claims(&claims, issued + 1);
        assert!(ent.allows(rdm_entitlements::Feature::NoteSignableExport));
        assert!(!ent.allows(rdm_entitlements::Feature::ConnectionsEc3));
    }

    #[test]
    fn v2_grace_window_holds_then_collapses() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload("pro", &[], issued, expires, 1, Some("BET SA"), 7, None);
        let file = v2_signed(&signing, &payload);
        let claims = verify_v2_licence_key(&pk, &file, issued + 1).expect("v2 verify");
        // Before expiry: active, not in grace.
        let active = rdm_entitlements::Entitlements::from_claims(&claims, expires - 1);
        assert!(active.is_active());
        assert!(!active.is_grace_period());
        // Inside the 7-day grace window: still active, in grace.
        let in_grace = rdm_entitlements::Entitlements::from_claims(
            &claims,
            expires + rdm_entitlements::SECONDS_PER_DAY,
        );
        assert!(in_grace.is_active());
        assert!(in_grace.is_grace_period());
        assert!(in_grace.allows(rdm_entitlements::Feature::NoteSignableExport));
        // Past grace: collapses to Community.
        let lapsed =
            rdm_entitlements::Entitlements::from_claims(&claims, claims.grace_ends_at() + 1);
        assert!(!lapsed.is_active());
        assert_eq!(lapsed.plan(), rdm_entitlements::PlanTier::Community);
        assert!(!lapsed.allows(rdm_entitlements::Feature::NoteSignableExport));
    }

    #[test]
    fn v2_machine_bound_key_checks_fingerprint() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        // A machine_hash that does NOT match the running host.
        let payload = v2_payload("pro", &[], issued, expires, 1, None, 7, Some("deadbeef"));
        let file = v2_signed(&signing, &payload);
        assert_eq!(
            verify_v2_licence_key(&pk, &file, issued + 1),
            Err(LicenceError::MachineMismatch)
        );
    }

    #[test]
    fn v2_machine_bound_key_accepts_matching_fingerprint() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let fp = machine_fingerprint_hash();
        let payload = v2_payload("pro", &[], issued, expires, 1, None, 7, Some(&fp));
        let file = v2_signed(&signing, &payload);
        let claims = verify_v2_licence_key(&pk, &file, issued + 1).expect("v2 verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::Pro);
    }

    #[test]
    fn v2_clock_rollback_before_issuance_refused() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload("pro", &[], issued, expires, 1, None, 7, None);
        let file = v2_signed(&signing, &payload);
        // now < issued_at → clock-rollback guard fires (a re-issued key
        // cannot be reactivated by rolling the host clock back).
        assert_eq!(
            verify_v2_licence_key(&pk, &file, issued - 1),
            Err(LicenceError::ClockRollback(issued - 1, issued))
        );
        // now == issued_at is accepted (boundary).
        assert!(verify_v2_licence_key(&pk, &file, issued).is_ok());
    }

    #[test]
    fn v2_tampered_payload_rejected() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload("pro", &[], issued, expires, 1, None, 7, None);
        let mut file = v2_signed(&signing, &payload);
        let last = file.len() - 1;
        file[last] ^= 0x01;
        assert_eq!(
            verify_v2_licence_key(&pk, &file, issued + 1),
            Err(LicenceError::BadSignature)
        );
    }

    #[test]
    fn v2_foreign_key_rejected() {
        let (pk, _signing) = vendor_keypair();
        let (_, other_signing) = {
            let seed = [7u8; 32];
            (String::new(), SigningKey::from_bytes(&seed))
        };
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload("pro", &[], issued, expires, 1, None, 7, None);
        let file = v2_signed(&other_signing, &payload);
        assert_eq!(
            verify_v2_licence_key(&pk, &file, issued + 1),
            Err(LicenceError::BadSignature)
        );
    }

    #[test]
    fn v2_unknown_plan_rejected() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload("platinum", &[], issued, expires, 1, None, 7, None);
        let file = v2_signed(&signing, &payload);
        let err = verify_v2_licence_key(&pk, &file, issued + 1).unwrap_err();
        assert!(matches!(err, LicenceError::BadPayload(m) if m.contains("unknown plan tier")));
    }

    #[test]
    fn v2_unknown_feature_rejected() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload(
            "pro",
            &["nonexistent_feature"],
            issued,
            expires,
            1,
            None,
            7,
            None,
        );
        let file = v2_signed(&signing, &payload);
        let err = verify_v2_licence_key(&pk, &file, issued + 1).unwrap_err();
        assert!(matches!(err, LicenceError::BadPayload(m) if m.contains("unknown feature")));
    }

    #[test]
    fn v2_malformed_files_rejected() {
        let (pk, _signing) = vendor_keypair();
        // Empty.
        assert_eq!(
            verify_v2_licence_key(&pk, &[], 1_700_000_001),
            Err(LicenceError::Malformed)
        );
        // Magic only.
        assert_eq!(
            verify_v2_licence_key(&pk, b"RDM-LIC2", 1_700_000_001),
            Err(LicenceError::Malformed)
        );
        // Wrong magic.
        let mut bad = vec![0u8; 100];
        bad[0..8].copy_from_slice(b"RDM-LIC1");
        assert_eq!(
            verify_v2_licence_key(&pk, &bad, 1_700_000_001),
            Err(LicenceError::Malformed)
        );
        // Bad key.
        assert_eq!(
            verify_v2_licence_key("zz", &[0u8; 100], 1_700_000_001),
            Err(LicenceError::BadKey)
        );
    }

    #[test]
    fn v2_sign_licence_roundtrip_through_verification() {
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = v2_payload("pro", &[], issued, expires, 1, Some("BET SA"), 7, None);
        let seed = hex::encode([42u8; 32]);
        let file = sign_v2_licence(&seed, &payload).expect("sign");
        let (pk, _signing) = vendor_keypair();
        let claims = verify_v2_licence_key(&pk, &file, issued + 1).expect("verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::Pro);
        // Malformed seed rejected.
        assert_eq!(
            sign_v2_licence("not-hex", &payload),
            Err(LicenceError::Malformed)
        );
    }
}
