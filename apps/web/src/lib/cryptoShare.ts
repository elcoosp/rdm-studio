// apps/web/src/lib/cryptoShare.ts — M16.37–M16.39 encrypted share core.
//
// 0-bytes-cloud crypto for snapshot links (M16.37–M16.38) and `.rdmshare`
// files (M16.39). Everything runs on `crypto.subtle` (AES-256-GCM); the
// key lives in the URL FRAGMENT — it is never sent to any server.
//
// ── Formats ──────────────────────────────────────────────────────────────
// `RDMC1` (link/JSON blob, base64url):  magic "RDMC1" | flags(1) | iv(12)
//   | AES-256-GCM ciphertext. flags bit0 = payload is deflate-raw
//   compressed. The AES-256 key is exported raw and travels in `#k=`.
// `RDMS1` (.rdmshare container bytes):  magic "RDMS1" | flags(1)
//   | [salt(16) when passphrase] | iv(12) | [key(32) when NOT
//   passphrase-protected] | AES-256-GCM ciphertext.
//   flags bit0 = passphrase-protected, bit1 = payload compressed.
//   Without a passphrase the random key rides in the header: that mode is
//   transport obfuscation only (documented, not E2E).
//
// ── Passphrase KDF (M16.39) ──────────────────────────────────────────────
// PBKDF2-HMAC-SHA-256, 310 000 iterations (OWASP 2024 floor for
// PBKDF2-HMAC-SHA256), 16-byte random salt, 256-bit output. Roadmap note:
// Argon2id was the aspirational KDF; it ships in @noble/hashes but only as
// a transitive dependency of @noble/curves, so the file container keeps
// every KDF inside WebCrypto with the 310k PBKDF2 floor instead. Swapping
// to Argon2id later is a one-function change behind `deriveFileKey`.
//
// ── Compression (M16.38) ─────────────────────────────────────────────────
// `CompressionStream('deflate-raw')` is used when available and the
// container records the fact in its flags byte (decrypt fails CLOSED when
// the flag is set but DecompressionStream is missing — we never ship a
// silently-degraded decrypt). `fflate` exists in the lockfile only as a
// transitive dependency, it is NOT a direct dependency of apps/web, so the
// roadmap's "fflate fallback" direction is inverted: CompressionStream is
// primary, raw store is the fallback. Wrong key / tampered byte / wrong
// passphrase all fail closed through GCM authentication before any
// decompression or parsing happens.

const RDMC_MAGIC = "RDMC1";
const RDMS_MAGIC = "RDMS1";

const FLAG_COMPRESSED = 0b01;
const FLAG_PASSPHRASE = 0b10;

const IV_BYTES = 12;
const KEY_BYTES = 32;
const SALT_BYTES = 16;

/** `ArrayBuffer`-backed bytes: what every `crypto.subtle` / `Blob` boundary takes. */
export type Bytes = Uint8Array<ArrayBuffer>;

/** PBKDF2-HMAC-SHA-256 iteration count (OWASP floor, see module doc). */
export const PBKDF2_ITERATIONS = 310_000;

/**
 * M16.38: maximum share-link length before the size estimator warns the
 * user (browsers and chat apps mangle URLs beyond ~8 000 characters).
 */
export const SAFE_LINK_CHARS = 8000;

// ── base64url helpers ────────────────────────────────────────────────────

/** Encodes bytes as unpadded URL-safe base64 (URL-fragment friendly). */
export function toBase64Url(bytes: Bytes): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i] as number);
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

/** Decodes unpadded URL-safe base64. Throws on non-alphabet characters. */
export function fromBase64Url(text: string): Bytes {
  const b64 = text.replace(/-/g, "+").replace(/_/g, "/");
  const padded = b64 + "=".repeat((4 - (b64.length % 4)) % 4);
  const binary = atob(padded);
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

function randomBytes(length: number): Bytes {
  const bytes = new Uint8Array(length);
  crypto.getRandomValues(bytes);
  return bytes;
}

const textEncoder = new TextEncoder();
const textDecoder = new TextDecoder();

function aesKey(keyBytes: Bytes, usage: "encrypt" | "decrypt"): Promise<CryptoKey> {
  return crypto.subtle.importKey("raw", keyBytes, { name: "AES-GCM" }, false, [usage]);
}

// ── deflate-raw compression (CompressionStream primary, raw fallback) ────

async function deflateRaw(bytes: Bytes): Promise<Bytes | null> {
  if (typeof CompressionStream === "undefined") {
    return null; // fallback: store raw, flag bit stays clear
  }
  const stream = new Blob([bytes]).stream().pipeThrough(new CompressionStream("deflate-raw"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

async function inflateRaw(bytes: Bytes): Promise<Bytes> {
  if (typeof DecompressionStream === "undefined") {
    throw new Error("RDMS: this environment cannot decompress a compressed share");
  }
  const stream = new Blob([bytes]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
  return new Uint8Array(await new Response(stream).arrayBuffer());
}

// ── deterministic core (also the known-answer-vector seam) ───────────────

/**
 * Encrypts an arbitrary payload into the `RDMC1` container. Exported for
 * the deterministic known-answer vectors (FX-CRYPTO-VECTORS): tests pin
 * the key and the IV instead of drawing them at random.
 *
 * `compress = false` forces the raw-store path (flags bit0 clear) — the
 * KAT seam: deflate-raw output is platform-dependent (Node's zlib vs
 * Chrome's CompressionStream choose different encodings), so a byte-pinned
 * known-answer vector must bypass it. AES-GCM over the identical plaintext
 * is byte-identical on every platform.
 */
export async function encryptRdmc1(
  payload: Bytes,
  keyBytes: Bytes,
  ivBytes: Bytes,
  compress = true,
): Promise<Bytes> {
  const compressed = compress ? await deflateRaw(payload) : null;
  const flags = compressed === null ? 0 : FLAG_COMPRESSED;
  const body: Bytes = compressed ?? payload;
  const key = await aesKey(keyBytes, "encrypt");
  const ciphertext = new Uint8Array(
    await crypto.subtle.encrypt({ name: "AES-GCM", iv: ivBytes }, key, body),
  );
  const header = new TextEncoder().encode(RDMC_MAGIC);
  const out = new Uint8Array(header.length + 1 + IV_BYTES + ciphertext.length);
  out.set(header, 0);
  out[header.length] = flags;
  out.set(ivBytes, header.length + 1);
  out.set(ciphertext, header.length + 1 + IV_BYTES);
  return out;
}

/**
 * Decrypts an `RDMC1` container back to the raw payload bytes. Fails
 * closed: any tampered byte, wrong key or truncated container throws
 * before a single plaintext byte is produced (GCM authentication).
 */
export async function decryptRdmc1(container: Bytes, keyBytes: Bytes): Promise<Bytes> {
  const magic = new TextEncoder().encode(RDMC_MAGIC);
  if (container.length < magic.length + 1 + IV_BYTES + 16) {
    throw new Error("RDMC1: container too short");
  }
  for (let i = 0; i < magic.length; i++) {
    if (container[i] !== magic[i]) {
      throw new Error("RDMC1: unknown container magic");
    }
  }
  const flags = container[magic.length] as number;
  const iv = container.slice(magic.length + 1, magic.length + 1 + IV_BYTES);
  const ciphertext = container.slice(magic.length + 1 + IV_BYTES);
  const key = await aesKey(keyBytes, "decrypt");
  let body: Bytes;
  try {
    body = new Uint8Array(await crypto.subtle.decrypt({ name: "AES-GCM", iv }, key, ciphertext));
  } catch {
    throw new Error("RDMC1: authentication failed (tampered blob or wrong key)");
  }
  if ((flags & FLAG_COMPRESSED) !== 0) {
    return inflateRaw(body);
  }
  return body;
}

// ── M16.37: encrypted JSON blobs and share links ─────────────────────────

export interface EncryptedJson {
  /** `RDMC1` container, base64url (no padding, URL-safe). */
  blob: string;
  /** Raw AES-256 key, base64url — the `#k=` fragment value. */
  keyB64: string;
}

/**
 * M16.37: encrypts a model JSON string with a fresh random AES-256-GCM
 * key and a fresh random 96-bit IV (deflate-raw compressed when the
 * platform provides CompressionStream).
 */
export async function encryptJson(model: string): Promise<EncryptedJson> {
  const keyBytes = randomBytes(KEY_BYTES);
  const ivBytes = randomBytes(IV_BYTES);
  const container = await encryptRdmc1(textEncoder.encode(model), keyBytes, ivBytes);
  return { blob: toBase64Url(container), keyB64: toBase64Url(keyBytes) };
}

/**
 * M16.37: decrypts an `RDMC1` blob back to the model JSON string. Fails
 * closed on tamper (GCM auth), wrong key, truncated blob or unknown
 * magic — it never returns partial data.
 */
export async function decryptJson(blob: string, keyB64: string): Promise<string> {
  let container: Bytes;
  let keyBytes: Bytes;
  try {
    container = fromBase64Url(blob);
    keyBytes = fromBase64Url(keyB64);
  } catch {
    throw new Error("RDMC1: blob and key must be valid base64url");
  }
  if (keyBytes.length !== KEY_BYTES) {
    throw new Error(`RDMC1: key must be ${KEY_BYTES} bytes, got ${keyBytes.length}`);
  }
  return textDecoder.decode(await decryptRdmc1(container, keyBytes));
}

/** Parsed `#k=…&e=…` fragment of an encrypted share link. */
export interface ShareLinkParts {
  keyB64: string;
  blob: string;
}

/**
 * M16.37: reads `#k=<key>&e=<blob>` from a URL hash fragment (the exact
 * inverse of {@link makeShareLink}); `null` when the fragment carries no
 * encrypted payload.
 */
export function readShareLink(fragment: string): ShareLinkParts | null {
  const key = /(?:^|[#&])k=([^&]+)/.exec(fragment)?.[1];
  const blob = /(?:^|[#&])e=([^&]+)/.exec(fragment)?.[1];
  if (key === undefined || blob === undefined || key.length === 0 || blob.length === 0) {
    return null;
  }
  return { keyB64: key, blob };
}

/**
 * M16.37–M16.38: builds the encrypted share link
 * `<base>#k=<keyB64>&e=<blob>` — payload and key both live in the URL
 * fragment, which browsers never transmit to servers (0-bytes-cloud G7).
 * `base` defaults to the app root so tests can pin the origin.
 */
export async function makeShareLink(model: string, base = "/"): Promise<string> {
  const { blob, keyB64 } = await encryptJson(model);
  return `${base}#k=${keyB64}&e=${blob}`;
}

/**
 * M16.38: length in characters of the share link that would be produced
 * for this model (`base = "/"`), before any clipboard truncation. Callers
 * compare against {@link SAFE_LINK_CHARS} to warn the user.
 */
export async function estimateShareChars(model: string): Promise<number> {
  return (await makeShareLink(model, "/")).length;
}

// ── M16.39: `.rdmshare` file container ───────────────────────────────────

/**
 * Packs a model into the `RDMS1` file container (M16.39). With a
 * passphrase: PBKDF2-SHA-256 (see module doc) derives the AES-256-GCM
 * key from a random 16-byte salt. Without: a fresh random key rides in
 * the header (transport obfuscation only, documented).
 */
export async function packRdmShare(model: string, passphrase?: string): Promise<Bytes> {
  const protectedByPassphrase = typeof passphrase === "string" && passphrase.length > 0;
  const ivBytes = randomBytes(IV_BYTES);
  const salt: Bytes = protectedByPassphrase ? randomBytes(SALT_BYTES) : new Uint8Array(0);
  const keyBytes =
    typeof passphrase === "string" && passphrase.length > 0
      ? await deriveFileKey(passphrase, salt)
      : randomBytes(KEY_BYTES);
  const compressed = await deflateRaw(textEncoder.encode(model));
  const flags =
    (protectedByPassphrase ? FLAG_PASSPHRASE : 0) | (compressed === null ? 0 : FLAG_COMPRESSED);
  const key = await aesKey(keyBytes, "encrypt");
  const ciphertext = new Uint8Array(
    await crypto.subtle.encrypt(
      { name: "AES-GCM", iv: ivBytes },
      key,
      compressed ?? textEncoder.encode(model),
    ),
  );
  const header = new TextEncoder().encode(RDMS_MAGIC);
  const keyBlock: Bytes = protectedByPassphrase ? new Uint8Array(0) : keyBytes;
  const out = new Uint8Array(
    header.length + 1 + salt.length + IV_BYTES + keyBlock.length + ciphertext.length,
  );
  let offset = 0;
  out.set(header, offset);
  offset += header.length;
  out[offset] = flags;
  offset += 1;
  out.set(salt, offset);
  offset += salt.length;
  out.set(ivBytes, offset);
  offset += IV_BYTES;
  out.set(keyBlock, offset);
  offset += keyBlock.length;
  out.set(ciphertext, offset);
  return out;
}

/**
 * Unpacks an `RDMS1` container back to the model JSON string. A wrong
 * passphrase (or any tampered byte) fails closed through GCM
 * authentication before the payload is decompressed or parsed — nothing
 * about the content leaks.
 */
export async function unpackRdmShare(bytes: Bytes, passphrase?: string): Promise<string> {
  const header = new TextEncoder().encode(RDMS_MAGIC);
  if (bytes.length < header.length + 1 + IV_BYTES + 16) {
    throw new Error("RDMS1: container too short");
  }
  for (let i = 0; i < header.length; i++) {
    if (bytes[i] !== header[i]) {
      throw new Error("RDMS1: unknown container magic");
    }
  }
  const flags = bytes[header.length] as number;
  const protectedByPassphrase = (flags & FLAG_PASSPHRASE) !== 0;
  let offset = header.length + 1;
  const salt: Bytes = protectedByPassphrase
    ? bytes.slice(offset, offset + SALT_BYTES)
    : new Uint8Array(0);
  offset += salt.length;
  const iv = bytes.slice(offset, offset + IV_BYTES);
  offset += IV_BYTES;
  let keyBytes: Bytes;
  if (protectedByPassphrase) {
    if (typeof passphrase !== "string" || passphrase.length === 0) {
      throw new Error("RDMS1: this container requires a passphrase");
    }
    keyBytes = await deriveFileKey(passphrase, salt);
  } else {
    keyBytes = bytes.slice(offset, offset + KEY_BYTES);
    offset += KEY_BYTES;
    if (keyBytes.length !== KEY_BYTES) {
      throw new Error("RDMS1: embedded key missing");
    }
  }
  const ciphertext = bytes.slice(offset);
  const key = await aesKey(keyBytes, "decrypt");
  let body: Bytes;
  try {
    body = new Uint8Array(await crypto.subtle.decrypt({ name: "AES-GCM", iv }, key, ciphertext));
  } catch {
    throw new Error("RDMS1: authentication failed (wrong passphrase or tampered file)");
  }
  if ((flags & FLAG_COMPRESSED) !== 0) {
    body = await inflateRaw(body);
  }
  return textDecoder.decode(body);
}

/** PBKDF2-HMAC-SHA-256 → 256-bit AES-GCM key (the M16.39 KDF seam). */
async function deriveFileKey(passphrase: string, salt: Bytes): Promise<Bytes> {
  const base = await crypto.subtle.importKey(
    "raw",
    textEncoder.encode(passphrase),
    "PBKDF2",
    false,
    ["deriveBits"],
  );
  return new Uint8Array(
    await crypto.subtle.deriveBits(
      { name: "PBKDF2", hash: "SHA-256", salt, iterations: PBKDF2_ITERATIONS },
      base,
      KEY_BYTES * 8,
    ),
  );
}
