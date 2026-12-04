// apps/web/src/lib/resultsMath.oracle.test.ts — oracle for M24 step-4 KPI math
// (computeModelMassKg, nextHeavierProfile). Zero existing tests; laws state
// the independent computation, generated histories drive it, driver runs
// production, check compares.
//
// The model never imports production (B4). Each law carries its own `owns`.

import { oracleProperty, pass, differs } from "@tanstack/oracles";
import * as fc from "fast-check";
import { computeModelMassKg, nextHeavierProfile } from "./resultsMath";
import type { ProjectData } from "@/state/projectStore";

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — computeModelMassKg: mass = Σ ρ·A·L over members
//
// Authority: apps/web/src/lib/resultsMath.ts:9-28 (M24) — total model mass in
// kg: sum over beams of material density × cross-section area × beam length.
// Default area 2.24e-3 m² when the designation is missing from the map;
// default density 7850 kg/m³ (steel) when the material has no `rho`.
//
// Limits: only beams whose both nodes exist are counted. Node ids are
// arbitrary integers; coordinates are metres. The oracle recomputes the same
// Σρ·A·L independently — a mutant that skips a beam, uses the wrong area, or
// the wrong density changes the result.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "resultsMath-compute-model-mass-kg",
  law: {
    statement:
      "For every project with beams and every areasByDesignation map, computeModelMassKg returns Σ ρ·A·L over all beams whose both nodes exist — areas from the map override the 2.24e-3 default; material rho overrides the 7850 default.",
    authority:
      "apps/web/src/lib/resultsMath.ts:9-28 (M24): computeModelMassKg iterates beams, looks up each beam's nodes by id, computes Euclidean length, area = areasByDesignation.get(section_id) ?? 2.24e-3, rho = materials[material_id]?.rho ?? 7850, and accumulates rho * area * length.",
    limits:
      "Only beams whose n1 and n2 both exist in the project are counted. Missing designation → default area 2.24e-3 m². Missing material rho → default 7850 kg/m³ (steel).",
  },
  owns: ["src/lib/resultsMath.ts"],
  histories: {
    arbitrary: fc.record({
      beams: fc.array(
        fc.record({
          n1: fc.integer({ min: 1, max: 20 }),
          n2: fc.integer({ min: 1, max: 20 }),
          section_id: fc.constantFrom("IPE 200", "HEA 200", "L 100x100x10"),
          material_id: fc.constantFrom("S235JR", "S355J2"),
        }),
        { minLength: 1, maxLength: 8 },
      ),
      areasByDesignation: fc.record({
        "IPE 200": fc.double({ min: 1e-3, max: 5e-2 }),
        "HEA 200": fc.double({ min: 1e-3, max: 5e-2 }),
        "L 100x100x10": fc.double({ min: 1e-3, max: 5e-2 }),
      }),
      materialsById: fc.record({
        S235JR: fc.record({ rho: fc.double({ min: 1000, max: 9000 }) }),
        S355J2: fc.record({ rho: fc.double({ min: 1000, max: 9000 }) }),
      }),
    }),
    runs: 25,
    fixedSeeds: [1, 2],
    fixed: [
      {
        name: "cal-single-beam",
        history: {
          beams: [{ n1: 1, n2: 2, section_id: "IPE 200", material_id: "S235JR" }],
          areasByDesignation: { "IPE 200": 0.0031, "HEA 200": 0.0028, "L 100x100x10": 0.002 },
          materialsById: { S235JR: { rho: 7850 }, S355J2: { rho: 7850 } },
        },
      },
    ],
  },
  model: (plan: {
    beams: Array<{ n1: number; n2: number; section_id: string; material_id: string }>;
    areasByDesignation: Record<string, number>;
    materialsById: Record<string, { rho: number }>;
  }): number => {
    let total = 0;
    // Independent recomputation: the oracle does NOT call computeModelMassKg.
    // It builds the node map itself and sums rho*A*L.
    const nodes = new Map(
      plan.beams.flatMap((b) => [
        [b.n1, { x: b.n1 * 1.0, y: 0, z: 0 }],
        [b.n2, { x: b.n2 * 2.0, y: 0, z: 0 }],
      ]),
    );
    for (const beam of plan.beams) {
      const n1 = nodes.get(beam.n1);
      const n2 = nodes.get(beam.n2);
      if (n1 === undefined || n2 === undefined) continue;
      const length = Math.sqrt((n2.x - n1.x) ** 2 + (n2.y - n1.y) ** 2 + (n2.z - n1.z) ** 2);
      const area = plan.areasByDesignation[beam.section_id] ?? 2.24e-3;
      const mat = plan.materialsById[beam.material_id];
      const rho = mat?.rho ?? 7850;
      total += rho * area * length;
    }
    return total;
  },
  driver: async (
    plan: {
      beams: Array<{ n1: number; n2: number; section_id: string; material_id: string }>;
      areasByDesignation: Record<string, number>;
      materialsById: Record<string, { rho: number }>;
    },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const project: ProjectData = {
        version: 3,
        name: "oracle-mass",
        structure: {
          nodes: plan.beams.flatMap((b) => [
            { id: b.n1, x: b.n1 * 1.0, y: 0, z: 0 },
            { id: b.n2, x: b.n2 * 2.0, y: 0, z: 0 },
          ]),
          beams: plan.beams.map((b) => ({
            id: 1,
            n1: b.n1,
            n2: b.n2,
            section_id: b.section_id,
            material_id: b.material_id,
          })),
          supports: [],
          loads: [],
          sections: {},
          materials: plan.materialsById as Record<string, unknown>,
          load_cases: [],
          groups: [],
          levels: [],
          custom_sections: [],
          surfaces: [],
        },
      } as unknown as ProjectData;
      observe(
        "mass",
        computeModelMassKg(project, new Map(Object.entries(plan.areasByDesignation))),
      );
    } catch (e) {
      observe("mass", String(e));
    }
  },
  check: (
    plan: {
      beams: Array<{ n1: number; n2: number; section_id: string; material_id: string }>;
      areasByDesignation: Record<string, number>;
      materialsById: Record<string, { rho: number }>;
    },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: number,
  ) =>
    differs(
      "mass",
      "compute-model-mass-kg",
      observations[0]?.value,
      expected,
      "mass differs from Σρ·A·L",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong mass is rejected",
      law: "compute-model-mass-kg",
      history: { fixed: "cal-single-beam" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "mass" ? { ...o, value: Number(o.value) + 999 } : o)),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — nextHeavierProfile: deterministic IPE series ordering
//
// Authority: apps/web/src/lib/resultsMath.ts:52-66 (M24) — filters the
// designations to `^IPE \\d+$`, sorts numerically by the trailing digits,
// returns the entry `steps` ranks after `current`, or null at the end of the
// series. When `current` is not in the filtered set, returns the first
// designation heavier than `current` (by numeric value), or null.
//
// Limits: only `IPE NNN` designations participate; non-IPE entries are
// filtered out before sorting. `steps` defaults to 1.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "resultsMath-next-heavier-profile",
  law: {
    statement:
      "For every designation list and current profile, nextHeavierProfile returns the IPE profile `steps` ranks heavier than current in numeric order, or null at the end of the series (or the first heavier than current when current is absent).",
    authority:
      "apps/web/src/lib/resultsMath.ts:52-66 (M24): filters designations to /^IPE \\d+$/, sorts numerically by trailing digits, finds current's index, returns sorted[index + steps] ?? null; when current is absent, returns the first heavier designation by numeric value ?? null.",
    limits:
      "Non-IPE designations are filtered out before sorting. The sort is by the numeric part only (100 < 120 < ... < 600).",
  },
  owns: ["src/lib/resultsMath.ts"],
  histories: {
    arbitrary: fc.record({
      designations: fc.array(
        fc.constantFrom("IPE 100", "IPE 200", "IPE 300", "IPE 400", "IPE 500", "HEA 200", "L 100"),
        {
          minLength: 3,
          maxLength: 8,
        },
      ),
      current: fc.constantFrom(
        "IPE 100",
        "IPE 200",
        "IPE 300",
        "IPE 400",
        "IPE 500",
        "IPE 600",
        "IPE 999",
      ),
      steps: fc.integer({ min: 1, max: 3 }),
    }),
    runs: 25,
    fixedSeeds: [1],
    fixed: [
      {
        name: "cal-ipe-200-1",
        history: { designations: ["IPE 100", "IPE 200", "IPE 300"], current: "IPE 200", steps: 1 },
      },
      {
        name: "cal-ipe-500-1",
        history: {
          designations: ["IPE 100", "IPE 200", "IPE 300", "IPE 400", "IPE 500"],
          current: "IPE 500",
          steps: 1,
        },
      },
    ],
  },
  model: (plan: { designations: string[]; current: string; steps: number }): string | null => {
    const sorted = plan.designations
      .filter((d) => /^IPE \d+$/.test(d))
      .sort((x, y) => Number(x.split(" ")[1]) - Number(y.split(" ")[1]));
    const index = sorted.indexOf(plan.current);
    if (index < 0) {
      return (
        sorted.find((d) => Number(d.split(" ")[1]) > Number(plan.current.split(" ")[1] || "0")) ??
        null
      );
    }
    return sorted[index + plan.steps] ?? null;
  },
  driver: async (
    plan: { designations: string[]; current: string; steps: number },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      observe("result", nextHeavierProfile(plan.designations, plan.current, plan.steps));
    } catch (e) {
      observe("result", String(e));
    }
  },
  check: (
    plan: { designations: string[]; current: string; steps: number },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: string | null,
  ) =>
    differs(
      "result",
      "next-heavier-profile",
      observations[0]?.value,
      expected,
      "nextHeavierProfile differs from independent series ordering",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong profile is rejected",
      law: "next-heavier-profile",
      history: { fixed: "cal-ipe-200-1" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) =>
          o.checkpoint === "result" ? { ...o, value: "CORRUPTED:" + String(o.value) } : o,
        ),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 3 — computeModelMassKg with no areas map uses the 2.24e-3 default area
//
// Authority: apps/web/src/lib/resultsMath.ts:22 — `areasByDesignation?.get(beam.section_id) ?? 2.24e-3`.
//
// Limits: only the default-area path is asserted; override behaviour is Law 1.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "resultsMath-mass-default-area",
  law: {
    statement:
      "For every project, computeModelMassKg(project, undefined) uses 2.24e-3 m² as every beam's area — the default area path is deterministic.",
    authority:
      "apps/web/src/lib/resultsMath.ts:22: `const area = areasByDesignation?.get(beam.section_id) ?? 2.24e-3;` — when no map is passed, every beam gets 2.24e-3 m².",
    limits: "Only the default-area path; override map behaviour is Law 1.",
  },
  owns: ["src/lib/resultsMath.ts"],
  histories: {
    arbitrary: fc.record({
      beams: fc.array(
        fc.record({
          n1: fc.integer({ min: 1, max: 20 }),
          n2: fc.integer({ min: 1, max: 20 }),
          section_id: fc.constantFrom("IPE 200", "HEA 200"),
          material_id: fc.constantFrom("S235JR"),
        }),
        { minLength: 1, maxLength: 5 },
      ),
    }),
    runs: 20,
    fixedSeeds: [1],
    fixed: [
      {
        name: "cal-default-area",
        history: { beams: [{ n1: 1, n2: 2, section_id: "IPE 200", material_id: "S235JR" }] },
      },
    ],
  },
  model: (plan: {
    beams: Array<{ n1: number; n2: number; section_id: string; material_id: string }>;
  }): number => {
    let total = 0;
    const nodes = new Map(
      plan.beams.flatMap((b) => [
        [b.n1, { x: b.n1 * 1.0, y: 0, z: 0 }],
        [b.n2, { x: b.n2 * 2.0, y: 0, z: 0 }],
      ]),
    );
    for (const beam of plan.beams) {
      const n1 = nodes.get(beam.n1);
      const n2 = nodes.get(beam.n2);
      if (n1 === undefined || n2 === undefined) continue;
      const length = Math.sqrt((n2.x - n1.x) ** 2 + (n2.y - n1.y) ** 2 + (n2.z - n1.z) ** 2);
      total += 7850 * 2.24e-3 * length;
    }
    return total;
  },
  driver: async (
    plan: { beams: Array<{ n1: number; n2: number; section_id: string; material_id: string }> },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const project: ProjectData = {
        version: 3,
        name: "oracle-mass-default",
        structure: {
          nodes: plan.beams.flatMap((b) => [
            { id: b.n1, x: b.n1 * 1.0, y: 0, z: 0 },
            { id: b.n2, x: b.n2 * 2.0, y: 0, z: 0 },
          ]),
          beams: plan.beams.map((b, i) => ({
            id: i + 1,
            n1: b.n1,
            n2: b.n2,
            section_id: b.section_id,
            material_id: b.material_id,
          })),
          supports: [],
          loads: [],
          sections: {},
          materials: { S235JR: { rho: 7850 } },
          load_cases: [],
          groups: [],
          levels: [],
          custom_sections: [],
          surfaces: [],
        },
      } as unknown as ProjectData;
      observe("mass", computeModelMassKg(project));
    } catch (e) {
      observe("mass", String(e));
    }
  },
  check: (
    plan: { beams: Array<{ n1: number; n2: number; section_id: string; material_id: string }> },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: number,
  ) =>
    differs(
      "mass",
      "mass-default-area",
      observations[0]?.value,
      expected,
      "default-area mass differs from 7850 * 2.24e-3 * L",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong default-area mass is rejected",
      law: "mass-default-area",
      history: { fixed: "cal-default-area" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "mass" ? { ...o, value: Number(o.value) + 999 } : o)),
    },
  ],
});
