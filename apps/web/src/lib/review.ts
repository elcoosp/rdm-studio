// apps/web/src/lib/review.ts — M16.41–M16.42 + M16.44 review data model.
//
// Append-only SIGNED review events anchored to node/member/result/camera.
// Ed25519 signatures come from `@noble/curves` (audited, tiny, vendored by
// pnpm). The event log is a SET of signed events: `mergeEvents` unions by
// id and is commutative / associative / idempotent, so replicas converge
// without a CRDT library. Tombstones are ordinary events that hide their
// target from `liveEvents` while keeping the append-only history intact.
//
// Model-hash binding (M16.44): every event carries the SHA-256 hex of the
// canonical `.rdm` serialization (the `model_hash` / `project_fingerprint`
// WASM export), and `verifyBinding` reports which events were written
// against a different model revision.
//
// Signatures cover the canonical payload — every field of the event in a
// FIXED key order, minus `sig` — so re-serializations can never silently
// reorder a signed payload. Verification fails closed on malformed keys,
// malformed signatures and any tampered field.

import { ed25519 } from "@noble/curves/ed25519.js";

const textEncoder = new TextEncoder();

// ── base64url (same alphabet as cryptoShare; kept local to avoid a
//    circular import from the crypto module) ──────────────────────────────

function toBase64Url(bytes: Uint8Array): string {
  let binary = "";
  for (let i = 0; i < bytes.length; i++) {
    binary += String.fromCharCode(bytes[i] as number);
  }
  return btoa(binary).replace(/\+/g, "-").replace(/\//g, "_").replace(/=+$/, "");
}

function fromBase64Url(text: string): Uint8Array {
  const b64 = text.replace(/-/g, "+").replace(/_/g, "/");
  const binary = atob(b64 + "=".repeat((4 - (b64.length % 4)) % 4));
  const out = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) {
    out[i] = binary.charCodeAt(i);
  }
  return out;
}

// ── event model (M16.41) ─────────────────────────────────────────────────

export type ReviewAnchorKind = "node" | "member" | "result" | "camera";

export interface ReviewAnchor {
  kind: ReviewAnchorKind;
  /** Stable id of the anchor (node id, beam id, result key, camera slot). */
  ref: string;
}

/** A signed comment anchored to the model. */
export interface SignedReviewComment {
  kind: "comment";
  /** Unique event id (uuid); the merge key of the log. */
  id: string;
  /** Authoring timestamp (ms since epoch). */
  ts: number;
  anchor: ReviewAnchor;
  /** Comment body (plain text). */
  body: string;
  /** base64url of the author's Ed25519 PUBLIC key. */
  authorKeyId: string;
  /** SHA-256 hex of the canonical model this event was written against. */
  modelHash: string;
  /** base64url Ed25519 signature over the canonical payload. */
  sig: string;
}

/** A signed tombstone hiding another event (`targetId`) from the UI. */
export interface SignedReviewTombstone {
  kind: "tombstone";
  id: string;
  ts: number;
  /** The id of the event being hidden. */
  targetId: string;
  authorKeyId: string;
  modelHash: string;
  sig: string;
}

export type ReviewEvent = SignedReviewComment | SignedReviewTombstone;

/** A signed event without its signature (the `signEvent` input). */
export type UnsignedReviewEvent =
  | Omit<SignedReviewComment, "sig">
  | Omit<SignedReviewTombstone, "sig">;

export interface ReviewAuthorKey {
  /** 32-byte Ed25519 secret key. */
  secretKey: Uint8Array;
  /** 32-byte Ed25519 public key. */
  publicKey: Uint8Array;
  /** `keyId` = base64url(publicKey) — what events carry. */
  keyId: string;
}

/** Generates a fresh Ed25519 author key. */
export function generateAuthorKey(): ReviewAuthorKey {
  const { secretKey, publicKey } = ed25519.keygen();
  return {
    secretKey,
    publicKey,
    keyId: toBase64Url(publicKey),
  };
}

/**
 * Canonical signed payload of an event: every signed field in a fixed
 * key order (`kind, id, ts, [anchor|targetId], authorKeyId, modelHash`).
 * `sig` is excluded — it signs this string's UTF-8 bytes.
 */
export function canonicalEventPayload(event: UnsignedReviewEvent): string {
  if (event.kind === "comment") {
    return JSON.stringify({
      kind: event.kind,
      id: event.id,
      ts: event.ts,
      anchor: { kind: event.anchor.kind, ref: event.anchor.ref },
      body: event.body,
      authorKeyId: event.authorKeyId,
      modelHash: event.modelHash,
    });
  }
  return JSON.stringify({
    kind: event.kind,
    id: event.id,
    ts: event.ts,
    targetId: event.targetId,
    authorKeyId: event.authorKeyId,
    modelHash: event.modelHash,
  });
}

/** Full canonical form including the signature (merge tie-break key). */
function canonicalEventWithSig(event: ReviewEvent): string {
  return `${canonicalEventPayload(event)}|${event.sig}`;
}

/**
 * Signs an event: returns the same event with `sig` set to the base64url
 * Ed25519 signature of its canonical payload (M16.41).
 */
export function signEvent<T extends UnsignedReviewEvent>(event: T, secretKey: Uint8Array): T & { sig: string } {
  const message = textEncoder.encode(canonicalEventPayload(event));
  return { ...event, sig: toBase64Url(ed25519.sign(message, secretKey)) };
}

export interface VerifyOutcome {
  ok: boolean;
  /** `null` when `ok`, otherwise why the event was rejected. */
  reason: string | null;
}

/**
 * Verifies a signed event (M16.41): rebuilds the canonical payload from
 * the event fields and checks the Ed25519 signature. Rejects wrong
 * signatures, tampered payloads and malformed keys/signatures — fails
 * closed on every path.
 */
export function verifyEvent(event: ReviewEvent): VerifyOutcome {
  try {
    const publicKey = fromBase64Url(event.authorKeyId);
    const signature = fromBase64Url(event.sig);
    const message = textEncoder.encode(canonicalEventPayload(event));
    const valid = ed25519.verify(signature, message, publicKey);
    return valid
      ? { ok: true, reason: null }
      : { ok: false, reason: "signature does not match the event payload" };
  } catch {
    return { ok: false, reason: "malformed key or signature encoding" };
  }
}

// ── merge (M16.42) ───────────────────────────────────────────────────────

/**
 * Union of two event logs by id (M16.42). The result is sorted by the
 * full canonical form, which makes the merge commutative, associative
 * and idempotent even when two replicas disagree about the content
 * behind one id: the lexicographically smallest canonical event wins,
 * deterministically, on every replica.
 */
export function mergeEvents(a: readonly ReviewEvent[], b: readonly ReviewEvent[]): ReviewEvent[] {
  const byId = new Map<string, ReviewEvent>();
  for (const event of [...a, ...b]) {
    const previous = byId.get(event.id);
    if (
      previous === undefined ||
      canonicalEventWithSig(event) < canonicalEventWithSig(previous)
    ) {
      byId.set(event.id, event);
    }
  }
  return [...byId.values()].sort((x, y) =>
    canonicalEventWithSig(x) < canonicalEventWithSig(y) ? -1 : 1,
  );
}

/** Ids of the tombstones in the log. */
function tombstonedIds(events: readonly ReviewEvent[]): Set<string> {
  const ids = new Set<string>();
  for (const event of events) {
    if (event.kind === "tombstone") {
      ids.add(event.targetId);
    }
  }
  return ids;
}

/**
 * Live (non-hidden) comments of a merged log: every comment whose id is
 * not tombstoned. Tombstones themselves never appear. Verification of
 * the tombstone signature is the caller's responsibility (`verifyEvent`).
 */
export function liveEvents(events: readonly ReviewEvent[]): SignedReviewComment[] {
  const hidden = tombstonedIds(events);
  return events.filter(
    (event): event is SignedReviewComment => event.kind === "comment" && !hidden.has(event.id),
  );
}

// ── model-hash binding (M16.44) ──────────────────────────────────────────

export interface BindingReport {
  /** True when every event was written against `modelHash`. */
  ok: boolean;
  /**
   * `added`: ids of events bound to the CURRENT model hash — the comments
   * that belong to this revision.
   */
  added: string[];
  /**
   * `removed`: ids of events bound to a DIFFERENT hash — stale comments
   * from an earlier revision (the UI warns about these and shows this
   * diff summary).
   */
  removed: string[];
}

/**
 * M16.44: checks which events are bound to the given model hash. A model
 * edit changes the hash, so previously written events become "removed"
 * from the current revision — the caller warns with the diff summary
 * (`removed.length > 0`) instead of silently mixing revisions.
 */
export function verifyBinding(events: readonly ReviewEvent[], modelHash: string): BindingReport {
  const added: string[] = [];
  const removed: string[] = [];
  for (const event of events) {
    if (event.modelHash === modelHash) {
      added.push(event.id);
    } else {
      removed.push(event.id);
    }
  }
  added.sort();
  removed.sort();
  return { ok: removed.length === 0, added, removed };
}
