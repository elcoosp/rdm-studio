/**
 * M19.11 — the patch bridge between the Zustand store's interactive edits
 * and the worker-owned `ProjectHandle` (M19.10): every interactive edit is
 * a typed reversible `Patch` (the exact `rdm-api::patch` vocabulary,
 * serde-tagged JSON) whose payload stays far below the 2 KB boundary
 * budget; the `PatchOutcome.inverse` drives the zundo undo/redo mirror so
 * undo/redo parity survives the handle round-trip. Live drag rides the
 * store's existing latest-wins lane (≥ 30 updates/s) while the handle
 * receives the coalesced geometry patch.
 */
import { feaClient } from "./workerClient";
import type { PatchOutcomeDto } from "./workerClient";
import {
  currentRecorderModelHash,
  recordModelKeyframe,
  recordModelPatch,
  setRecorderModelHash,
} from "@/lib/flightRecorder";

/** The < 2 KB boundary-traffic budget of M19.10 (edits only). */
export const PATCH_PAYLOAD_BUDGET_BYTES = 2048;

/**
 * One typed reversible patch, serde-tagged exactly like
 * `rdm_api::patch::Patch` (externally tagged enum, snake_case fields —
 * the store's canonical `.rdm` shape).
 */
export type PatchCommand = Record<string, Record<string, unknown>>;

let handleId: number | null = null;
/** Failure telemetry of the last rejected patch (typed atomic apply). */
let lastFault: string | null = null;

/** Currently open handle id (`null` = no engine-side mirror yet). */
export function activeHandleId(): number | null {
  return handleId;
}

/** Last patch fault (surfaced by the validation panel / tests). */
export function lastPatchFault(): string | null {
  return lastFault;
}

/** Test seam: reset the bridge (no handle leaks across unit tests). */
export function resetPatchBridge(): void {
  handleId = null;
  lastFault = null;
}

/**
 * Opens (or re-opens) the engine-side handle for the current project.
 * Called by the save/load flows and by `resyncHandleAfterHistory`.
 */
export async function openHandleForProject(projectJson: string): Promise<number> {
  const opened = await feaClient.handleOpen(projectJson);
  handleId = opened.handleId;
  lastFault = null;
  setRecorderModelHash(opened.summary.model_hash);
  return opened.handleId;
}

/** Closes the engine-side handle (project unload / page teardown). */
export async function closeHandleForProject(): Promise<void> {
  if (handleId !== null) {
    const id = handleId;
    handleId = null;
    await feaClient.handleClose(id);
  }
}

/**
 * Emits one typed patch to the handle (fire-and-forget — the store stays
 * the rendering source of truth; the handle mirrors it engine-side).
 * Rejected patches are atomic (state untouched) and recorded as the last
 * fault; the bridge stays silent when no handle is open. Applied patches
 * are mirrored into the flight recorder (applied patch + dirty kind +
 * post-mutation canonical hash — the replay-assertion triple).
 */
export async function emitStorePatch(patch: PatchCommand): Promise<PatchOutcomeDto | null> {
  if (handleId === null) {
    return null;
  }
  const payload = JSON.stringify(patch);
  if (payload.length >= PATCH_PAYLOAD_BUDGET_BYTES) {
    // A payload over the budget means a caller tried to smuggle a whole
    // project through the edit lane — refuse (M19.10 contract).
    lastFault = `patch payload ${payload.length} bytes exceeds the 2048-byte boundary budget`;
    return null;
  }
  try {
    const outcome = await feaClient.handleApplyPatch(handleId, payload);
    lastFault = null;
    recordModelPatch(outcome.applied, outcome.dirty, outcome.post_hash);
    return outcome;
  } catch (error) {
    lastFault = String(error);
    return null;
  }
}

/**
 * Replays an exact inverse on the handle (the zundo undo path — applying
 * it restores the engine state byte-for-byte, `apply ∘ inverse = identity`).
 * The applied outcome is mirrored into the flight recorder like any edit.
 */
export async function undoOnHandle(inverse: PatchCommand): Promise<PatchOutcomeDto | null> {
  if (handleId === null) {
    return null;
  }
  try {
    const outcome = await feaClient.handleUndo(handleId, JSON.stringify(inverse));
    lastFault = null;
    recordModelPatch(outcome.applied, outcome.dirty, outcome.post_hash);
    return outcome;
  } catch (error) {
    lastFault = String(error);
    return null;
  }
}

/**
 * Undo/redo parity over the handle: the zundo temporal walk restores the
 * store snapshot; the engine mirror re-syncs by re-opening the handle on
 * the restored canonical project (exact, monotone, idempotent). A resync
 * keyframe marks the restored state on the flight-recorder timeline so
 * timeline scrubbing never replays from t = 0.
 */
export async function resyncHandleAfterHistory(projectJson: string): Promise<void> {
  await closeHandleForProject();
  await openHandleForProject(projectJson);
  try {
    const project: Parameters<typeof recordModelKeyframe>[1] = JSON.parse(projectJson);
    recordModelKeyframe("resync", project, currentRecorderModelHash());
  } catch {
    // The resync keyframe stays best-effort — the handle is already open.
  }
}

// ---------------------------------------------------------------------------
// Typed patch builders (the exact `rdm-api::patch` vocabulary — each one
// serializes to a payload well under the 2 KB boundary budget).
// ---------------------------------------------------------------------------

/** Geometry edit (M19.14 reanalysis path). */
export function moveNodePatch(nodeId: number, position: [number, number, number]): PatchCommand {
  return { MoveNode: { node_id: nodeId, position } };
}

/** Topology edit: one new member (full canonical beam record). */
export function addBeamPatch(beam: Record<string, unknown>): PatchCommand {
  return { AddMember: { beam } };
}

/** Topology edit: one member removed. */
export function deleteBeamPatch(beamId: number): PatchCommand {
  return { DeleteMember: { beam_id: beamId } };
}

/** Support edit: one support record appended (one per node). */
export function addSupportPatch(support: Record<string, unknown>): PatchCommand {
  return { AddSupport: { support } };
}

/** Support edit: the node's support removed (before an AddSupport). */
export function deleteSupportPatch(nodeId: number): PatchCommand {
  return { DeleteSupport: { node_id: nodeId } };
}

/** Load edit: one elementary load appended (`load_id 0` = allocate). */
export function addLoadPatch(load: Record<string, unknown>): PatchCommand {
  return { AddLoad: { load_id: 0, load } };
}

/** Load edit: one load replaced by its arena id. */
export function replaceLoadPatch(loadId: number, load: Record<string, unknown>): PatchCommand {
  return { ReplaceLoad: { load_id: loadId, load } };
}

/** Load edit: one load removed by its arena id. */
export function deleteLoadPatch(loadId: number): PatchCommand {
  return { DeleteLoad: { load_id: loadId } };
}

/** Section patch: one member's end-release tables. */
export function setMemberReleasesPatch(
  beamId: number,
  releasesStart: boolean[],
  releasesEnd: boolean[],
): PatchCommand {
  return {
    SetMemberReleases: {
      beam_id: beamId,
      releases_start: releasesStart,
      releases_end: releasesEnd,
    },
  };
}

/** Section patch: one member's section designation. */
export function setMemberSectionPatch(beamId: number, sectionId: string): PatchCommand {
  return { SetMemberSection: { beam_id: beamId, section_id: sectionId } };
}
