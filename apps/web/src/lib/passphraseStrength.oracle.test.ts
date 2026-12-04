// apps/web/src/lib/passphraseStrength.oracle.test.ts — oracle for M18.21
// passphrase strength heuristic (pure, UI-free). Laws state the independent
// computation, generated histories drive it, driver runs production, check
// compares.
//
// The model never imports production (B4). Each law carries its own `owns`.

import { oracleProperty, pass, differs } from "@tanstack/oracles";
import * as fc from "fast-check";
import { passphraseStrengthBits, strengthBand } from "./passphraseStrength";

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — passphraseStrengthBits: deterministic entropy estimate
//
// Authority: apps/web/src/lib/passphraseStrength.ts:11-30 — bits = length ×
// log2(pool), where pool sums 26/26/10/33 for lowercase/uppercase/digits/
// symbols present; minus 6 for triple repeats (aaa) or 4+ ascending
// sequences (0123, qwer, etc.); floored at 0; rounded to integer.
//
// Limits: only printable ASCII-ish strings are in domain. Unicode beyond
// the four regex classes still counts length but adds no pool bits.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "passphraseStrength-bits-deterministic",
  law: {
    statement:
      "For every passphrase p, passphraseStrengthBits(p) returns length × log2(pool) − penalties, floored at 0 and rounded — pool sums character-class bits present; penalties subtract 6 for triple repeats or ascending sequences.",
    authority:
      "apps/web/src/lib/passphraseStrength.ts:11-30: pool += 26/26/10/33 per class present; bits = length * log2(max(pool,2)); bits -= 6 for /(.)\\1\\1/ or the ascending-sequence regex; return Math.max(0, Math.round(bits)).",
    limits:
      "Only the four regex character classes contribute pool bits. Unicode characters add length but no pool. Empty string returns 0.",
  },
  owns: ["src/lib/passphraseStrength.ts"],
  histories: {
    arbitrary: fc.string({ unit: "grapheme", maxLength: 60 }),
    runs: 30,
    fixedSeeds: [1, 2],
    fixed: [
      { name: "cal-empty", history: "" },
      { name: "cal-strong", history: "CorrectHorseBatteryStaple!" },
      { name: "cal-repeat", history: "aaaaaa" },
      { name: "cal-sequence", history: "password123456" },
    ],
  },
  model: (plan: string): number => {
    if (plan.length === 0) return 0;
    let pool = 0;
    if (/[a-z]/.test(plan)) pool += 26;
    if (/[A-Z]/.test(plan)) pool += 26;
    if (/[0-9]/.test(plan)) pool += 10;
    if (/[^a-zA-Z0-9]/.test(plan)) pool += 33;
    let bits = plan.length * Math.log2(Math.max(pool, 2));
    const repeats = /(.)\1\1/.test(plan) ? 6 : 0;
    const sequences = /(0123|1234|2345|3456|4567|5678|6789|abcd|bcde|cdef|qwer|asdf)/i.test(plan)
      ? 6
      : 0;
    bits -= repeats + sequences;
    return Math.max(0, Math.round(bits));
  },
  driver: async (
    plan: string,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      observe("bits", passphraseStrengthBits(plan));
    } catch (e) {
      observe("bits", String(e));
    }
  },
  check: (
    plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: number,
  ) =>
    differs(
      "bits",
      "bits-deterministic",
      observations[0]?.value,
      expected,
      "passphraseStrengthBits differs from independent entropy estimate",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong bits is rejected",
      law: "bits-deterministic",
      history: { fixed: "cal-empty" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "bits" ? { ...o, value: 999 } : o)),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — strengthBand: deterministic band boundaries
//
// Authority: apps/web/src/lib/passphraseStrength.ts:33-41 — empty (≤0),
// very-weak (<28), weak (<40), acceptable (<60), strong (≥60).
//
// Limits: only the five band labels are asserted; the exact bit values that
// produce them come from Law 1.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "passphraseStrength-band-boundaries",
  law: {
    statement:
      "For every bit value b, strengthBand(b) returns empty when b ≤ 0, very-weak when 0 < b < 28, weak when 28 ≤ b < 40, acceptable when 40 ≤ b < 60, strong when b ≥ 60.",
    authority:
      "apps/web/src/lib/passphraseStrength.ts:33-41: if (bits <= 0) return 'empty'; if (bits < 28) return 'very-weak'; if (bits < 40) return 'weak'; if (bits < 60) return 'acceptable'; return 'strong'.",
    limits:
      "Band boundaries only. NaN / Infinity inputs are out of domain (bits is always a finite integer from Law 1).",
  },
  owns: ["src/lib/passphraseStrength.ts"],
  histories: {
    arbitrary: fc.integer({ min: -10, max: 100 }),
    runs: 30,
    fixedSeeds: [1],
    fixed: [
      { name: "cal-empty", history: 0 },
      { name: "cal-very-weak", history: 27 },
      { name: "cal-weak", history: 28 },
      { name: "cal-acceptable", history: 40 },
      { name: "cal-strong", history: 60 },
    ],
  },
  model: (plan: number): "empty" | "very-weak" | "weak" | "acceptable" | "strong" => {
    if (plan <= 0) return "empty";
    if (plan < 28) return "very-weak";
    if (plan < 40) return "weak";
    if (plan < 60) return "acceptable";
    return "strong";
  },
  driver: async (
    plan: number,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      observe("band", strengthBand(plan));
    } catch (e) {
      observe("band", String(e));
    }
  },
  check: (
    plan: number,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: "empty" | "very-weak" | "weak" | "acceptable" | "strong",
  ) =>
    differs(
      "band",
      "band-boundaries",
      observations[0]?.value,
      expected,
      "strengthBand differs from independent band boundaries",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong band is rejected",
      law: "band-boundaries",
      history: { fixed: "cal-strong" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "band" ? { ...o, value: "empty" } : o)),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 3 — passphraseStrengthBits monotonic in length (same charset, no
// new penalties)
//
// Authority: apps/web/src/lib/passphraseStrength.ts:11-30 — adding a
// character that belongs to an already-present class increases length ×
// log2(pool) without adding new penalties, so bits should not decrease
// unless the new char creates a triple repeat or ascending sequence.
//
// Limits: only true when no new penalty is introduced. Appending a char
// that completes "aaa" or "0123" can decrease bits — those cases are
// excluded by checking the result string against the penalty regexes.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "passphraseStrength-bits-monotonic",
  law: {
    statement:
      "For every passphrase p and every appended character c that does not create a triple-repeat or ascending-sequence penalty in p+c, passphraseStrengthBits(p+c) ≥ passphraseStrengthBits(p) — adding entropy never lowers the score when no new penalty is introduced.",
    authority:
      "apps/web/src/lib/passphraseStrength.ts:11-30: bits = length * log2(pool) − penalties; pool is monotonic in charset coverage, length is monotonic, penalties only increase — so bits are monotonic when penalties don't newly appear.",
    limits:
      "Excludes appended chars that newly create /(.)\\1\\1/ or the ascending-sequence regex in p+c (those can lower bits by 6).",
  },
  owns: ["src/lib/passphraseStrength.ts"],
  histories: {
    arbitrary: fc.record({
      prefix: fc.string({ unit: "grapheme", maxLength: 50 }),
      appended: fc.string({ unit: "grapheme", maxLength: 5, minLength: 1 }),
    }),
    runs: 25,
    fixedSeeds: [1],
    fixed: [{ name: "cal-mono", history: { prefix: "Ab1!", appended: "X" } }],
  },
  model: (_plan: { prefix: string; appended: string }): boolean => true,
  driver: async (
    plan: { prefix: string; appended: string },
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      const before = passphraseStrengthBits(plan.prefix);
      const combined = plan.prefix + plan.appended;
      const hasNewPenalty =
        /(.)\1\1/.test(combined) ||
        /(0123|1234|2345|3456|4567|5678|6789|abcd|bcde|cdef|qwer|asdf)/i.test(combined);
      const after = passphraseStrengthBits(combined);
      observe("ok", !hasNewPenalty ? after >= before : true);
    } catch {
      observe("ok", false);
    }
  },
  check: (
    _plan: { prefix: string; appended: string },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: boolean,
  ) =>
    differs(
      "ok",
      "bits-monotonic",
      observations[0]?.value,
      expected,
      "bits decreased without a new penalty",
    ) ?? pass,
  calibrations: [
    {
      name: "false monotonic is rejected",
      law: "bits-monotonic",
      history: { fixed: "cal-mono" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "ok" ? { ...o, value: false } : o)),
    },
  ],
});
