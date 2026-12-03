//! Offline update policy (M18.24 + Commercial Desktop Release Readiness):
//! the default is **OFF** and the only accepted update path on an
//! air-gapped machine is an "import update bundle" whose manifest must
//! carry a valid Ed25519 signature over the bundle metadata (version,
//! platform target, artifact names, SHA-256 sums). A tampered bundle is
//! rejected before anything is written to disk.
//!
//! The online auto-updater (`tauri-plugin-updater`, desktop shell) is
//! only ever *initialized* when the user explicitly flipped
//! `DesktopSettings.updates_enabled` — a fresh install never phones
//! home.
//!
//! Release-manifest verification (this milestone) enforces, in order:
//!
//! 1. **Ed25519 signature** over the manifest bytes (existing — rejects
//!    foreign or tampered bundles);
//! 2. **Platform target** — every artifact MUST carry an explicit `platform`
//!    tag matching [`PlatformTarget::current`] (legacy untagged
//!    `platform: None` artifacts are REJECTED — no backward-compat: a
//!    manifest with an untagged artifact is refused with
//!    [`UpdateError::NoPlatformArtifact`], and a manifest whose artifact
//!    targets another platform is refused with
//!    [`UpdateError::WrongPlatform`] before the host-coverage check);
//! 3. **SHA-256 artifact digests** — the imported bytes are re-hashed
//!    and compared to the signed sums (existing);
//! 4. **Monotonic SemVer** — a manifest whose `version` is not strictly
//!    greater than the running `current_version` is rejected, so a
//!    downgrade attack that re-signs an old (still-valid) manifest is
//!    refused even though the signature itself verifies.

use ed25519_dalek::Signature;
use ed25519_dalek::VerifyingKey;
use serde::Deserialize;
use serde::Serialize;

/// Update bundle manifest (UTF-8 JSON signed as a whole).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct UpdateManifest {
    /// Update version (`3.0.0`) — SemVer, compared against the running
    /// version by [`verify_manifest_for_current`].
    pub version: String,
    /// Release notes summary shown before install.
    #[serde(default)]
    pub notes: String,
    /// Bundle artifacts with their SHA-256 sums (hex) and platform tag.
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
    /// Target platform this artifact installs on. REQUIRED (no backward-
    /// compat): every artifact in an `UpdateManifest` MUST carry an explicit
    /// `platform` matching [`PlatformTarget::current`]. A missing tag
    /// (`None`) is refused with [`UpdateError::NoPlatformArtifact`]; a tag
    /// for another platform is refused with [`UpdateError::WrongPlatform`].
    /// The field stays `Option` on the wire so a manifest that omits it
    /// surfaces a typed `NoPlatformArtifact` instead of a serde failure.
    #[serde(default)]
    pub platform: Option<PlatformTarget>,
}

/// Canonical platform targets the release pipeline produces (matches the
/// matrix in `.github/workflows/release-desktop.yml`). The wire ids are
/// stable across the Rust engine, the signing manifest and the CI matrix
/// — never rename a variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum PlatformTarget {
    /// `aarch64-apple-darwin` (Apple Silicon Mac).
    #[serde(rename = "darwin-aarch64")]
    DarwinAarch64,
    /// `x86_64-apple-darwin` (Intel Mac).
    #[serde(rename = "darwin-x86_64")]
    DarwinX86_64,
    /// `x86_64-pc-windows-msvc` (64-bit Windows).
    #[serde(rename = "windows-x86_64")]
    WindowsX86_64,
    /// `x86_64-unknown-linux-gnu` (Linux AppImage / deb / rpm).
    #[serde(rename = "linux-x86_64")]
    LinuxX86_64,
}

impl PlatformTarget {
    /// The canonical wire id of this target.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            PlatformTarget::DarwinAarch64 => "darwin-aarch64",
            PlatformTarget::DarwinX86_64 => "darwin-x86_64",
            PlatformTarget::WindowsX86_64 => "windows-x86_64",
            PlatformTarget::LinuxX86_64 => "linux-x86_64",
        }
    }

    /// Parses a wire id (`None` for an unknown id so the verifier maps it
    /// to a typed `BadPayload` instead of panicking).
    #[must_use]
    pub fn from_id(id: &str) -> Option<PlatformTarget> {
        match id {
            "darwin-aarch64" => Some(PlatformTarget::DarwinAarch64),
            "darwin-x86_64" => Some(PlatformTarget::DarwinX86_64),
            "windows-x86_64" => Some(PlatformTarget::WindowsX86_64),
            "linux-x86_64" => Some(PlatformTarget::LinuxX86_64),
            _ => None,
        }
    }

    /// Resolves the platform target of the *running* host — the value the
    /// downgrade + platform-target gate compares artifact tags against.
    /// Build-tagged so a cross-compile never lies about its target.
    #[must_use]
    pub fn current() -> PlatformTarget {
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        {
            PlatformTarget::DarwinAarch64
        }
        #[cfg(all(target_os = "macos", target_arch = "x86_64"))]
        {
            PlatformTarget::DarwinX86_64
        }
        #[cfg(all(target_os = "windows", target_arch = "x86_64"))]
        {
            PlatformTarget::WindowsX86_64
        }
        #[cfg(all(target_os = "linux", target_arch = "x86_64"))]
        {
            PlatformTarget::LinuxX86_64
        }
        // The release pipeline does not ship to other targets yet; the
        // gate refuses a manifest whose artifacts target an unknown host
        // rather than silently skipping it.
        #[cfg(not(any(
            all(target_os = "macos", target_arch = "aarch64"),
            all(target_os = "macos", target_arch = "x86_64"),
            all(target_os = "windows", target_arch = "x86_64"),
            all(target_os = "linux", target_arch = "x86_64"),
        )))]
        {
            compile_error!(
                "rdm-desktop-core::updates: PlatformTarget::current has no \
                 arm for this target — add a release-matrix entry or restrict \
                 the build to a supported target."
            );
        }
    }
}

impl std::fmt::Display for PlatformTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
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
    /// The manifest carries no artifact matching the host platform.
    #[error("update manifest carries no artifact for platform {0}")]
    NoPlatformArtifact(String),
    /// An artifact targets a platform other than the running host (a
    /// cross-platform downgrade vector).
    #[error(
        "artifact {0} targets platform {1} but the running host is {2} — refusing cross-platform install"
    )]
    WrongPlatform(String, String, String),
    /// The manifest `version` is not strictly greater than the running
    /// version (a downgrade attack — even a re-signed old manifest is
    /// refused).
    #[error("update version {0} is not greater than the running version {1} — downgrade refused")]
    Downgrade(String, String),
    /// The manifest or running `version` is not valid SemVer.
    #[error("version is not valid SemVer: {0}")]
    BadSemver(String),
}

/// Signed-manifest file layout: `RDM-UPD1` magic + 64-byte Ed25519
/// signature + manifest JSON bytes.
pub const MANIFEST_MAGIC: &[u8; 8] = b"RDM-UPD1";

/// Parsed but not-yet-SemVer-checked SemVer (major.minor.patch, no
/// pre-release/build metadata — the release pipeline never ships a
/// pre-release to the auto-updater).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
}

/// Parses a `major.minor.patch` SemVer string. Returns `None` for
/// anything else (pre-releases, build metadata, non-numeric components).
fn parse_semver(s: &str) -> Option<SemVer> {
    let mut parts = s.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
    })
}

/// Verifies a signed manifest and returns the parsed metadata (signature
/// and structure only — no platform or downgrade gate; the import-update
/// flow that has no running version uses this entry point).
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

/// Verifies a signed manifest **and** applies the platform + SemVer
/// downgrade gates against the running host — the entry point the desktop
/// shell's auto-updater calls before staging any artifact.
///
/// - `current_version` is the running app version (`major.minor.patch`);
///   the manifest `version` must be strictly greater or
///   [`UpdateError::Downgrade`] is returned (a re-signed old manifest is
///   refused even though its signature verifies).
/// - Every artifact carried by the manifest MUST carry an explicit
///   `platform` tag matching [`PlatformTarget::current`] (no backward-
///   compat: legacy untagged `platform: None` artifacts are refused). An
///   artifact targeting another platform is refused with
///   [`UpdateError::WrongPlatform`] before the host-coverage check; an
///   artifact with no platform tag is refused with
///   [`UpdateError::NoPlatformArtifact`]; a manifest with no host-matching
///   artifact is likewise refused with [`UpdateError::NoPlatformArtifact`].
///
/// # Errors
///
/// Returns [`UpdateError`] on any signature, structure, platform or
/// SemVer failure.
pub fn verify_manifest_for_current(
    public_key_hex: &str,
    signed_manifest: &[u8],
    current_version: &str,
) -> Result<UpdateManifest, UpdateError> {
    let manifest = verify_manifest(public_key_hex, signed_manifest)?;
    let current = parse_semver(current_version)
        .ok_or_else(|| UpdateError::BadSemver(current_version.to_owned()))?;
    let incoming = parse_semver(&manifest.version)
        .ok_or_else(|| UpdateError::BadSemver(manifest.version.clone()))?;
    if incoming <= current {
        return Err(UpdateError::Downgrade(
            manifest.version.clone(),
            current_version.to_owned(),
        ));
    }
    let host = PlatformTarget::current();
    // Every artifact MUST carry an explicit platform tag (no backward-compat:
    // a manifest with an untagged artifact is refused outright). An artifact
    // targeting another platform is the more specific failure (a
    // cross-platform downgrade vector) and short-circuits before the
    // host-coverage check below.
    for artifact in &manifest.artifacts {
        match artifact.platform {
            None => {
                return Err(UpdateError::NoPlatformArtifact(format!(
                    "{} (missing platform tag)",
                    artifact.name
                )));
            }
            Some(p) if p != host => {
                return Err(UpdateError::WrongPlatform(
                    artifact.name.clone(),
                    p.as_str().to_owned(),
                    host.as_str().to_owned(),
                ));
            }
            Some(_) => {}
        }
    }
    // Every artifact is now host-targeted. At least one must be present or
    // the manifest is a no-op for this host.
    let has_host_artifact = manifest.artifacts.iter().any(|a| a.platform == Some(host));
    if !has_host_artifact {
        return Err(UpdateError::NoPlatformArtifact(host.as_str().to_owned()));
    }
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
                {"name": format!("{}_3.0.0_amd64.AppImage", rdm_model::brand::BRAND_SLUG), "sha256": "abc123", "size_bytes": 10}
            ]
        }))
        .expect("manifest json")
    }

    /// A multi-platform manifest whose host artifact targets the running
    /// host (used by the downgrade + platform-target tests).
    fn manifest_json_with_platform(version: &str, platform: PlatformTarget) -> Vec<u8> {
        let slug = rdm_model::brand::BRAND_SLUG;
        let ext = match platform {
            PlatformTarget::DarwinAarch64 | PlatformTarget::DarwinX86_64 => "dmg",
            PlatformTarget::WindowsX86_64 => "exe",
            PlatformTarget::LinuxX86_64 => "AppImage",
        };
        let name = format!("{slug}_{version}_{ext}");
        serde_json::to_vec(&json!({
            "version": version,
            "notes": "Release",
            "artifacts": [
                {"name": name, "sha256": "deadbeef", "size_bytes": 1, "platform": platform.as_str()}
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
        let artifact = format!("{}_3.0.0_amd64.AppImage", rdm_model::brand::BRAND_SLUG);
        let artifacts = vec![(artifact.clone(), b"corrupted!".to_vec())];
        assert_eq!(
            verify_bundle(&manifest, &artifacts),
            Err(UpdateError::HashMismatch(artifact))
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

    // ----- New: platform target + SemVer downgrade protection -----

    #[test]
    fn platform_target_wire_ids_round_trip() {
        for target in [
            PlatformTarget::DarwinAarch64,
            PlatformTarget::DarwinX86_64,
            PlatformTarget::WindowsX86_64,
            PlatformTarget::LinuxX86_64,
        ] {
            assert_eq!(
                PlatformTarget::from_id(target.as_str()),
                Some(target),
                "{target} round-trip"
            );
        }
        assert!(PlatformTarget::from_id("no-such-target").is_none());
    }

    #[test]
    fn platform_target_current_matches_a_known_target() {
        // The current host must resolve to one of the four shipped targets
        // (the compile_error! arm guarantees this at build time, but the
        // test pins the invariant for documentation).
        let current = PlatformTarget::current();
        assert!(matches!(
            current,
            PlatformTarget::DarwinAarch64
                | PlatformTarget::DarwinX86_64
                | PlatformTarget::WindowsX86_64
                | PlatformTarget::LinuxX86_64
        ));
    }

    #[test]
    fn downgrade_refused_even_with_valid_signature() {
        let (pk, signing) = vendor();
        let host = PlatformTarget::current();
        // Manifest version 2.0.0 < running 3.0.0 → downgrade refused.
        let file = signed(&signing, &manifest_json_with_platform("2.0.0", host));
        let err = verify_manifest_for_current(&pk, &file, "3.0.0").unwrap_err();
        assert_eq!(
            err,
            UpdateError::Downgrade("2.0.0".to_owned(), "3.0.0".to_owned())
        );
    }

    #[test]
    fn equal_version_refused() {
        let (pk, signing) = vendor();
        let host = PlatformTarget::current();
        // Equal versions are refused (the gate is strictly greater).
        let file = signed(&signing, &manifest_json_with_platform("3.0.0", host));
        let err = verify_manifest_for_current(&pk, &file, "3.0.0").unwrap_err();
        assert_eq!(
            err,
            UpdateError::Downgrade("3.0.0".to_owned(), "3.0.0".to_owned())
        );
    }

    #[test]
    fn higher_version_with_host_artifact_accepted() {
        let (pk, signing) = vendor();
        let host = PlatformTarget::current();
        let file = signed(&signing, &manifest_json_with_platform("3.1.0", host));
        let manifest = verify_manifest_for_current(&pk, &file, "3.0.0").expect("accept upgrade");
        assert_eq!(manifest.version, "3.1.0");
        assert_eq!(manifest.artifacts[0].platform, Some(host));
    }

    #[test]
    fn wrong_platform_artifact_refused() {
        let (pk, signing) = vendor();
        let host = PlatformTarget::current();
        // Pick a target that is NOT the running host.
        let other = [
            PlatformTarget::DarwinAarch64,
            PlatformTarget::DarwinX86_64,
            PlatformTarget::WindowsX86_64,
            PlatformTarget::LinuxX86_64,
        ]
        .into_iter()
        .find(|t| *t != host)
        .expect("at least one other target exists");
        let file = signed(&signing, &manifest_json_with_platform("3.1.0", other));
        let err = verify_manifest_for_current(&pk, &file, "3.0.0").unwrap_err();
        assert!(matches!(err, UpdateError::WrongPlatform(_, _, _)));
    }

    #[test]
    fn no_platform_artifact_refused() {
        let (pk, signing) = vendor();
        // A manifest that carries a platform tag but for none of the
        // host's targets — build a multi-platform manifest where every
        // artifact targets a non-host platform.
        let host = PlatformTarget::current();
        let other = [
            PlatformTarget::DarwinAarch64,
            PlatformTarget::DarwinX86_64,
            PlatformTarget::WindowsX86_64,
            PlatformTarget::LinuxX86_64,
        ]
        .into_iter()
        .find(|t| *t != host)
        .expect("at least one other target exists");
        let payload = serde_json::to_vec(&json!({
            "version": "3.1.0",
            "notes": "Release",
            "artifacts": [
                {"name": "other-only", "sha256": "00", "size_bytes": 1, "platform": other.as_str()}
            ]
        }))
        .expect("json");
        let file = signed(&signing, &payload);
        // The single artifact targets `other` → WrongPlatform wins over
        // NoPlatformArtifact (the loop short-circuits on the first
        // mismatched artifact), proving the cross-platform guard fires
        // even when no host artifact exists.
        let err = verify_manifest_for_current(&pk, &file, "3.0.0").unwrap_err();
        assert!(matches!(err, UpdateError::WrongPlatform(_, _, _)));
    }

    #[test]
    fn untagged_artifact_refused_no_backward_compat() {
        let (pk, signing) = vendor();
        // A manifest whose artifact omits the platform tag (the legacy
        // single-artifact shape) is REFUSED — no backward-compat. Every
        // artifact must explicitly carry a platform matching the host.
        let payload = serde_json::to_vec(&json!({
            "version": "3.1.0",
            "notes": "Release",
            "artifacts": [
                {"name": "legacy-untagged", "sha256": "00", "size_bytes": 1}
            ]
        }))
        .expect("json");
        let file = signed(&signing, &payload);
        let err = verify_manifest_for_current(&pk, &file, "3.0.0").unwrap_err();
        assert!(matches!(
            err,
            UpdateError::NoPlatformArtifact(msg) if msg.contains("legacy-untagged")
                && msg.contains("missing platform tag")
        ));
    }

    #[test]
    fn empty_artifacts_refused() {
        let (pk, signing) = vendor();
        // A manifest with no artifacts at all has no host-matching artifact.
        let payload = serde_json::to_vec(&json!({
            "version": "3.1.0",
            "notes": "Release",
            "artifacts": []
        }))
        .expect("json");
        let file = signed(&signing, &payload);
        let err = verify_manifest_for_current(&pk, &file, "3.0.0").unwrap_err();
        assert!(matches!(err, UpdateError::NoPlatformArtifact(_)));
    }

    #[test]
    fn bad_semver_running_version_refused() {
        let (pk, signing) = vendor();
        let host = PlatformTarget::current();
        let file = signed(&signing, &manifest_json_with_platform("3.1.0", host));
        let err = verify_manifest_for_current(&pk, &file, "not-a-version").unwrap_err();
        assert_eq!(err, UpdateError::BadSemver("not-a-version".to_owned()));
    }

    #[test]
    fn bad_semver_manifest_version_refused() {
        let (pk, signing) = vendor();
        let payload = serde_json::to_vec(&json!({
            "version": "v3.1.0-rc1",
            "notes": "Release",
            "artifacts": []
        }))
        .expect("json");
        let file = signed(&signing, &payload);
        let err = verify_manifest_for_current(&pk, &file, "3.0.0").unwrap_err();
        assert_eq!(err, UpdateError::BadSemver("v3.1.0-rc1".to_owned()));
    }

    #[test]
    fn semver_major_minor_patch_compared() {
        let (pk, signing) = vendor();
        let host = PlatformTarget::current();
        // 3.0.10 > 3.0.0 → accepted.
        let file = signed(&signing, &manifest_json_with_platform("3.0.10", host));
        assert!(verify_manifest_for_current(&pk, &file, "3.0.0").is_ok());
        // 3.1.0 > 3.0.10 → accepted.
        let file = signed(&signing, &manifest_json_with_platform("3.1.0", host));
        assert!(verify_manifest_for_current(&pk, &file, "3.0.10").is_ok());
        // 4.0.0 > 3.99.99 → accepted.
        let file = signed(&signing, &manifest_json_with_platform("4.0.0", host));
        assert!(verify_manifest_for_current(&pk, &file, "3.99.99").is_ok());
        // 3.0.0 > 3.0.0 → refused (equal).
        let file = signed(&signing, &manifest_json_with_platform("3.0.0", host));
        assert!(matches!(
            verify_manifest_for_current(&pk, &file, "3.0.0"),
            Err(UpdateError::Downgrade(_, _))
        ));
    }
}
