//! Offline update policy (M18.24): the default is **OFF** and the only
//! accepted update path on an air-gapped machine is an "import update
//! bundle" whose manifest must carry a valid Ed25519 signature over the
//! bundle metadata (version, artifact names, SHA-256 sums). A tampered
//! bundle is rejected before anything is written to disk.
//!
//! The online auto-updater (`tauri-plugin-updater`, desktop shell) is
//! only ever *initialized* when the user explicitly flipped
//! `DesktopSettings.updates_enabled` — a fresh install never phones
//! home.

use ed25519_dalek::Signature;
use ed25519_dalek::VerifyingKey;
use serde::Deserialize;

/// Update bundle manifest (UTF-8 JSON signed as a whole).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UpdateManifest {
    /// Update version (`3.0.0`).
    pub version: String,
    /// Release notes summary shown before install.
    #[serde(default)]
    pub notes: String,
    /// Bundle artifacts with their SHA-256 sums (hex).
    pub artifacts: Vec<UpdateArtifact>,
}

/// One bundle artifact (installer, WebView2 offline runtime, ...).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UpdateArtifact {
    /// File name inside the bundle.
    pub name: String,
    /// Lowercase SHA-256 hex of the artifact bytes.
    pub sha256: String,
    /// Byte size (informational, pre-flight space check).
    #[serde(default)]
    pub size_bytes: u64,
}

/// Update verification failures.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum UpdateError {
    /// The manifest is not parseable JSON.
    #[error("update manifest is not valid JSON: {0}")]
    Malformed(String),
    /// The Ed25519 signature over the manifest bytes failed.
    #[error("update manifest signature verification failed (tampered or foreign bundle)")]
    BadSignature,
    /// The embedded public key is invalid.
    #[error("update public key is malformed")]
    BadKey,
    /// The artifact bytes do not match the signed SHA-256 sum.
    #[error("artifact {0} hash mismatch — bundle corrupted or tampered")]
    HashMismatch(String),
    /// The bundle contains an artifact that the signed manifest does not
    /// list (additive tampering).
    #[error("artifact {0} is not covered by the signed manifest")]
    UnlistedArtifact(String),
}

/// Signed-manifest file layout: `RDM-UPD1` magic + 64-byte Ed25519
/// signature + manifest JSON bytes.
pub const MANIFEST_MAGIC: &[u8; 8] = b"RDM-UPD1";

/// Verifies a signed manifest and returns the parsed metadata.
///
/// # Errors
///
/// Returns [`UpdateError`] on malformed JSON, bad signature or bad key.
pub fn verify_manifest(
    public_key_hex: &str,
    signed_manifest: &[u8],
) -> Result<UpdateManifest, UpdateError> {
    if signed_manifest.len() < MANIFEST_MAGIC.len() + 64 {
        return Err(UpdateError::Malformed("too short".to_owned()));
    }
    if &signed_manifest[0..8] != MANIFEST_MAGIC {
        return Err(UpdateError::Malformed("bad magic".to_owned()));
    }
    let key_bytes = hex::decode(public_key_hex).map_err(|_| UpdateError::BadKey)?;
    let key = VerifyingKey::from_bytes(&key_bytes.try_into().map_err(|_| UpdateError::BadKey)?)
        .map_err(|_| UpdateError::BadKey)?;
    let signature_bytes: [u8; 64] = signed_manifest[8..72]
        .try_into()
        .map_err(|_| UpdateError::Malformed("signature slice".to_owned()))?;
    let signature = Signature::from_bytes(&signature_bytes);
    let payload = &signed_manifest[72..];
    key.verify_strict(payload, &signature)
        .map_err(|_| UpdateError::BadSignature)?;
    let manifest: UpdateManifest =
        serde_json::from_slice(payload).map_err(|e| UpdateError::Malformed(e.to_string()))?;
    Ok(manifest)
}

/// Verifies every bundle artifact against the signed manifest sums (the
/// import-update-bundle dialog runs this before staging anything).
///
/// # Errors
///
/// Returns [`UpdateError::HashMismatch`] for a corrupted artifact and
/// [`UpdateError::UnlistedArtifact`] for an uncovered file.
pub fn verify_bundle(
    manifest: &UpdateManifest,
    artifacts: &[(String, Vec<u8>)],
) -> Result<(), UpdateError> {
    use sha2::Digest;
    for (name, bytes) in artifacts {
        let Some(expected) = manifest.artifacts.iter().find(|a| &a.name == name) else {
            return Err(UpdateError::UnlistedArtifact(name.clone()));
        };
        let digest = sha2::Sha256::digest(bytes);
        let hex_digest = hex::encode(digest);
        if hex_digest != expected.sha256.to_ascii_lowercase() {
            return Err(UpdateError::HashMismatch(name.clone()));
        }
    }
    for signed in &manifest.artifacts {
        if !artifacts.iter().any(|(name, _)| name == &signed.name) {
            return Err(UpdateError::HashMismatch(format!(
                "{} (missing from bundle)",
                signed.name
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::Signer;
    use ed25519_dalek::SigningKey;
    use serde_json::json;

    fn vendor() -> (String, SigningKey) {
        let seed = [11u8; 32];
        let signing = SigningKey::from_bytes(&seed);
        (hex::encode(signing.verifying_key().to_bytes()), signing)
    }

    fn manifest_json() -> Vec<u8> {
        serde_json::to_vec(&json!({
            "version": "3.0.0",
            "notes": "Sparse eigensolver release",
            "artifacts": [
                {"name": "rdm-studio_3.0.0_amd64.AppImage", "sha256": "abc123", "size_bytes": 10}
            ]
        }))
        .expect("manifest json")
    }

    fn signed(signing: &SigningKey, payload: &[u8]) -> Vec<u8> {
        let signature = signing.sign(payload);
        let mut out = Vec::with_capacity(72 + payload.len());
        out.extend_from_slice(MANIFEST_MAGIC);
        out.extend_from_slice(&signature.to_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn tampered_bundle_rejected() {
        let (pk, signing) = vendor();
        let mut file = signed(&signing, &manifest_json());
        let last = file.len() - 1;
        file[last] ^= 0x01;
        assert_eq!(verify_manifest(&pk, &file), Err(UpdateError::BadSignature));
    }

    #[test]
    fn valid_manifest_roundtrip() {
        let (pk, signing) = vendor();
        let file = signed(&signing, &manifest_json());
        let manifest = verify_manifest(&pk, &file).expect("verify");
        assert_eq!(manifest.version, "3.0.0");
        assert_eq!(manifest.artifacts.len(), 1);
    }

    #[test]
    fn artifact_hash_mismatch_rejected() {
        let (pk, signing) = vendor();
        let file = signed(&signing, &manifest_json());
        let manifest = verify_manifest(&pk, &file).expect("verify");
        let artifacts = vec![(
            "rdm-studio_3.0.0_amd64.AppImage".to_owned(),
            b"corrupted!".to_vec(),
        )];
        assert_eq!(
            verify_bundle(&manifest, &artifacts),
            Err(UpdateError::HashMismatch(
                "rdm-studio_3.0.0_amd64.AppImage".to_owned()
            ))
        );
    }

    #[test]
    fn unlisted_artifact_rejected() {
        let (pk, signing) = vendor();
        let file = signed(&signing, &manifest_json());
        let manifest = verify_manifest(&pk, &file).expect("verify");
        let artifacts = vec![("extra.so".to_owned(), vec![0u8; 10])];
        assert_eq!(
            verify_bundle(&manifest, &artifacts),
            Err(UpdateError::UnlistedArtifact("extra.so".to_owned()))
        );
    }

    #[test]
    fn missing_artifact_rejected() {
        let (pk, signing) = vendor();
        let file = signed(&signing, &manifest_json());
        let manifest = verify_manifest(&pk, &file).expect("verify");
        assert!(verify_bundle(&manifest, &[]).is_err());
    }

    #[test]
    fn unsigned_manifest_rejected() {
        let (pk, _signing) = vendor();
        let unsigned = manifest_json();
        // Unsigned bytes longer than 72 fail the magic check; short ones
        // the length check — both are hard rejections.
        assert!(matches!(
            verify_manifest(&pk, &unsigned),
            Err(UpdateError::Malformed(_))
        ));
        assert_eq!(
            verify_manifest(&pk, b"RDM-UPD1"),
            Err(UpdateError::Malformed("too short".to_owned()))
        );
    }
}
