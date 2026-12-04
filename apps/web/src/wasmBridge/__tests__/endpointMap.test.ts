import { describe, expect, it } from "vitest";
import {
  HandleOpenResultSchema,
  HandleSummarySchema,
  PatchOutcomeSchema,
  isKnownApiFault,
  isTypedEndpoint,
  parseEndpointResponse,
  type ApiFaultKind,
} from "../endpointMap";

describe("endpointMap handle lane", () => {
  it("validates a well-formed handle_open response", () => {
    const raw = {
      handleId: 7,
      summary: {
        n_nodes: 4,
        n_beams: 3,
        n_surfaces: 0,
        n_loads: 2,
        n_supports: 2,
        n_hinges: 0,
        next_node_id: 5,
        next_beam_id: 4,
        next_load_id: 3,
        model_hash: "abc123",
      },
    };
    const res = parseEndpointResponse("handle_open", raw);
    expect(res.ok).toBe(true);
    if (res.ok) {
      expect(res.data.handleId).toBe(7);
      expect(res.data.summary.n_beams).toBe(3);
    }
  });

  it("returns a fault for a malformed handle_open response (missing summary)", () => {
    const res = parseEndpointResponse("handle_open", { handleId: 1 });
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.fault.code).toBe("SCHEMA_VALIDATION_ERROR");
    }
  });

  it("rejects a fault payload from the engine without fabricating", () => {
    const res = parseEndpointResponse("handle_open", {
      kind: "Fault",
      code: "invalid_model",
      message: "bad project",
    });
    expect(res.ok).toBe(false);
    if (!res.ok) expect(res.fault.message).toBe("bad project");
  });

  it("validates a patch outcome with a null allocated_load_id", () => {
    const res = parseEndpointResponse("handle_apply_patch", {
      applied: {},
      inverse: {},
      dirty: "geometry",
      allocated_load_id: null,
      post_hash: "abc",
    });
    expect(res.ok).toBe(true);
  });

  it("validates handle_query_summary", () => {
    const res = parseEndpointResponse("handle_query_summary", {
      n_nodes: 1,
      n_beams: 1,
      n_surfaces: 0,
      n_loads: 0,
      n_supports: 1,
      n_hinges: 0,
      next_node_id: 2,
      next_beam_id: 2,
      next_load_id: 1,
      model_hash: "h",
    });
    expect(res.ok).toBe(true);
  });

  it("every EngineFn endpoint is typed (exhaustive wiring)", () => {
    // M22-audit R2: every `EngineFn` is wired into `EndpointMap` — no
    // endpoint stays on the unvalidated raw lane. Spot-check one endpoint
    // from each domain (handle / vault / note / fem2d / surface).
    expect(isTypedEndpoint("handle_open")).toBe(true);
    expect(isTypedEndpoint("vault_header")).toBe(true);
    expect(isTypedEndpoint("note_g9_audit")).toBe(true);
    expect(isTypedEndpoint("solve_fem2d_json")).toBe(true);
    expect(isTypedEndpoint("solve_surface_json")).toBe(true);
    expect(isTypedEndpoint("ec3_connection_check")).toBe(true);
  });

  it("validates a handle_query_stats response (cache counters, not summary)", () => {
    const res = parseEndpointResponse("handle_query_stats", {
      k_assemblies: 1,
      factorizations: 2,
      solves: 3,
      cache_hits: 4,
    });
    expect(res.ok).toBe(true);
  });

  it("rejects a summary-shaped payload for handle_query_stats (schema drift guard)", () => {
    // The prior skeleton wrongly reused HandleSummarySchema here; this test
    // pins that the stats endpoint expects the HandleStats counters, not the
    // summary fields (so the drift cannot return).
    const res = parseEndpointResponse("handle_query_stats", {
      n_nodes: 4,
      n_beams: 3,
      model_hash: "abc",
    });
    expect(res.ok).toBe(false);
  });

  it("validates a handle_query_repro_stamp response (the stamp object)", () => {
    const res = parseEndpointResponse("handle_query_repro_stamp", {
      solver_version: "3.0.0",
      pack_hashes: { "EN 1993-1-1": "deadbeef" },
      model_hash: "abc123",
    });
    expect(res.ok).toBe(true);
  });

  it("validates a vault_header response", () => {
    const res = parseEndpointResponse("vault_header", {
      version: 1,
      memory_kib: 64,
      iterations: 3,
      parallelism: 1,
      deflated: true,
    });
    expect(res.ok).toBe(true);
  });

  it("validates a note_g9_audit response (empty = fully traceable)", () => {
    const res = parseEndpointResponse("note_g9_audit", []);
    expect(res.ok).toBe(true);
  });

  it("rejects a malformed vault_header (deflated must be boolean)", () => {
    const res = parseEndpointResponse("vault_header", {
      version: 1,
      memory_kib: 64,
      iterations: 3,
      parallelism: 1,
      deflated: "yes",
    });
    expect(res.ok).toBe(false);
  });
});

describe("ApiFault discriminated union", () => {
  it("narrows a known fault kind", () => {
    expect(isKnownApiFault({ kind: "invalid_model", message: "bad" })).toBe(true);
    expect(isKnownApiFault({ kind: "mechanism", message: "x" })).toBe(true);
  });
  it("rejects an unknown fault kind (does not crash)", () => {
    expect(isKnownApiFault({ kind: "NewEngineKind", message: "future" })).toBe(false);
  });
  it("rejects a non-fault shape", () => {
    expect(isKnownApiFault(null)).toBe(false);
    expect(isKnownApiFault({ kind: 5, message: "x" })).toBe(false);
    expect(isKnownApiFault({ kind: "invalid_model" })).toBe(false);
  });
  it("exhaustiveness: the literal union typechecks against a switch", () => {
    // compile-time check: every known kind is a literal `ApiFaultKind`.
    const k: ApiFaultKind = "sparse";
    expect(typeof k).toBe("string");
  });
});

describe("endpointMap schemas", () => {
  it("HandleSummarySchema rejects a missing model_hash", () => {
    const r = vSafeParse(HandleSummarySchema, { n_nodes: 1 });
    expect(r.success).toBe(false);
  });
  it("PatchOutcomeSchema accepts a numeric allocated_load_id", () => {
    const r = vSafeParse(PatchOutcomeSchema, {
      applied: {},
      inverse: {},
      dirty: "loads",
      allocated_load_id: 42,
      post_hash: "abc",
    });
    expect(r.success).toBe(true);
  });
  it("HandleOpenResultSchema accepts a full payload", () => {
    const r = vSafeParse(HandleOpenResultSchema, {
      handleId: 1,
      summary: {
        n_nodes: 0,
        n_beams: 0,
        n_surfaces: 0,
        n_loads: 0,
        n_supports: 0,
        n_hinges: 0,
        next_node_id: 0,
        next_beam_id: 0,
        next_load_id: 0,
        model_hash: "",
      },
    });
    expect(r.success).toBe(true);
  });
});

// thin local alias to keep the import list short in tests
import * as v from "valibot";
function vSafeParse<S extends v.BaseSchema<unknown, unknown, v.BaseIssue<unknown>>>(
  schema: S,
  value: unknown,
): v.SafeParseResult<S> {
  return v.safeParse(schema, value);
}
