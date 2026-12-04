// apps/web/src/wasmBridge/recorderClient.ts — M24 main-thread facade over
// the worker-owned `.rdmrec` flight recorder (docs/plans/rdmrec.md,
// subsystem 2). All encoding/decoding/determinism verification runs in the
// FEA worker through the ENGINE_CALL lane — the WASM module is never
// loaded twice, and the heavy DEFLATE/SHA-256 work never blocks the main
// thread. Binary payloads cross the boundary as Uint8Array (structured
// clone); session payloads ride JSON strings.
import { feaClient } from "./workerClient";
import type {
  RecordingSessionJson,
  ReplayAuditReport,
} from "@/lib/flightRecorder";

/**
 * Encodes one recording session into the binary `.rdmrec` container
 * (DEFLATE-compressed, SHA-256-authenticated header). `scrub` runs the
 * engine-side PII scrubber first; `stripGeometry` additionally zeroes
 * coordinates/loads (automatic background beta telemetry).
 */
export async function encodeRdmrec(
  sessionJson: string,
  scrub: boolean,
  stripGeometry: boolean,
): Promise<Uint8Array> {
  const result = await feaClient.engineCall(
    "recorder_encode_rdmrec",
    sessionJson,
    scrub,
    stripGeometry,
  );
  if (result instanceof Uint8Array) return result;
  throw new Error("recorder_encode_rdmrec returned a non-binary payload");
}

/** Decodes a `.rdmrec` container back into the recording session JSON. */
export async function decodeRdmrec(bytes: Uint8Array): Promise<RecordingSessionJson> {
  const json = await feaClient.engineCall("recorder_decode_rdmrec", bytes);
  if (typeof json !== "string") {
    throw new Error("recorder_decode_rdmrec returned a non-string payload");
  }
  const session: RecordingSessionJson = JSON.parse(json);
  return session;
}

/** Runs the deterministic replay audit of a `.rdmrec` container. */
export async function verifyDeterminism(bytes: Uint8Array): Promise<ReplayAuditReport> {
  const json = await feaClient.engineCall("recorder_verify_determinism", bytes);
  if (typeof json !== "string") {
    throw new Error("recorder_verify_determinism returned a non-string payload");
  }
  const report: ReplayAuditReport = JSON.parse(json);
  return report;
}

/** The container magic check, owned engine-side (one owner of `RDMR`). */
export async function looksLikeRdmrec(bytes: Uint8Array): Promise<boolean> {
  const result = await feaClient.engineCall("recorder_looks_like_rdmrec", bytes);
  return result === true;
}

// ─────────────────────────────────────────────────────────────────────────────
// Base64 transport (the beta relay embeds the container in a JSON POST —
// chunked so large recordings never blow the string-argument stack)
// ─────────────────────────────────────────────────────────────────────────────

const BASE64_CHUNK = 0x8000;

/** Encodes bytes as base64 (chunked `btoa`, no stack overflow on MiB). */
export function bytesToBase64(bytes: Uint8Array): string {
  let binary = "";
  for (let index = 0; index < bytes.length; index += BASE64_CHUNK) {
    const chunk = bytes.subarray(index, index + BASE64_CHUNK);
    binary += String.fromCharCode(...chunk);
  }
  return btoa(binary);
}

/** Decodes base64 back into bytes (the Studio Replay remote-download path). */
export function base64ToBytes(base64: string): Uint8Array {
  const binary = atob(base64);
  const bytes = new Uint8Array(binary.length);
  for (let index = 0; index < binary.length; index += 1) {
    bytes[index] = binary.charCodeAt(index);
  }
  return bytes;
}
