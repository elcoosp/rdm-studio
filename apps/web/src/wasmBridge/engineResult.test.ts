import { describe, expect, it } from "vitest";
import * as v from "valibot";
import { isEngineFault, parseValidatedEngineJson, toEngineResult } from "./engineResult";

describe("engineResult discriminated transport guard", () => {
  it("identifies Fault objects cleanly", () => {
    expect(isEngineFault({ kind: "Fault", message: "Unknown section PRS 300" })).toBe(true);
    expect(isEngineFault({ a: 0.00285, mass_per_m: 22.4 })).toBe(false);
    expect(isEngineFault(null)).toBe(false);
  });

  it("narrows custom section Fault payloads without throwing", () => {
    const res = toEngineResult<{ a: number; mass_per_m: number }>(
      { kind: "Fault", message: "Section not in catalog" },
      (val): val is { a: number; mass_per_m: number } =>
        typeof val === "object" &&
        val !== null &&
        typeof (val as { a?: unknown }).a === "number" &&
        typeof (val as { mass_per_m?: unknown }).mass_per_m === "number",
    );
    expect(res.ok).toBe(false);
    if (!res.ok) {
      expect(res.fault.kind).toBe("Fault");
    }
  });

  it("validates JSON strings and rejects malformed composite defs via Valibot", () => {
    const ItemSchema = v.object({ kind: v.string(), depth: v.number() });
    const okRes = parseValidatedEngineJson('{"kind":"plate","depth":0.012}', ItemSchema);
    expect(okRes.ok).toBe(true);
    if (okRes.ok) {
      expect(okRes.data.depth).toBe(0.012);
    }

    const badRes = parseValidatedEngineJson('{"kind":"plate","depth":"bad"}', ItemSchema);
    expect(badRes.ok).toBe(false);
  });

  it("treats omitted Rust serde Option fields (undefined) identically to null", () => {
    const stripFootingResult: { punching?: { beta: number } | null } = JSON.parse("{}");
    expect(stripFootingResult.punching != null).toBe(false);
    expect(stripFootingResult.punching?.beta).toBeUndefined();
  });
});
