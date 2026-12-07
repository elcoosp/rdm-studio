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
import { isTelemetryOptedOut, getSessionId, type TelemetryEvent } from "./productTelemetry";
import { APP_VERSION } from "@/releases/userChangelog";
import { exportSessionJson } from "./flightRecorder";
import { bytesToBase64, encodeRdmrec } from "@/wasmBridge/recorderClient";

const FLUSH_INTERVAL_MS = 5000;
const RECORDING_INTERVAL_MS = 60000;
const BETA_RELAY_ENDPOINT = "/api/beta-telemetry";
/** Cap on the re-queued batch when the relay is down (offline / 503). */
const MAX_PERSISTED_QUEUE = 400;
const MAX_UTM_LENGTH = 128;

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
  /** Landing cohort (only set when `?utm_source=…` was on the entry URL). */
  utm_source?: string;
  /** Landing cohort (only set when `?utm_campaign=…` was on the entry URL). */
  utm_campaign?: string;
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
  if (
    import.meta.env.VITE_BETA_TELEMETRY !== "1" &&
    (typeof window === "undefined" ||
      (window as { __RDM_BETA_TELEMETRY__?: boolean }).__RDM_BETA_TELEMETRY__ !== true)
  )
    return false;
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

// ─────────────────────────────────────────────────────────────────────────────
// UTM cohort tagging: the beta deployment URL carries
// `?utm_source=…&utm_campaign=…` — capture it ONCE at app boot (the studio
// route strips foreign params on navigation) and stamp every payload so the
// unattended external test is cohort-attributable without cookies or storage.
// ─────────────────────────────────────────────────────────────────────────────

function utmParam(search: string, key: string): string | null {
  const value = new URLSearchParams(search).get(key);
  if (value === null) return null;
  const sanitized = value
    .trim()
    .replace(/[^A-Za-z0-9._~-]/g, "_")
    .slice(0, MAX_UTM_LENGTH);
  return sanitized.length > 0 ? sanitized : null;
}

function readUtmCohort(): { source: string | null; campaign: string | null } {
  if (typeof window === "undefined") return { source: null, campaign: null };
  const search = window.location !== undefined ? window.location.search : "";
  return { source: utmParam(search, "utm_source"), campaign: utmParam(search, "utm_campaign") };
}

const utmCohort = readUtmCohort();

/** Stamps the landing cohort onto a payload (no-op when absent). */
function withUtmCohort(payload: BetaTelemetryPayload): BetaTelemetryPayload {
  if (utmCohort.source !== null) payload.utm_source = utmCohort.source;
  if (utmCohort.campaign !== null) payload.utm_campaign = utmCohort.campaign;
  return payload;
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

/** Drains the queue into one POST (fail-silent — the batch is re-queued). */
export async function flushBetaTelemetry(): Promise<void> {
  if (!isBetaTelemetryEnabled()) return;
  const events = queue;
  queue = [];
  if (events.length === 0) return;
  const sent = await sendBetaPayload(
    withUtmCohort({
      session_id: getSessionId(),
      app_version: APP_VERSION,
      user_agent_short: userAgentShort(),
      events,
    }),
  );
  if (!sent) {
    // Unattended resilience: the relay is down (offline / 503 unconfigured
    // credentials) — put the batch back so a later flush still delivers it.
    queue = [...events.slice(-MAX_PERSISTED_QUEUE), ...queue];
  }
}

/**
 * Sends one payload to the same-origin endpoint. `true` only on an HTTP 2xx
 * — a 503 (persistence unconfigured), 4xx or network fault resolves `false`
 * so callers can fall back to the local `.rdmrec` download honestly.
 */
async function sendBetaPayload(payload: BetaTelemetryPayload): Promise<boolean> {
  try {
    const response = await fetch(BETA_RELAY_ENDPOINT, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload),
      keepalive: true,
    });
    return response.ok;
  } catch {
    // fail-silent by contract: local dev (404), offline, relay down — the
    // next batch simply re-accumulates locally.
    return false;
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

/**
 * Explicit submission (FeedbackModal) — batch + recording + feedback row.
 * Resolves `true` only when the relay accepted the payload (HTTP 2xx); a
 * 503 (credentials unconfigured), 4xx or offline fault resolves `false` so
 * the caller falls back to the local `.rdmrec` download.
 */
export async function submitBetaFeedback(feedback: {
  category: string;
  comment: string;
  includeRecording: boolean;
  includeModel: boolean;
}): Promise<boolean> {
  if (!isBetaTelemetryEnabled()) return false;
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
  const sent = await sendBetaPayload(withUtmCohort(payload));
  if (!sent) queue = [...events.slice(-MAX_PERSISTED_QUEUE), ...queue];
  return sent;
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
  const blob = new Blob([JSON.stringify(withUtmCohort(payload))], { type: "application/json" });
  try {
    const delivered = navigator.sendBeacon(BETA_RELAY_ENDPOINT, blob);
    if (delivered !== true) queue = [...events.slice(-MAX_PERSISTED_QUEUE), ...queue];
  } catch {
    // best-effort — the 2 s crash-guard and local archive stay authoritative
    queue = [...events.slice(-MAX_PERSISTED_QUEUE), ...queue];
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
  const sent = await sendBetaPayload(withUtmCohort(payload));
  if (!sent) {
    // Relay down — keep the events and re-arm the recording cadence.
    queue = [...events.slice(-MAX_PERSISTED_QUEUE), ...queue];
    mutationSeen = true;
  }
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
