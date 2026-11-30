# Format `.rdmx` — encrypted RDM project container (M18.19)

**Status:** implemented in `crates/rdm-vault` (single Rust source of truth,
compiled into both the desktop shell and the wasm bridge so the web build
opens the same files, M18.23). Reference test vectors: FX-CRYPTO-VECTORS
(`RDMX1`, pinned in `crates/rdm-vault/src/lib.rs` `vectors_kat`, regenerable
through `cargo run -p rdm-vault --bin rdm_vault_kat`).

## Goals

- **Confidentiality at rest** for projects carrying client data: a stolen
  laptop, an unlocked backup share or a misdirected `.rdmx` must not leak
  the model, the notes or the firm branding.
- **Authenticity**: any byte flip — payload, header *or* a KDF-parameter
  downgrade — is detected before the project is parsed.
- **No recovery path**: losing the passphrase loses the project. This is a
  product decision (M18.21), stated in the UI at encryption time.
- **Air-gap friendly**: no network, no escrow, no license server round-trip
  is involved at any point.

## Container layout

All integers are little-endian. Offsets are fixed; the header is exactly
59 bytes and is followed by the AEAD ciphertext.

| Offset | Size | Field | Notes |
|-------:|-----:|-------|-------|
| 0      | 4    | `magic`        | ASCII `RDMX` |
| 4      | 2    | `version`      | container format version, currently `1` |
| 6      | 4    | `kdf_m`        | Argon2id memory cost in KiB |
| 10     | 4    | `kdf_t`        | Argon2id iterations |
| 14     | 4    | `kdf_p`        | Argon2id lanes |
| 18     | 16   | `salt`         | random per container |
| 34     | 24   | `nonce`        | random per container (XChaCha20 extended nonce) |
| 58     | 1    | `flags`        | bit 0 = payload DEFLATE-compressed |
| 59     | …    | `ciphertext`   | plaintext ‖ 16-byte Poly1305 tag |

## Cryptographic construction

1. **KDF** — Argon2id (RFC 9106) over the UTF-8 passphrase bytes:
   `key = Argon2id(passphrase, salt, m = kdf_m KiB, t = kdf_t, p = kdf_p, out = 32 bytes)`.
   Production defaults `m = 65 536` (64 MiB), `t = 3`, `p = 1`; the
   autosave path may pin lighter parameters (M18.23) — they are recorded
   in the header, so `open` never guesses.
2. **AEAD** — XChaCha20-Poly1305 (RFC 8439 construction with the
   extended 24-byte nonce) encrypting the payload with the *serialized
   59-byte header as additional authenticated data*:

   ```text
   ciphertext = XChaCha20Poly1305(key, nonce, plaintext || tag, aad = header[0..59])
   ```

   Because the header is AAD, editing any header byte (magic, version,
   KDF cost, salt, nonce, flags) invalidates the tag: **parameter
   downgrades are authenticated failures**, not silent misreads.
3. **Payload** — the canonical `.rdm` project JSON (schema v2/v3), DEFLATE
   compressed when `flags & 1` (`Compression::fast`, raw deflate stream,
   no zip/gzip wrapper). Structural JSON compresses ~5×; the flag keeps
   tiny files readable by the same code path.

## Implementation rules (enforced by tests)

- Salt and nonce come from the OS CSPRNG (`getrandom`: `/dev/urandom`,
  `BCryptGenRandom`, `crypto.getRandomValues` on wasm) and are never
  reused across containers.
- The derived key lives in a `zeroize`-on-drop buffer; the plaintext
  returned by `open` is owned by the caller (the app layer zeroes it
  after parse, M18.22).
- Header sanity before paying the Argon2 cost: `1 024 ≤ m ≤ 1 048 576`
  KiB, `1 ≤ t ≤ 64`, `1 ≤ p ≤ 16`; out-of-range values are rejected with
  `Kdf` before any memory is committed (a hostile header cannot force a
  4 GiB allocation).
- `open` rejects containers shorter than `59 + 16` bytes with
  `Truncated`/`TruncatedPayload` *before* deriving keys.

## Known-answer vectors (FX-CRYPTO-VECTORS)

`RDMX1` — passphrase `correct horse battery staple`, plaintext
`{"version":2,"name":"FX-CRYPTO-VECTORS","structure":{}}`,
fixed 16-byte salt + 24-byte nonce, `m = 8 192`, `t = 2`, `p = 1`,
uncompressed. The ciphertext (bytes 59…) is pinned hex in the test-suite;
any drift without an intentional format change fails CI.

## Versioning policy

`version` is a migration gate, not a decoration: readers must reject
unknown versions (`UnsupportedVersion`) instead of best-effort parsing.
A v2 container format (e.g. post-quantum KDF options) would ship a new
version constant plus golden migration vectors in this file.
