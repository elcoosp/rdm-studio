// apps/web/src/lib/units.oracle.test.ts — oracle for M22-audit R4 display
// unit conversions (m→mm, N→kN, Pa→MPa, fixed-point formatting). Zero locale
// awareness here — "en-US" dot decimal is the contract; locale rendering lives
// at the component layer.
//
// The model never imports production (B4). Each law carries its own `owns`.

import { oracleProperty, pass, differs, type Verdict } from "@tanstack/oracles";
import * as fc from "fast-check";
import {
  formatFixed,
  formatKn,
  formatKnm,
  formatMm,
  formatMpa,
  formatRatio,
  mToMm,
  nToKn,
  paToMpa,
} from "./units";

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — unit conversions: mToMm = m*1000, nToKn = n/1000, paToMpa = pa*1e-6
//
// Authority: apps/web/src/lib/units.ts:16-30 — MM_PER_M = 1000, KN_PER_N =
// 1/1000, MPA_PER_PA = 1e-6; mToMm multiplies, nToKn divides by 1000,
// paToMpa multiplies by 1e-6.
//
// Limits: bare float multiplication — for very large values floating-point
// rounding is expected; the oracle tolerates 1e-9 relative difference.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "units-conversions",
  law: {
    statement:
      "For every finite value v: mToMm(v) = v×1000, nToKn(v) = v/1000, paToMpa(v) = v×1e-6 — SI-to-display unit conversions are exact scalar multiples.",
    authority:
      "apps/web/src/lib/units.ts:16-30: MM_PER_M = 1000, KN_PER_N = 1/1000, MPA_PER_PA = 1e-6; mToMm returns m * MM_PER_M, nToKn returns n * KN_PER_N, paToMpa returns pa * MPA_PER_PA.",
    limits:
      "Finite values only. Floating-point rounding is tolerated at 1e-9 relative difference for very large values.",
  },
  owns: ["src/lib/units.ts"],
  histories: {
    arbitrary: fc.record({
      m: fc.double({ min: -1e6, max: 1e6, noNaN: true }),
      n: fc.double({ min: -1e6, max: 1e6, noNaN: true }),
      pa: fc.double({ min: -1e6, max: 1e6, noNaN: true }),
    }),
    runs: 30,
    fixedSeeds: [1, 2],
    fixed: [
      { name: "cal-m", history: { m: 1.5, n: 5000, pa: 5e5 } },
      { name: "cal-zero", history: { m: 0, n: 0, pa: 0 } },
    ],
  },
  model: (plan: { m: number; n: number; pa: number }): { mm: number; kn: number; mpa: number } => ({
    mm: plan.m * 1000,
    kn: plan.n / 1000,
    mpa: plan.pa * 1e-6,
  }),
  driver: async (
    plan: { m: number; n: number; pa: number },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      observe("mm", mToMm(plan.m));
      observe("kn", nToKn(plan.n));
      observe("mpa", paToMpa(plan.pa));
    } catch (e) {
      observe("mm", String(e));
      observe("kn", String(e));
      observe("mpa", String(e));
    }
  },
  check: (
    plan: { m: number; n: number; pa: number },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: { mm: number; kn: number; mpa: number },
  ): Verdict => {
    const close = (a: unknown, b: number): boolean => {
      if (typeof a !== "number") return false;
      if (!Number.isFinite(a) || !Number.isFinite(b)) return a === b;
      const absDiff = Math.abs(a - b);
      const absMax = Math.max(Math.abs(a), Math.abs(b));
      return absDiff <= 1e-12 * Math.max(1, absMax);
    };
    const ok =
      close(observations[0]?.value, expected.mm) &&
      close(observations[1]?.value, expected.kn) &&
      close(observations[2]?.value, expected.mpa);
    return ok
      ? pass
      : (differs(
          "all",
          "units-conversions",
          observations,
          expected,
          "unit conversion differs from scalar multiple",
        ) ?? pass);
  },
  calibrations: [
    {
      name: "wrong mToMm is rejected",
      law: "units-conversions",
      history: { fixed: "cal-m" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "mm" ? { ...o, value: Number(o.value) + 999 } : o)),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — formatFixed: deterministic dot-decimal with given digits
//
// Authority: apps/web/src/lib/units.ts:64-66 — routes through formatNumber
// pinned to "en-US"; returns "—" for non-finite values (NaN / ±Infinity /
// null / undefined).
//
// Limits: the oracle only tests finite numbers; non-finite handling is
// covered by the existing units.test.ts. Digits default to 2.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "units-format-fixed",
  law: {
    statement:
      "For every finite value v and digit count d, formatFixed(v, d) returns v rounded to d decimal places with a dot decimal separator and no thousands grouping.",
    authority:
      "apps/web/src/lib/units.ts:64-66: formatFixed returns formatNumber(value, digits, 'en-US') — deterministic dot decimal, grouping disabled by the en-US pin at the formatNumber layer.",
    limits: "Finite values only. Non-finite inputs return '—' (covered by units.test.ts).",
  },
  owns: ["src/lib/units.ts"],
  histories: {
    arbitrary: fc.record({
      value: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
      digits: fc.integer({ min: 0, max: 6 }),
    }),
    runs: 30,
    fixedSeeds: [1],
    fixed: [{ name: "cal-fixed", history: { value: 3.14159, digits: 2 } }],
  },
  model: (plan: { value: number; digits: number }): string => {
    const str = plan.value.toFixed(plan.digits);
    return plan.value < 0 && str === "0"
      ? "-0" + (plan.digits > 0 ? "." + "0".repeat(plan.digits) : "")
      : str;
  },
  driver: async (
    plan: { value: number; digits: number },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      observe("result", formatFixed(plan.value, plan.digits));
    } catch (e) {
      observe("result", String(e));
    }
  },
  check: (
    plan: { value: number; digits: number },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: string,
  ) =>
    differs(
      "result",
      "format-fixed",
      observations[0]?.value,
      expected,
      "formatFixed differs from independent toFixed formatting",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong formatFixed is rejected",
      law: "format-fixed",
      history: { fixed: "cal-fixed" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) =>
          o.checkpoint === "result" ? { ...o, value: "CORRUPTED:" + String(o.value) } : o,
        ),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 3 — formatting functions carry the correct unit suffix
//
// Authority: apps/web/src/lib/units.ts:33-55 — formatMm appends " mm",
// formatKn appends " kN", formatKnm appends " kN·m", formatMpa appends " MPa",
// formatRatio returns the bare number with no suffix.
//
// Limits: suffix strings are exact (including the middle dot in kN·m).
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "units-format-suffixes",
  law: {
    statement:
      "For every finite value v: formatMm(v) ends with ' mm', formatKn(v) ends with ' kN', formatKnm(v) ends with ' kN·m', formatMpa(v) ends with ' MPa', formatRatio(v) has no unit suffix.",
    authority:
      "apps/web/src/lib/units.ts:33-55: each formatter prefixes formatNumber(convertedValue, digits, 'en-US') and appends its unit suffix — ' mm', ' kN', ' kN·m', ' MPa'; formatRatio returns formatNumber(ratio, 2, 'en-US') with no suffix.",
    limits:
      "Finite values only. The numeric part follows Law 2 (formatFixed-equivalent); this law asserts only the suffix.",
  },
  owns: ["src/lib/units.ts"],
  histories: {
    arbitrary: fc.record({
      value: fc.float({ min: -1e6, max: 1e6, noNaN: true }),
    }),
    runs: 20,
    fixedSeeds: [1],
    fixed: [{ name: "cal-suffix", history: { value: 42.5 } }],
  },
  model: (_plan: {
    value: number;
  }): { mm: string; kn: string; knm: string; mpa: string; ratio: string } => ({
    mm: " mm",
    kn: " kN",
    knm: " kN·m",
    mpa: " MPa",
    ratio: "",
  }),
  driver: async (
    plan: { value: number },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      observe("mm", formatMm(plan.value));
      observe("kn", formatKn(plan.value));
      observe("knm", formatKnm(plan.value));
      observe("mpa", formatMpa(plan.value));
      observe("ratio", formatRatio(plan.value));
    } catch (e) {
      observe("mm", String(e));
      observe("kn", String(e));
      observe("knm", String(e));
      observe("mpa", String(e));
      observe("ratio", String(e));
    }
  },
  check: (
    _plan: { value: number },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: { mm: string; kn: string; knm: string; mpa: string; ratio: string },
  ): typeof pass => {
    const mm = String(observations[0]?.value);
    const kn = String(observations[1]?.value);
    const knm = String(observations[2]?.value);
    const mpa = String(observations[3]?.value);
    const ratio = String(observations[4]?.value);
    const ok =
      mm.endsWith(expected.mm) &&
      kn.endsWith(expected.kn) &&
      knm.endsWith(expected.knm) &&
      mpa.endsWith(expected.mpa) &&
      !ratio.endsWith(" mm") &&
      !ratio.endsWith(" kN") &&
      !ratio.endsWith(" kN·m") &&
      !ratio.endsWith(" MPa");
    return ok
      ? pass
      : (differs("all", "units-format-suffixes", observations, expected, "unit suffix mismatch") ??
          pass);
  },
  calibrations: [
    {
      name: "wrong suffix is rejected",
      law: "units-format-suffixes",
      history: { fixed: "cal-suffix" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "mm" ? { ...o, value: String(o.value) + " WRONG" } : o)),
    },
  ],
});
