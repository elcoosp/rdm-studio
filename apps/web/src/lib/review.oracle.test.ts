// apps/web/src/lib/review.oracle.test.ts — oracle for M16.41–M16.44 review
// data model. Laws state the independent computation; generated histories
// drive it; driver runs production; check compares.
//
// The model never imports production (B4). Each law carries its own `owns`.

import { oracleProperty, pass, differs } from "@tanstack/oracles";
import * as fc from "fast-check";
import {
  generateAuthorKey,
  signEvent,
  mergeEvents,
  liveEvents,
  verifyBinding,
  canonicalEventPayload,
  type ReviewEvent,
  type SignedReviewComment,
  type UnsignedReviewEvent,
} from "./review";

// ─────────────────────────────────────────────────────────────────────────────
// Helpers: build arbitrary signed review events
// ─────────────────────────────────────────────────────────────────────────────

const ANCHOR_KINDS = ["node", "member", "result", "camera"] as const;
const HEX64 = fc
  .array(
    fc.constantFrom("0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "a", "b", "c", "d", "e", "f"),
    { minLength: 64, maxLength: 64 },
  )
  .map((c) => c.join(""));

function arbUnsignedComment(_keyId: string): fc.Arbitrary<UnsignedReviewEvent> {
  return fc.record({
    kind: fc.constant("comment"),
    id: fc.string({ unit: "grapheme", minLength: 1, maxLength: 36 }),
    ts: fc.integer({ min: 0, max: 2e12 }),
    anchor: fc.record({
      kind: fc.constantFrom(...ANCHOR_KINDS),
      ref: fc.string({ unit: "grapheme", minLength: 1, maxLength: 40 }),
    }),
    body: fc.string({ unit: "grapheme", maxLength: 200 }),
    authorKeyId: fc.constant(_keyId),
    modelHash: HEX64,
  });
}

function arbUnsignedTombstone(_keyId: string): fc.Arbitrary<UnsignedReviewEvent> {
  return fc.record({
    kind: fc.constant("tombstone"),
    id: fc.string({ unit: "grapheme", minLength: 1, maxLength: 36 }),
    ts: fc.integer({ min: 0, max: 2e12 }),
    targetId: fc.string({ unit: "grapheme", minLength: 1, maxLength: 36 }),
    authorKeyId: fc.constant(_keyId),
    modelHash: HEX64,
  });
}

function arbUnsignedEvent(_keyId: string): fc.Arbitrary<UnsignedReviewEvent> {
  return fc.oneof(arbUnsignedComment(_keyId), arbUnsignedTombstone(_keyId));
}

function canonicalKey(event: ReviewEvent): string {
  return canonicalEventPayload(event) + "|" + event.sig;
}

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — mergeEvents is commutative: merge(a, b) === merge(b, a)
//
// Authority: apps/web/src/lib/review.ts:190-201 — union by id, smallest
// canonicalEventWithSig wins, sorted by canonical form.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "review-merge-commutative",
  law: {
    statement:
      "For any two signed event logs a and b, mergeEvents(a, b) produces the same events (same ids, same canonical forms, same order) as mergeEvents(b, a) — merge is commutative.",
    authority:
      "apps/web/src/lib/review.ts:190-201: byId map union where canonicalEventWithSig(event) < canonicalEventWithSig(previous) wins; result sorted by canonicalEventWithSig.",
    limits:
      "Same id + conflicting content → smallest canonical form wins, identical regardless of argument order.",
  },
  owns: ["src/lib/review.ts"],
  histories: {
    arbitrary: fc
      .record({
        _keyId: fc.string({ unit: "grapheme", minLength: 1, maxLength: 44 }),
        a: fc.array(arbUnsignedEvent("unused"), { minLength: 0, maxLength: 8 }),
        b: fc.array(arbUnsignedEvent("unused"), { minLength: 0, maxLength: 8 }),
      })
      .map(({ _keyId, a, b }) => {
        const { secretKey } = generateAuthorKey();
        const sign = (e: UnsignedReviewEvent) => signEvent(e, secretKey);
        return [a.map(sign), b.map(sign)];
      }),
    runs: 30,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: [ReviewEvent[], ReviewEvent[]]): ReviewEvent[] => {
    const [a, b] = plan;
    const byId = new Map<string, ReviewEvent>();
    for (const event of [...a, ...b]) {
      const previous = byId.get(event.id);
      if (previous === undefined || canonicalKey(event) < canonicalKey(previous)) {
        byId.set(event.id, event);
      }
    }
    return [...byId.values()].sort((x, y) => (canonicalKey(x) < canonicalKey(y) ? -1 : 1));
  },
  driver: async (
    plan: [ReviewEvent[], ReviewEvent[]],
    observe: (checkpoint: string, value: unknown) => void,
  ) => {
    const [a, b] = plan;
    observe("merge-ab", mergeEvents(a, b));
    observe("merge-ba", mergeEvents(b, a));
  },
  check: (
    _plan: [ReviewEvent[], ReviewEvent[]],
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    _expected: ReviewEvent[],
  ) =>
    differs(
      "merge-ab",
      "merge-commutative",
      observations[0]?.value,
      observations[1]?.value,
      "mergeEvents(a, b) !== mergeEvents(b, a) — not commutative",
    ) ?? pass,
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — mergeEvents is idempotent: merge(a, a) === a
//
// Authority: same mergeEvents — dedup by id, smallest canonical form wins.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "review-merge-idempotent",
  law: {
    statement:
      "For any signed event log a, mergeEvents(a, a) returns exactly a (same events, same order) — merge is idempotent.",
    authority:
      "apps/web/src/lib/review.ts:190-201: same id dedup keeps the smallest canonical form; identical inputs → identical output.",
    limits: "No duplicates possible when both inputs are the same array.",
  },
  owns: ["src/lib/review.ts"],
  histories: {
    arbitrary: fc
      .record({
        _keyId: fc.string({ unit: "grapheme", minLength: 1, maxLength: 44 }),
        events: fc.array(arbUnsignedEvent("unused"), { minLength: 0, maxLength: 8 }),
      })
      .map(({ _keyId, events }) => {
        const { secretKey } = generateAuthorKey();
        return events.map((e) => signEvent(e, secretKey));
      }),
    runs: 30,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: ReviewEvent[]): ReviewEvent[] =>
    [...plan].sort((x, y) => (canonicalKey(x) < canonicalKey(y) ? -1 : 1)),
  driver: async (plan: ReviewEvent[], observe: (checkpoint: string, value: unknown) => void) => {
    observe("merged", mergeEvents(plan, plan));
  },
  check: (
    _plan: ReviewEvent[],
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: ReviewEvent[],
  ) =>
    differs(
      "merged",
      "merge-idempotent",
      observations[0]?.value,
      expected,
      "mergeEvents(a, a) !== a — not idempotent",
    ) ?? pass,
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 3 — mergeEvents is associative: merge(merge(a, b), c) === merge(a, merge(b, c))
//
// Authority: same mergeEvents — union by id is associative.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "review-merge-associative",
  law: {
    statement:
      "For any three signed event logs a, b, c, mergeEvents(mergeEvents(a, b), c) equals mergeEvents(a, mergeEvents(b, c)) — merge is associative.",
    authority:
      "apps/web/src/lib/review.ts:190-201: union-by-id is a set operation, inherently associative.",
    limits: "Same id conflicts resolve to smallest canonical form, consistently across groupings.",
  },
  owns: ["src/lib/review.ts"],
  histories: {
    arbitrary: fc
      .record({
        _keyId: fc.string({ unit: "grapheme", minLength: 1, maxLength: 44 }),
        a: fc.array(arbUnsignedEvent("unused"), { minLength: 0, maxLength: 6 }),
        b: fc.array(arbUnsignedEvent("unused"), { minLength: 0, maxLength: 6 }),
        c: fc.array(arbUnsignedEvent("unused"), { minLength: 0, maxLength: 6 }),
      })
      .map(({ _keyId, a, b, c }) => {
        const { secretKey } = generateAuthorKey();
        const sign = (e: UnsignedReviewEvent) => signEvent(e, secretKey);
        return [a.map(sign), b.map(sign), c.map(sign)];
      }),
    runs: 30,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: [ReviewEvent[], ReviewEvent[], ReviewEvent[]]): ReviewEvent[] => {
    const [a, b, c] = plan;
    const byId = new Map<string, ReviewEvent>();
    for (const event of [...a, ...b, ...c]) {
      const previous = byId.get(event.id);
      if (previous === undefined || canonicalKey(event) < canonicalKey(previous)) {
        byId.set(event.id, event);
      }
    }
    return [...byId.values()].sort((x, y) => (canonicalKey(x) < canonicalKey(y) ? -1 : 1));
  },
  driver: async (
    plan: [ReviewEvent[], ReviewEvent[], ReviewEvent[]],
    observe: (checkpoint: string, value: unknown) => void,
  ) => {
    const [a, b, c] = plan;
    observe("merged", mergeEvents(mergeEvents(a, b), c));
  },
  check: (
    _plan: [ReviewEvent[], ReviewEvent[], ReviewEvent[]],
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: ReviewEvent[],
  ) =>
    differs(
      "merged",
      "merge-associative",
      observations[0]?.value,
      expected,
      "mergeEvents(merge(a,b),c) !== merge(a,merge(b,c)) — not associative",
    ) ?? pass,
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 4 — liveEvents: tombstoned comments are hidden; tombstones never appear
//
// Authority: apps/web/src/lib/review.ts:219-224 — filter comments not in
// tombstonedIds set.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "review-live-events-hides-tombstoned",
  law: {
    statement:
      "For any signed event log, liveEvents returns exactly the comments whose id is not targeted by any tombstone; tombstones themselves never appear in the result.",
    authority:
      "apps/web/src/lib/review.ts:204-224: tombstonedIds collects targetIds; liveEvents filters kind === 'comment' && !hidden.has(id).",
    limits: "A tombstone targeting a non-existent id is harmless (nothing to hide).",
  },
  owns: ["src/lib/review.ts"],
  histories: {
    arbitrary: fc
      .record({
        _keyId: fc.string({ unit: "grapheme", minLength: 1, maxLength: 44 }),
        events: fc.array(arbUnsignedEvent("unused"), { minLength: 0, maxLength: 10 }),
      })
      .map(({ _keyId, events }) => {
        const { secretKey } = generateAuthorKey();
        return events.map((e) => signEvent(e, secretKey));
      }),
    runs: 30,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: ReviewEvent[]): SignedReviewComment[] => {
    const hidden = new Set<string>();
    for (const event of plan) {
      if (event.kind === "tombstone") hidden.add(event.targetId);
    }
    return plan.filter((e): e is SignedReviewComment => e.kind === "comment" && !hidden.has(e.id));
  },
  driver: async (plan: ReviewEvent[], observe: (checkpoint: string, value: unknown) => void) => {
    observe("live", liveEvents(plan));
  },
  check: (
    _plan: ReviewEvent[],
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: SignedReviewComment[],
  ) =>
    differs(
      "live",
      "live-events-hides-tombstoned",
      observations[0]?.value,
      expected,
      "liveEvents returned wrong set of comments",
    ) ?? pass,
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 5 — verifyBinding partitions events by modelHash
//
// Authority: apps/web/src/lib/review.ts:250-262 — added when modelHash
// matches, removed otherwise; both arrays sorted.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "review-verify-binding-partitions",
  law: {
    statement:
      "For any signed event log and model hash, verifyBinding returns {ok, added, removed} where added contains exactly the ids bound to the hash, removed contains exactly the rest, both sorted, and ok === (removed.length === 0).",
    authority:
      "apps/web/src/lib/review.ts:250-262: iterate events, push id to added or removed by modelHash equality, sort both, ok = removed empty.",
    limits: "Every event is in exactly one of added / removed — a complete partition.",
  },
  owns: ["src/lib/review.ts"],
  histories: {
    arbitrary: fc
      .record({
        _keyId: fc.string({ unit: "grapheme", minLength: 1, maxLength: 44 }),
        events: fc.array(arbUnsignedEvent("unused"), { minLength: 0, maxLength: 10 }),
        modelHash: HEX64,
      })
      .map(({ _keyId, events, modelHash }) => {
        const { secretKey } = generateAuthorKey();
        return { events: events.map((e) => signEvent(e, secretKey)), modelHash };
      }),
    runs: 30,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: { events: ReviewEvent[]; modelHash: string }) => {
    const added: string[] = [];
    const removed: string[] = [];
    for (const event of plan.events) {
      if (event.modelHash === plan.modelHash) added.push(event.id);
      else removed.push(event.id);
    }
    added.sort();
    removed.sort();
    return { ok: removed.length === 0, added, removed };
  },
  driver: async (
    plan: { events: ReviewEvent[]; modelHash: string },
    observe: (checkpoint: string, value: unknown) => void,
  ) => {
    observe("binding", verifyBinding(plan.events, plan.modelHash));
  },
  check: (
    _plan: { events: ReviewEvent[]; modelHash: string },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: { ok: boolean; added: string[]; removed: string[] },
  ) =>
    differs(
      "binding",
      "verify-binding-partitions",
      observations[0]?.value,
      expected,
      "verifyBinding returned wrong partition",
    ) ?? pass,
});
