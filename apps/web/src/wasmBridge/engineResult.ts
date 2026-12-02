import * as v from "valibot";

export interface EngineFaultPayload {
  kind: "Fault";
  code?: string;
  message?: string;
  detail?: string;
}

export type EngineResult<T> = { ok: true; data: T } | { ok: false; fault: EngineFaultPayload };

/** Type guard detecting `{ kind: "Fault" }` payloads returned across the WASM boundary. */
export function isEngineFault(value: unknown): value is EngineFaultPayload {
  return (
    typeof value === "object" &&
    value !== null &&
    "kind" in value &&
    (value as { kind?: unknown }).kind === "Fault"
  );
}

/** Wraps an unknown WASM RPC response into a discriminated `EngineResult<T>`. */
export function toEngineResult<T>(
  raw: unknown,
  guard?: (value: unknown) => value is T,
): EngineResult<T> {
  if (isEngineFault(raw)) {
    return { ok: false, fault: raw };
  }
  if (guard !== undefined && !guard(raw)) {
    return {
      ok: false,
      fault: { kind: "Fault", code: "INVALID_SHAPE", message: "Unexpected engine payload shape" },
    };
  }
  return { ok: true, data: raw as T };
}

/** Parses JSON text or an already-parsed object and validates it against a Valibot schema. */
export function parseValidatedEngineJson<
  TSchema extends v.BaseSchema<unknown, unknown, v.BaseIssue<unknown>>,
>(raw: unknown, schema: TSchema): EngineResult<v.InferOutput<TSchema>> {
  let candidate: unknown = raw;
  if (typeof raw === "string") {
    try {
      candidate = JSON.parse(raw) as unknown;
    } catch (error) {
      return {
        ok: false,
        fault: {
          kind: "Fault",
          code: "JSON_PARSE_ERROR",
          message: error instanceof Error ? error.message : "Invalid JSON",
        },
      };
    }
  }
  if (isEngineFault(candidate)) {
    return { ok: false, fault: candidate };
  }
  const parsed = v.safeParse(schema, candidate);
  if (!parsed.success) {
    const first = parsed.issues.at(0);
    return {
      ok: false,
      fault: {
        kind: "Fault",
        code: "SCHEMA_VALIDATION_ERROR",
        message: first?.message.unwrap_or("Schema validation failed"),
      },
    };
  }
  return { ok: true, data: parsed.output };
}
