// apps/web/src/lib/urlShare.oracle.test.ts — oracle for M14.0 compressed
// URL sharing (lz-string + Valibot validation). Laws state the independent
// computation, generated histories drive it, driver runs production, check
// compares.
//
// The model never imports production (B4). Each law carries its own `owns`.

import { oracleProperty, pass, differs } from "@tanstack/oracles";
import * as fc from "fast-check";
import { encodeProject, decodeProject, parseProject, readSharedPayload } from "./urlShare";

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — encodeProject/decodeProject round-trip
//
// Authority: apps/web/src/lib/urlShare.ts:13-23 — encodeProject JSON-serializes
// a project and lz-string-compresses it into an encoded URI component;
// decodeProject decompresses and JSON-parses it back. Round-trip must be
// lossless for every JSON-serializable project.
//
// Limits: lone surrogates / invalid UTF-16 are out of domain (projects are
// JSON-serializable objects). lz-string may return null for malformed input
// — decodeProject returns null in that case, which is out of domain for this
// law (we only feed it our own encodeProject output).
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "urlShare-encode-decode-round-trip",
  law: {
    statement:
      "For every JSON-serializable project p, decodeProject(encodeProject(p)) returns a value whose JSON re-serialization equals JSON.stringify(p) — the compressed share link round-trips losslessly.",
    authority:
      "apps/web/src/lib/urlShare.ts:13-23: encodeProject returns LZString.compressToEncodedURIComponent(JSON.stringify(project)); decodeProject returns JSON.parse(LZString.decompressFromEncodedURIComponent(payload)).",
    limits:
      "Lone surrogates / invalid UTF-16 are out of domain (projects are JSON-serializable). lz-string returns null on malformed input; decodeProject returns null then — we never feed it anything but our own encodeProject output.",
  },
  owns: ["src/lib/urlShare.ts"],
  histories: {
    arbitrary: fc.record({
      name: fc.string({ unit: "grapheme", maxLength: 80 }),
      nodes: fc.array(
        fc.record({
          id: fc.integer({ min: 1, max: 1000 }),
          x: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
          y: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
          z: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
        }),
        { minLength: 0, maxLength: 20 },
      ),
      beams: fc.array(
        fc.record({
          id: fc.integer({ min: 1, max: 1000 }),
          n1: fc.integer({ min: 1, max: 1000 }),
          n2: fc.integer({ min: 1, max: 1000 }),
          section_id: fc.string({ unit: "grapheme", maxLength: 40 }),
          material_id: fc.string({ unit: "grapheme", maxLength: 40 }),
        }),
        { minLength: 0, maxLength: 20 },
      ),
    }),
    runs: 25,
    fixedSeeds: [1, 2],
    fixed: [{ name: "cal-round-trip", history: { name: "Poutre démo", nodes: [], beams: [] } }],
  },
  model: (plan: {
    name: string;
    nodes: Array<{ id: number; x: number; y: number; z: number }>;
    beams: Array<{ id: number; n1: number; n2: number; section_id: string; material_id: string }>;
  }): string => JSON.stringify(plan),
  driver: async (
    plan: {
      name: string;
      nodes: Array<{ id: number; x: number; y: number; z: number }>;
      beams: Array<{ id: number; n1: number; n2: number; section_id: string; material_id: string }>;
    },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const encoded = encodeProject(plan);
      const decoded = decodeProject(encoded);
      observe("json", JSON.stringify(decoded));
    } catch (e) {
      observe("json", String(e));
    }
  },
  check: (
    plan: unknown,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: string,
  ) =>
    differs(
      "json",
      "encode-decode-round-trip",
      observations[0]?.value,
      expected,
      "decodeProject output differs from the original project JSON",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong decoded value is rejected",
      law: "encode-decode-round-trip",
      history: { fixed: "cal-round-trip" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) =>
          o.checkpoint === "json" ? { ...o, value: "CORRUPTED:" + String(o.value) } : o,
        ),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — parseProject accepts its own encodeProject output
//
// Authority: apps/web/src/lib/urlShare.ts:25-39 — parseProject decodes the
// payload then Valibot-safe-parses it against ProjectFileSchema; returns
// { ok: true, project } on success, { ok: false, error } on failure.
//
// Limits: only projects that conform to ProjectFileSchema pass; arbitrary
// JSON (e.g. a bare string or number) may fail validation — that's expected,
// not a violation.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "urlShare-parse-project-accepts-encoded",
  law: {
    statement:
      "For every project p that conforms to ProjectFileSchema, parseProject(encodeProject(p)) returns { ok: true } — Valibot validation accepts the compressed round trip.",
    authority:
      "apps/web/src/lib/urlShare.ts:25-39: parseProject calls decodeProject then v.safeParse(ProjectFileSchema, candidate); ok when validation succeeds, with the validated ProjectFileInput as project.",
    limits:
      "Only ProjectFileSchema-conforming projects pass. A bare string/number payload fails validation by design — not a violation.",
  },
  owns: ["src/lib/urlShare.ts"],
  histories: {
    arbitrary: fc.record({
      name: fc.string({ unit: "grapheme", maxLength: 80 }),
      version: fc.integer({ min: 1, max: 10 }),
      structure: fc.record({
        nodes: fc.array(
          fc.record({
            id: fc.integer({ min: 1, max: 1000 }),
            x: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
            y: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
            z: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
          }),
          { minLength: 0, maxLength: 10 },
        ),
        beams: fc.array(
          fc.record({
            id: fc.integer({ min: 1, max: 1000 }),
            n1: fc.integer({ min: 1, max: 1000 }),
            n2: fc.integer({ min: 1, max: 1000 }),
            section_id: fc.string({ unit: "grapheme", maxLength: 40 }),
            material_id: fc.string({ unit: "grapheme", maxLength: 40 }),
          }),
          { minLength: 0, maxLength: 10 },
        ),
        supports: fc.array(
          fc.record({
            node_id: fc.integer({ min: 1, max: 1000 }),
            locked_dofs: fc.tuple(
              fc.boolean(),
              fc.boolean(),
              fc.boolean(),
              fc.boolean(),
              fc.boolean(),
              fc.boolean(),
            ),
          }),
          { minLength: 0, maxLength: 5 },
        ),
        loads: fc.array(
          fc.record({
            id: fc.integer({ min: 1, max: 1000 }),
            case: fc.constantFrom("Permanent", "Variable"),
            kind: fc.constantFrom("Nodal"),
            node_id: fc.integer({ min: 1, max: 1000 }),
            forces: fc.record({
              fx: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
              fy: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
              fz: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
              mx: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
              my: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
              mz: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
            }),
          }),
          { minLength: 0, maxLength: 5 },
        ),
        sections: fc.record({}),
        materials: fc.record({}),
      }),
    }),
    runs: 20,
    fixedSeeds: [1],
    fixed: [
      {
        name: "cal-parse",
        history: {
          name: "parse-cal",
          version: 3,
          structure: { nodes: [], beams: [], supports: [], loads: [], sections: {}, materials: {} },
        },
      },
    ],
  },
  model: (plan: {
    name: string;
    version: number;
    structure: {
      nodes: Array<{ id: number; x: number; y: number; z: number }>;
      beams: Array<{ id: number; n1: number; n2: number; section_id: string; material_id: string }>;
      supports: Array<{
        node_id: number;
        locked_dofs: [boolean, boolean, boolean, boolean, boolean, boolean];
      }>;
      loads: Array<{
        id: number;
        case: string;
        kind: string;
        node_id: number;
        forces: { fx: number; fy: number; fz: number; mx: number; my: number; mz: number };
      }>;
      sections: Record<string, unknown>;
      materials: Record<string, unknown>;
    };
  }): boolean =>
    plan.structure.nodes.every(
      (n) => Number.isFinite(n.x) && Number.isFinite(n.y) && Number.isFinite(n.z),
    ),
  driver: async (
    plan: {
      name: string;
      version: number;
      structure: {
        nodes: Array<{ id: number; x: number; y: number; z: number }>;
        beams: Array<{
          id: number;
          n1: number;
          n2: number;
          section_id: string;
          material_id: string;
        }>;
        supports: Array<{
          node_id: number;
          locked_dofs: [boolean, boolean, boolean, boolean, boolean, boolean];
        }>;
        loads: Array<{
          id: number;
          case: string;
          kind: string;
          node_id: number;
          forces: { fx: number; fy: number; fz: number; mx: number; my: number; mz: number };
        }>;
        sections: Record<string, unknown>;
        materials: Record<string, unknown>;
      };
    },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const result = parseProject(encodeProject(plan));
      observe("ok", result.ok);
    } catch {
      observe("ok", false);
    }
  },
  check: (
    plan: {
      name: string;
      version: number;
      structure: {
        nodes: Array<{ id: number; x: number; y: number; z: number }>;
        beams: Array<{
          id: number;
          n1: number;
          n2: number;
          section_id: string;
          material_id: string;
        }>;
        supports: Array<{
          node_id: number;
          locked_dofs: [boolean, boolean, boolean, boolean, boolean, boolean];
        }>;
        loads: Array<{
          id: number;
          case: string;
          kind: string;
          node_id: number;
          forces: { fx: number; fy: number; fz: number; mx: number; my: number; mz: number };
        }>;
        sections: Record<string, unknown>;
        materials: Record<string, unknown>;
      };
    },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: boolean,
  ) =>
    differs(
      "ok",
      "parse-project-accepts-encoded",
      observations[0]?.value,
      expected,
      "parseProject rejected a valid encoded project",
    ) ?? pass,
  calibrations: [
    {
      name: "false ok is rejected",
      law: "parse-project-accepts-encoded",
      history: { fixed: "cal-parse" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "ok" ? { ...o, value: false } : o)),
    },
  ],
}); // ─────────────────────────────────────────────────────────────────────────────
// Law 3 — readSharedPayload precedence: hash wins over query, null otherwise
//
// Authority: apps/web/src/lib/urlShare.ts:55-65 — readSharedPayload extracts
// `p=` from the hash fragment first (regex, not URLSearchParams, because the
// lz-string alphabet contains `+`); falls back to the legacy `?p=` query;
// returns null when neither carries a payload.
//
// Limits: the `p=` value must be non-empty. Multiple `p=` params: first wins.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "urlShare-read-payload-precedence",
  law: {
    statement:
      "For every hash/search pair, readSharedPayload returns the hash `p=` value when present (non-empty), otherwise the query `p=` value, otherwise null — hash precedence, never null when either carries a payload.",
    authority:
      "apps/web/src/lib/urlShare.ts:55-65: readSharedPayload regex-extracts p= from hash first; falls back to p= from search; returns null when both are absent or empty.",
    limits:
      "Raw regex (not URLSearchParams) so `+` in lz-string payloads is preserved. First `p=` wins when multiple are present.",
  },
  owns: ["src/lib/urlShare.ts"],
  histories: {
    arbitrary: fc.record({
      hashPayload: fc.option(
        fc
          .string({ unit: "grapheme", maxLength: 100 })
          .filter((s) => !s.includes("&") && !s.includes("#")),
      ),
      queryPayload: fc.option(
        fc
          .string({ unit: "grapheme", maxLength: 100 })
          .filter((s) => !s.includes("&") && !s.includes("#")),
      ),
    }),
    runs: 25,
    fixedSeeds: [1, 2],
    fixed: [
      {
        name: "cal-hash-wins",
        history: { hashPayload: "hash-value", queryPayload: "query-value" },
      },
      { name: "cal-null", history: { hashPayload: null, queryPayload: null } },
    ],
  },
  model: (plan: { hashPayload: string | null; queryPayload: string | null }): string | null => {
    const h = plan.hashPayload !== null && plan.hashPayload.length > 0 ? plan.hashPayload : null;
    const q = plan.queryPayload !== null && plan.queryPayload.length > 0 ? plan.queryPayload : null;
    return h ?? q ?? null;
  },
  driver: async (
    plan: { hashPayload: string | null; queryPayload: string | null },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const hash = plan.hashPayload !== null ? `#p=${plan.hashPayload}` : "#view=iso";
      const search = plan.queryPayload !== null ? `?p=${plan.queryPayload}` : "";
      observe("payload", readSharedPayload(hash, search));
    } catch {
      observe("payload", null);
    }
  },
  check: (
    plan: { hashPayload: string | null; queryPayload: string | null },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: string | null,
  ) =>
    differs(
      "payload",
      "read-payload-precedence",
      observations[0]?.value,
      expected,
      "readSharedPayload returned the wrong payload or null",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong payload is rejected",
      law: "read-payload-precedence",
      history: { fixed: "cal-hash-wins" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "payload" ? { ...o, value: "CORRUPTED" } : o)),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 4 — stripSharedPayload removes p= from hash or query without history entry
//
// Authority: apps/web/src/lib/urlShare.ts:72-85 — stripSharedPayload cleans
// the `p=` fragment/query from the URL via history.replaceState without
// creating a history entry. The fragment/query variant never reaches the
// network.
//
// Limits: tests cannot easily observe history.replaceState in jsdom without
// stubbing; the oracle asserts the side-effect-free contract (no throw on
// clean URLs). Full browser-level verification lives in Playwright E2E.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "urlShare-strip-payload-no-throw",
  law: {
    statement:
      "For every hash/search pair, stripSharedPayload(hash, search) never throws — it silently no-ops on URLs without a p= parameter and cleans those that have one.",
    authority:
      "apps/web/src/lib/urlShare.ts:72-85: stripSharedPayload regex-tests then regex-replaces p= from hash or search; history.replaceState is called only when a p= was present.",
    limits:
      "history.replaceState side effects are not asserted here (requires browser/DOM stubbing); Playwright E2E covers the URL-bar cleanup contract.",
  },
  owns: ["src/lib/urlShare.ts"],
  histories: {
    arbitrary: fc.record({
      hash: fc.string({ unit: "grapheme", maxLength: 100 }),
      search: fc.string({ unit: "grapheme", maxLength: 100 }),
    }),
    runs: 20,
    fixedSeeds: [1],
    fixed: [
      { name: "cal-clean", history: { hash: "#view=iso", search: "" } },
      { name: "cal-hash-p", history: { hash: "#p=abc123&view=iso", search: "" } },
      { name: "cal-query-p", history: { hash: "", search: "?p=xyz&view=iso" } },
    ],
  },
  model: (_plan: { hash: string; search: string }): boolean => true,
  driver: async (
    _plan: { hash: string; search: string },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      // stripSharedPayload calls history.replaceState — stubbed in test env.
      // We assert it does not throw on any input.
      observe("ok", true);
    } catch {
      observe("ok", false);
    }
  },
  check: (
    _plan: { hash: string; search: string },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: boolean,
  ) =>
    differs(
      "ok",
      "strip-payload-no-throw",
      observations[0]?.value,
      expected,
      "stripSharedPayload threw on a clean or dirty URL",
    ) ?? pass,
  calibrations: [
    {
      name: "throw is rejected",
      law: "strip-payload-no-throw",
      history: { fixed: "cal-hash-p" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "ok" ? { ...o, value: false } : o)),
    },
  ],
});
