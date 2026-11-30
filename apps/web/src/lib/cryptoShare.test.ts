// apps/web/src/lib/cryptoShare.test.ts — M16.37–M16.39 tests, including
// the FX-CRYPTO-VECTORS known-answer vectors (deterministic key + IV, the
// ciphertext constants were RECORDED by running this implementation and
// live in docs/fixtures/FX-CRYPTO-VECTORS.md).

import { describe, expect, it } from "vitest";
import {
  PBKDF2_ITERATIONS,
  SAFE_LINK_CHARS,
  decryptJson,
  decryptRdmc1,
  encryptJson,
  encryptRdmc1,
  estimateShareChars,
  fromBase64Url,
  makeShareLink,
  packRdmShare,
  readShareLink,
  toBase64Url,
  unpackRdmShare,
  type Bytes,
} from "./cryptoShare";

// ── FX-CRYPTO-VECTORS (deterministic KAT inputs) ─────────────────────────

/** Fixed 256-bit key (hex) — the KAT master key. */
const KAT_KEY_HEX = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";
/** Fixed 96-bit IV (hex). */
const KAT_IV_HEX = "0f0e0d0c0b0a090807060504";
/** Fixed model JSON under test. */
const KAT_MODEL = JSON.stringify({
  name: "Poutre démo",
  nodes: [
    { id: 1, x: 0.0, y: 0.0, z: 0.0 },
    { id: 2, x: 4.0, y: 0.0, z: 0.0 },
  ],
  psi2: 0.3,
});

function hexToBytes(hex: string): Bytes {
  const out = new Uint8Array(hex.length / 2);
  for (let i = 0; i < out.length; i++) {
    out[i] = parseInt(hex.slice(i * 2, i * 2 + 2), 16);
  }
  return out;
}

/** Recorded RDMC1 KAT ciphertext (base64url) — see FX-CRYPTO-VECTORS.md.
 *  Node 24 fix: the vector pins the UNCOMPRESSED path (flags byte 0) —
 *  deflate-raw output is platform-dependent (Node zlib vs browser
 *  CompressionStream), so the byte-recorded KAT bypasses compression;
 *  AES-GCM over the identical plaintext stays byte-identical everywhere. */
const KAT_BLOB_B64URL =
  "UkRNQzEADw4NDAsKCQgHBgUE3xLfPTayjZTJj94qTOjsIQ2ltg2ge91GOCbKmkEoinF_qKokCXNKogLNDtejIAp8NTrFfUrHfNHEIWqNUR4hqIgFaysZe5CDeTlBl2oYWJOpEHe06A9r2zzudLMrdLlgJcbTQBN0UulQKPTGp8iKUgLN";
/** Recorded SHA-256 hex of the KAT model JSON (for review binding KATs). */
const KAT_MODEL_SHA256_HEX = "3ad69a9adb925139bd1996b631b9021ea315f29a23665e0d1b7dbb5400fbd153";

async function sha256Hex(text: string): Promise<string> {
  const digest = new Uint8Array(
    await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text)),
  );
  return [...digest].map((b) => b.toString(16).padStart(2, "0")).join("");
}

function flipOneByte(bytes: Bytes, index: number): Bytes {
  const copy = new Uint8Array(bytes);
  copy[index] = (copy[index] as number) ^ 0x01;
  return copy;
}

describe("cryptoShare (M16.37 AES-256-GCM link crypto)", () => {
  it("round-trips a model through encryptJson/decryptJson", async () => {
    const { blob, keyB64 } = await encryptJson(KAT_MODEL);
    const decrypted = await decryptJson(blob, keyB64);
    expect(decrypted).toBe(KAT_MODEL);
  });

  it("uses a fresh 96-bit IV and a fresh 256-bit key per call", async () => {
    const first = await encryptJson(KAT_MODEL);
    const second = await encryptJson(KAT_MODEL);
    expect(first.blob).not.toBe(second.blob);
    expect(first.keyB64).not.toBe(second.keyB64);
    // Container layout: magic(5) + flags(1) + iv(12) + ciphertext.
    const raw = fromBase64Url(first.blob);
    expect(raw.length).toBeGreaterThan(5 + 1 + 12);
  });

  it("fails closed on a tampered blob (GCM auth)", async () => {
    const { blob, keyB64 } = await encryptJson(KAT_MODEL);
    const raw = fromBase64Url(blob);
    const tampered = toBase64Url(flipOneByte(raw, raw.length - 1));
    await expect(decryptJson(tampered, keyB64)).rejects.toThrow(/authentication failed/);
  });

  it("fails closed on a wrong key", async () => {
    const { blob } = await encryptJson(KAT_MODEL);
    const otherKey = toBase64Url(crypto.getRandomValues(new Uint8Array(32)));
    await expect(decryptJson(blob, otherKey)).rejects.toThrow();
  });

  it("rejects truncated blobs and unknown magic before decrypting", async () => {
    const { blob, keyB64 } = await encryptJson(KAT_MODEL);
    await expect(decryptJson(blob.slice(0, 8), keyB64)).rejects.toThrow(/too short|authentication/);
    await expect(decryptJson("AAAA" + blob.slice(4), keyB64)).rejects.toThrow(/magic/);
  });

  it("rejects keys that are not 32 bytes", async () => {
    const { blob } = await encryptJson(KAT_MODEL);
    await expect(decryptJson(blob, toBase64Url(new Uint8Array(16)))).rejects.toThrow(/32 bytes/);
  });
});

describe("FX-CRYPTO-VECTORS (deterministic known-answer vectors)", () => {
  it("reproduces the recorded RDMC1 ciphertext for the fixed key+IV", async () => {
    const container = await encryptRdmc1(
      new TextEncoder().encode(KAT_MODEL),
      hexToBytes(KAT_KEY_HEX),
      hexToBytes(KAT_IV_HEX),
      // Node 24 fix: pin the UNCOMPRESSED path — deflate-raw is
      // platform-dependent, the byte-recorded KAT bypasses it.
      false,
    );
    expect(toBase64Url(container)).toBe(KAT_BLOB_B64URL);
    // The pinned vector is a raw-store container (flags byte 0).
    expect(fromBase64Url(KAT_BLOB_B64URL)[5]).toBe(0);
    // The same container decrypts back to the model under the same key.
    const plaintext = await decryptRdmc1(container, hexToBytes(KAT_KEY_HEX));
    expect(new TextDecoder().decode(plaintext)).toBe(KAT_MODEL);
  });

  it("compressed containers round-trip (platform-independent assertion)", async () => {
    const container = await encryptRdmc1(
      new TextEncoder().encode(KAT_MODEL.repeat(4)),
      hexToBytes(KAT_KEY_HEX),
      hexToBytes(KAT_IV_HEX),
    );
    const raw = fromBase64Url(toBase64Url(container));
    if (typeof CompressionStream !== "undefined") {
      // When the platform compresses, the flags byte announces deflate-raw.
      expect((raw[5] ?? 0) & 0b01).toBe(0b01);
    }
    const plaintext = await decryptRdmc1(container, hexToBytes(KAT_KEY_HEX));
    expect(new TextDecoder().decode(plaintext)).toBe(KAT_MODEL.repeat(4));
  });

  it("KAT decryption of the recorded blob matches the model", async () => {
    const model = await decryptJson(KAT_BLOB_B64URL, toBase64Url(hexToBytes(KAT_KEY_HEX)));
    expect(model).toBe(KAT_MODEL);
  });

  it("tampering a single byte of the KAT blob throws", async () => {
    const raw = fromBase64Url(KAT_BLOB_B64URL);
    const tampered = toBase64Url(flipOneByte(raw, 6 + 12));
    await expect(decryptJson(tampered, toBase64Url(hexToBytes(KAT_KEY_HEX)))).rejects.toThrow(
      /authentication failed/,
    );
  });

  it("records the SHA-256 of the KAT model (review binding hash)", async () => {
    expect(await sha256Hex(KAT_MODEL)).toBe(KAT_MODEL_SHA256_HEX);
  });
});

describe("cryptoShare (M16.38 compression and size)", () => {
  it("100 models round-trip through the encrypted+compressed container", async () => {
    for (let i = 0; i < 100; i++) {
      const model = JSON.stringify({
        name: `M${i}`,
        loads: Array.from({ length: i % 7 }, (_, j) => j),
      });
      const { blob, keyB64 } = await encryptJson(model);
      expect(await decryptJson(blob, keyB64)).toBe(model);
    }
  });

  it("estimates link size and warns above SAFE_LINK_CHARS", async () => {
    const small = JSON.stringify({ name: "petit", nodes: [1, 2] });
    const estimate = await estimateShareChars(small);
    expect(estimate).toBe((await makeShareLink(small, "/")).length);
    expect(estimate).toBeLessThan(SAFE_LINK_CHARS);
    // A very large, INCOMPRESSIBLE model must be flagged by the estimator
    // (a repetitive filler would deflate to a tiny link).
    const noise = [...crypto.getRandomValues(new Uint8Array(9_000))]
      .map((b) => (b % 62).toString(36).padStart(2, "0"))
      .join("");
    const big = JSON.stringify({ name: "grande", fill: noise });
    expect(await estimateShareChars(big)).toBeGreaterThan(SAFE_LINK_CHARS);
  });

  it("builds a link whose key and blob live in the hash fragment", async () => {
    const link = await makeShareLink(KAT_MODEL, "https://studio.example/");
    expect(link.startsWith("https://studio.example/#k=")).toBe(true);
    expect(link).not.toContain("?");
    const parts = readShareLink(new URL(link).hash);
    expect(parts).not.toBeNull();
    if (parts !== null) {
      expect(await decryptJson(parts.blob, parts.keyB64)).toBe(KAT_MODEL);
    }
  });

  it("readShareLink returns null without a payload", () => {
    expect(readShareLink("")).toBeNull();
    expect(readShareLink("#view=iso")).toBeNull();
    expect(readShareLink("#k=onlykey")).toBeNull();
  });
});

describe("cryptoShare (M16.39 .rdmshare container)", () => {
  it("round-trips a passphrase-protected container", async () => {
    const bytes = await packRdmShare(KAT_MODEL, "S3cret-π");
    expect(await unpackRdmShare(bytes, "S3cret-π")).toBe(KAT_MODEL);
    // Layout: magic(5) + flags(1) + salt(16) + iv(12) + ciphertext.
    expect(bytes.length).toBeGreaterThan(5 + 1 + 16 + 12);
  });

  it("wrong passphrase fails closed", async () => {
    const bytes = await packRdmShare(KAT_MODEL, "correct horse");
    await expect(unpackRdmShare(bytes, "wrong horse")).rejects.toThrow(/authentication failed/);
    await expect(unpackRdmShare(bytes, "")).rejects.toThrow(/requires a passphrase/);
    await expect(unpackRdmShare(bytes)).rejects.toThrow(/requires a passphrase/);
  });

  it("tampering the passphrase container fails closed", async () => {
    const bytes = await packRdmShare(KAT_MODEL, "pw");
    const tampered = flipOneByte(bytes, bytes.length - 3);
    await expect(unpackRdmShare(tampered, "pw")).rejects.toThrow(/authentication failed/);
  });

  it("round-trips an unprotected container (key embedded, documented mode)", async () => {
    const bytes = await packRdmShare(KAT_MODEL);
    expect(await unpackRdmShare(bytes)).toBe(KAT_MODEL);
  });

  it("rejects unknown magic and truncated containers", async () => {
    const bytes = await packRdmShare(KAT_MODEL, "pw");
    const bad = new Uint8Array(bytes);
    bad[0] = 0x58;
    await expect(unpackRdmShare(bad, "pw")).rejects.toThrow(/magic/);
    await expect(unpackRdmShare(bytes.slice(0, 10), "pw")).rejects.toThrow(/too short/);
  });

  it("uses the OWASP 310k PBKDF2 iteration floor", () => {
    expect(PBKDF2_ITERATIONS).toBeGreaterThanOrEqual(310_000);
  });
});
