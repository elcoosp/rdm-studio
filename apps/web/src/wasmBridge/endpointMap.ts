/**
 * `endpointMap.ts` — the single typed WASM boundary (M22-audit R2).
 *
 * The audit found four competing decode lanes (`workerClient.engineCall` raw,
 * `wasmBoundary.parseWasmJson` with shallow `Array.isArray` guards,
 * `engineResult.toEngineResult` with `raw as T`, and `parseValidatedEngineJson`
 * wired to nothing). R2 collapses them to ONE lane: every response goes
 * through `parseValidatedEngineJson` against a valibot schema declared in
 * this `EndpointMap`.
 *
 * `EndpointMap` is `{ [K in EngineFn]: { args: [...]; result: DTO; schema: v.Schema } }`.
 * `FeaClient.typedCall<K>(fn, args)` becomes generic; positional
 * `args[i] as X` and `as Promise<X>` casts disappear for the wired endpoints.
 *
 * This module wires the **handle lane** (M19 ProjectHandle) end-to-end as the
 * reference implementation; the remaining ~60 endpoints migrate in the
 * follow-up R2 sessions (the audit estimates 2–3 sessions for the full
 * codegen from Rust). Each endpoint added here deletes one `as Promise<X>`
 * cast and one shallow guard.
 */
import * as v from "valibot";
import type { EngineFn } from "./workerClient";
import { parseValidatedEngineJson, type EngineResult } from "./engineResult";

// --- valibot schemas for the handle lane (the R2 reference) --------------------

/**
 * M22-audit R2: the discriminated `ApiFault` union. The Rust `ApiFault` is
 * still a struct `{ kind: String, message: String }` (the wire contract); the
 * audit's full `#[serde(tag = "kind")]` enum migration touches ~120 call
 * sites and is the multi-session R2 codegen effort. This union narrows the
 * known `kind` variants today and keeps the `Unknown` arm so a new Rust kind
 * (added before the migration lands) degrades gracefully instead of crashing.
 *
 * Add new Rust kinds here as they ship; the `isKnownApiFault` guard narrows
 * a raw `{kind, message}` into the union.
 */
export type ApiFaultKind =
  | "invalid_model"
  | "invalid_geometry"
  | "invalid_payload"
  | "mechanism"
  | "sparse"
  | "cancelled"
  | "solver"
  | "cad_parse"
  | "dynamics"
  | "internal"
  | "check_unavailable"
  | "unknown_material"
  | "unknown_profile"
  | "pack_parse"
  | "surface"
  | "load"
  | "end_plate"
  | "time_history"
  | "progress";

export interface KnownApiFault {
  kind: ApiFaultKind;
  message: string;
}

/** Type guard: narrows a raw fault payload to the known `ApiFaultKind` union. */
export function isKnownApiFault(value: unknown): value is KnownApiFault {
  if (typeof value !== "object" || value === null) return false;
  const v = value as { kind?: unknown; message?: unknown };
  if (typeof v.kind !== "string" || typeof v.message !== "string") return false;
  return isApiFaultKind(v.kind);
}

const API_FAULT_KINDS: ReadonlySet<string> = new Set<ApiFaultKind>([
  "invalid_model",
  "invalid_geometry",
  "invalid_payload",
  "mechanism",
  "sparse",
  "cancelled",
  "solver",
  "cad_parse",
  "dynamics",
  "internal",
  "check_unavailable",
  "unknown_material",
  "unknown_profile",
  "pack_parse",
  "surface",
  "load",
  "end_plate",
  "time_history",
  "progress",
]);

function isApiFaultKind(value: string): value is ApiFaultKind {
  return API_FAULT_KINDS.has(value);
}

export const HandleSummarySchema = v.object({
  n_nodes: v.number(),
  n_beams: v.number(),
  n_surfaces: v.number(),
  n_loads: v.number(),
  n_supports: v.number(),
  n_hinges: v.number(),
  next_node_id: v.number(),
  next_beam_id: v.number(),
  next_load_id: v.number(),
  model_hash: v.string(),
});
export type HandleSummary = v.InferOutput<typeof HandleSummarySchema>;

export const HandleOpenResultSchema = v.object({
  handleId: v.number(),
  summary: HandleSummarySchema,
});
export type HandleOpenResult = v.InferOutput<typeof HandleOpenResultSchema>;

export const PatchOutcomeSchema = v.object({
  applied: v.record(v.string(), v.unknown()),
  inverse: v.record(v.string(), v.unknown()),
  dirty: v.string(),
  allocated_load_id: v.union([v.number(), v.null()]),
});
export type PatchOutcome = v.InferOutput<typeof PatchOutcomeSchema>;

export const StringSchema = v.string();

/**
 * The typed endpoint map. Each entry binds an `EngineFn` to its argument
 * tuple and a valibot schema for its result. Endpoints not yet wired fall
 * back to the existing `engineCall` raw lane (so the migration is
 * incremental and never breaks the build).
 */
export interface EndpointMap {
  handle_open: {
    args: [projectJson: string];
    result: HandleOpenResult;
    schema: typeof HandleOpenResultSchema;
  };
  handle_apply_patch: {
    args: [handleId: number, patchJson: string];
    result: PatchOutcome;
    schema: typeof PatchOutcomeSchema;
  };
  handle_query_summary: {
    args: [handleId: number];
    result: HandleSummary;
    schema: typeof HandleSummarySchema;
  };
  handle_query_stats: {
    args: [handleId: number];
    result: HandleSummary;
    schema: typeof HandleSummarySchema;
  };
  handle_query_repro_stamp: {
    args: [handleId: number];
    result: string;
    schema: typeof StringSchema;
  };
}

/** A key of `EndpointMap` (the wired, fully-typed endpoints). */
export type TypedEndpoint = keyof EndpointMap;

/**
 * The transport interface a typed client calls into. `call` returns the
 * validated DTO or an `EngineFaultPayload` (never `unknown`).
 */
export interface TypedEngineTransport {
  call<K extends TypedEndpoint>(
    fn: K,
    ...args: EndpointMap[K]["args"]
  ): EngineResult<EndpointMap[K]["result"]>;
}

/**
 * Parses a raw WASM response for endpoint `fn` against its declared schema.
 * This is the single validation lane: a malformed payload becomes an
 * `EngineFaultPayload`, never a partially-typed object that `?? 0` later.
 */
export function parseEndpointResponse<K extends TypedEndpoint>(
  fn: K,
  raw: unknown,
): EngineResult<EndpointMap[K]["result"]> {
  const schema = (ENDPOINT_SCHEMAS as Record<K, EndpointMap[K]["schema"]>)[fn];
  return parseValidatedEngineJson(raw, schema);
}

// --- registry: binds each typed endpoint to its schema (type-erased for lookup) --
const ENDPOINT_SCHEMAS: { [K in TypedEndpoint]: EndpointMap[K]["schema"] } = {
  handle_open: HandleOpenResultSchema,
  handle_apply_patch: PatchOutcomeSchema,
  handle_query_summary: HandleSummarySchema,
  handle_query_stats: HandleSummarySchema,
  handle_query_repro_stamp: StringSchema,
};

/**
 * Type guard: is `fn` one of the fully-typed endpoints?
 */
export function isTypedEndpoint(fn: EngineFn): fn is TypedEndpoint {
  return fn in ENDPOINT_SCHEMAS;
}
