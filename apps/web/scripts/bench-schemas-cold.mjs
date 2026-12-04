/**
 * bench-schemas-cold.mjs — cold-start child (spawned by bench-schemas.mjs):
 * fresh-process import + schema construction + first parse of hall-200
 * against the full shared mirror set. Usage: node --import tsx
 * bench-schemas-cold.mjs <valibot|arktype>
 */
import { performance } from "node:perf_hooks";
import * as v from "valibot";
import { ProjectFileArk } from "./bench-mirrors.mjs";
import * as PL from "./bench-payloads.mjs";

const which = process.argv[2] ?? "valibot";
const t0 = performance.now();
let parse;
if (which === "valibot") {
  const P = await import("../src/schemas/project.schema.ts");
  parse = (i) => v.parse(P.ProjectFileSchema, i);
} else {
  parse = (i) => ProjectFileArk(i);
}
const t1 = performance.now();
const ok = parse(PL.hall200());
const t2 = performance.now();
const rejected =
  ok && typeof ok === "object" && ("success" in ok ? ok.success === false : false);
if (rejected) {
  console.error("COLD PARSE REJECTED — mirror or payload mismatch");
  process.exit(1);
}
console.log(
  JSON.stringify({
    importDefineMs: Number(t1 - t0).toFixed(1),
    firstParseMs: Number(t2 - t1).toFixed(1),
    totalMs: Number(t2 - t0).toFixed(1),
  }),
);
