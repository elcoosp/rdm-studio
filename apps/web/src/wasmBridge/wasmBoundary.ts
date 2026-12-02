import type {
  ChapterLayoutEntryDto,
  G9ViolationDto,
  GraphDto,
  TraceNodeDto,
  VisaDto,
  VisaKeypairDto,
} from "./workerClient";

/**
 * Copies a slice out of WebAssembly linear memory into a standalone JS-owned
 * ArrayBuffer so `postMessage(..., [bytes.buffer])` never detaches
 * `wasm.memory.buffer`.
 */
export function detachWasmBytes(view: Uint8Array): Uint8Array {
  return view.slice();
}

/**
 * Parses and runtime-validates any JSON-or-object payload crossing the
 * `rdm-wasm` boundary so malformed shapes fail fast at the bridge instead of
 * propagating as `undefined` into React components.
 */
export function parseWasmJson<T>(
  raw: unknown,
  guard: (value: unknown) => value is T,
  endpoint: string,
): T {
  let parsed: unknown = raw;
  if (typeof raw === "string") {
    try {
      parsed = JSON.parse(raw);
    } catch (err) {
      throw new Error(
        `[${endpoint}] Invalid JSON from WASM: ${err instanceof Error ? err.message : String(err)}`,
      );
    }
  }
  if (!guard(parsed)) {
    throw new Error(`[${endpoint}] WASM payload failed runtime schema guard`);
  }
  return parsed;
}

export function isGraphDto(value: unknown): value is GraphDto {
  if (typeof value !== "object" || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.nodes === "object" &&
    candidate.nodes !== null &&
    !Array.isArray(candidate.nodes) &&
    Array.isArray(candidate.roots)
  );
}

export function isTraceNodeArray(value: unknown): value is TraceNodeDto[] {
  return Array.isArray(value);
}

export function isChapterLayoutArray(value: unknown): value is ChapterLayoutEntryDto[] {
  return Array.isArray(value);
}

export function isG9ViolationArray(value: unknown): value is G9ViolationDto[] {
  return Array.isArray(value);
}

export function isVisaKeypair(value: unknown): value is VisaKeypairDto {
  if (typeof value !== "object" || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return typeof candidate.publicKey === "string" && typeof candidate.secretKey === "string";
}

export function isVisaDto(value: unknown): value is VisaDto {
  if (typeof value !== "object" || value === null) return false;
  const candidate = value as Record<string, unknown>;
  return (
    typeof candidate.public_key_hex === "string" && typeof candidate.signature_hex === "string"
  );
}

/**
 * Normalizes the embedded `project` field of a serialized `NoteRequest`
 * through the canonical SI serializer so every note endpoint receives an
 * identical model representation.
 */
export function normalizeNoteRequestJson(
  requestJson: string,
  serializeProject: (project: unknown) => string,
): string {
  const rawReq: unknown = JSON.parse(requestJson);
  if (rawReq !== null && typeof rawReq === "object" && "project" in rawReq) {
    const reqObj = rawReq as Record<string, unknown>;
    const projectObj =
      typeof reqObj.project === "string" ? JSON.parse(reqObj.project) : reqObj.project;
    reqObj.project = serializeProject(projectObj);
  }
  return JSON.stringify(rawReq);
}
