import * as v from "valibot";
import type { G9ViolationDto, GraphDto } from "./workerClient";

/**
 * Copies a slice out of WebAssembly linear memory into a standalone JS-owned
 * ArrayBuffer so `postMessage(..., [bytes.buffer])` never detaches
 * `wasm.memory.buffer`.
 */
export function detachWasmBytes(view: Uint8Array): Uint8Array {
  return view.slice();
}

// --- M22-audit R2: real valibot shape schemas for the live boundary guards --
//
// The previous `isTraceNodeArray` / `isChapterLayoutArray` / `isG9ViolationArray`
// guards were `Array.isArray(value)` theater — they asserted `TraceNodeDto[]`
// on ANY array. The dead guards (`isTraceNodeArray`, `isChapterLayoutArray`,
// `isVisaKeypair`, `isVisaDto` had zero callers) are deleted; the two live
// guards (`isGraphDto`, `isG9ViolationArray`) now validate the full element
// shape through valibot so a malformed payload fails fast at the bridge
// instead of propagating as `undefined` into React.

const SourceRefSchema = v.object({
  pack: v.string(),
  version: v.string(),
  annex: v.optional(v.union([v.string(), v.null()])),
  hash: v.optional(v.union([v.string(), v.null()])),
  draft: v.boolean(),
});

export const TraceNodeSchema = v.variant("kind", [
  v.object({
    kind: v.literal("input"),
    id: v.string(),
    key: v.string(),
    label: v.string(),
    value: v.number(),
    unit: v.string(),
    source: SourceRefSchema,
  }),
  v.object({
    kind: v.literal("value"),
    id: v.string(),
    key: v.string(),
    label: v.string(),
    value: v.number(),
    unit: v.string(),
    origin: v.optional(v.union([v.string(), v.null()])),
  }),
  v.object({
    kind: v.literal("formula"),
    id: v.string(),
    key: v.string(),
    latex: v.string(),
    ast: v.optional(v.unknown()),
    substituted: v.string(),
    result: v.string(),
    operands: v.array(v.string()),
    clause: v.optional(v.union([v.string(), v.null()])),
  }),
  v.object({
    kind: v.literal("clause"),
    id: v.string(),
    reference: v.string(),
    title: v.string(),
    source: SourceRefSchema,
  }),
  v.object({
    kind: v.literal("check"),
    id: v.string(),
    key: v.string(),
    label: v.string(),
    eta: v.number(),
    limit: v.number(),
    unit: v.string(),
    passed: v.boolean(),
    formula: v.string(),
    clause: v.string(),
  }),
]);

const GraphMetaSchema = v.object({
  model_hash: v.string(),
  stamp: v.string(),
});

export const GraphDtoSchema = v.object({
  nodes: v.record(v.string(), TraceNodeSchema),
  roots: v.array(v.string()),
  meta: GraphMetaSchema,
});

export const G9ViolationSchema = v.object({
  chapter: v.string(),
  block_index: v.number(),
  row: v.union([v.number(), v.null()]),
  column: v.union([v.number(), v.null()]),
  reason: v.string(),
});

const G9ViolationArraySchema = v.array(G9ViolationSchema);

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

/** Type guard: narrows a raw payload to a fully-validated `GraphDto`. */
export function isGraphDto(value: unknown): value is GraphDto {
  return v.safeParse(GraphDtoSchema, value).success;
}

/** Type guard: narrows a raw payload to a fully-validated `G9ViolationDto[]`. */
export function isG9ViolationArray(value: unknown): value is G9ViolationDto[] {
  return v.safeParse(G9ViolationArraySchema, value).success;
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
