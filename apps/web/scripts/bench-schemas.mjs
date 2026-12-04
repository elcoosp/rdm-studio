/**
 * bench-schemas.mjs — Valibot 1.5.0 vs ArkType 3.0.3 on the REAL production
 * schemas and payloads (Session 50, AGENTS.md direct-to-green).
 *
 * Runs three phases:
 *   1. EQUIVALENCE — every payload goes through the real Valibot schema and
 *      the exact-semantics ArkType 3 mirror; accept/reject and (normalized)
 *      output must agree, otherwise the run FAILS with the mismatch list.
 *   2. THROUGHPUT — ops/sec + p50/p99 latency on valid AND invalid payloads
 *      for: ProjectFile/PersistedEnvelope (.rdm import), the four `_studio`
 *      search-param schemas (URL-first fallback behavior), the WASM bridge
 *      DTOs and the beta-telemetry strict body.
 *   3. COLD START — fresh child process per library: import + schema
 *      construction + first parse of the 200-member hall.
 *
 * Usage: pnpm --filter web run bench:schemas [-- --json out/bench.json]
 */
import { performance } from "node:perf_hooks";
import { spawnSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, resolve } from "node:path";
import * as v from "valibot";
import * as pkg from "arktype";
import * as P from "../src/schemas/project.schema";
import * as S from "../src/schemas/searchParams.schema";
import { GraphDtoSchema, G9ViolationSchema } from "../src/wasmBridge/wasmBoundary";
import { HandleSummarySchema } from "../src/wasmBridge/endpointMap";
import * as PL from "./bench-payloads.mjs";
const BetaTelemetryBodyValibot = v.strictObject({
  session_id: v.string(),
  app_version: v.string(),
  user_agent_short: v.string(),
  events: v.array(
    v.strictObject({
      ts: v.number(),
      kind: v.string(),
      props: v.optional(v.record(v.string(), v.unknown())),
    }),
  ),
  rdmrec_base64: v.optional(v.string()),
  utm_source: v.optional(v.pipe(v.string(), v.maxLength(128))),
  utm_campaign: v.optional(v.pipe(v.string(), v.maxLength(128))),
  feedback: v.optional(
    v.strictObject({
      id: v.string(),
      category: v.string(),
      comment: v.string(),
      include_model: v.boolean(),
    }),
  ),
});

import {
  ProjectFileArk,
  PersistedEnvelopeArk,
  StudioBaseSearchArk,
  GeometryFullSearchArk,
  LoadsFullSearchArk,
  ResultsFullSearchArk,
  arkSearchParse,
  GraphDtoArk,
  G9ArrayArk,
  HandleSummaryArk,
  BetaTelemetryBodyArk,
} from "./bench-mirrors.mjs";
const HERE = dirname(fileURLToPath(import.meta.url));

/* ------------------------------------------------------------------ */
/* ArkType 3 mirrors — exact semantic ports of the Valibot schemas.    */
/* (syntax verified empirically against arktype@3.0.3)                 */
/* ------------------------------------------------------------------ */

/* ------------------------------------------------------------------ */
/* Case definitions: [label, valibotParse, arktypeParse, payload gen]  */
/* ------------------------------------------------------------------ */

const vp = (schema) => (input) => v.safeParse(schema, input);
const projectCases = () => [
  [
    "project/portal-frame valid",
    vp(P.ProjectFileSchema),
    (i) => ProjectFileArk(i),
    () => PL.smallPortalFrame(),
  ],
  ["project/hall-200 valid", vp(P.ProjectFileSchema), (i) => ProjectFileArk(i), () => PL.hall200()],
  [
    "envelope/hall-200 valid",
    vp(P.PersistedEnvelopeSchema),
    (i) => PersistedEnvelopeArk(i),
    () => PL.persistedEnvelope(PL.hall200()),
  ],
  [
    "project/invalid (10 payloads)",
    vp(P.ProjectFileSchema),
    (i) => ProjectFileArk(i),
    () => PL.invalidProjects(),
  ],
  [
    "envelope/invalid (3 payloads)",
    vp(P.PersistedEnvelopeSchema),
    (i) => PersistedEnvelopeArk(i),
    () => PL.invalidEnvelopes(),
  ],
];
const searchCases = () => [
  [
    "search/base valid",
    vp(S.StudioBaseSearchSchema),
    (i) => arkSearchParse(StudioBaseSearchArk, i),
    () => PL.searchPayloads().baseValid,
  ],
  [
    "search/base invalid→fallback",
    vp(S.StudioBaseSearchSchema),
    (i) => arkSearchParse(StudioBaseSearchArk, i),
    () => PL.searchPayloads().baseInvalid,
  ],
  [
    "search/geometry-full valid",
    vp(S.GeometryFullSearchSchema),
    (i) => arkSearchParse(GeometryFullSearchArk, i),
    () => PL.searchPayloads().geometryValid,
  ],
  [
    "search/geometry-full invalid",
    vp(S.GeometryFullSearchSchema),
    (i) => arkSearchParse(GeometryFullSearchArk, i),
    () => PL.searchPayloads().geometryInvalid,
  ],
  [
    "search/loads-full valid",
    vp(S.LoadsFullSearchSchema),
    (i) => arkSearchParse(LoadsFullSearchArk, i),
    () => PL.searchPayloads().loadsValid,
  ],
  [
    "search/loads-full invalid",
    vp(S.LoadsFullSearchSchema),
    (i) => arkSearchParse(LoadsFullSearchArk, i),
    () => PL.searchPayloads().loadsInvalid,
  ],
  [
    "search/results-full valid",
    vp(S.ResultsFullSearchSchema),
    (i) => arkSearchParse(ResultsFullSearchArk, i),
    () => PL.searchPayloads().resultsValid,
  ],
  [
    "search/results-full invalid",
    vp(S.ResultsFullSearchSchema),
    (i) => arkSearchParse(ResultsFullSearchArk, i),
    () => PL.searchPayloads().resultsInvalid,
  ],
];
const dtoCases = () => [
  [
    "dto/trace-graph (40 nodes)",
    vp(GraphDtoSchema),
    (i) => GraphDtoArk(i),
    () => PL.traceGraphDto(),
  ],
  [
    "dto/g9-violations (25 rows)",
    vp(v.array(G9ViolationSchema)),
    (i) => G9ArrayArk(i),
    () => PL.g9Violations(),
  ],
  [
    "dto/handle-summary",
    vp(HandleSummarySchema),
    (i) => HandleSummaryArk(i),
    () => ({
      n_nodes: 130,
      n_beams: 200,
      n_surfaces: 4,
      n_loads: 200,
      n_supports: 30,
      n_hinges: 0,
      next_node_id: 131,
      next_beam_id: 201,
      next_load_id: 201,
      model_hash: "deadbeef01",
    }),
  ],
  [
    "dto/invalid (5 payloads)",
    vp(v.array(G9ViolationSchema)),
    (i) => G9ArrayArk(i),
    () => PL.invalidDtos(),
  ],
];
const telemetryCases = () => [
  [
    "telemetry/valid (200 events)",
    vp(BetaTelemetryBodyValibot),
    (i) => BetaTelemetryBodyArk(i),
    () => PL.telemetryBody(),
  ],
  [
    "telemetry/invalid (5 bodies)",
    vp(BetaTelemetryBodyValibot),
    (i) => BetaTelemetryBodyArk(i),
    () => PL.invalidTelemetryBodies(),
  ],
];

const allCases = () => [...projectCases(), ...searchCases(), ...dtoCases(), ...telemetryCases()];

/* ------------------------------------------------------------------ */
/* Phase 1: equivalence                                                */
/* ------------------------------------------------------------------ */

const normalize = (out) => (out === undefined ? undefined : JSON.parse(JSON.stringify(out)));

function valibotOut(result) {
  return result.success ? normalize(result.output) : "REJECT";
}
function arkOut(out) {
  if (out instanceof pkg.ArkErrors) {
    const first = [...out]
      .slice(0, 3)
      .map((e) => `${e.path?.join(".")} ${String(e.problem ?? e.message).slice(0, 160)}`);
    return { REJECT: first };
  }
  return normalize(out);
}

function runEquivalence() {
  const mismatches = [];
  let checked = 0;
  for (const [label, vParse, aParse, make] of allCases()) {
    const payloads = Array.isArray(make()) ? make() : [make()];
    for (const payload of payloads) {
      checked += 1;
      const vOut = valibotOut(vParse(payload));
      const aOut = arkOut(aParse(JSON.parse(JSON.stringify(payload))));
      const aIsReject = aOut && typeof aOut === "object" && "REJECT" in aOut;
      const vIsReject = vOut === "REJECT";
      const same =
        vIsReject === aIsReject && (vIsReject || JSON.stringify(vOut) === JSON.stringify(aOut));
      if (!same) {
        mismatches.push({
          label,
          payloadKeys: Object.keys(payload).join(","),
          arkReject: aIsReject ? aOut.REJECT : undefined,
          vReject: vIsReject,
          vOutLen: vIsReject ? 0 : JSON.stringify(vOut)?.length,
          aOutLen: aIsReject ? 0 : JSON.stringify(aOut)?.length,
        });
      }
    }
  }
  return { checked, mismatches };
}

/* ------------------------------------------------------------------ */
/* Phase 2: throughput                                                 */
/* ------------------------------------------------------------------ */

function percentile(sorted, p) {
  const idx = Math.min(sorted.length - 1, Math.max(0, Math.ceil((p / 100) * sorted.length) - 1));
  return sorted[idx];
}

function benchOnce(label, parse, make, { warmupMs = 120, runMs = 350, batchMax = 100 } = {}) {
  const payloads = Array.isArray(make()) ? make() : [make()];
  const isMulti = Array.isArray(make());
  const pick = (i) => (isMulti ? payloads[i % payloads.length] : payloads[0]);
  // warmup (single ops)
  const wStart = performance.now();
  let wi = 0;
  while (performance.now() - wStart < warmupMs) {
    parse(pick(wi));
    wi += 1;
  }
  // choose a batch size so one sample is >= ~40µs (performance.now granularity)
  let batch = 1;
  {
    const t0 = performance.now();
    for (let i = 0; i < 50; i++) parse(pick(i));
    const perOp = (performance.now() - t0) / 50;
    if (perOp < 0.04) batch = Math.min(batchMax, Math.ceil(0.04 / Math.max(perOp, 0.0005)));
  }
  const samples = [];
  const start = performance.now();
  let i = 0;
  let ops = 0;
  while (true) {
    const t0 = performance.now();
    for (let k = 0; k < batch; k++) parse(pick(i + k));
    const dt = performance.now() - t0;
    samples.push(dt / batch);
    i += batch;
    ops += batch;
    if (performance.now() - start >= runMs) break;
  }
  const total = performance.now() - start;
  const sorted = [...samples].sort((a, b) => a - b);
  return {
    label,
    opsPerSec: Math.round((ops / total) * 1000),
    p50us: Number(percentile(sorted, 50).toFixed(2)),
    p99us: Number(percentile(sorted, 99).toFixed(2)),
    meanUs: Number((total / ops).toFixed(2)),
    iters: ops,
    batch,
  };
}

/* ------------------------------------------------------------------ */
/* Phase 3: cold start (fresh child process per library)               */
/* ------------------------------------------------------------------ */

function coldStart() {
  const runs = { valibot: [], arktype: [] };
  for (let i = 0; i < 4; i++) {
    for (const lib of Object.keys(runs)) {
      const wStart = performance.now();
      const res = spawnSync(
        process.execPath,
        ["--import", "tsx", resolve(HERE, "bench-schemas-cold.mjs"), lib],
        {
          cwd: resolve(HERE),
          encoding: "utf8",
          timeout: 60_000,
        },
      );
      const wallMs = performance.now() - wStart;
      const line = (res.stdout ?? "").trim().split("\n").pop();
      try {
        runs[lib].push({ ...JSON.parse(line), wallMs: Number(wallMs.toFixed(1)) });
      } catch {
        runs[lib].push({
          importDefineMs: -1,
          firstParseMs: -1,
          totalMs: -1,
          error: (res.stderr ?? "").slice(0, 200),
        });
      }
    }
  }
  const summarize = (list) => {
    const walls = list.map((r) => Number(r.wallMs)).sort((a, b) => a - b);
    return {
      wallMinMs: walls[0],
      wallMedianMs: walls[Math.floor(walls.length / 2)],
      firstParseMedianMs: list.map((r) => Number(r.firstParseMs)).sort((a, b) => a - b)[2],
    };
  };
  return { valibot: summarize(runs.valibot), arktype: summarize(runs.arktype) };
}

/* ------------------------------------------------------------------ */

function fmt(n) {
  return n.toLocaleString("en-US");
}

async function main() {
  console.log("=== PHASE 1: semantic equivalence (valibot 1.5.0 vs arktype 3.0.3) ===");
  const eq = runEquivalence();
  if (eq.mismatches.length > 0) {
    console.error(`EQUIVALENCE FAILURES: ${eq.mismatches.length}/${eq.checked}`);
    for (const m of eq.mismatches.slice(0, 10)) console.error(JSON.stringify(m, null, 2));
    process.exitCode = 1;
    return;
  }
  console.log(`✓ ${eq.checked} payload comparisons agree (accept/reject + normalized output)`);

  console.log("\n=== PHASE 2: throughput (valid + invalid payloads) ===");
  const header = ["case", "library", "ops/sec", "p50 (µs)", "p99 (µs)", "mean (µs)", "iters"];
  const rows = [];
  for (const [label, vParse, aParse, make] of allCases()) {
    const payloadDesc = make();
    const n = Array.isArray(payloadDesc) ? payloadDesc.length : 1;
    const bv = benchOnce(label, vParse, make);
    const ba = benchOnce(label, aParse, make);
    rows.push([`${label} (${n} payload${n > 1 ? "s" : ""})`, "valibot 1.5.0", bv, "valibot"]);
    rows.push([label, "arktype 3.0.3", ba, "arktype"]);
  }
  console.log(`| ${header.join(" | ")} |`);
  console.log(`|${header.map(() => "---").join("|")}|`);
  for (const [label, lib, r] of rows) {
    console.log(
      `| ${label} | ${lib} | ${fmt(r.opsPerSec)} | ${r.p50us} | ${r.p99us} | ${r.meanUs} | ${r.iters} |`,
    );
  }

  console.log(
    "\n=== PHASE 3: cold start (fresh process: import + define + first parse of hall-200) ===",
  );
  const cold = coldStart();
  console.log(
    "| library | process wall (median of 4, incl. node boot + imports + define + first parse) | schema define→first parse (median) |",
  );
  console.log("|---|---|---|");
  console.log(
    `| valibot 1.5.0 | ${cold.valibot.wallMedianMs} ms | ${cold.valibot.firstParseMedianMs} ms |`,
  );
  console.log(
    `| arktype 3.0.3 | ${cold.arktype.wallMedianMs} ms | ${cold.arktype.firstParseMedianMs} ms |`,
  );

  if (process.argv.includes("--json")) {
    const outPath = resolve(HERE, "../../out/bench-schemas.json");
    mkdirSync(dirname(outPath), { recursive: true });
    writeFileSync(
      outPath,
      JSON.stringify(
        {
          date: new Date().toISOString(),
          equivalence: { checked: eq.checked, mismatches: eq.mismatches.length },
          rows: rows.map(([label, lib, r]) => ({ label, library: lib, ...r })),
          cold,
        },
        null,
        2,
      ),
    );
    console.log(`\nJSON results → ${outPath}`);
  }
}

main().catch((err) => {
  console.error(err);
  process.exitCode = 1;
});
