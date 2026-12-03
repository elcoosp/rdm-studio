import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const BANNED_CLAIMS = [
  "49 benchmarks",
  "49 built-in",
  "49 / 49",
  "49/49",
  "Solveur multi-cœurs",
  "Multi-core solver",
  "AES-256-GCM",
  "EN 1994-1-1",
  "6082-T6",
  "Eurocodes EN 1990–1999 complets",
];

describe("site i18n catalog freshness & claim hygiene", () => {
  for (const locale of ["fr", "en", "de", "es"]) {
    it(`has zero stale or inaccurate claims in ${locale}.ts`, () => {
      const compiled = readFileSync(resolve(__dirname, `locales/${locale}.ts`), "utf8");
      for (const banned of BANNED_CLAIMS) {
        expect(compiled).not.toContain(banned);
      }
    });
  }

  it("has zero French leakage in es.ts", () => {
    const es = readFileSync(resolve(__dirname, "locales/es.ts"), "utf8");
    expect(es).not.toContain("Un solveur 3D Timoshenko");
    expect(es).not.toContain("Un même modèle traverse");
    expect(es).not.toContain("Poutre mixte IPE 300");
  });
});
