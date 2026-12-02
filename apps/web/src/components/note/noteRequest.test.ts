import { describe, expect, it } from "vitest";
import {
  mergeCartouche,
  packsFromGraph,
  snapshotInputs,
  superposeReactions,
  type FirmProfileFields,
} from "./noteRequest";
import type { GraphDto, SolveReport } from "@/wasmBridge/workerClient";
import type { ProjectData } from "@/state/projectStore";

/**
 * M20 — unit tests of the BET note request assembly: the cartouche
 * prefill rule (M20.13), the engine-derived standards listing (M20.22),
 * the snapshot inputs (M20.14) and the reaction superposition (M20.24).
 * The engine itself is covered by the Rust + E2E gates.
 */

const project = (): ProjectData =>
  ({
    version: 2,
    name: "Halle de stockage",
    structure: {
      nodes: [
        { id: 1, x: 0, y: 0, z: 0 },
        { id: 2, x: 4, y: 0, z: 0 },
      ],
      beams: [{ id: 7, n1: 1, n2: 2, section_id: "IPE 200", material_id: "S235JR" }],
      supports: [{ node_id: 1 }],
      loads: [
        {
          case: "Permanent",
          kind: "Nodal",
          node_id: 2,
          forces: { fx: 0, fy: 0, fz: -10_000, mx: 0, my: 0, mz: 0 },
        },
        {
          case: "Variable",
          kind: "Uniform",
          beam_id: 7,
          q_start: 2_000,
          q_end: 3_000,
          direction: { x: 0, y: 0, z: -1 },
        },
      ],
      sections: {},
      materials: {},
      self_weight_enabled: false,
    },
  }) as unknown as ProjectData;

describe("mergeCartouche (M20.13 firm prefill)", () => {
  it("prefills empty note fields from the firm profile", () => {
    const firm: FirmProfileFields = {
      bet: "BET Structures & Métal",
      redacteur: "L. Martin",
      checkerName: "A. Diallo",
      reference: "BET-2026-0142-NA",
    };
    const merged = mergeCartouche(firm, {
      projet: "Halle de stockage",
      moa: "",
      moe: "",
      bet: "",
      redacteur: "",
      verificateur: "",
      indice: "B",
      date: "",
      reference: "",
      adresse: "",
    });
    expect(merged.bet).toBe("BET Structures & Métal");
    expect(merged.redacteur).toBe("L. Martin");
    expect(merged.verificateur).toBe("A. Diallo");
    expect(merged.reference).toBe("BET-2026-0142-NA");
    // Note-specific overrides win.
    expect(merged.projet).toBe("Halle de stockage");
    expect(merged.indice).toBe("B");
  });

  it("keeps a note field that overrides the firm profile", () => {
    const merged = mergeCartouche({ bet: "Firm BET" }, { ...blankCartouche(), bet: "Note BET" });
    expect(merged.bet).toBe("Note BET");
  });
});

function blankCartouche() {
  return {
    projet: "",
    moa: "",
    moe: "",
    bet: "",
    redacteur: "",
    verificateur: "",
    indice: "A",
    date: "",
    reference: "",
    adresse: "",
  };
}

describe("packsFromGraph (M20.22 standards chapter)", () => {
  it("dedupes engine SourceRefs and ORs the draft flags", () => {
    const graph: GraphDto = {
      nodes: {
        a: {
          kind: "clause",
          id: "a",
          reference: "EN 1993-1-1 §6.2",
          title: "Résistance",
          source: { pack: "EN 1993-1-1", version: "2005", draft: false },
        },
        b: {
          kind: "input",
          id: "b",
          key: "inputs/fy",
          label: "fy",
          value: 235e6,
          unit: "Pa",
          source: { pack: "EN 1993-1-1", version: "2005", draft: false },
        },
        c: {
          kind: "clause",
          id: "c",
          reference: "NF EN 1991-1-3/NA §5.2",
          title: "Neige",
          source: { pack: "NF EN 1991-1-3/NA", version: "NA 2014", draft: true },
        },
      },
      roots: ["a"],
      meta: { model_hash: "h", stamp: "s" },
    };
    const packs = packsFromGraph(graph);
    expect(packs).toHaveLength(2);
    expect(packs[0]?.pack).toBe("EN 1993-1-1");
    expect(packs[0]?.draft).toBe(false);
    expect(packs[1]?.draft).toBe(true);
  });
});

describe("snapshotInputs (M20.14 freeze)", () => {
  it("snapshots beam areas and load magnitudes under stable keys", () => {
    const inputs = snapshotInputs(project(), new Map([["IPE 200", 2.85e-3]]));
    expect(inputs["inputs/beam/7/a"]).toBeCloseTo(2.85e-3, 15);
    expect(inputs["inputs/load/0/fz"]).toBe(-10_000);
    expect(inputs["inputs/load/1/q_start"]).toBe(2_000);
    expect(inputs["inputs/load/1/q_end"]).toBe(3_000);
  });

  it("falls back to 0 for unknown sections (catalog miss)", () => {
    const inputs = snapshotInputs(project(), new Map());
    expect(inputs["inputs/beam/7/a"]).toBe(0);
  });
});

describe("superposeReactions (M20.24)", () => {
  const report = (): SolveReport =>
    ({
      n_nodes: 2,
      n_beams: 1,
      cases: [
        {
          code: "G",
          displacements: [],
          reactions: [1000, 0, 42_000, 0, 0, 0, 0, 0, 0, 0, 0, 0],
          beam_end_forces: [],
        },
        {
          code: "Q",
          displacements: [],
          reactions: [0, 0, 10_000, 0, 0, 0, 0, 0, 0, 0, 0, 0],
          beam_end_forces: [],
        },
      ],
      combinations: [],
      inactive_beam_ids: [],
    }) as unknown as SolveReport;

  it("superposes the engine multipliers per support", () => {
    const rows = superposeReactions(
      project(),
      report(),
      [
        ["G", 1.35],
        ["Q", 1.5],
      ],
      "ELU",
    );
    expect(rows).toHaveLength(1);
    expect(rows[0]?.key).toBe("N1/ELU");
    // 1.35 × 42 kN + 1.50 × 10 kN = 71.7 kN.
    expect(rows[0]?.values[2]).toBeCloseTo(71_700, 6);
  });

  it("returns no rows without a solve report", () => {
    expect(superposeReactions(project(), null, [["G", 1]], "ELU")).toHaveLength(0);
  });
});
