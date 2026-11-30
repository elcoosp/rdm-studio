# FX-CRYPTO-VECTORS — M16.37 / M16.41 known-answer vectors

Deterministic test vectors for the encrypted share flows. Every vector was
**derived by running the implementation** (`apps/web/src/lib/cryptoShare.ts`
and `apps/web/src/lib/review.ts`) and is asserted by
`cryptoShare.test.ts` / `review.test.ts`. Ed25519 and PBKDF2 primitives
additionally reference their RFC known-answer vectors.

## 1. RDMC1 container — AES-256-GCM (M16.37)

Container layout: `"RDMC1"` (5 ASCII bytes) | flags (1 byte, bit0 =
deflate-raw compressed payload) | IV (12 bytes) | AES-256-GCM ciphertext
(16-byte auth tag appended).

* Model JSON (exact UTF-8 text):

```json
{"name":"Poutre démo","nodes":[{"id":1,"x":0,"y":0,"z":0},{"id":2,"x":4,"y":0,"z":0}],"psi2":0.3}
```

* Key (32 bytes hex): `000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f`
* IV (12 bytes hex): `0f0e0d0c0b0a090807060504`
* Container length: 106 bytes (5 + 1 + 12 + 72 uncompressed + 16 tag)
* Container base64url (recorded ciphertext — the encryption is
  deterministic for this fixed key/IV over the RAW payload; **flags byte
  0, uncompressed**). Node 24 fix (M18): deflate-raw output is
  platform-dependent (Node's zlib picks different encodings than browser
  `CompressionStream`), so the byte-pinned KAT bypasses compression via
  `encryptRdmc1(..., compress = false)`; AES-GCM over the identical
  plaintext is byte-identical on every platform. Compression stays covered
  by a platform-independent roundtrip test in `cryptoShare.test.ts`:

```
UkRNQzEADw4NDAsKCQgHBgUE3xLfPTayjZTJj94qTOjsIQ2ltg2ge91GOCbKmkEoinF_qKokCXNKogLNDtejIAp8NTrFfUrHfNHEIWqNUR4hqIgFaysZe5CDeTlBl2oYWJOpEHe06A9r2zzudLMrdLlgJcbTQBN0UulQKPTGp8iKUgLN
```

* Decrypting this blob with `decryptJson(blob, keyB64url(key))` returns the
  exact model JSON; flipping **any** byte (tests flip the last ciphertext
  byte and the first IV byte) makes `decryptJson` throw
  `RDMC1: authentication failed (tampered blob or wrong key)` — fail closed,
  no partial plaintext.

## 2. SHA-256 model hash (M16.44 binding)

SHA-256 of the exact UTF-8 model JSON above:

```
3ad69a9adb925139bd1996b631b9021ea315f29a23665e0d1b7dbb5400fbd153
```

This is the same value the WASM exports `model_hash` / `project_fingerprint`
compute (canonical `.rdm` serialization, SHA-256 hex) — review events bind
their `modelHash` field to it and `verifyBinding` diffs event ids against it.

## 3. PBKDF2-HMAC-SHA-256 (M16.39 `.rdmshare` KDF)

The `.rdmshare` passphrase KDF is PBKDF2-HMAC-SHA-256 with
`310 000` iterations (OWASP floor for this primitive; see the module doc in
`cryptoShare.ts` for the Argon2id note), a 16-byte random salt stored in the
container, and a 256-bit output. Primitive-level vector (PBKDF2 §2,
`password` / `salt`, 1 iteration, 32 bytes):

```
PBKDF2-HMAC-SHA256("password", "salt", 1, dkLen=32)
= 120fb6cffcf8b32c43e7225256c4f837a86548c92ccc35480805987cb70be17b
```

`RDMS1` container layout: `"RDMS1"` | flags (bit0 = passphrase-protected,
bit1 = payload compressed) | [salt 16 bytes when passphrase-protected] |
IV (12 bytes) | [raw key 32 bytes when NOT passphrase-protected — transport
obfuscation mode, documented] | AES-256-GCM ciphertext. A wrong passphrase
or a tampered byte throws `RDMS1: authentication failed …` before any
decompression or parsing (nothing about the content leaks).

## 4. Ed25519 (M16.41 review signatures)

Signatures are Ed25519 over the UTF-8 bytes of the canonical event payload
(fixed key order, `sig` excluded; see `canonicalEventPayload` in
`review.ts`). Primitive-level vector — RFC 8032 §7.1 TEST 1:

* Secret key: `9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60`
* Public key: `d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a`
* Message: empty
* Signature:
  `e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b`

Application-level KATs live in `cryptoShare.test.ts` (recorded RDMC1 blob,
tamper) and `review.test.ts` (sign → verify round-trip; tampered body /
timestamp / anchor / signature / author key all rejected; merge property
tests 3 × 220 random cases for commutativity, associativity, idempotence).
