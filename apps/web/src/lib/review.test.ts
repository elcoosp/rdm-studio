// apps/web/src/lib/review.test.ts — M16.41–M16.42 + M16.44 tests:
// Ed25519 signature verify/reject, tombstones, merge property tests
// (commutative, associative, idempotent — 220 random cases) and the
// model-hash binding diff summary. The Ed25519 KAT is RFC 8032 test
// vector #1 (see docs/fixtures/FX-CRYPTO-VECTORS.md).

import { describe, expect, it } from "vitest";
import { ed25519 } from "@noble/curves/ed25519.js";
import {
  canonicalEventPayload,
  generateAuthorKey,
  liveEvents,
  mergeEvents,
  signEvent,
  verifyBinding,
  verifyEvent,
  type ReviewEvent,
  type SignedReviewComment,
} from "./review";

// Deterministic 64-hex-char stand-in model hash for the unit tests (the
// binding itself only compares strings).
const MODEL_HASH = "3f0a1b2c3d4e5f60718293a4b5c6d7e8f90a1b2c3d4e5f60718293a4b5c6d7e8";

interface Author {
  secretKey: Uint8Array;
  keyId: string;
}

function author(): Author {
  const key = generateAuthorKey();
  return { secretKey: key.secretKey, keyId: key.keyId };
}

function commentEvent(
  authorKey: Author,
  overrides?: Partial<Omit<SignedReviewComment, "sig">>,
): ReviewEvent {
  const base: Omit<SignedReviewComment, "sig"> = {
    kind: "comment",
    id: overrides?.id ?? `evt-${Math.random().toString(36).slice(2, 10)}`,
    ts: 1_727_600_000_000,
    anchor: { kind: "node", ref: "12" },
    body: "Poteau trop sollicité",
    authorKeyId: authorKey.keyId,
    modelHash: MODEL_HASH,
  };
  return signEvent({ ...base, ...overrides }, authorKey.secretKey);
}

function tombstoneEvent(
  authorKey: Author,
  targetId: string,
  id?: string,
  modelHash = MODEL_HASH,
): ReviewEvent {
  return signEvent(
    {
      kind: "tombstone",
      id: id ?? `tomb-${targetId}`,
      ts: 1_727_600_001_000,
      targetId,
      authorKeyId: authorKey.keyId,
      modelHash,
    },
    authorKey.secretKey,
  );
}

describe("review signatures (M16.41)", () => {
  it("signs and verifies an anchored comment", () => {
    const key = author();
    const event = commentEvent(key, { anchor: { kind: "member", ref: "7" }, body: "ELU ok" });
    expect(verifyEvent(event)).toEqual({ ok: true, reason: null });
  });

  it("verifies a tombstone event", () => {
    const key = author();
    const target = commentEvent(key, { id: "evt-1" });
    const tomb = tombstoneEvent(key, target.id);
    expect(verifyEvent(tomb).ok).toBe(true);
  });

  it("rejects a tampered body", () => {
    const key = author();
    const event = commentEvent(key, { body: "original" });
    const tampered = { ...event, body: "tampered" } as ReviewEvent;
    const outcome = verifyEvent(tampered);
    expect(outcome.ok).toBe(false);
    expect(outcome.reason).toMatch(/signature/);
  });

  it("rejects a tampered anchor and timestamp", () => {
    const key = author();
    const event = commentEvent(key);
    expect(verifyEvent({ ...event, ts: event.ts + 1 } as ReviewEvent).ok).toBe(false);
    expect(verifyEvent({ ...event, anchor: { kind: "camera", ref: "12" } } as ReviewEvent).ok).toBe(
      false,
    );
  });

  it("rejects a tampered signature and a swapped author key", () => {
    const key = author();
    const event = commentEvent(key);
    const flipped = [...event.sig].map((c, i) => (i === 0 ? (c === "A" ? "B" : "A") : c)).join("");
    expect(verifyEvent({ ...event, sig: flipped }).ok).toBe(false);
    const other = author();
    const forged = { ...event, authorKeyId: other.keyId } as ReviewEvent;
    expect(verifyEvent(forged).ok).toBe(false);
  });

  it("rejects malformed base64 keys and signatures (fails closed)", () => {
    const key = author();
    const event = commentEvent(key);
    expect(verifyEvent({ ...event, authorKeyId: "!!!" }).ok).toBe(false);
    expect(verifyEvent({ ...event, sig: "**" }).ok).toBe(false);
  });

  it("canonical payload is stable across re-serialization", () => {
    const key = author();
    const event = commentEvent(key);
    const rebuilt = JSON.parse(JSON.stringify(event)) as ReviewEvent;
    const { sig: _sig, ...unsigned } = event;
    expect(canonicalEventPayload(rebuilt)).toBe(canonicalEventPayload(unsigned));
  });

  it("Ed25519 RFC 8032 test vector 1 (KAT)", () => {
    // RFC 8032 §7.1 TEST 1 secret key.
    const sk = Uint8Array.from(
      "9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60".match(/.{2}/g) as string[],
      (h) => parseInt(h, 16),
    );
    const msg = Uint8Array.of();
    const expectedSig = Uint8Array.from(
      "e5564300c360ac729086e2cc806e828a84877f1eb8e5d974d873e065224901555fb8821590a33bacc61e39701cf9b46bd25bf5f0595bbe24655141438e7a100b".match(
        /.{2}/g,
      ) as string[],
      (h) => parseInt(h, 16),
    );
    expect([...ed25519.sign(msg, sk)]).toEqual([...expectedSig]);
    expect(ed25519.verify(expectedSig, msg, ed25519.getPublicKey(sk))).toBe(true);
  });
});

describe("merge (M16.42)", () => {
  it("union by id keeps both replicas' events", () => {
    const key = author();
    const a = [commentEvent(key, { id: "1", body: "A" })];
    const b = [commentEvent(key, { id: "2", body: "B" })];
    const merged = mergeEvents(a, b);
    expect(merged.map((e) => e.id).sort()).toEqual(["1", "2"]);
  });

  it("duplicate ids converge to one event", () => {
    const key = author();
    const a = [commentEvent(key, { id: "1", body: "same" })];
    const b = [commentEvent(key, { id: "1", body: "same" })];
    expect(mergeEvents(a, b)).toHaveLength(1);
    expect(mergeEvents(a, b)).toEqual(mergeEvents(b, a));
  });

  it("tombstones hide their target from liveEvents", () => {
    const key = author();
    const target = commentEvent(key, { id: "evt-9", body: "obsolete" });
    const keeper = commentEvent(key, { id: "evt-10", body: "gardé" });
    const tomb = tombstoneEvent(key, "evt-9");
    const merged = mergeEvents([target, keeper], [tomb]);
    const live = liveEvents(merged);
    expect(live.map((e) => e.id)).toEqual(["evt-10"]);
    expect(merged).toHaveLength(3);
  });

  it("mergeResults are order-insensitive on shuffled inputs", () => {
    const key = author();
    const events = ["a", "b", "c", "d"].map((id) => commentEvent(key, { id, body: `body ${id}` }));
    const shuffled = [...events].reverse();
    expect(mergeEvents(events, [])).toEqual(mergeEvents(shuffled, []));
  });

  // Property tests: 220 random cases per law (M16.42 asks ≥ 200).
  describe("property tests (220 random cases)", () => {
    // Deterministic PRNG so failures reproduce exactly.
    function mulberry32(seed: number): () => number {
      let state = seed >>> 0;
      return () => {
        state = (state + 0x6d2b79f5) >>> 0;
        let t = state;
        t = Math.imul(t ^ (t >>> 15), t | 1);
        t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
        return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
      };
    }

    const ID_POOL = ["e1", "e2", "e3", "e4", "e5", "e6", "e7", "e8"];
    const KEYS: readonly Author[] = [author(), author()];

    function pickKey(rand: () => number): Author {
      const index = Math.floor(rand() * KEYS.length) % KEYS.length;
      const key = KEYS[index];
      if (key === undefined) {
        throw new Error("key pool is empty");
      }
      return key;
    }

    function pickId(rand: () => number): string {
      const index = Math.floor(rand() * ID_POOL.length) % ID_POOL.length;
      const id = ID_POOL[index];
      if (id === undefined) {
        throw new Error("id pool is empty");
      }
      return id;
    }

    function randomEventSet(rand: () => number): ReviewEvent[] {
      const count = Math.floor(rand() * 6);
      const events: ReviewEvent[] = [];
      for (let i = 0; i < count; i++) {
        const key = pickKey(rand);
        const id = pickId(rand);
        if (rand() < 0.25) {
          events.push(tombstoneEvent(key, pickId(rand), `t-${id}-${i}`));
        } else {
          // Same id can appear with different bodies: the merge must still
          // converge deterministically (min canonical form wins).
          events.push(
            commentEvent(key, {
              id,
              body: `body ${id} #${Math.floor(rand() * 3)}`,
              anchor: { kind: rand() < 0.5 ? "node" : "result", ref: `${Math.floor(rand() * 20)}` },
            }),
          );
        }
      }
      return events;
    }

    function equalSets(a: ReviewEvent[], b: ReviewEvent[]): boolean {
      return JSON.stringify(a) === JSON.stringify(b);
    }

    it("is commutative: merge(a, b) === merge(b, a)", () => {
      const rand = mulberry32(0x5eed);
      for (let i = 0; i < 220; i++) {
        const a = randomEventSet(rand);
        const b = randomEventSet(rand);
        expect(equalSets(mergeEvents(a, b), mergeEvents(b, a))).toBe(true);
      }
    });

    it("is associative: merge(merge(a, b), c) === merge(a, merge(b, c))", () => {
      const rand = mulberry32(0x51ee);
      for (let i = 0; i < 220; i++) {
        const a = randomEventSet(rand);
        const b = randomEventSet(rand);
        const c = randomEventSet(rand);
        const left = mergeEvents(mergeEvents(a, b), c);
        const right = mergeEvents(a, mergeEvents(b, c));
        expect(equalSets(left, right)).toBe(true);
      }
    });

    it("is idempotent: merge(a, merge(a, b)) === merge(a, b)", () => {
      const rand = mulberry32(0x1dea);
      for (let i = 0; i < 220; i++) {
        const a = randomEventSet(rand);
        const b = randomEventSet(rand);
        const merged = mergeEvents(a, b);
        expect(equalSets(mergeEvents(a, merged), merged)).toBe(true);
      }
    });

    it("every merged event still verifies (signatures survive the merge)", () => {
      const rand = mulberry32(0x516);
      for (let i = 0; i < 220; i++) {
        const merged = mergeEvents(randomEventSet(rand), randomEventSet(rand));
        for (const event of merged) {
          expect(verifyEvent(event).ok).toBe(true);
        }
      }
    });
  });
});

describe("model-hash binding (M16.44)", () => {
  it("reports ok when all events are bound to the current hash", () => {
    const key = author();
    const events = [commentEvent(key, { id: "1" }), commentEvent(key, { id: "2" })];
    const report = verifyBinding(events, MODEL_HASH);
    expect(report.ok).toBe(true);
    expect(report.added).toEqual(["1", "2"]);
    expect(report.removed).toEqual([]);
  });

  it("flags stale events and returns the diff summary when the model changed", () => {
    const key = author();
    const newHash = "a".repeat(64);
    const events = [
      commentEvent(key, { id: "keep-1", modelHash: newHash }),
      commentEvent(key, { id: "stale-1" }),
      tombstoneEvent(key, "keep-1", "tomb-1", newHash),
    ];
    const report = verifyBinding(events, newHash);
    expect(report.ok).toBe(false);
    expect(report.added).toEqual(["keep-1", "tomb-1"]);
    expect(report.removed).toEqual(["stale-1"]);
  });
});
