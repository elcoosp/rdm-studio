/**
 * bench-bundle.mjs — production bundle size of the validation layer:
 * builds two isolated Vite lib bundles (minified ES) — one importing the REAL
 * production Valibot schemas (project + searchParams + wasmBridge +
 * endpointMap), one importing the exact-semantics ArkType 3 mirrors — and
 * reports minified + gzipped sizes from the actual build output.
 *
 * Usage: node --import tsx scripts/bench-bundle.mjs
 */
import { build } from "vite";
import { gzipSync } from "node:zlib";
import { mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const HERE = dirname(fileURLToPath(import.meta.url));
const WORK = resolve(HERE, "bench-bundle");

const entryValibot = /* ts */ `
import * as P from "../../src/schemas/project.schema";
import * as S from "../../src/schemas/searchParams.schema";
import { TraceNodeSchema, GraphDtoSchema, G9ViolationSchema } from "../../src/wasmBridge/wasmBoundary";
import { HandleSummarySchema, HandleStatsSchema, ReproStampSchema } from "../../src/wasmBridge/endpointMap";

// Retain every production validation surface (the same schemas the app parses
// .rdm files, URL search params, WASM DTOs with).
export default [
  P.ProjectFileSchema, P.PersistedEnvelopeSchema, P.StructureSchema, P.SurfaceSchema,
  P.SurfaceLoadSchema, P.SettingsSchema, P.LoadCaseDefSchema, P.GroupSchema, P.LevelSchema,
  S.StudioBaseSearchSchema, S.GeometryFullSearchSchema, S.LoadsFullSearchSchema,
  S.ResultsFullSearchSchema, S.TemplateSlug, TraceNodeSchema, GraphDtoSchema,
  G9ViolationSchema, HandleSummarySchema, HandleStatsSchema, ReproStampSchema,
];
`;

const entryArktype = /* ts */ `
import {
  ProjectFileArk, PersistedEnvelopeArk, StructureArk, LoadArk,
  StudioBaseSearchArk, GeometryFullSearchArk, LoadsFullSearchArk, ResultsFullSearchArk,
  GraphDtoArk, G9ArrayArk, HandleSummaryArk, BetaTelemetryBodyArk,
} from "../bench-mirrors.mjs";

// The same validation surface, expressed with the ArkType 3 mirrors.
export default [
  ProjectFileArk, PersistedEnvelopeArk, StructureArk, LoadArk,
  StudioBaseSearchArk, GeometryFullSearchArk, LoadsFullSearchArk, ResultsFullSearchArk,
  GraphDtoArk, G9ArrayArk, HandleSummaryArk, BetaTelemetryBodyArk,
];
`;

async function buildOne(name, entryTs) {
  const dir = WORK;
  mkdirSync(dir, { recursive: true });
  const entryPath = join(dir, `entry-${name}.ts`);
  writeFileSync(entryPath, entryTs);
  const outDir = join(WORK, `dist-${name}`);
  rmSync(outDir, { recursive: true, force: true });
  await build({
    root: resolve(HERE, ".."),
    configFile: false,
    logLevel: "error",
    build: {
      lib: { entry: entryPath, formats: ["es"], fileName: `bundle-${name}` },
      outDir,
      emptyOutDir: true,
      minify: true,
    },
  });
  const files = readdirSync(outDir).filter((f) => f.endsWith(".js"));
  let minified = 0;
  let gzipped = 0;
  const parts = [];
  for (const f of files) {
    const bytes = readFileSync(join(outDir, f));
    const gz = gzipSync(bytes, { level: 9 });
    minified += bytes.length;
    gzipped += gz.length;
    parts.push({ file: f, minified: bytes.length, gzipped: gz.length });
  }
  return { name, minified, gzipped, parts };
}

function fmt(n) {
  return `${(n / 1024).toFixed(1)} KiB (${n.toLocaleString("en-US")} bytes)`;
}

const results = [];
for (const [name, entry] of [
  ["valibot", entryValibot],
  ["arktype", entryArktype],
]) {
  results.push(await buildOne(name, entry));
}
console.log("=== PHASE 4: production bundle size (minified ES, actual Vite build output) ===");
console.log("| validation layer | minified | gzipped (level 9) |");
console.log("|---|---|---|");
for (const r of results) {
  console.log(
    `| ${r.name === "valibot" ? "valibot 1.5.0 (real schemas)" : "arktype 3.0.3 (mirrors)"} | ${fmt(r.minified)} | ${fmt(r.gzipped)} |`,
  );
}
const v = results[0];
const a = results[1];
console.log(
  `\nDelta: arktype ${(((a.gzipped - v.gzipped) / v.gzipped) * 100).toFixed(1)}% gzip vs valibot (${(a.gzipped - v.gzipped).toLocaleString("en-US")} bytes)`,
);
for (const r of results) console.log(r.name, "chunks:", JSON.stringify(r.parts));
mkdirSync(resolve(HERE, "../../out"), { recursive: true });
writeFileSync(resolve(HERE, "../../out/bench-bundle.json"), JSON.stringify(results, null, 2));
