import { describe, expect, it } from "vitest";
import { renderBetBody } from "./pdfBetChapters";
import type { ProjectData } from "@/state/projectStore";
import type { SolveReport } from "@/wasmBridge/workerClient";

/**
 * M22-audit R3: the BET *note de calcul* is a PURE RENDERER. These tests
 * pin the no-fabrication guarantees — an unknown material, a missing
 * combination or a missing deflection limit renders `—` (an explicit fault
 * indicator), never an invented S235 strength / 0 kN reaction / hardcoded
 * L/250 pass.
 */

const beam = (material_id: string): ProjectData["structure"]["beams"][number] => ({
  id: 1,
  n1: 1,
  n2: 2,
  section_id: "IPE 200",
  material_id,
  roll_angle_rad: 0,
  releases_start: [false, false, false, false, false, false],
  releases_end: [false, false, false, false, false, false],
  k_buckling_y: 1,
  k_buckling_z: 1,
});

const project = (material_id: string): ProjectData => ({
  version: 1,
  name: "R3 test",
  structure: {
    sections: {},
    materials: {},
    nodes: [
      { id: 1, x: 0, y: 0, z: 0 },
      { id: 2, x: 5, y: 0, z: 0 },
    ],
    beams: [beam(material_id)],
    supports: [
      {
        node_id: 1,
        locked_dofs: [true, true, true, true, true, true],
        spring_stiffness: [0, 0, 0, 0, 0, 0],
      },
      {
        node_id: 2,
        locked_dofs: [true, true, true, false, false, false],
        spring_stiffness: [0, 0, 0, 0, 0, 0],
      },
    ],
    loads: [],
    self_weight_enabled: false,
  },
});

const chapter = (id: string) => ({
  layout: { chapters: [{ id, enabled: true }] },
});

const noReport: SolveReport = {
  n_nodes: 2,
  n_beams: 1,
  cases: [],
  combinations: [],
  inactive_beam_ids: [],
  governing_envelopes: [],
  materials: [],
};

describe("pdfBetChapters R3 — no silent fabrication", () => {
  it("renders an unknown material grade as — (never S235)", () => {
    const html = renderBetBody(chapter("materiaux"), project("S999"), noReport);
    // The materiaux chapter must NOT fabricate S235 strengths for an
    // unknown designation.
    expect(html).not.toContain("235,0");
    expect(html).not.toContain("360,0");
    // fy / fu cells render the explicit fault indicator.
    expect(html).toContain("—");
  });

  it("renders the solver-resolved material strengths when present", () => {
    const report: SolveReport = {
      ...noReport,
      materials: [
        {
          designation: "S355",
          e: 210e9,
          g: 81e9,
          nu: 0.3,
          rho: 7850,
          fy: 355e6,
          fu: 510e6,
          alpha_t: 1.2e-5,
        },
      ],
    };
    const html = renderBetBody(chapter("materiaux"), project("S355"), report);
    // fy = 355 MPa, fu = 510 MPa — the real catalog values, rendered.
    expect(html).toContain("355.0");
    expect(html).toContain("510.0");
    // E = 210 000 MPa.
    expect(html).toContain("210000");
  });

  it("renders — for ELU/ELS reactions when the combination is missing", () => {
    // No ULS/SLS combination → the resultats chapter must NOT fabricate a
    // 0.00 kN resultant; it renders the — fault row.
    const html = renderBetBody(chapter("resultats"), project("S235JR"), noReport);
    expect(html).toContain("—");
    // A fabricated 0.00 kN reaction would appear as "0.00" in every cell —
    // the sum row for a missing combination is the — placeholder.
    const sumMatches = html.match(/>\s*Σ\s*</g) ?? [];
    expect(sumMatches.length).toBeGreaterThan(0);
  });

  it("reads ELU reactions directly from uls.reactions (no client recombination)", () => {
    const report: SolveReport = {
      ...noReport,
      cases: [],
      combinations: [
        {
          kind: "ULS",
          label: "1,35 G + 1,50 Q",
          multipliers: [
            ["G", 1.35],
            ["Q", 1.5],
          ],
          beams: [],
          reactions: [10_000, 0, 50_000, 0, 0, 0, 0, 0, 60_000, 0, 0, 0],
        },
      ],
      governing_envelopes: [],
      materials: [],
    };
    const html = renderBetBody(chapter("resultats"), project("S235JR"), report);
    // Node 1 (index 0): Rz = 50000 N = 50.00 kN — read directly from
    // uls.reactions[2], not recomputed from elementary cases.
    expect(html).toContain("50.00");
  });

  it("drives the SLS deflection limit from sls_deflection_limits (not L/250)", () => {
    // Beam length = 5 m → a hardcoded L/250 would be 5000/250 = 20.00 mm.
    // The solver-reported L/250 limit (sls_deflection_limits[1]) is set to
    // 0.025 m = 25.00 mm here, so the chapter must render 25.00 (the
    // solver value), proving it does NOT recompute len/250.
    const report: SolveReport = {
      ...noReport,
      combinations: [
        {
          kind: "ULS",
          label: "ULS",
          multipliers: [["G", 1.35]],
          beams: [
            {
              beam_id: 1,
              utilization: 0.5,
              governing_check: "Résistance",
              checks: [],
              class_index: 1,
              chi_y: null,
              chi_z: null,
              chi_lt: null,
              m_rd: 0,
              max_sigma_vm: 0,
              midspan_deflection: 0.01,
              n_pl_rd: 0,
              v_pl_rd: 0,
              m_cr: null,
              lambda_lt: null,
              length: 5,
              sls_deflection_limits: [0.05, 0.025, 0.016_666],
            },
          ],
          reactions: [],
        },
        {
          kind: "SLS",
          label: "SLS",
          multipliers: [["G", 1.0]],
          beams: [
            {
              beam_id: 1,
              utilization: 0,
              governing_check: "",
              checks: [],
              class_index: null,
              chi_y: null,
              chi_z: null,
              chi_lt: null,
              m_rd: 0,
              max_sigma_vm: 0,
              midspan_deflection: 0.01,
              n_pl_rd: 0,
              v_pl_rd: 0,
              m_cr: null,
              lambda_lt: null,
              length: 5,
              sls_deflection_limits: [0.05, 0.025, 0.016_666],
            },
          ],
          reactions: [],
        },
      ],
      governing_envelopes: [],
      materials: [],
    };
    const html = renderBetBody(chapter("verifications_elu_els"), project("S235JR"), report);
    // 0.025 m → 25.00 mm (the solver limit), NOT 20.00 (hardcoded L/250).
    expect(html).toContain("25.00");
    expect(html).not.toContain("20.00");
  });

  it("does not fabricate STRUCTURE VÉRIFIÉE when unsolved or when SLS fails", () => {
    const unsolvedHtml = renderBetBody(chapter("conclusions"), project("S235JR"), noReport);
    expect(unsolvedHtml).not.toContain("STRUCTURE VÉRIFIÉE");
    expect(unsolvedHtml).toContain("AUCUN CALCUL");
    expect(unsolvedHtml).toContain("η_max = —");

    const slsFailReport: SolveReport = {
      ...noReport,
      combinations: [
        {
          kind: "ULS",
          label: "ULS",
          multipliers: [["G", 1.35]],
          beams: [
            {
              beam_id: 1,
              utilization: 0.45,
              governing_check: "Résistance",
              checks: [],
              class_index: 1,
              chi_y: null,
              chi_z: null,
              chi_lt: null,
              m_rd: 50_000,
              max_sigma_vm: 100e6,
              midspan_deflection: 0.03,
              n_pl_rd: 100_000,
              v_pl_rd: 50_000,
              m_cr: null,
              lambda_lt: null,
              length: 5,
              sls_deflection_limits: [0.05, 0.02, 0.016],
            },
          ],
          reactions: [],
        },
        {
          kind: "SLS",
          label: "SLS",
          multipliers: [["G", 1.0]],
          beams: [
            {
              beam_id: 1,
              utilization: 0,
              governing_check: "",
              checks: [],
              class_index: null,
              chi_y: null,
              chi_z: null,
              chi_lt: null,
              m_rd: 0,
              max_sigma_vm: 0,
              midspan_deflection: 0.03,
              n_pl_rd: 0,
              v_pl_rd: 0,
              m_cr: null,
              lambda_lt: null,
              length: 5,
              sls_deflection_limits: [0.05, 0.02, 0.016],
            },
          ],
          reactions: [],
        },
      ],
    };
    const failHtml = renderBetBody(chapter("conclusions"), project("S235JR"), slsFailReport);
    expect(failHtml).not.toContain("STRUCTURE VÉRIFIÉE");
    expect(failHtml).toContain("NON VÉRIFIÉ");
  });
});
