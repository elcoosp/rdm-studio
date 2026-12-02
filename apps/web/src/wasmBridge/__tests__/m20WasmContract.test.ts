import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { beforeAll, describe, expect, it } from "vitest";
import init, {
  note_g9_audit,
  note_generate_docx,
  note_generate_pdf,
  solve,
  trace_graph_json,
} from "../../wasm-pkg/rdm_wasm.js";
import {
  detachWasmBytes,
  isG9ViolationArray,
  isGraphDto,
  normalizeNoteRequestJson,
  parseWasmJson,
} from "../wasmBoundary";

let canonicalProjectJson = "";

beforeAll(async () => {
  const wasmPath = resolve(__dirname, "../../wasm-pkg/rdm_wasm_bg.wasm");
  await init({ module_or_path: readFileSync(wasmPath) });
  const fixturePath = resolve(__dirname, "../../../../../fuzz/corpus/rdm_project/seed_portal.rdm");
  canonicalProjectJson = readFileSync(fixturePath, "utf8");
});

describe("M20 WASM boundary contract", () => {
  it("parses trace_graph_json into a valid GraphDto", () => {
    const graph = parseWasmJson(
      trace_graph_json(canonicalProjectJson),
      isGraphDto,
      "trace_graph_json",
    );
    expect(Object.keys(graph.nodes).length).toBeGreaterThan(0);
    expect(graph.roots.length).toBeGreaterThan(0);
  });

  it("renders valid DOCX & PDF bytes and keeps WASM memory intact after detachWasmBytes", () => {
    const requestJson = normalizeNoteRequestJson(
      JSON.stringify({
        project: canonicalProjectJson,
        locale: "fr",
        indice: "A",
        cartouche: {
          projet: "Contrat M20",
          moa: "",
          moe: "",
          bet: "BET",
          redacteur: "Ing",
          verificateur: "Verif",
          indice: "A",
          date: "2026-12-02",
          reference: "BET-2026-0001-A",
          adresse: "",
        },
        layout: { chapters: [] },
        annex_full: false,
        packs: [],
        reactions: {},
        mass_kg: 134.4,
        free_texts: {},
        figures: [],
      }),
      (p) => JSON.stringify(p),
    );

    const g9 = parseWasmJson(note_g9_audit(requestJson), isG9ViolationArray, "note_g9_audit");
    expect(Array.isArray(g9)).toBe(true);

    const docx = detachWasmBytes(note_generate_docx(requestJson));
    expect(docx[0]).toBe(0x50);
    expect(docx[1]).toBe(0x4b);

    const pdf = detachWasmBytes(note_generate_pdf(requestJson));
    expect(new TextDecoder().decode(pdf.slice(0, 5))).toBe("%PDF-");

    // Invariant: WASM linear memory must remain un-detached after byte exports.
    expect(solve(canonicalProjectJson)).toBeTruthy();
  });
});
