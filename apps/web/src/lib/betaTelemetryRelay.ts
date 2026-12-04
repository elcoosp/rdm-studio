// apps/web/src/lib/betaTelemetryRelay.ts — same-origin beta telemetry relay
// (docs/plans/rdmrec.md, subsystem 4).
//
// Activation gate (ALL three must hold — one `isBetaTelemetryEnabled()`
// owner so the zero-egress contract has a single audit point):
//   1. `import.meta.env.VITE_BETA_TELEMETRY === "1"` (explicit beta deploy),
//   2. `!isTelemetryOptedOut()` (localStorage["rdm-telemetry-optout"] !== "1"),
//   3. not Tauri desktop (0 bytes cloud — threat-model P3/V5/V7).
//
// Standard production (flag unset) and desktop: every function below is a
// no-op — 0 network calls, 0 bytes leaving the device. Beta deployments
// flush PII-scrubbed event batches to the SAME-ORIGIN `/api/beta-telemetry`
// every 5 s (fetch keepalive), encode a compressed scrubbed `.rdmrec` every
// 60 s when mutations/solves happened, and switch to
// `navigator.sendBeacon` on `visibilitychange === "hidden"` so the batch
// and the recording survive tab close.
import {
  isTelemetryOptedOut,
  getSessionId,
  type TelemetryEvent,
} from "./productTelemetry";
import { APP_VERSION } from "@/releases/userChangelog";
import { exportSessionJson } from "./flightRecorder";
import { bytesToBase64, encodeRdmrec } from "@/wasmBridge/recorderClient";

const FLUSH_INTERVAL_MS = 5000;
const RECORDING_INTERVAL_MS = 60000;
const BETA_RELAY_ENDPOINT = "/api/beta-telemetry";

/** One queued, PII-scrubbed beta record (already allowlist-sanitized). */
export interface BetaTelemetryRecord {
  ts: number;
  kind: string;
  props: Record<string, unknown> | null;
}

/** The JSON POST body schema of `/api/beta-telemetry`. */
export interface BetaTelemetryPayload {
  session_id: string;
  app_version: string;
  user_agent_short: string;
  events: BetaTelemetryRecord[];
  rdmrec_base64?: string;
  feedback?: {
    id: string;
    category: string;
    comment: string;
    include_model: boolean;
  };
}

let queue: BetaTelemetryRecord[] = [];
let relayTimersStarted = false;
let flushTimer: ReturnType<typeof setInterval> | null = null;
let recordingTimer: ReturnType<typeof setInterval> | null = null;
/** Set by the recorder sensors when new mutations/solves landed. */
let mutationSeen = false;
let lastRecordingAt = 0;

/**
 * True iff the same-origin beta relay may send anything. Standard
 * production builds never set `VITE_BETA_TELEMETRY`, desktop never passes
 * the runtime check — both stay at strictly 0 bytes cloud.
 */
export function isBetaTelemetryEnabled(): boolean {
  if (import.meta.env.VITE_BETA_TELEMETRY !== "1") return false;
  if (isTelemetryOptedOut()) return false;
  return !isTauriRuntime();
}

/** Tauri desktop detection without importing `@tauri-apps/api`. */
export function isTauriRuntime(): boolean {
  if (typeof window === "undefined") return false;
  return "__TAURI_INTERNALS__" in window || "__TAURI__" in window;
}

function userAgentShort(): string {
  if (typeof navigator === "undefined") return "unknown";
  const ua = navigator.userAgent;
  // Family + major version only (no full UA — PII hygiene at the source).
  const engine = ua.includes("Firefox")
    ? "Firefox"
    : ua.includes("Edg/")
      ? "Edge"
      : ua.includes("Chrome")
        ? "Chrome"
        : ua.includes("Safari")
          ? "Safari"
          : "Other";
  const match = /(?:Firefox|Edg\/|Chrome|Version\/)[ /](\d+)/.exec(ua);
  const major = match !== null && match.length > 1 && match[1] !== undefined ? match[1] : "";
  return major.length > 0 ? `${engine} ${major}` : engine;
}

/** Queues one sanitized product event (no-op unless the beta gate opens). */
export function enqueueBetaTelemetry(event: TelemetryEvent): void {
  if (!isBetaTelemetryEnabled()) return;
  queue.push({
    ts: event.ts,
    kind: event.kind,
    props: event.props === undefined ? null : event.props,
  });
}

/** Marks that a mutation/solve landed (drives the 60 s recording cadence). */
export function markBetaMutation(): void {
  mutationSeen = true;
}

/** Drains the queue into one POST (100% fail-silent). */
export async function flushBetaTelemetry(): Promise<void> {
  if (!isBetaTelemetryEnabled()) return;
  const events = queue;
  queue = [];
  if (events.length === 0) return;
  await sendBetaPayload({
    session_id: getSessionId(),
    app_version: APP_VERSION,
    user_agent_short: userAgentShort(),
    events,
  });
}

async function sendBetaPayload(payload: BetaTelemetryPayload): Promise<void> {
  try {
    await fetch(BETA_RELAY_ENDPOINT, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
      keepalive: true,
    });
  } catch {
    // fail-silent by contract: local dev (404), offline, relay down — the
    // next batch simply re-accumulates locally.
  }
}

/** Encodes the current session into a scrubbed, geometry-stripped `.rdmrec`. */
async function encodeScrubbedRecording(): Promise<string | null> {
  const sessionJson = exportSessionJson();
  if (sessionJson === null) return null;
  try {
    const bytes = await encodeRdmrec(JSON.stringify(sessionJson), true, true);
    return bytesToBase64(bytes);
  } catch {
    // WASM not ready / encode fault — the next cadence retries.
    return null;
  }
}

/** Explicit submission (FeedbackModal) — batch + recording + feedback row. */
export async function submitBetaFeedback(feedback: {
  category: string;
  comment: string;
  includeRecording: boolean;
  includeModel: boolean;
}): Promise<void> {
  if (!isBetaTelemetryEnabled()) return;
  const events = queue;
  queue = [];
  const payload: BetaTelemetryPayload = {
    session_id: getSessionId(),
    app_version: APP_VERSION,
    user_agent_short: userAgentShort(),
    events,
    feedback: {
      id: crypto.randomUUID(),
      category: feedback.category,
      comment: feedback.comment,
      include_model: feedback.includeModel,
    },
  };
  if (feedback.includeRecording) {
    const rdmrec = await encodeScrubbedRecording();
    if (rdmrec !== null) payload.rdmrec_base64 = rdmrec;
  }
  await sendBetaPayload(payload);
}

/** The hidden-tab path: `navigator.sendBeacon` keeps the batch + recording. */
export function beaconBetaTelemetry(): void {
  if (!isBetaTelemetryEnabled()) return;
  if (typeof navigator === "undefined" || typeof navigator.sendBeacon !== "function") return;
  const events = queue;
  queue = [];
  const payload: BetaTelemetryPayload = {
    session_id: getSessionId(),
    app_version: APP_VERSION,
    user_agent_short: userAgentShort(),
    events,
  };
  const blob = new Blob([JSON.stringify(payload)], { type: "application/json" });
  try {
    navigator.sendBeacon(BETA_RELAY_ENDPOINT, blob);
  } catch {
    // best-effort — the 2 s crash-guard and local archive stay authoritative
  }
}

/** The 60 s cadence: flush + attach a scrubbed recording when mutations happened. */
async function recordingTick(): Promise<void> {
  if (!isBetaTelemetryEnabled()) return;
  if (!mutationSeen) {
    await flushBetaTelemetry();
    return;
  }
  mutationSeen = false;
  lastRecordingAt = Date.now();
  const rdmrec = await encodeScrubbedRecording();
  const events = queue;
  queue = [];
  const payload: BetaTelemetryPayload = {
    session_id: getSessionId(),
    app_version: APP_VERSION,
    user_agent_short: userAgentShort(),
    events,
  };
  if (rdmrec !== null) payload.rdmrec_base64 = rdmrec;
  await sendBetaPayload(payload);
}

/**
 * Starts the 5 s flush / 60 s recording / hidden-beacon timers. Idempotent
 * and a strict no-op unless the beta gate is open (unit tests assert the
 * zero-egress contract through this).
 */
export function startBetaTelemetryRelay(): void {
  if (relayTimersStarted || typeof window === "undefined") return;
  if (!isBetaTelemetryEnabled()) return;
  relayTimersStarted = true;
  flushTimer = setInterval(() => {
    void flushBetaTelemetry();
  }, FLUSH_INTERVAL_MS);
  recordingTimer = setInterval(() => {
    void recordingTick();
  }, RECORDING_INTERVAL_MS);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") {
      beaconBetaTelemetry();
    }
  });
}

/** Test seam: stops timers and drops every queued record. */
export function resetBetaTelemetryRelayForTests(): void {
  if (flushTimer !== null) clearInterval(flushTimer);
  if (recordingTimer !== null) clearInterval(recordingTimer);
  flushTimer = null;
  recordingTimer = null;
  relayTimersStarted = false;
  queue = [];
  mutationSeen = false;
  lastRecordingAt = 0;
}

/** Test seam: the queued-but-unflushed records. */
export function queuedBetaRecordsForTests(): BetaTelemetryRecord[] {
  return queue.slice();
}

/** Test seam: the last recording timestamp. */
export function lastBetaRecordingAtForTests(): number {
  return lastRecordingAt;
}
