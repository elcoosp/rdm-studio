// apps/web/src/lib/flightRecorder.ts — the main-thread flight recorder core
// (docs/plans/rdmrec.md, subsystem 3).
//
// Zero-re-render design: every high-frequency sensor (camera pose 10 Hz,
// BVH pick probes, solver telemetry, patches, product events, sanitized
// logs) lands in a MODULE-LEVEL ring buffer — no React state, no Zustand
// update, no re-render. The buffer serializes into the exact
// `rdm_api::recorder::RecordingSession` JSON shape the WASM bridge
// encodes into the binary `.rdmrec` container.
//
// On top of the ring buffer: the IndexedDB crash guard
// (`rdm-flight-crash-guard`, persisted every 2 s while dirty, flipped to a
// clean marker on pagehide / hidden) and the rolling 10-session local
// archive (`rdm-flight-archive`), both through idb-keyval with a
// localStorage mirror so the node unit-test environment and private-mode
// browsers stay functional.

import { get as idbGet, set as idbSet } from "idb-keyval";
import { getSessionId, type TelemetryEvent } from "./productTelemetry";
import { markBetaMutation } from "./betaTelemetryRelay";
import { APP_VERSION } from "@/releases/userChangelog";
import type { ProjectData } from "@/state/projectStore";

// ─────────────────────────────────────────────────────────────────────────────
// Recorded event schema (mirrors `rdm_api::recorder::RecordedEvent` 1:1)
// ─────────────────────────────────────────────────────────────────────────────

export interface RecordedEventModelKeyframe {
  kind: "model_keyframe";
  reason: string;
  project: ProjectData;
  model_hash: string;
}

export interface RecordedEventModelPatch {
  kind: "model_patch";
  /** The patch AS APPLIED by the engine (allocated ids resolved). */
  patch: Record<string, unknown>;
  /** Cache invalidation kind (`geometry` | `loads` | ...). */
  dirty: string;
  /** Canonical model hash after the mutation. */
  post_hash: string;
}

export interface RecordedEventCameraPose {
  kind: "camera_pose";
  view: string;
  pos_mm: [number, number, number];
  target_mm: [number, number, number];
}

export interface RecordedEventPickProbe {
  kind: "pick_probe";
  hit: boolean;
  beam_id: number | null;
  latency_us: number;
}

export interface RecordedEventSolveTelemetry {
  kind: "solve_telemetry";
  lane: string;
  duration_us: number;
  n_nodes: number;
  n_beams: number;
  max_eta: number | null;
  fault_kind: string | null;
}

export interface RecordedEventProductEvent {
  kind: "product_event";
  /** Event name (the Rust field is renamed off the internal serde tag). */
  product_kind: string;
  props: Record<string, unknown>;
}

export interface RecordedEventSanitizedLog {
  kind: "sanitized_log";
  level: string;
  message: string;
}

export type RecordedEvent =
  | RecordedEventModelKeyframe
  | RecordedEventModelPatch
  | RecordedEventCameraPose
  | RecordedEventPickProbe
  | RecordedEventSolveTelemetry
  | RecordedEventProductEvent
  | RecordedEventSanitizedLog;

export interface RecordedFrame {
  dt_ms: number;
  event: RecordedEvent;
}

export interface RecordingSessionJson {
  manifest: {
    app_version: string;
    repro_stamp: {
      solver_version: string;
      pack_hashes: Record<string, string>;
      model_hash: string;
    };
    scrubbed: boolean;
    initial_project: unknown;
  };
  frames: RecordedFrame[];
}

/** Mirrors `rdm_api::recorder::ReplayAuditReport` (Studio Replay badge). */
export interface ReplayAuditReport {
  total_frames: number;
  patches_replayed: number;
  keyframes_loaded: number;
  deterministic: boolean;
  first_divergence_frame: number | null;
}

// ─────────────────────────────────────────────────────────────────────────────
// Module-level ring buffer (zero re-renders)
// ─────────────────────────────────────────────────────────────────────────────

const MAX_FRAMES = 4000;
const MAX_KEYFRAMES = 25;
const CRASH_GUARD_KEY = "rdm-flight-crash-guard";
const ARCHIVE_KEY = "rdm-flight-archive";
const ARCHIVE_LIMIT = 10;
const CRASH_GUARD_INTERVAL_MS = 2000;
const MS_TO_US = 1000;

let frames: RecordedFrame[] = [];
let lastFrameTs = 0;
let keyframeCount = 0;
let droppedFrames = 0;
/** Set on every mutation/solve — drives the crash-guard persist timer. */
let dirty = false;
let initialProjectJson: unknown = null;
let lastModelHash = "";
let lastSolveOkAt = 0;
/** Monotonic archive stamp — same-millisecond saves keep a stable order. */
let lastArchiveSavedAt = 0;
let guardTimerStarted = false;
let crashGuardPersistTimer: ReturnType<typeof setInterval> | null = null;

export interface CrashGuardRecord {
  cleanShutdown: boolean;
  savedAt: number;
  appVersion: string;
  sessionId: string;
  framesTail: RecordedFrame[];
  scrubbedProjectName: string;
}

export interface ArchiveEntry {
  savedAt: number;
  sessionJson: RecordingSessionJson;
}

function nowMs(): number {
  return typeof performance !== "undefined" ? performance.now() : Date.now();
}

function pushFrame(event: RecordedEvent): void {
  const ts = nowMs();
  const dt = lastFrameTs === 0 ? 0 : ts > lastFrameTs ? ts - lastFrameTs : 0;
  lastFrameTs = ts;
  if (event.kind === "model_keyframe") {
    keyframeCount += 1;
  }
  frames.push({ dt_ms: Math.min(Math.round(dt), 0xffffffff), event });
  dirty = true;
  while (frames.length > MAX_FRAMES) {
    const dropped = frames.shift();
    if (dropped !== undefined && dropped.event.kind === "model_keyframe") {
      keyframeCount -= 1;
    }
    droppedFrames += 1;
  }
  // Keyframe cap: drop the OLDEST keyframe frames first (patches stay —
  // the exported session re-bases on the first surviving keyframe).
  while (keyframeCount > MAX_KEYFRAMES) {
    const index = frames.findIndex((f) => f.event.kind === "model_keyframe");
    if (index < 0) {
      keyframeCount = 0;
      break;
    }
    frames.splice(index, 1);
    keyframeCount -= 1;
    droppedFrames += 1;
  }
}

function recorderId(): string {
  return getSessionId();
}

// ─────────────────────────────────────────────────────────────────────────────
// Sensor hooks (called from productTelemetry, handlePatch, the store,
// the viewport bridges and the worker client — all fire-and-forget)
// ─────────────────────────────────────────────────────────────────────────────

/** Records one full-project keyframe (loadProject, template, resync). */
export function recordModelKeyframe(
  reason: string,
  project: ProjectData,
  modelHash: string,
): void {
  initialProjectJson = project;
  if (modelHash.length > 0) lastModelHash = modelHash;
  pushFrame({ kind: "model_keyframe", reason, project, model_hash: modelHash });
}

/** The canonical model hash reported by the worker handle (open/resync). */
export function setRecorderModelHash(modelHash: string): void {
  if (modelHash.length > 0) lastModelHash = modelHash;
}

/** The last canonical model hash seen by the recorder (export manifests). */
export function currentRecorderModelHash(): string {
  return lastModelHash;
}

/** Records one applied patch (from `PatchOutcomeDto`, engine truth). */
export function recordModelPatch(
  patch: Record<string, unknown>,
  dirtyKind: string,
  postHash: string,
): void {
  pushFrame({ kind: "model_patch", patch, dirty: dirtyKind, post_hash: postHash });
  markBetaMutation();
}

/** Records one quantized camera pose (10 Hz throttle, > 5 mm moves). */
export function recordCameraPose(
  view: string,
  posMm: [number, number, number],
  targetMm: [number, number, number],
): void {
  if (!posMm.every(Number.isFinite) || !targetMm.every(Number.isFinite)) return;
  pushFrame({ kind: "camera_pose", view, pos_mm: posMm, target_mm: targetMm });
}

export interface PickProbeInput {
  hit: boolean;
  beamId: number | null;
  latencyUs: number;
}

/** Records one BVH raycast probe (pointerdown in the 3D stage). */
export function recordPickProbe(probe: PickProbeInput): void {
  pushFrame({
    kind: "pick_probe",
    hit: probe.hit,
    beam_id: probe.beamId,
    latency_us: probe.latencyUs,
  });
}

export interface SolveTelemetryInput {
  lane: string;
  durationMs: number;
  nNodes: number;
  nBeams: number;
  maxEta: number | null;
  faultKind: string | null;
}

/** Records one solver execution (worker SOLVE_TELEMETRY lane, non-blocking). */
export function recordSolve(telemetry: SolveTelemetryInput): void {
  if (telemetry.faultKind === null && telemetry.maxEta !== null) {
    lastSolveOkAt = Date.now();
  }
  pushFrame({
    kind: "solve_telemetry",
    lane: telemetry.lane,
    duration_us: Math.round(telemetry.durationMs * MS_TO_US),
    n_nodes: telemetry.nNodes,
    n_beams: telemetry.nBeams,
    max_eta: telemetry.maxEta,
    fault_kind: telemetry.faultKind,
  });
  if (telemetry.faultKind !== null) sessionFaultSeen = true;
  markBetaMutation();
}

/** Mirrors one sanitized product-telemetry event into the timeline. */
export function recordProductEventFrame(event: TelemetryEvent): void {
  pushFrame({
    kind: "product_event",
    product_kind: event.kind,
    props: event.props === undefined ? {} : event.props,
  });
}

/** Mirrors one console error/warning/unhandled rejection (path-sanitized). */
export function recordSanitizedLog(level: string, message: string): void {
  pushFrame({
    kind: "sanitized_log",
    level,
    message: message.slice(0, 512),
  });
  if (level === "error" || level === "unhandled") sessionFaultSeen = true;
}

/** Whether a successful Eurocode-check solve happened this session. */
export function hasConfidentSolve(): boolean {
  return lastSolveOkAt > 0;
}

let sessionFaultSeen = false;
let rdm7ConfidenceToastShown = false;

/**
 * Whether a solver fault or console error was recorded this session (the
 * « Retour BET » header badge reads this).
 */
export function hasSessionFault(): boolean {
  return sessionFaultSeen;
}

/**
 * One-shot gate of the post-solve RDM7 confidence micro-toast: true ONCE
 * per session, and only after a successful solve landed in the timeline.
 */
export function shouldShowRdm7ConfidenceToast(): boolean {
  if (rdm7ConfidenceToastShown) return false;
  if (lastSolveOkAt === 0) return false;
  rdm7ConfidenceToastShown = true;
  return true;
}

// ─────────────────────────────────────────────────────────────────────────────
// Session export (keyframe re-basing keeps every export replayable)
// ─────────────────────────────────────────────────────────────────────────────

/**
 * Builds the `RecordingSession` JSON for the WASM encoder. When ring
 * frames were dropped, the export re-bases on the FIRST surviving
 * keyframe (its project becomes `manifest.initial_project`) so every
 * exported `.rdmrec` replays deterministically from its own manifest.
 * Returns null when no base project is known.
 */
export function exportSessionJson(): RecordingSessionJson | null {
  // Once frames were dropped and no keyframe survived, replaying from the
  // manifest would misapply patches — the export honestly returns null.
  if (droppedFrames > 0) {
    const hasKeyframe = frames.some((f) => f.event.kind === "model_keyframe");
    if (!hasKeyframe) return null;
  }
  return exportTailSessionJson(frames, initialProjectJson, lastModelHash);
}

/**
 * Keyframe-re-based session export over an ARBITRARY frame list (the crash
 * -guard tail and the live ring share the same replayability contract):
 * the first surviving keyframe becomes `manifest.initial_project` and all
 * frames before it are dropped. Returns null when no base project exists.
 */
export function exportTailSessionJson(
  tail: RecordedFrame[],
  fallbackBaseProject: unknown,
  fallbackModelHash: string,
): RecordingSessionJson | null {
  let baseProject = fallbackBaseProject;
  let baseHash = fallbackModelHash;
  let exportFrames = tail;
  const firstKeyframeIndex = tail.findIndex((f) => f.event.kind === "model_keyframe");
  const firstFrame = firstKeyframeIndex >= 0 ? tail[firstKeyframeIndex] : undefined;
  if (firstFrame !== undefined) {
    const first = firstFrame.event;
    if (first.kind === "model_keyframe") {
      baseProject = first.project;
      baseHash = first.model_hash;
      exportFrames = tail.slice(firstKeyframeIndex);
    }
  }
  if (baseProject === null) return null;
  return {
    manifest: {
      app_version: APP_VERSION,
      repro_stamp: {
        solver_version: APP_VERSION,
        pack_hashes: {},
        model_hash: baseHash,
      },
      scrubbed: false,
      initial_project: baseProject,
    },
    frames: exportFrames.map((f) => ({ dt_ms: f.dt_ms, event: f.event })),
  };
}

/** Live ring statistics (UI badges + tests). */
export function flightRecorderStats(): {
  frames: number;
  keyframes: number;
  dropped: number;
} {
  return { frames: frames.length, keyframes: keyframeCount, dropped: droppedFrames };
}

/** Test seam: reset every module-level buffer. */
export function resetFlightRecorderForTests(): void {
  frames = [];
  lastFrameTs = 0;
  keyframeCount = 0;
  droppedFrames = 0;
  dirty = false;
  lastArchiveSavedAt = 0;
  initialProjectJson = null;
  lastModelHash = "";
  lastSolveOkAt = 0;
  sessionFaultSeen = false;
  rdm7ConfidenceToastShown = false;
}

// ─────────────────────────────────────────────────────────────────────────────
// IndexedDB crash guard + rolling 10-session archive (idb-keyval)
// ─────────────────────────────────────────────────────────────────────────────

function mirrorSet(key: string, value: unknown): void {
  if (typeof localStorage === "undefined") return;
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // storage full / private mode — the guard stays memory-only
  }
}

async function dualSet(key: string, value: unknown): Promise<void> {
  mirrorSet(key, value);
  try {
    await idbSet(key, value);
  } catch {
    // IndexedDB unavailable — the localStorage mirror above suffices
  }
}

async function dualGet<T>(key: string): Promise<T | null> {
  try {
    const stored = await idbGet<T>(key);
    if (stored !== undefined && stored !== null) return stored;
  } catch {
    // fall through to the mirror
  }
  if (typeof localStorage === "undefined") return null;
  try {
    const raw = localStorage.getItem(key);
    if (raw === null) return null;
    const parsed: T = JSON.parse(raw);
    return parsed;
  } catch {
    return null;
  }
}

function currentGuard(cleanShutdown: boolean): CrashGuardRecord {
  const project: unknown = initialProjectJson;
  let projectName = "";
  if (project !== null && typeof project === "object" && "name" in project) {
    if (typeof project.name === "string") projectName = project.name;
  }
  return {
    cleanShutdown,
    savedAt: Date.now(),
    appVersion: APP_VERSION,
    sessionId: recorderId(),
    framesTail: frames.slice(-300),
    scrubbedProjectName: projectName.length > 0 ? "<redacted>" : "",
  };
}

async function persistGuard(cleanShutdown: boolean): Promise<void> {
  dirty = false;
  await dualSet(CRASH_GUARD_KEY, currentGuard(cleanShutdown));
}

/**
 * Starts the crash-guard timers (2 s persist while dirty) and the clean
 * -shutdown listeners. Idempotent — the studio shell calls it once.
 */
export function startFlightRecorder(): void {
  if (guardTimerStarted || typeof window === "undefined") return;
  guardTimerStarted = true;
  crashGuardPersistTimer = setInterval(() => {
    if (!dirty) return;
    void persistGuard(false);
  }, CRASH_GUARD_INTERVAL_MS);
  const markClean = () => {
    if (crashGuardPersistTimer !== null) {
      clearInterval(crashGuardPersistTimer);
      crashGuardPersistTimer = null;
    }
    void persistGuard(true);
    void saveSessionToArchive();
  };
  window.addEventListener("pagehide", markClean);
  document.addEventListener("visibilitychange", () => {
    if (document.visibilityState === "hidden") {
      void persistGuard(true);
    }
  });
}

/**
 * Startup recovery: reads the crash guard and returns it when the previous
 * session ended dirty (no clean `pagehide`). The caller surfaces the
 * one-click recovery toast and must call `clearCrashGuard()` afterwards.
 */
export async function readCrashRecovery(): Promise<CrashGuardRecord | null> {
  const guard = await dualGet<CrashGuardRecord>(CRASH_GUARD_KEY);
  if (guard === null) return null;
  if (guard.cleanShutdown) return null;
  return guard;
}

/** Clears the crash guard after the recovery toast was dismissed/served. */
export async function clearCrashGuard(): Promise<void> {
  dirty = false;
  await dualSet(CRASH_GUARD_KEY, currentGuard(true));
}

async function saveSessionToArchive(): Promise<void> {
  const sessionJson = exportSessionJson();
  if (sessionJson === null) return;
  try {
    const stored = await dualGet<Record<string, ArchiveEntry>>(ARCHIVE_KEY);
    const archive = stored !== null ? stored : {};
    lastArchiveSavedAt = Math.max(Date.now(), lastArchiveSavedAt + 1);
    archive[recorderId()] = { savedAt: lastArchiveSavedAt, sessionJson };
    const ids = Object.keys(archive).sort((a, b) => {
      const left = archive[a];
      const right = archive[b];
      return (right === undefined ? 0 : right.savedAt) - (left === undefined ? 0 : left.savedAt);
    });
    const pruned: Record<string, ArchiveEntry> = {};
    for (const id of ids.slice(0, ARCHIVE_LIMIT)) {
      const entry = archive[id];
      if (entry !== undefined) pruned[id] = entry;
    }
    await dualSet(ARCHIVE_KEY, pruned);
  } catch {
    // best-effort archive
  }
}

/** The locally archived sessions, newest first (Studio Replay loader). */
export async function listArchiveSessions(): Promise<
  Array<{ sessionId: string; savedAt: number; sessionJson: RecordingSessionJson }>
> {
  const stored = await dualGet<Record<string, ArchiveEntry>>(ARCHIVE_KEY);
  if (stored === null) return [];
  return Object.entries(stored)
    .map(([sessionId, entry]) => ({
      sessionId,
      savedAt: entry.savedAt,
      sessionJson: entry.sessionJson,
    }))
    .sort((a, b) => b.savedAt - a.savedAt);
}

/** Saves one session JSON into the rolling archive (FeedbackModal path). */
export async function saveSessionToArchiveNow(
  sessionId: string,
  sessionJson: RecordingSessionJson,
): Promise<void> {
  try {
    const stored = await dualGet<Record<string, ArchiveEntry>>(ARCHIVE_KEY);
    const archive = stored !== null ? stored : {};
    lastArchiveSavedAt = Math.max(Date.now(), lastArchiveSavedAt + 1);
    archive[sessionId] = { savedAt: lastArchiveSavedAt, sessionJson };
    const ids = Object.keys(archive).sort((a, b) => {
      const left = archive[a];
      const right = archive[b];
      return (right === undefined ? 0 : right.savedAt) - (left === undefined ? 0 : left.savedAt);
    });
    const pruned: Record<string, ArchiveEntry> = {};
    for (const id of ids.slice(0, ARCHIVE_LIMIT)) {
      const entry = archive[id];
      if (entry !== undefined) pruned[id] = entry;
    }
    await dualSet(ARCHIVE_KEY, pruned);
  } catch {
    // best-effort
  }
}
