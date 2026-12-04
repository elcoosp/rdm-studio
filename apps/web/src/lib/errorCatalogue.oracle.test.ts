// apps/web/src/lib/errorCatalogue.oracle.test.ts — oracle for M17.19 web error
// catalogue lookups. Laws state the independent computation; generated
// histories drive it; driver runs production; check compares.
//
// The model never imports production (B4). Each law carries its own `owns`.

import { oracleProperty, pass, differs } from "@tanstack/oracles";
import * as fc from "fast-check";
import {
  ERROR_GUIDES,
  guideForFault,
  guideForKind,
  guideText,
  type ErrorGuide,
} from "./errorCatalogue";

const KINDS = ERROR_GUIDES.map((g) => g.kind);

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — guideForKind: known kinds return their own guide; unknown → undefined
//
// Authority: apps/web/src/lib/errorCatalogue.ts:106-108 — BY_KIND map lookup.
// Limits: unknown kinds (future engine kinds not yet mapped) return undefined.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "errorCatalogue-guide-for-kind",
  law: {
    statement:
      "For every known kind k, guideForKind(k) returns a guide whose .kind === k; for every unknown kind it returns undefined — no false positives, no false negatives.",
    authority:
      "apps/web/src/lib/errorCatalogue.ts:101-108: BY_KIND is built from ERROR_GUIDES; guideForKind does BY_KIND.get(kind).",
    limits:
      "Only the 8 committed kinds are in domain; arbitrary strings test the undefined branch.",
  },
  owns: ["src/lib/errorCatalogue.ts"],
  histories: {
    arbitrary: fc.oneof(
      fc.constantFrom(...KINDS),
      fc.string({ unit: "grapheme", maxLength: 40 }).filter((s) => !KINDS.includes(s)),
    ),
    runs: 40,
    fixedSeeds: [1],
    fixed: [{ name: "cal-known", history: "invalid_model" }],
  },
  model: (plan: string): ErrorGuide | undefined =>
    KINDS.includes(plan) ? ERROR_GUIDES.find((g) => g.kind === plan) : undefined,
  driver: async (plan: string, observe: (checkpoint: string, value: unknown) => void) => {
    observe("guide", guideForKind(plan));
  },
  check: (
    plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: ErrorGuide | undefined,
  ) =>
    differs(
      "guide",
      "guide-for-kind",
      observations[0]?.value,
      expected,
      "guideForKind returned a different guide or non-undefined for unknown kind",
    ) ?? pass,
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — guideForFault: always returns a guide; unknown kinds fall back to internal
//
// Authority: apps/web/src/lib/errorCatalogue.ts:114-116 — BY_KIND.get(kind)
// ?? internal-with-kind-override. Never undefined.
// Limits: the internal guide's title/action are used verbatim; only .kind is overridden.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "errorCatalogue-guide-for-fault-never-undefined",
  law: {
    statement:
      "For every kind string, guideForFault(kind, locale) returns a defined ErrorGuide — never undefined — even for kinds the engine does not yet know (falls back to the internal guide with the requested kind).",
    authority:
      "apps/web/src/lib/errorCatalogue.ts:114-116: BY_KIND.get(kind) ?? ({ ...BY_KIND.get('internal')!, kind }).",
    limits: "The fallback keeps internal's titleFr/actionFr; only kind changes.",
  },
  owns: ["src/lib/errorCatalogue.ts"],
  histories: {
    arbitrary: fc.string({ unit: "grapheme", maxLength: 40 }),
    runs: 40,
    fixedSeeds: [1],
    fixed: [
      { name: "cal-known", history: "mechanism" },
      { name: "cal-unknown", history: "future_engine_kind_2030" },
    ],
  },
  model: (plan: string): ErrorGuide => {
    const known = ERROR_GUIDES.find((g) => g.kind === plan);
    if (known) return known;
    const internal = ERROR_GUIDES.find((g) => g.kind === "internal")!;
    return { ...internal, kind: plan };
  },
  driver: async (plan: string, observe: (checkpoint: string, value: unknown) => void) => {
    observe("guide", guideForFault(plan, "en"));
  },
  check: (
    plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: ErrorGuide,
  ) =>
    differs(
      "guide",
      "guide-for-fault-never-undefined",
      observations[0]?.value,
      expected,
      "guideForFault returned a different guide than the fallback model",
    ) ?? pass,
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 3 — guideText: FR locale → French, anything else → English
//
// Authority: apps/web/src/lib/errorCatalogue.ts:119-123 — locale.toLowerCase()
// startsWith("fr") selects FR; every other locale selects EN.
// Limits: locale "fr", "fr-FR", "fr_FR" → French; "en", "en-US", "de", "" → English.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "errorCatalogue-guide-text-locale",
  law: {
    statement:
      "For every guide and locale, guideText returns {title, action}: French fields when the locale starts with 'fr' (case-insensitive), English fields otherwise — never mixed, never empty.",
    authority:
      "apps/web/src/lib/errorCatalogue.ts:119-123: locale.toLowerCase().startsWith('fr') ? {titleFr, actionFr} : {titleEn, actionEn}.",
    limits: "titleFr/actionFr/titleEn/actionEn are all non-empty in every committed guide.",
  },
  owns: ["src/lib/errorCatalogue.ts"],
  histories: {
    arbitrary: fc.record({
      kind: fc.constantFrom(...KINDS),
      locale: fc.oneof(
        fc.constantFrom("fr", "fr-FR", "fr_FR", "Fr"),
        fc.constantFrom("en", "en-US", "de", "es", "", "pt_BR"),
      ),
    }),
    runs: 40,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: { kind: string; locale: string }): { title: string; action: string } => {
    const guide = ERROR_GUIDES.find((g) => g.kind === plan.kind)!;
    const fr = plan.locale.toLowerCase().startsWith("fr");
    return fr
      ? { title: guide.titleFr, action: guide.actionFr }
      : { title: guide.titleEn, action: guide.actionEn };
  },
  driver: async (
    plan: { kind: string; locale: string },
    observe: (checkpoint: string, value: unknown) => void,
  ) => {
    const guide = ERROR_GUIDES.find((g) => g.kind === plan.kind)!;
    observe("text", guideText(guide, plan.locale));
  },
  check: (
    plan: { kind: string; locale: string },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: { title: string; action: string },
  ) =>
    differs(
      "text",
      "guide-text-locale",
      observations[0]?.value,
      expected,
      "guideText returned wrong language or empty fields",
    ) ?? pass,
});
