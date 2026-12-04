// apps/web/src/lib/cryptoShare.oracle.test.ts — oracle for the M16.37–M16.39
// encrypted-share layer. Laws are stated first (prose below each property),
// then the independent model, generated histories, driver, and check.
//
// The model never imports production (B4). Each law carries its own
// `owns` entry so the gap check judges exactly this module.
//
// Drivers wrap production calls in try/catch and observe errors, so a
// mutant that makes production throw is a law violation (a kill), not an
// unobserved crash gap.

import { oracleProperty, pass, differs } from "@tanstack/oracles";
import * as fc from "fast-check";
import {
  decryptJson,
  decryptRdmc1,
  encryptJson,
  encryptRdmc1,
  fromBase64Url,
  makeShareLink,
  packRdmShare,
  readShareLink,
  toBase64Url,
  unpackRdmShare,
} from "./cryptoShare";

type Obs = { threw: boolean; value: unknown };

function obsOf(v: unknown): Obs {
  return { threw: false, value: v };
}

function obsThrew(e: unknown): Obs {
  return { threw: true, value: String(e) };
}

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — Round trip: decryptJson(encryptJson(m)) === m
//
// Authority: apps/web/src/lib/cryptoShare.ts:193-218 (M16.37) — encryptJson
// encrypts a model JSON string with a fresh random AES-256-GCM key and IV;
// decryptJson decrypts an RDMC1 blob back to the model JSON string.
//
// Limits: lone surrogates / invalid UTF-16 are out of domain (model strings
// are valid JSON). The encrypted blob length is unpinned (random key/IV per
// call).
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "cryptoShare-round-trip",
  law: {
    statement:
      "For every model string m in the valid-JSON domain, decryptJson(encryptJson(m)) returns m exactly — an encrypted share round-trips losslessly.",
    authority:
      "apps/web/src/lib/cryptoShare.ts:193-218 (M16.37): encryptJson encrypts a model JSON string with a fresh random AES-256-GCM key and IV (deflate-raw compressed when CompressionStream exists); decryptJson decrypts an RDMC1 blob back to the model JSON string, failing closed on tamper or wrong key.",
    limits:
      "Lone surrogates and invalid UTF-16 are out of domain (model strings are valid JSON). The encrypted blob length is unpinned (random key/IV per call). Compression depends on the platform (Node zlib vs browser CompressionStream), so byte length is not deterministic across platforms.",
  },
  owns: ["src/lib/cryptoShare.ts"],
  histories: {
    arbitrary: fc.string({ unit: "grapheme", maxLength: 300 }),
    runs: 30,
    fixedSeeds: [1, 2],
    fixed: [
      { name: "cal-simple", history: '{"name":"cal"}' },
      { name: "cal-empty", history: "" },
      { name: "cal-unicode", history: '{"name":"Poutre démo π 🔧"}' },
    ],
  },
  model: (plan: string): Obs => obsOf(plan),
  driver: async (
    plan: string,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const { blob, keyB64 } = await encryptJson(plan);
      observe("result", obsOf(await decryptJson(blob, keyB64)));
    } catch (e) {
      observe("result", obsThrew(e));
    }
  },
  check: (
    plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Obs,
  ) =>
    differs(
      "result",
      "round-trip",
      observations[0]?.value,
      expected,
      "decrypted plaintext differs from the model",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong plaintext is rejected",
      law: "round-trip",
      history: { fixed: "cal-simple" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: string) =>
        trace.map((o) =>
          o.checkpoint === "result"
            ? { ...o, value: obsThrew("CORRUPTED:" + String((o.value as Obs)?.value)) }
            : o,
        ),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — Share-link inverse: readShareLink(makeShareLink(m)) → decrypt → m
//
// Authority: apps/web/src/lib/cryptoShare.ts:246-249 (M16.37–M16.38) —
// makeShareLink builds <base>#k=<keyB64>&e=<blob>; readShareLink reads
// #k=…&e=… and is "the exact inverse of makeShareLink".
//
// Limits: the base is pinned to https://studio.example/ (a real origin adds
// prefix length). Key and blob are unpadded base64url.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "cryptoShare-share-link-inverse",
  law: {
    statement:
      "For every model string m, readShareLink parses the fragment that makeShareLink wrote, and decryptJson(parts.blob, parts.keyB64) returns m — the encrypted share link round-trips.",
    authority:
      "apps/web/src/lib/cryptoShare.ts:246-249 (M16.37–M16.38): makeShareLink builds <base>#k=<keyB64>&e=<blob> — payload and key both live in the URL fragment; readShareLink reads #k=…&e=… and is the exact inverse of makeShareLink.",
    limits:
      "The base is pinned to https://studio.example/ (a real origin adds prefix length, so SAFE_LINK_CHARS measured here underestimates a real link). Key and blob are unpadded base64url.",
  },
  owns: ["src/lib/cryptoShare.ts"],
  histories: {
    arbitrary: fc.record({
      model: fc.string({ unit: "grapheme", maxLength: 200 }),
    }),
    runs: 30,
    fixedSeeds: [1, 2],
    fixed: [{ name: "cal-link", history: { model: '{"name":"link-cal"}' } }],
  },
  model: (plan: { model: string }): Obs => obsOf(plan.model),
  driver: async (
    plan: { model: string },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const link = await makeShareLink(plan.model, "https://studio.example/");
      const parts = readShareLink(new URL(link).hash);
      if (parts === null) {
        observe("result", obsOf(null));
        return;
      }
      observe("result", obsOf(await decryptJson(parts.blob, parts.keyB64)));
    } catch (e) {
      observe("result", obsThrew(e));
    }
  },
  check: (
    plan: { model: string },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Obs,
  ) =>
    differs(
      "result",
      "share-link-inverse",
      observations[0]?.value,
      expected,
      "share-link decryption differs from the model",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong plaintext is rejected",
      law: "share-link-inverse",
      history: { fixed: "cal-link" },
      corrupt: (
        trace: ReadonlyArray<{ checkpoint: string; value: unknown }>,
        _plan: { model: string },
      ) =>
        trace.map((o) =>
          o.checkpoint === "result"
            ? { ...o, value: obsThrew("CORRUPTED:" + String((o.value as Obs)?.value)) }
            : o,
        ),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2b — readShareLink returns null on fragments without a payload
//
// Authority: apps/web/src/lib/cryptoShare.ts:231-238 (M16.37) — readShareLink
// returns null when the fragment carries no encrypted payload.
//
// Limits: only the `k=`/`e=` presence is decided; malformed base64url inside
// `k=`/`e=` is passed through to decryptJson, which fails closed.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "cryptoShare-read-share-link-null",
  law: {
    statement:
      "For every fragment string f that carries no `k=` and `e=` pair, readShareLink(f) returns null.",
    authority:
      "apps/web/src/lib/cryptoShare.ts:231-238 (M16.37): readShareLink reads #k=…&e=… from a URL hash fragment; null when the fragment carries no encrypted payload.",
    limits:
      "A fragment with `k=` but no `e=` (or vice versa) returns null; a fragment with both but invalid base64url passes through to decryptJson, which fails closed.",
  },
  owns: ["src/lib/cryptoShare.ts"],
  histories: {
    enumerated: ["", "#view=iso", "#k=onlykey", "#e=onlyblob", "#k=&e=", "#x=1&k=#y=2"],
    states: [],
  },
  model: (_plan: string): Obs => obsOf(null),
  driver: async (
    plan: string,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      observe("result", obsOf(readShareLink(plan)));
    } catch (e) {
      observe("result", obsThrew(e));
    }
  },
  check: (
    plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Obs,
  ) =>
    differs(
      "result",
      "read-share-link-null",
      observations[0]?.value,
      expected,
      "readShareLink did not return null",
    ) ?? pass,
  calibrations: [
    {
      name: "non-null is rejected",
      law: "read-share-link-null",
      history: { enumerated: 0 },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: string) =>
        trace.map((o) =>
          o.checkpoint === "result" ? { ...o, value: { keyB64: "x", blob: "y" } } : o,
        ),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 3 — Fail-closed tamper: flipping any byte of encryptJson(m).blob throws
//
// Authority: apps/web/src/lib/cryptoShare.ts:153-177 (M16.37) — decryptRdmc1
// throws on any tampered byte, wrong key, or truncated container before a
// single plaintext byte is produced (GCM authentication).
//
// Limits: the tampered byte index is derived from a generated ratio (0-1) of
// the container length. Magic/header tampering throws "unknown container
// magic" rather than "authentication failed" — still a throw (fail-closed).
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "cryptoShare-fail-closed-tamper",
  law: {
    statement:
      "For every model string m, flipping any byte of encryptJson(m).blob makes decryptJson(blob, keyB64) throw — tampered shares fail closed, never returning partial or wrong plaintext.",
    authority:
      "apps/web/src/lib/cryptoShare.ts:153-177 (M16.37): decryptRdmc1 validates the RDMC1 magic and flags, then AES-GCM-decrypts; any tampered byte, wrong key, or truncated container throws before a single plaintext byte is produced (GCM authentication).",
    limits:
      "The tampered byte index is derived from a generated ratio (0-1) of the container length. Magic/header tampering throws 'unknown container magic' rather than 'authentication failed' — still a throw (fail-closed).",
  },
  owns: ["src/lib/cryptoShare.ts"],
  histories: {
    arbitrary: fc.record({
      model: fc.string({ unit: "grapheme", maxLength: 200 }),
      ratio: fc.float({ min: 0, max: 1 }),
    }),
    runs: 20,
    fixedSeeds: [1],
    fixed: [{ name: "cal-tamper", history: { model: '{"name":"tamper-cal"}', ratio: 0.5 } }],
  },
  model: (_plan: { model: string; ratio: number }): Obs => obsOf(true),
  driver: async (
    plan: { model: string; ratio: number },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const { blob, keyB64 } = await encryptJson(plan.model);
      const raw = fromBase64Url(blob);
      const ratio = Number.isFinite(plan.ratio) ? plan.ratio : 0;
      const index = Math.floor(ratio * (raw.length - 1));
      const copy = new Uint8Array(raw);
      copy[index] = (copy[index] as number) ^ 0x01;
      const tampered = toBase64Url(copy);
      await decryptJson(tampered, keyB64);
      observe("result", obsOf(false));
    } catch {
      observe("result", obsOf(true));
    }
  },
  check: (
    plan: { model: string; ratio: number },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Obs,
  ) =>
    differs(
      "result",
      "fail-closed-tamper",
      observations[0]?.value,
      expected,
      "tampered blob did not throw",
    ) ?? pass,
  calibrations: [
    {
      name: "no-throw is rejected",
      law: "fail-closed-tamper",
      history: { fixed: "cal-tamper" },
      corrupt: (
        trace: ReadonlyArray<{ checkpoint: string; value: unknown }>,
        _plan: { model: string; ratio: number },
      ) => trace.map((o) => (o.checkpoint === "result" ? { ...o, value: obsOf(false) } : o)),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 4 — pack/unpack round trip (no passphrase): unpackRdmShare(packRdmShare(m)) === m
//
// Authority: apps/web/src/lib/cryptoShare.ts:268-304 (M16.39) — packRdmShare
// packs a model into the RDMS1 container with a fresh random key in the
// header when no passphrase is given (transport obfuscation, documented as
// not E2E); unpackRdmShare reverses it.
//
// Limits: passphrase-protected containers use PBKDF2 (310k iterations) and are
// not covered here (slow, separate key derivation).
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "cryptoShare-pack-unpack-round-trip",
  law: {
    statement:
      "For every model string m, unpackRdmShare(packRdmShare(m)) returns m — the key-embedded RDMS1 container round-trips (transport-obfuscation mode, documented as not E2E).",
    authority:
      "apps/web/src/lib/cryptoShare.ts:268-304 (M16.39): packRdmShare packs a model into the RDMS1 container — with a passphrase, PBKDF2-SHA-256 (310k iterations) derives the key from a random salt; without, a fresh random key rides in the header. unpackRdmShare reverses it, failing closed on wrong passphrase or tamper.",
    limits:
      "Passphrase-protected containers use PBKDF2 (310k iterations) and are not covered here (slow, separate key derivation path). The key-embedded mode is documented as transport obfuscation only, not E2E.",
  },
  owns: ["src/lib/cryptoShare.ts"],
  histories: {
    arbitrary: fc.string({ unit: "grapheme", maxLength: 200 }),
    runs: 15,
    fixedSeeds: [1],
    fixed: [{ name: "cal-pack", history: '{"name":"pack-cal"}' }],
  },
  model: (plan: string): Obs => obsOf(plan),
  driver: async (
    plan: string,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const bytes = await packRdmShare(plan);
      observe("result", obsOf(await unpackRdmShare(bytes)));
    } catch (e) {
      observe("result", obsThrew(e));
    }
  },
  check: (
    plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Obs,
  ) =>
    differs(
      "result",
      "pack-unpack-round-trip",
      observations[0]?.value,
      expected,
      "pack/unpack round trip differs from the model",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong plaintext is rejected",
      law: "pack-unpack-round-trip",
      history: { fixed: "cal-pack" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: string) =>
        trace.map((o) =>
          o.checkpoint === "result"
            ? { ...o, value: obsThrew("CORRUPTED:" + String((o.value as Obs)?.value)) }
            : o,
        ),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 5 — encryptRdmc1/decryptRdmc1 deterministic round trip (compress=false)
//
// Authority: apps/web/src/lib/cryptoShare.ts:126-146 (M16.38) — encryptRdmc1
// with compress=false produces an uncompressed RDMC1 container (flags byte 0),
// the KAT seam; decryptRdmc1 reverses it. This covers the non-compressed path
// of unpackRdmShare's inflate branch.
//
// Limits: fixed key+IV are used (not random), so this does not cover key/IV
// generation. The plaintext is arbitrary text, not necessarily valid JSON.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "cryptoShare-rdmc1-raw-round-trip",
  law: {
    statement:
      "For every plaintext string t, encryptRdmc1(encode(t), key, iv, false) followed by decryptRdmc1(container, key) returns encode(t) — the uncompressed RDMC1 path round-trips.",
    authority:
      "apps/web/src/lib/cryptoShare.ts:126-146 (M16.38): encryptRdmc1 with compress=false forces the raw-store path (flags byte 0); decryptRdmc1 reverses it. This is the known-answer-vector seam: AES-GCM over identical plaintext is byte-identical on every platform.",
    limits:
      "Fixed test key and IV are used (not random), so this does not cover key/IV generation. The plaintext is arbitrary text; JSON validity is not required.",
  },
  owns: ["src/lib/cryptoShare.ts"],
  histories: {
    arbitrary: fc.string({ unit: "binary", maxLength: 200 }),
    runs: 20,
    fixedSeeds: [1],
    fixed: [{ name: "cal-raw", history: "raw-payload-bytes" }],
  },
  model: (plan: string): Obs => obsOf(plan),
  driver: async (
    plan: string,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    const key = new Uint8Array([
      0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25,
      26, 27, 28, 29, 30, 31,
    ]);
    const iv = new Uint8Array([15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4]);
    try {
      const container = await encryptRdmc1(new TextEncoder().encode(plan), key, iv, false);
      observe("result", obsOf(new TextDecoder().decode(await decryptRdmc1(container, key))));
    } catch (e) {
      observe("result", obsThrew(e));
    }
  },
  check: (
    plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Obs,
  ) =>
    differs(
      "result",
      "rdmc1-raw-round-trip",
      observations[0]?.value,
      expected,
      "RDMC1 raw round trip differs from the plaintext",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong plaintext is rejected",
      law: "rdmc1-raw-round-trip",
      history: { fixed: "cal-raw" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: string) =>
        trace.map((o) =>
          o.checkpoint === "result"
            ? { ...o, value: obsThrew("CORRUPTED:" + String((o.value as Obs)?.value)) }
            : o,
        ),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 7 — decryptRdmc1 rejects truncated containers
//
// Authority: apps/web/src/lib/cryptoShare.ts:153-157 (M16.37) — decryptRdmc1
// throws "RDMC1: container too short" when the container is shorter than
// magic(5) + flags(1) + IV(12) + tag(16) = 34 bytes.
//
// Limits: only the length gate is checked; shorter containers that pass the
// length gate but have bad magic/flags/auth are covered by Law 3.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "cryptoShare-rdmc1-truncated",
  law: {
    statement:
      "For every container shorter than 34 bytes, decryptRdmc1(container, key) throws — truncated containers fail closed before any decryption.",
    authority:
      'apps/web/src/lib/cryptoShare.ts:153-157 (M16.37): decryptRdmc1 validates `container.length < magic.length + 1 + IV_BYTES + 16` (34 bytes) and throws "RDMC1: container too short" before reading magic, flags, IV, or ciphertext.',
    limits:
      "Only the length gate is tested. Containers of exactly 34+ bytes with bad magic, flags, or GCM auth are covered by Law 3 (fail-closed tamper).",
  },
  owns: ["src/lib/cryptoShare.ts"],
  histories: {
    arbitrary: fc.integer({ min: 0, max: 33 }),
    runs: 25,
    fixedSeeds: [1],
    fixed: [
      { name: "cal-truncated-zero", history: 0 },
      { name: "cal-truncated-33", history: 33 },
    ],
  },
  model: (_plan: number): Obs => obsOf(true),
  driver: async (
    plan: number,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    const key = new Uint8Array(32);
    try {
      const container = new Uint8Array(plan);
      await decryptRdmc1(container, key);
      observe("result", obsOf(false));
    } catch {
      observe("result", obsOf(true));
    }
  },
  check: (
    plan: number,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Obs,
  ) =>
    differs(
      "result",
      "rdmc1-truncated",
      observations[0]?.value,
      expected,
      "truncated container did not throw",
    ) ?? pass,
  calibrations: [
    {
      name: "no-throw is rejected",
      law: "rdmc1-truncated",
      history: { fixed: "cal-truncated-zero" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: number) =>
        trace.map((o) => (o.checkpoint === "result" ? { ...o, value: obsOf(false) } : o)),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 8 — decryptJson rejects wrong key length
//
// Authority: apps/web/src/lib/cryptoShare.ts:213-216 (M16.37) — decryptJson
// throws "RDMC1: key must be 32 bytes" when the key decodes to anything other
// than 32 bytes, before any decryption.
//
// Limits: invalid base64url key strings are passed to fromBase64Url, which
// throws its own error; that path is not separately modeled.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "cryptoShare-decrypt-json-wrong-key",
  law: {
    statement:
      "For every keyB64 that decodes to a non-32-byte key, decryptJson(blob, keyB64) throws — wrong-length keys fail closed before any decryption.",
    authority:
      'apps/web/src/lib/cryptoShare.ts:213-216 (M16.37): decryptJson decodes the key with fromBase64Url, then checks `keyBytes.length !== KEY_BYTES` (32) and throws "RDMC1: key must be 32 bytes, got N" before calling decryptRdmc1.',
    limits:
      "Invalid base64url key strings throw from fromBase64Url before the length check; that path is not separately modeled.",
  },
  owns: ["src/lib/cryptoShare.ts"],
  histories: {
    arbitrary: fc.constantFrom(1, 2, 4, 8, 16, 31, 33, 48, 64),
    runs: 25,
    fixedSeeds: [1],
    fixed: [
      { name: "cal-wrong-key-16", history: 16 },
      { name: "cal-wrong-key-33", history: 33 },
    ],
  },
  model: (_plan: number): Obs => obsOf(true),
  driver: async (
    plan: number,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    const { blob } = await encryptJson('{"name":"key-length-check"}');
    const keyBytes = new Uint8Array(plan);
    for (let i = 0; i < plan; i += 1) keyBytes[i] = i;
    const keyB64 = toBase64Url(keyBytes);
    try {
      await decryptJson(blob, keyB64);
      observe("result", obsOf(false));
    } catch {
      observe("result", obsOf(true));
    }
  },
  check: (
    plan: number,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Obs,
  ) =>
    differs(
      "result",
      "decrypt-json-wrong-key",
      observations[0]?.value,
      expected,
      "wrong-length key did not throw",
    ) ?? pass,
  calibrations: [
    {
      name: "no-throw is rejected",
      law: "decrypt-json-wrong-key",
      history: { fixed: "cal-wrong-key-16" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: number) =>
        trace.map((o) => (o.checkpoint === "result" ? { ...o, value: obsOf(false) } : o)),
    },
  ],
});
