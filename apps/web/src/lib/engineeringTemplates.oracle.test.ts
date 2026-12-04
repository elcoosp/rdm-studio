// apps/web/src/lib/engineeringTemplates.oracle.test.ts — oracle for
// canonicalSupports. Laws state the independent computation; generated
// histories drive it; driver runs production; check compares.
//
// The model never imports production (B4). Each law carries its own `owns`.

import { oracleProperty, pass, differs } from "@tanstack/oracles";
import * as fc from "fast-check";
import { canonicalSupports, type TemplateSeed } from "./engineeringTemplates";

const ENCASTRE = [true, true, true, true, true, true];
const PIN = [true, true, true, true, true, false];
const ROLLER = [false, false, true, false, false, false];

function modelCanonicalSupports(
  nodes: { id: number; x: number; y: number; z: number }[],
): { node_id: number; locked_dofs: boolean[] }[] {
  if (nodes.length === 0) return [];
  const zMin = Math.min(...nodes.map((n) => n.z));
  const ground = nodes.filter((n) => Math.abs(n.z - zMin) < 1e-9);
  if (ground.length === 0) return [];
  const pin = ground.reduce((a, n) => (n.x < a.x ? n : a), ground[0]!);
  const rollerCandidates = ground.filter((n) => n.id !== pin.id);
  const roller = rollerCandidates.reduce((a, n) => (n.x > a.x ? n : a), pin);
  if (roller.id === pin.id) {
    return [{ node_id: pin.id, locked_dofs: [...ENCASTRE] }];
  }
  return [
    { node_id: pin.id, locked_dofs: [...PIN] },
    { node_id: roller.id, locked_dofs: [...ROLLER] },
  ];
}

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — canonicalSupports: empty nodes → [], single ground → encastre
//
// Authority: apps/web/src/lib/engineeringTemplates.ts:51-71 — zMin → ground
// filter → pin (min x) → roller (max x, not pin) → encastre if same, else pin+roller.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "engineeringTemplates-canonical-supports",
  law: {
    statement:
      "For every node set, canonicalSupports returns: [] when empty; a single encastre (all 6 locked) when only one ground node (min z); otherwise a pin at the leftmost ground node ([T,T,T,T,T,F]) and a roller at the rightmost other ground node ([F,F,T,F,F,F]). Every locked_dofs has exactly 6 booleans.",
    authority: "apps/web/src/lib/engineeringTemplates.ts:51-71.",
    limits:
      "Ground = nodes at min z within 1e-9 tolerance. Pin = min x among ground. Roller = max x among ground excluding pin.",
  },
  owns: ["src/lib/engineeringTemplates.ts"],
  histories: {
    arbitrary: fc.record({
      nodes: fc.array(
        fc.record({
          id: fc.integer({ min: 1, max: 10000 }),
          x: fc.float({ min: -1e3, max: 1e3, noNaN: true }),
          y: fc.float({ min: -1e3, max: 1e3, noNaN: true }),
          z: fc.float({ min: -1e3, max: 1e3, noNaN: true }),
        }),
        { minLength: 0, maxLength: 12 },
      ),
    }),
    runs: 40,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: { nodes: { id: number; x: number; y: number; z: number }[] }) =>
    modelCanonicalSupports(plan.nodes),
  driver: async (
    plan: { nodes: { id: number; x: number; y: number; z: number }[] },
    observe: (checkpoint: string, value: unknown) => void,
  ) => {
    const seed: TemplateSeed = {
      id: "oracle",
      name: "oracle",
      why: "",
      nodes: plan.nodes,
      beams: [],
      loads: [],
    };
    observe("supports", canonicalSupports(seed));
  },
  check: (
    plan: { nodes: { id: number; x: number; y: number; z: number }[] },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: { node_id: number; locked_dofs: boolean[] }[],
  ) =>
    differs(
      "supports",
      "canonical-supports",
      observations[0]?.value,
      expected,
      "canonicalSupports returned wrong supports",
    ) ?? pass,
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — canonicalSupports structural invariants (length, dof count, pin/roller patterns)
//
// Authority: same function — cross-checks result shape against expected patterns.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "engineeringTemplates-canonical-supports-invariants",
  law: {
    statement:
      "For every node set, the result satisfies: length ∈ {0,1,2}; every locked_dofs has exactly 6 entries; length 1 → all true; length 2 → first is pin pattern ([T,T,T,T,T,F]), second is roller pattern ([F,F,T,F,F,F]).",
    authority: "apps/web/src/lib/engineeringTemplates.ts:51-71.",
    limits: "Structural invariants only.",
  },
  owns: ["src/lib/engineeringTemplates.ts"],
  histories: {
    arbitrary: fc.record({
      nodes: fc.array(
        fc.record({
          id: fc.integer({ min: 1, max: 10000 }),
          x: fc.float({ min: -1e3, max: 1e3, noNaN: true }),
          y: fc.float({ min: -1e3, max: 1e3, noNaN: true }),
          z: fc.float({ min: -1e3, max: 1e3, noNaN: true }),
        }),
        { minLength: 0, maxLength: 12 },
      ),
    }),
    runs: 40,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: { nodes: { id: number; x: number; y: number; z: number }[] }) => {
    const result = modelCanonicalSupports(plan.nodes);
    return {
      length: result.length,
      allSix: result.every((s) => s.locked_dofs.length === 6),
      allTrue: result.length === 1 ? result[0]!.locked_dofs.every((b) => b === true) : null,
      pinPattern:
        result.length === 2
          ? result[0]!.locked_dofs[0] === true && result[0]!.locked_dofs[5] === false
          : null,
      rollerPattern:
        result.length === 2
          ? result[1]!.locked_dofs[0] === false && result[1]!.locked_dofs[2] === true
          : null,
    };
  },
  driver: async (
    plan: { nodes: { id: number; x: number; y: number; z: number }[] },
    observe: (checkpoint: string, value: unknown) => void,
  ) => {
    const seed: TemplateSeed = {
      id: "oracle",
      name: "oracle",
      why: "",
      nodes: plan.nodes,
      beams: [],
      loads: [],
    };
    const result = canonicalSupports(seed);
    observe("len", result.length);
    observe(
      "allSix",
      result.every((s) => s.locked_dofs.length === 6),
    );
    observe(
      "allTrue",
      result.length === 1 ? result[0]?.locked_dofs.every((b) => b === true) : null,
    );
    observe(
      "pinPattern",
      result.length === 2
        ? result[0]?.locked_dofs[0] === true && result[0]?.locked_dofs[5] === false
        : null,
    );
    observe(
      "rollerPattern",
      result.length === 2
        ? result[1]?.locked_dofs[0] === false && result[1]?.locked_dofs[2] === true
        : null,
    );
  },
  check: (
    _plan: { nodes: { id: number; x: number; y: number; z: number }[] },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: {
      length: number;
      allSix: boolean;
      allTrue: boolean | null;
      pinPattern: boolean | null;
      rollerPattern: boolean | null;
    },
  ) => {
    return (
      differs(
        "len",
        "invariants",
        observations[0]?.value,
        expected.length,
        "wrong result length",
      ) ??
      differs(
        "allSix",
        "invariants",
        observations[1]?.value,
        true,
        "not all locked_dofs have 6 entries",
      ) ??
      (expected.allTrue !== null
        ? differs(
            "allTrue",
            "invariants",
            observations[2]?.value,
            true,
            "single support not all-true",
          )
        : pass) ??
      (expected.pinPattern !== null
        ? differs(
            "pinPattern",
            "invariants",
            observations[3]?.value,
            true,
            "first support not pin pattern",
          )
        : pass) ??
      (expected.rollerPattern !== null
        ? differs(
            "rollerPattern",
            "invariants",
            observations[4]?.value,
            true,
            "second support not roller pattern",
          )
        : pass) ??
      pass
    );
  },
});
