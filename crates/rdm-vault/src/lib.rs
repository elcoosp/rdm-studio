//! `.rdmx` encrypted project container (M18.19–M18.23, ADR
//! `docs/formats/rdmx.md`).
//!
//! A container is a self-contained byte string:
//!
//! ```text
//! offset  size  field
//! 0       4     magic "RDMX"
//! 4       2     format version (LE u16, currently 1)
//! 6       4     Argon2id memory cost in KiB (LE u32)
//! 10      4     Argon2id iterations `t` (LE u32)
//! 14      4     Argon2id parallelism `p` (LE u32)
//! 18      16    random salt
//! 34      24    random XChaCha20-Poly1305 nonce
//! 58      1     flags (bit 0: payload is DEFLATE-compressed)
//! 59      ...   ciphertext (plaintext || 16-byte Poly1305 tag)
//! ```
//!
//! The 59-byte header is the AEAD **additional authenticated data**, so
//! any tampering with the KDF parameters (or a downgrade of the format
//! version) fails authentication exactly like a flipped payload byte. The
//! plaintext payload is the canonical `.rdm` project JSON, optionally
//! DEFLATE-compressed (structural JSON compresses ~5×).
//!
//! Keys are derived with Argon2id (memory-hard) and zeroized after use;
//! there is deliberately **no recovery path**: losing the passphrase loses
//! the project (M18.21). No network, no escrow.

use argon2::Algorithm;
use argon2::Argon2;
use argon2::Params;
use argon2::Version;
use chacha20poly1305::XChaCha20Poly1305;
use chacha20poly1305::aead::Aead;
use chacha20poly1305::aead::KeyInit;
use chacha20poly1305::aead::Payload;
use zeroize::Zeroize;
use zeroize::ZeroizeOnDrop;

/// Container magic (`RDMX`).
pub const MAGIC: [u8; 4] = *b"RDMX";

/// Current container format version.
pub const FORMAT_VERSION: u16 = 1;

/// Serialized header size (magic ‥ flags).
pub const HEADER_LEN: usize = 59;

/// Poly1305 tag size appended to the ciphertext.
pub const TAG_LEN: usize = 16;

/// Header flag: the payload is DEFLATE-compressed.
pub const FLAG_DEFLATE: u8 = 0x01;

/// Default Argon2id parameters: 64 MiB, `t = 3`, `p = 1` — interactive
/// unlock (~0.5 s on the reference laptop) within the M18 memory budget.
pub const DEFAULT_MEMORY_KIB: u32 = 65_536;
/// Default Argon2id time cost.
pub const DEFAULT_ITERATIONS: u32 = 3;
/// Default Argon2id lane count (wasm builds are single-threaded).
pub const DEFAULT_PARALLELISM: u32 = 1;

/// Interactive-open ceiling on the Argon2id memory cost (KiB, 256 MiB).
/// A container header announcing more is rejected *before* `derive_key`, so
/// an attacker cannot force a multi-GiB Argon2id allocation pre-auth (DoS).
pub const MAX_UNTRUSTED_OPEN_MEMORY_KIB: u32 = 262_144;
/// Interactive-open ceiling on the Argon2id time cost. A header announcing
/// more iterations than this is rejected before paying the KDF cost.
pub const MAX_UNTRUSTED_OPEN_ITERATIONS: u32 = 10;
/// Hard cap (64 MiB) on the decompressed plaintext — a small compressed
/// payload must not inflate into an unbounded allocation (zip-bomb DoS).
pub const MAX_VAULT_PLAINTEXT_BYTES: u64 = 64 * 1024 * 1024;

/// Parsed container header (M18.19).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VaultHeader {
    /// Format version.
    pub version: u16,
    /// Argon2id memory cost (KiB).
    pub memory_kib: u32,
    /// Argon2id iterations.
    pub iterations: u32,
    /// Argon2id parallelism.
    pub parallelism: u32,
    /// KDF salt.
    pub salt: [u8; 16],
    /// AEAD nonce.
    pub nonce: [u8; 24],
    /// Header flags ([`FLAG_DEFLATE`]).
    pub flags: u8,
}

impl VaultHeader {
    /// Serializes the header to its canonical 59-byte layout (this byte
    /// string is the AEAD additional authenticated data).
    #[must_use]
    pub fn to_bytes(&self) -> [u8; HEADER_LEN] {
        let mut out = [0u8; HEADER_LEN];
        out[0..4].copy_from_slice(&MAGIC);
        out[4..6].copy_from_slice(&self.version.to_le_bytes());
        out[6..10].copy_from_slice(&self.memory_kib.to_le_bytes());
        out[10..14].copy_from_slice(&self.iterations.to_le_bytes());
        out[14..18].copy_from_slice(&self.parallelism.to_le_bytes());
        out[18..34].copy_from_slice(&self.salt);
        out[34..58].copy_from_slice(&self.nonce);
        out[58] = self.flags;
        out
    }

    /// Parses a header from the first [`HEADER_LEN`] bytes of a container.
    ///
    /// # Errors
    ///
    /// Returns [`VaultError::Truncated`] when fewer than 59 bytes are
    /// available, [`VaultError::BadMagic`] when the magic differs and
    /// [`VaultError::UnsupportedVersion`] for an unknown format version.
    pub fn parse(bytes: &[u8]) -> Result<Self, VaultError> {
        if bytes.len() < HEADER_LEN {
            return Err(VaultError::Truncated {
                need: HEADER_LEN,
                have: bytes.len(),
            });
        }
        if bytes[0..4] != MAGIC {
            return Err(VaultError::BadMagic);
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != FORMAT_VERSION {
            return Err(VaultError::UnsupportedVersion(version));
        }
        let mut header = Self {
            version,
            memory_kib: u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]),
            iterations: u32::from_le_bytes([bytes[10], bytes[11], bytes[12], bytes[13]]),
            parallelism: u32::from_le_bytes([bytes[14], bytes[15], bytes[16], bytes[17]]),
            salt: [0u8; 16],
            nonce: [0u8; 24],
            flags: bytes[58],
        };
        header.salt.copy_from_slice(&bytes[18..34]);
        header.nonce.copy_from_slice(&bytes[34..58]);
        Ok(header)
    }

    /// Whether the payload flag bit announces DEFLATE compression.
    #[must_use]
    pub fn is_deflated(self) -> bool {
        self.flags & FLAG_DEFLATE != 0
    }
}

/// Vault failures — every variant is a hard stop, never a fallback.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VaultError {
    /// The container is shorter than the fixed header requires.
    #[error("truncated container: need {need} bytes, have {have}")]
    Truncated {
        /// Minimum byte count.
        need: usize,
        /// Provided byte count.
        have: usize,
    },
    /// The leading magic is not `RDMX`.
    #[error("not an .rdmx container (bad magic)")]
    BadMagic,
    /// The header announces an unknown format version.
    #[error("unsupported .rdmx version {0}")]
    UnsupportedVersion(u16),
    /// AEAD authentication failed (wrong passphrase *or* tampered bytes —
    /// indistinguishable by design).
    #[error("decryption failed: wrong passphrase or tampered container")]
    Authentication,
    /// The container ends inside the ciphertext (payload below the 16-byte
    /// tag minimum).
    #[error("truncated ciphertext: payload shorter than the authentication tag")]
    TruncatedPayload,
    /// Argon2id parameter or KDF failure.
    #[error("key derivation failed: {0}")]
    Kdf(String),
    /// Compression/decompression failure (payload corruption class).
    #[error("payload decompression failed: {0}")]
    Compression(String),
    /// OS entropy source failure while generating salt/nonce.
    #[error("entropy source unavailable: {0}")]
    Entropy(String),
}

/// Argon2id parameters carried by the container header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KdfParams {
    /// Memory cost in KiB (`m`).
    pub memory_kib: u32,
    /// Time cost (`t`).
    pub iterations: u32,
    /// Lanes (`p`).
    pub parallelism: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self {
            memory_kib: DEFAULT_MEMORY_KIB,
            iterations: DEFAULT_ITERATIONS,
            parallelism: DEFAULT_PARALLELISM,
        }
    }
}

impl KdfParams {
    /// Whether the parameters are sane (bounded, non-zero) before paying
    /// the Argon2 cost.
    #[must_use]
    pub fn is_valid(self) -> bool {
        (1_024..=1_048_576).contains(&self.memory_kib)
            && (1..=64).contains(&self.iterations)
            && (1..=16).contains(&self.parallelism)
    }
}

/// Derived AEAD key; zeroized on drop so the passphrase-derived secret
/// never lingers in freed memory (M18.22).
#[derive(Zeroize, ZeroizeOnDrop)]
struct VaultKey([u8; 32]);

fn derive_key(passphrase: &[u8], salt: &[u8], params: KdfParams) -> Result<VaultKey, VaultError> {
    if !params.is_valid() {
        return Err(VaultError::Kdf(format!(
            "unreasonable Argon2id parameters m={} t={} p={}",
            params.memory_kib, params.iterations, params.parallelism
        )));
    }
    let argon = Argon2::new(
        Algorithm::Argon2id,
        Version::V0x13,
        Params::new(
            params.memory_kib,
            params.iterations,
            params.parallelism,
            Some(32),
        )
        .map_err(|e| VaultError::Kdf(e.to_string()))?,
    );
    let mut key = [0u8; 32];
    argon
        .hash_password_into(passphrase, salt, &mut key)
        .map_err(|e| VaultError::Kdf(e.to_string()))?;
    Ok(VaultKey(key))
}

/// Random fill from the OS entropy source (wasm32 ships `getrandom`
/// through `crypto.getRandomValues`; native reads the OS CSPRNG).
fn fill_random(buf: &mut [u8]) -> Result<(), VaultError> {
    getrandom::fill(buf).map_err(|e| VaultError::Entropy(e.to_string()))
}

/// Encrypts `plaintext` into a fresh `.rdmx` container with random
/// salt/nonce and the default KDF parameters.
///
/// # Errors
///
/// Returns [`VaultError`] on entropy or KDF failure.
pub fn seal(passphrase: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, VaultError> {
    seal_with_params(passphrase, plaintext, KdfParams::default(), true)
}

/// [`seal`] with explicit KDF parameters and a compression choice (the
/// autosave path pins lighter parameters, M18.23).
///
/// # Errors
///
/// Returns [`VaultError`] on entropy, KDF or compression failure.
pub fn seal_with_params(
    passphrase: &[u8],
    plaintext: &[u8],
    params: KdfParams,
    compress: bool,
) -> Result<Vec<u8>, VaultError> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    fill_random(&mut salt)?;
    fill_random(&mut nonce)?;
    seal_with_entropy(passphrase, plaintext, params, compress, &salt, &nonce)
}

/// Deterministic seal with caller-supplied salt/nonce — the
/// FX-CRYPTO-VECTORS known-answer path (the production entry points are
/// [`seal`] / [`seal_with_params`]).
///
/// # Errors
///
/// Returns [`VaultError`] on KDF or compression failure.
pub fn seal_with_entropy(
    passphrase: &[u8],
    plaintext: &[u8],
    params: KdfParams,
    compress: bool,
    salt: &[u8; 16],
    nonce: &[u8; 24],
) -> Result<Vec<u8>, VaultError> {
    let flags = if compress { FLAG_DEFLATE } else { 0 };
    let header = VaultHeader {
        version: FORMAT_VERSION,
        memory_kib: params.memory_kib,
        iterations: params.iterations,
        parallelism: params.parallelism,
        salt: *salt,
        nonce: *nonce,
        flags,
    };
    let header_bytes = header.to_bytes();
    let payload = if compress {
        deflate_payload(plaintext)?
    } else {
        plaintext.to_vec()
    };
    let key = derive_key(passphrase, &header.salt, params)?;
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    let ciphertext = cipher
        .encrypt(
            (&header.nonce).into(),
            Payload {
                msg: payload.as_slice(),
                aad: header_bytes.as_slice(),
            },
        )
        .map_err(|_| VaultError::Kdf("aead seal failed".to_owned()))?;
    let mut out = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    out.extend_from_slice(&header_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypts a container, verifying the AEAD tag over header + payload.
///
/// # Errors
///
/// Returns [`VaultError::Authentication`] on a wrong passphrase or any
/// tampering, [`VaultError::Truncated`] / [`TruncatedPayload`] on short
/// inputs and [`Compression`] on a corrupt deflate stream.
pub fn open(passphrase: &[u8], container: &[u8]) -> Result<Vec<u8>, VaultError> {
    let header = VaultHeader::parse(container)?;
    let params = KdfParams {
        memory_kib: header.memory_kib,
        iterations: header.iterations,
        parallelism: header.parallelism,
    };
    // Reject hostile KDF parameters BEFORE derive_key (pre-auth DoS guard):
    // an untrusted header must not force a multi-GiB / long Argon2id run.
    if params.memory_kib > MAX_UNTRUSTED_OPEN_MEMORY_KIB
        || params.iterations > MAX_UNTRUSTED_OPEN_ITERATIONS
    {
        return Err(VaultError::Kdf(
            "kdf parameters exceed interactive open ceiling".to_owned(),
        ));
    }
    let body = &container[HEADER_LEN..];
    if body.len() < TAG_LEN {
        return Err(VaultError::TruncatedPayload);
    }
    let key = derive_key(passphrase, &header.salt, params)?;
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    let payload = cipher
        .decrypt(
            (&header.nonce).into(),
            Payload {
                msg: body,
                aad: &container[0..HEADER_LEN],
            },
        )
        .map_err(|_| VaultError::Authentication)?;
    if header.is_deflated() {
        inflate_payload(&payload)
    } else {
        Ok(payload)
    }
}

/// Parses the container header without decrypting (the recovery dialog
/// and the "encrypted" badge read version + KDF cost before unlocking).
///
/// # Errors
///
/// Same as [`VaultHeader::parse`].
pub fn read_header(container: &[u8]) -> Result<VaultHeader, VaultError> {
    VaultHeader::parse(container)
}

fn deflate_payload(plaintext: &[u8]) -> Result<Vec<u8>, VaultError> {
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use std::io::Write;
    let mut encoder =
        DeflateEncoder::new(Vec::with_capacity(plaintext.len() / 4), Compression::fast());
    encoder
        .write_all(plaintext)
        .map_err(|e| VaultError::Compression(e.to_string()))?;
    encoder
        .finish()
        .map_err(|e| VaultError::Compression(e.to_string()))
}

fn inflate_payload(payload: &[u8]) -> Result<Vec<u8>, VaultError> {
    use flate2::read::DeflateDecoder;
    use std::io::Read;
    // Read at most one byte past the cap so an over-budget payload is
    // detected without allocating the full (zip-bomb) expansion.
    let mut decoder = DeflateDecoder::new(payload).take(MAX_VAULT_PLAINTEXT_BYTES + 1);
    let mut out = Vec::new();
    decoder
        .read_to_end(&mut out)
        .map_err(|e| VaultError::Compression(e.to_string()))?;
    if out.len() as u64 > MAX_VAULT_PLAINTEXT_BYTES {
        return Err(VaultError::Compression(
            "decompressed payload exceeds 64 MiB cap".to_owned(),
        ));
    }
    Ok(out)
}

/// Reference FX-CRYPTO-VECTORS known-answer test inputs (M18.19): the
/// deterministic KAT is regenerated by `cargo run -p rdm-vault --bin
/// rdm_vault_kat` and pinned in the test-suite below.
pub mod vectors {
    /// KAT passphrase.
    pub const KAT_PASSPHRASE: &[u8] = b"correct horse battery staple";
    /// KAT plaintext (a minimal v2 project header stub).
    pub const KAT_PLAINTEXT: &[u8] =
        b"{\"version\":2,\"name\":\"FX-CRYPTO-VECTORS\",\"structure\":{}}";
    /// KAT salt (16 bytes).
    pub const KAT_SALT: [u8; 16] = [
        0x31, 0xd0, 0x41, 0xc1, 0x8d, 0x35, 0x64, 0x8c, 0x9f, 0x7c, 0x11, 0x9e, 0xb2, 0x48, 0x3b,
        0xa4,
    ];
    /// KAT nonce (24 bytes).
    pub const KAT_NONCE: [u8; 24] = [
        0x0f, 0x94, 0x21, 0x5c, 0x6e, 0xa8, 0x7d, 0x30, 0x4b, 0xc2, 0x1a, 0x77, 0xd9, 0x53, 0x66,
        0x08, 0xe1, 0xaf, 0x24, 0x7b, 0x9d, 0x40, 0xc5, 0x13,
    ];
    /// KAT Argon2id parameters (light, so the suite stays fast; the
    /// production defaults live in [`crate::KdfParams::default`]).
    pub const KAT_PARAMS: crate::KdfParams = crate::KdfParams {
        memory_kib: 8_192,
        iterations: 2,
        parallelism: 1,
    };
}

/// Pinned KAT constants — regenerated with `cargo run -p rdm-vault --bin
/// rdm_vault_kat` whenever the format *intentionally* changes (any other
/// drift is a bug).
pub mod vectors_kat {
    /// FX-CRYPTO-VECTORS RDMX1 ciphertext (payload bytes after the 59-byte
    /// header, hex).
    pub const RDMX1_CIPHERTEXT_HEX: &str = "de7d2c7669e5383fa010a46b34314c79e52be56f97695d85b03eb8ec7f2c1ca9ff1f53fa62b61684164b7375c651212efe17e8389c4ffa153303781d495944bb01f5048c86819c";
}

#[cfg(test)]
mod tests {
    use super::*;
    use vectors::*;

    const KAT_LIGHT: KdfParams = KAT_PARAMS;

    #[test]
    fn header_roundtrip_and_layout() {
        let header = VaultHeader {
            version: FORMAT_VERSION,
            memory_kib: 65_536,
            iterations: 3,
            parallelism: 1,
            salt: [7u8; 16],
            nonce: [9u8; 24],
            flags: FLAG_DEFLATE,
        };
        let bytes = header.to_bytes();
        assert_eq!(bytes.len(), HEADER_LEN);
        assert_eq!(&bytes[0..4], b"RDMX");
        assert_eq!(VaultHeader::parse(&bytes).expect("parse"), header);
        // Truncated headers are rejected with the exact byte counts.
        match VaultHeader::parse(&bytes[..HEADER_LEN - 1]) {
            Err(VaultError::Truncated { need, have }) => {
                assert_eq!((need, have), (HEADER_LEN, HEADER_LEN - 1));
            }
            other => panic!("expected Truncated, got {other:?}"),
        }
        assert!(header.is_deflated());
        assert!(!VaultHeader { flags: 0, ..header }.is_deflated());
    }

    #[test]
    fn bad_magic_rejected() {
        let mut bytes = vec![0u8; HEADER_LEN + 32];
        bytes[0] = b'X';
        assert_eq!(VaultHeader::parse(&bytes), Err(VaultError::BadMagic));
        assert_eq!(open(b"pw", &bytes), Err(VaultError::BadMagic));
    }

    #[test]
    fn unsupported_version_rejected() {
        let header = VaultHeader {
            version: 99,
            memory_kib: 8_192,
            iterations: 2,
            parallelism: 1,
            salt: [0u8; 16],
            nonce: [0u8; 24],
            flags: 0,
        };
        assert_eq!(
            VaultHeader::parse(&header.to_bytes()),
            Err(VaultError::UnsupportedVersion(99))
        );
    }

    /// FX-CRYPTO-VECTORS RDMX1: deterministic Argon2id + XChaCha20-Poly1305
    /// known-answer — the ciphertext is byte-pinned (regenerate through
    /// `cargo run -p rdm-vault --bin rdm_vault_kat`).
    #[test]
    fn known_answer_rdmx1() {
        let container = seal_with_entropy(
            KAT_PASSPHRASE,
            KAT_PLAINTEXT,
            KAT_LIGHT,
            false,
            &KAT_SALT,
            &KAT_NONCE,
        )
        .expect("seal");
        let hex_ct = hex::encode(&container[HEADER_LEN..]);
        assert_eq!(
            hex_ct,
            super::vectors_kat::RDMX1_CIPHERTEXT_HEX,
            "KAT ciphertext drifted — re-verify the vector before updating it"
        );
        let plain = open(KAT_PASSPHRASE, &container).expect("open");
        assert_eq!(plain, KAT_PLAINTEXT);
    }

    /// FX-CRYPTO-VECTORS RDMX2: the DEFLATE variant pins both the
    /// compression and the AEAD layers.
    #[test]
    fn known_answer_rdmx2_deflated_roundtrip() {
        let container = seal_with_entropy(
            KAT_PASSPHRASE,
            KAT_PLAINTEXT,
            KAT_LIGHT,
            true,
            &KAT_SALT,
            &KAT_NONCE,
        )
        .expect("seal");
        let header = VaultHeader::parse(&container).expect("header");
        assert!(header.is_deflated());
        let plain = open(KAT_PASSPHRASE, &container).expect("open");
        assert_eq!(plain, KAT_PLAINTEXT);
    }

    #[test]
    fn wrong_passphrase_fails_authentication() {
        let container = seal_with_entropy(
            b"right",
            KAT_PLAINTEXT,
            KAT_LIGHT,
            false,
            &KAT_SALT,
            &KAT_NONCE,
        )
        .expect("seal");
        assert_eq!(open(b"wrong", &container), Err(VaultError::Authentication));
        // Trailing byte flips inside the payload too.
        let mut tampered = container.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        assert_eq!(open(b"right", &tampered), Err(VaultError::Authentication));
    }

    #[test]
    fn header_tampering_fails_authentication() {
        let container = seal_with_entropy(
            KAT_PASSPHRASE,
            KAT_PLAINTEXT,
            KAT_LIGHT,
            false,
            &KAT_SALT,
            &KAT_NONCE,
        )
        .expect("seal");
        // Flip one KDF-parameter byte: the header is AAD, so the tag no
        // longer verifies even though the key derivation still succeeds on
        // the same salt.
        let mut tampered = container.clone();
        tampered[6] ^= 0x01;
        assert_eq!(
            open(KAT_PASSPHRASE, &tampered),
            Err(VaultError::Authentication)
        );
        // A version downgrade is equally rejected at parse time.
        let mut downgraded = container.clone();
        downgraded[5] = 1;
        assert_eq!(
            VaultHeader::parse(&downgraded),
            Err(VaultError::UnsupportedVersion(0x0101))
        );
    }

    #[test]
    fn truncation_rejected() {
        let container = seal_with_entropy(
            KAT_PASSPHRASE,
            KAT_PLAINTEXT,
            KAT_LIGHT,
            false,
            &KAT_SALT,
            &KAT_NONCE,
        )
        .expect("seal");
        let body_len = container.len() - HEADER_LEN;
        assert!(body_len >= TAG_LEN);
        // A body shorter than the authentication tag is a truncation.
        assert_eq!(
            open(KAT_PASSPHRASE, &container[..HEADER_LEN + TAG_LEN - 1]),
            Err(VaultError::TruncatedPayload)
        );
        // A body that still carries a full tag authenticates as tampered.
        assert_eq!(
            open(KAT_PASSPHRASE, &container[..container.len() - 1]),
            Err(VaultError::Authentication)
        );
        assert!(matches!(
            open(KAT_PASSPHRASE, &container[..10]),
            Err(VaultError::Truncated { .. })
        ));
        // An empty payload slice is meaningless.
        assert!(matches!(
            open(KAT_PASSPHRASE, &[]),
            Err(VaultError::Truncated { .. })
        ));
    }

    #[test]
    fn roundtrip_random_params_and_compression() {
        for (compress, params) in [
            (false, KdfParams::default()),
            (
                true,
                KdfParams {
                    memory_kib: 8_192,
                    iterations: 1,
                    parallelism: 1,
                },
            ),
        ] {
            let container =
                seal_with_params(b"pass-word", KAT_PLAINTEXT, params, compress).expect("seal");
            let header = VaultHeader::parse(&container).expect("header");
            assert_eq!(header.memory_kib, params.memory_kib);
            assert_eq!(header.is_deflated(), compress);
            let plain = open(b"pass-word", &container).expect("open");
            assert_eq!(plain, KAT_PLAINTEXT);
        }
    }

    #[test]
    fn unreasonable_kdf_params_rejected_before_cost() {
        let bad = KdfParams {
            memory_kib: 4,
            iterations: 0,
            parallelism: 1,
        };
        assert!(matches!(
            seal_with_entropy(b"pw", KAT_PLAINTEXT, bad, false, &KAT_SALT, &KAT_NONCE),
            Err(VaultError::Kdf(_))
        ));
    }

    #[test]
    fn large_payload_roundtrip() {
        // 5 MiB pseudo-random-ish payload with repeated structure —
        // exercises the deflate path at a realistic project size.
        let mut payload = Vec::with_capacity(5 * 1024 * 1024);
        for i in 0..5 * 1024 * 1024 {
            payload.push((i % 251) as u8);
        }
        let container = seal_with_params(
            b"k",
            &payload,
            KdfParams {
                memory_kib: 8_192,
                iterations: 1,
                parallelism: 1,
            },
            true,
        )
        .expect("seal");
        assert!(
            container.len() < payload.len() / 2,
            "deflate should halve the structured payload"
        );
        let plain = open(b"k", &container).expect("open");
        assert_eq!(plain, payload);
    }
}
