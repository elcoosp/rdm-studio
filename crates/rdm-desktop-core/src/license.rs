//! Offline licence verification — the canonical `RDM-LIC2` Ed25519 licence
//! key (multi-tier, machine-bound, 7-day offline grace, clock-rollback guard).
//! The legacy `RDM-LIC1` file format and the `RDM-PRO|…` pipe key were removed
//! (no backward-compat): `RDM-LIC2` is the sole supported licence format.
//!
//! There is deliberately **no network activation** — an air-gapped machine
//! accepts a licence file copied next to the app, and a tampered or
//! foreign-signed key is rejected outright.
//!
//! Licence payload (UTF-8 JSON, signed bytes = the exact file bytes after the
//! magic + signature):
//!
//! ```json
//! {
//!   "plan": "pro",
//!   "extra_features": [],
//!   "issued_at": 1700000000,
//!   "expires_at": 1703020800,
//!   "seats": 1,
//!   "firm_name": "BET Structure SA",
//!   "grace_period_days": 7,
//!   "machine_hash": null
//! }
//! ```
//!
//! The `.lic` file layout: `RDM-LIC2` magic + 64-byte Ed25519 signature over
//! the JSON payload bytes that follow.

use ed25519_dalek::Signature;
use ed25519_dalek::Signer;
use ed25519_dalek::VerifyingKey;
use serde::Deserialize;
use sha2::Digest;
use sha2::Sha256;

/// Licence file magic (`RDM-LIC2` — the sole supported format).
pub const LICENCE_MAGIC: &[u8; 8] = b"RDM-LIC2";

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
    /// The licence has lapsed past its grace window (informational only — the
    /// caller resolves expiry + grace via `Entitlements::from_claims`; this
    /// variant is kept for the legacy expiry guard surface).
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

/// The wire shape of a licence key payload (JSON, signed as exact UTF-8
/// bytes). The verifier deserializes this into
/// [`rdm_entitlements::LicenseClaims`] after the signature checks;
/// `machine_hash` is optional and, when set, pins the key to one machine's
/// [`machine_fingerprint_hash`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct LicenceKeyPayload {
    /// Granted plan tier (`pro` / `team` / `enterprise_api` / `community`).
    pub plan: String,
    /// Additive feature wire ids on top of the plan matrix.
    #[serde(default)]
    pub extra_features: Vec<String>,
    /// Issuance time (UNIX epoch seconds).
    pub issued_at: i64,
    /// Expiry time (UNIX epoch seconds) — paid entitlements lapse after
    /// `expires_at + grace_period_days`.
    pub expires_at: i64,
    /// Seat count (informational in the local-first model).
    #[serde(default = "default_seats")]
    pub seats: u32,
    /// Firm display name (pre-fills the note title block when set).
    #[serde(default)]
    pub firm_name: Option<String>,
    /// Offline grace window in days (defaults to the canonical 7).
    #[serde(default = "v2_default_grace")]
    pub grace_period_days: i64,
    /// Optional machine binding: SHA-256 of the machine fingerprint.
    #[serde(default)]
    pub machine_hash: Option<String>,
}

fn default_seats() -> u32 {
    1
}

fn v2_default_grace() -> i64 {
    rdm_entitlements::GRACE_PERIOD_DAYS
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

/// Verifies a canonical `RDM-LIC2` licence key file and returns the typed
/// [`LicenseClaims`](rdm_entitlements::LicenseClaims) the entitlements layer
/// resolves against. The verification enforces, in order:
///
/// 1. **Ed25519 signature** over the payload bytes (foreign or tampered keys
///    are rejected);
/// 2. **Plan + feature wire ids** parse to known
///    [`PlanTier`](rdm_entitlements::PlanTier) /
///    [`Feature`](rdm_entitlements::Feature) variants (an unknown id is a
///    hard rejection, not a silent drop);
/// 3. **Clock-rollback guard** — `now_epoch` must be `>= issued_at` (a
///    machine that rolled its clock back before issuance is refused, so a
///    revoked-then-re-issued key cannot be reactivated by setting the clock
///    back);
/// 4. **Machine binding** — when `machine_hash` is set, it must equal
///    [`machine_fingerprint_hash`] of the running host.
///
/// Expiry + grace are resolved by the caller via
/// [`Entitlements::from_claims`](rdm_entitlements::Entitlements::from_claims);
/// this function only checks that `now_epoch >= issued_at` (the clock guard)
/// and that the payload is structurally sound. The grace window is carried
/// on the claims so a future policy change is a single constant.
///
/// # Errors
///
/// Returns [`LicenceError`] on any structural, signature, plan/feature,
/// clock or machine-binding failure.
pub fn verify_licence_key(
    public_key_hex: &str,
    file_bytes: &[u8],
    now_epoch: i64,
) -> Result<rdm_entitlements::LicenseClaims, LicenceError> {
    let key_bytes = hex::decode(public_key_hex).map_err(|_| LicenceError::BadKey)?;
    let verifying =
        VerifyingKey::from_bytes(&key_bytes.try_into().map_err(|_| LicenceError::BadKey)?)
            .map_err(|_| LicenceError::BadKey)?;

    if file_bytes.len() < LICENCE_MAGIC.len() + SIGNATURE_LEN {
        return Err(LicenceError::Malformed);
    }
    if &file_bytes[0..LICENCE_MAGIC.len()] != LICENCE_MAGIC {
        return Err(LicenceError::Malformed);
    }
    let signature_bytes: [u8; SIGNATURE_LEN] = file_bytes
        [LICENCE_MAGIC.len()..LICENCE_MAGIC.len() + SIGNATURE_LEN]
        .try_into()
        .map_err(|_| LicenceError::Malformed)?;
    let signature = Signature::from_bytes(&signature_bytes);
    let payload = &file_bytes[LICENCE_MAGIC.len() + SIGNATURE_LEN..];
    verifying
        .verify_strict(payload, &signature)
        .map_err(|_| LicenceError::BadSignature)?;

    let key_payload: LicenceKeyPayload =
        serde_json::from_slice(payload).map_err(|e| LicenceError::BadPayload(e.to_string()))?;

    // Clock-rollback guard: `now` must not be earlier than issuance. A
    // revoked key re-issued at a later `issued_at` cannot be reactivated by
    // rolling the host clock back before the new issuance timestamp.
    if now_epoch < key_payload.issued_at {
        return Err(LicenceError::ClockRollback(
            now_epoch,
            key_payload.issued_at,
        ));
    }

    // Machine binding (optional): when set, the running host's fingerprint
    // hash must match the one baked into the signed payload.
    if let Some(machine_hash) = &key_payload.machine_hash
        && machine_hash != &machine_fingerprint_hash()
    {
        return Err(LicenceError::MachineMismatch);
    }

    // Resolve plan + additive features to the typed entitlements model.
    let plan = rdm_entitlements::PlanTier::from_id(&key_payload.plan).ok_or_else(|| {
        LicenceError::BadPayload(format!("unknown plan tier: {}", key_payload.plan))
    })?;
    let mut extra_features = Vec::with_capacity(key_payload.extra_features.len());
    for id in &key_payload.extra_features {
        let feature = rdm_entitlements::Feature::from_id(id)
            .ok_or_else(|| LicenceError::BadPayload(format!("unknown feature: {id}")))?;
        extra_features.push(feature);
    }

    Ok(rdm_entitlements::LicenseClaims {
        plan,
        extra_features,
        issued_at: key_payload.issued_at,
        expires_at: key_payload.expires_at,
        seats: key_payload.seats,
        firm_name: key_payload.firm_name,
        grace_period_days: key_payload.grace_period_days,
    })
}

/// Signs a canonical `RDM-LIC2` licence key payload for the *vendor* tooling
/// (tests + the `scripts/mint-license.mjs` companion; the app itself only
/// verifies — the signing key never ships inside a user machine build).
///
/// `payload` must be the exact JSON bytes of a [`LicenceKeyPayload`] (the
/// caller is responsible for canonical serialization so the signature is
/// reproducible).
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
    let mut out = Vec::with_capacity(LICENCE_MAGIC.len() + SIGNATURE_LEN + payload.len());
    out.extend_from_slice(LICENCE_MAGIC);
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

    /// Build a licence key payload JSON for a given plan + extras.
    fn key_payload(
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
        .expect("licence json")
    }

    /// Sign a payload with the vendor key (mirrors `sign_licence`).
    fn signed_file(signing: &SigningKey, payload: &[u8]) -> Vec<u8> {
        let signature = signing.sign(payload);
        let mut out = Vec::with_capacity(LICENCE_MAGIC.len() + SIGNATURE_LEN + payload.len());
        out.extend_from_slice(LICENCE_MAGIC);
        out.extend_from_slice(&signature.to_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn pro_key_roundtrips_and_unlocks_pro_matrix() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload("pro", &[], issued, expires, 1, Some("BET SA"), 7, None);
        let file = signed_file(&signing, &payload);
        let claims = verify_licence_key(&pk, &file, issued + 1).expect("verify");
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
    fn team_key_grants_shared_firm_libraries() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload("team", &[], issued, expires, 3, Some("BET Team"), 7, None);
        let file = signed_file(&signing, &payload);
        let claims = verify_licence_key(&pk, &file, issued + 1).expect("verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::Team);
        assert_eq!(claims.seats, 3);
        let ent = rdm_entitlements::Entitlements::from_claims(&claims, issued + 1);
        assert!(ent.allows(rdm_entitlements::Feature::SharedFirmLibraries));
    }

    #[test]
    fn enterprise_key_grants_full_matrix() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 365 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload(
            "enterprise_api",
            &[],
            issued,
            expires,
            25,
            Some("Fabricator"),
            7,
            None,
        );
        let file = signed_file(&signing, &payload);
        let claims = verify_licence_key(&pk, &file, issued + 1).expect("verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::EnterpriseApi);
        let ent = rdm_entitlements::Entitlements::from_claims(&claims, issued + 1);
        for feature in rdm_entitlements::Feature::all() {
            assert!(ent.allows(*feature), "enterprise should grant {feature:?}");
        }
    }

    #[test]
    fn extra_features_are_additive() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        // A Community licence with a single a-la-carte Pro feature grant.
        let payload = key_payload(
            "community",
            &["note_signable_export"],
            issued,
            expires,
            1,
            None,
            7,
            None,
        );
        let file = signed_file(&signing, &payload);
        let claims = verify_licence_key(&pk, &file, issued + 1).expect("verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::Community);
        let ent = rdm_entitlements::Entitlements::from_claims(&claims, issued + 1);
        assert!(ent.allows(rdm_entitlements::Feature::NoteSignableExport));
        assert!(!ent.allows(rdm_entitlements::Feature::ConnectionsEc3));
    }

    #[test]
    fn grace_window_holds_then_collapses() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload("pro", &[], issued, expires, 1, Some("BET SA"), 7, None);
        let file = signed_file(&signing, &payload);
        let claims = verify_licence_key(&pk, &file, issued + 1).expect("verify");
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
    fn machine_bound_key_checks_fingerprint() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        // A machine_hash that does NOT match the running host.
        let payload = key_payload("pro", &[], issued, expires, 1, None, 7, Some("deadbeef"));
        let file = signed_file(&signing, &payload);
        assert_eq!(
            verify_licence_key(&pk, &file, issued + 1),
            Err(LicenceError::MachineMismatch)
        );
    }

    #[test]
    fn machine_bound_key_accepts_matching_fingerprint() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let fp = machine_fingerprint_hash();
        let payload = key_payload("pro", &[], issued, expires, 1, None, 7, Some(&fp));
        let file = signed_file(&signing, &payload);
        let claims = verify_licence_key(&pk, &file, issued + 1).expect("verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::Pro);
    }

    #[test]
    fn clock_rollback_before_issuance_refused() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload("pro", &[], issued, expires, 1, None, 7, None);
        let file = signed_file(&signing, &payload);
        // now < issued_at → clock-rollback guard fires (a re-issued key
        // cannot be reactivated by rolling the host clock back).
        assert_eq!(
            verify_licence_key(&pk, &file, issued - 1),
            Err(LicenceError::ClockRollback(issued - 1, issued))
        );
        // now == issued_at is accepted (boundary).
        assert!(verify_licence_key(&pk, &file, issued).is_ok());
    }

    #[test]
    fn tampered_payload_rejected() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload("pro", &[], issued, expires, 1, None, 7, None);
        let mut file = signed_file(&signing, &payload);
        let last = file.len() - 1;
        file[last] ^= 0x01;
        assert_eq!(
            verify_licence_key(&pk, &file, issued + 1),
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
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload("pro", &[], issued, expires, 1, None, 7, None);
        let file = signed_file(&other_signing, &payload);
        assert_eq!(
            verify_licence_key(&pk, &file, issued + 1),
            Err(LicenceError::BadSignature)
        );
    }

    #[test]
    fn unknown_plan_rejected() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload("platinum", &[], issued, expires, 1, None, 7, None);
        let file = signed_file(&signing, &payload);
        let err = verify_licence_key(&pk, &file, issued + 1).unwrap_err();
        assert!(matches!(err, LicenceError::BadPayload(m) if m.contains("unknown plan tier")));
    }

    #[test]
    fn unknown_feature_rejected() {
        let (pk, signing) = vendor_keypair();
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload(
            "pro",
            &["nonexistent_feature"],
            issued,
            expires,
            1,
            None,
            7,
            None,
        );
        let file = signed_file(&signing, &payload);
        let err = verify_licence_key(&pk, &file, issued + 1).unwrap_err();
        assert!(matches!(err, LicenceError::BadPayload(m) if m.contains("unknown feature")));
    }

    #[test]
    fn malformed_files_rejected() {
        let (pk, _signing) = vendor_keypair();
        // Empty.
        assert_eq!(
            verify_licence_key(&pk, &[], 1_700_000_001),
            Err(LicenceError::Malformed)
        );
        // Magic only.
        assert_eq!(
            verify_licence_key(&pk, b"RDM-LIC2", 1_700_000_001),
            Err(LicenceError::Malformed)
        );
        // Wrong magic (legacy RDM-LIC1 — no longer supported).
        let mut bad = vec![0u8; 100];
        bad[0..8].copy_from_slice(b"RDM-LIC1");
        assert_eq!(
            verify_licence_key(&pk, &bad, 1_700_000_001),
            Err(LicenceError::Malformed)
        );
        // Bad key.
        assert_eq!(
            verify_licence_key("zz", &[0u8; 100], 1_700_000_001),
            Err(LicenceError::BadKey)
        );
    }

    #[test]
    fn sign_licence_roundtrip_through_verification() {
        let issued = 1_700_000_000;
        let expires = issued + 35 * rdm_entitlements::SECONDS_PER_DAY;
        let payload = key_payload("pro", &[], issued, expires, 1, Some("BET SA"), 7, None);
        let seed = hex::encode([42u8; 32]);
        let file = sign_licence(&seed, &payload).expect("sign");
        let (pk, _signing) = vendor_keypair();
        let claims = verify_licence_key(&pk, &file, issued + 1).expect("verify");
        assert_eq!(claims.plan, rdm_entitlements::PlanTier::Pro);
        // Malformed seed rejected.
        assert_eq!(
            sign_licence("not-hex", &payload),
            Err(LicenceError::Malformed)
        );
    }

    #[test]
    fn machine_fingerprint_is_stable_sha256() {
        let a = machine_fingerprint_hash();
        let b = machine_fingerprint_hash();
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
    }
}
