// apps/web/src/lib/productTelemetry.oracle.test.ts — oracle for product
// telemetry prop sanitization. Laws state the independent computation;
// generated histories drive it; driver runs production; check compares.
//
// The model never imports production (B4). Each law carries its own `owns`.

import { oracleProperty, pass, differs } from "@tanstack/oracles";
import * as fc from "fast-check";
import { sanitizeTelemetryProps, type TelemetryEventKind } from "./productTelemetry";

// Per-event allowlist mirrored from production (single source of truth is
// production; this model re-derives it to cross-check the allowlist itself).
const ALLOWLIST: Record<TelemetryEventKind, string[]> = {
  studio_opened: [],
  step_dwell: ["step", "dwell_ms"],
  step_completed: ["step"],
  locale_switched: ["from", "to"],
  node_placed: ["n_nodes"],
  beam_connected: ["n_beams"],
  composite_section_applied: ["beams", "elements"],
  section_searched: ["query"],
  section_zero_results: ["query"],
  search_zero_results: ["query"],
  support_preset_applied: ["preset"],
  support_spring_set: ["dof", "stiffness"],
  support_cleared: [],
  load_case_added: ["case"],
  load_accel_set: ["ax", "ay", "az"],
  member_group_created: ["members"],
  levels_autodetected: ["levels"],
  custom_material_added: ["e_gpa"],
  pattern_loads_generated: ["spans"],
  support_inclined: ["angle_deg"],
  connection_check_run: ["topology"],
  moving_train_run: ["preset"],
  self_weight_toggled: ["enabled"],
  env_load_set: ["type"],
  solve_attempted: ["n_nodes", "n_beams", "n_load_cases"],
  solver_fault: ["fault"],
  advanced_panel_used: ["panel"],
  whats_new_opened: ["version"],
  whats_new_cta: ["version", "route"],
  fem2d_solved: ["theory", "n_elements"],
  section_cut_used: ["axis"],
  force_diagram_toggled: ["visible"],
  export_completed: ["format"],
  chapters_customized: ["chapter"],
  share_url_copied: [],
  print_clicked: [],
  wasem_achieved: ["elapsed_ms", "n_beams", "export_format"],
  template_opened: ["template"],
  template_exported: [],
  validation_modal_opened: [],
  firm_branding_saved: [],
  undo_burst: ["count"],
  rage_click: ["count"],
  disabled_cta_click: ["target"],
  cad_tool_selected: ["tool"],
  command_palette_opened: [],
  command_palette_used: ["action"],
  tour_started: [],
  tour_completed: ["steps"],
  tour_skipped: [],
  feedback_submitted: ["rating"],
  optout_toggled: ["enabled"],
  web_opened: [],
  docs_opened: [],
  try_in_studio_clicked: ["template"],
  seo_page_cta_clicked: ["template"],
  hero_3d_opened: [],
  showcase_opened: ["tab"],
  bento_opened: [],
  beam_behavior_set: [],
  combinations_generated: [],
  support_settlement_set: [],
  opensource_clicked: [],
  dynamics_solve_started: ["n_modes", "n_steps"],
  footing_designed: ["supports", "kind"],
  share_link_created: ["chars"],
  review_comment_added: ["anchor"],
  project_encrypted: ["remember"],
};

const KINDS: TelemetryEventKind[] = Object.keys(ALLOWLIST) as TelemetryEventKind[];
const SEARCH_FIELDS = new Set(["query"]);

function sanitizeSearchTerm(value: unknown): string | undefined {
  if (typeof value !== "string") return undefined;
  const cleaned = value.replace(/[^a-zA-Z0-9._ -]/g, "").trim();
  return cleaned.slice(0, 24) || undefined;
}

function modelSanitize(
  kind: TelemetryEventKind,
  props: Record<string, unknown>,
): Record<string, unknown> | undefined {
  const allowed = new Set(ALLOWLIST[kind]);
  const out: Record<string, unknown> = {};
  let hasProps = false;
  for (const [key, value] of Object.entries(props)) {
    if (!allowed.has(key)) continue;
    let sanitized = value;
    if (SEARCH_FIELDS.has(key)) {
      sanitized = sanitizeSearchTerm(value);
      if (sanitized === undefined) continue;
    }
    out[key] = sanitized;
    hasProps = true;
  }
  return hasProps ? out : undefined;
}

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — allowlist filtering: non-allowlisted keys are always dropped
//
// Authority: apps/web/src/lib/productTelemetry.ts:196-218 — iterate props,
// skip keys not in ALLOWLIST[kind].
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "productTelemetry-allowlist-filter",
  law: {
    statement:
      "For every kind and prop set, sanitizeTelemetryProps returns only keys present in ALLOWLIST[kind]; every other key is dropped — no key outside the allowlist ever leaks through.",
    authority: "apps/web/src/lib/productTelemetry.ts:196-218: if (!allowed.has(key)) continue.",
    limits: "Values pass through unchanged unless the key is a search field.",
  },
  owns: ["src/lib/productTelemetry.ts"],
  histories: {
    arbitrary: fc.record({
      kind: fc.constantFrom(...KINDS),
      props: fc.dictionary(
        fc.string({ unit: "grapheme", minLength: 1, maxLength: 20 }),
        fc.oneof(fc.string(), fc.integer(), fc.boolean(), fc.float({ noNaN: true })),
        { maxKeys: 12 },
      ),
    }),
    runs: 40,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: { kind: TelemetryEventKind; props: Record<string, unknown> }) =>
    modelSanitize(plan.kind, plan.props),
  driver: async (
    plan: { kind: TelemetryEventKind; props: Record<string, unknown> },
    observe: (checkpoint: string, value: unknown) => void,
  ) => {
    observe("out", sanitizeTelemetryProps(plan.kind, plan.props));
  },
  check: (
    plan: { kind: TelemetryEventKind; props: Record<string, unknown> },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Record<string, unknown> | undefined,
  ) =>
    differs(
      "out",
      "allowlist-filter",
      observations[0]?.value,
      expected,
      "sanitizeTelemetryProps returned non-allowlisted keys",
    ) ?? pass,
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — search-term sanitization: "query" keys stripped to safe chars, max 24
//
// Authority: apps/web/src/lib/productTelemetry.ts:190-194, 209-212 — query
// values: replace non-[a-zA-Z0-9._ -], trim, slice(0,24), empty → drop.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "productTelemetry-search-term-sanitize",
  law: {
    statement:
      "For every kind that allows 'query', the query value is sanitized: only [a-zA-Z0-9._ -] survive, trimmed, max 24 chars; empty after sanitize → key dropped. Non-query kinds never sanitize.",
    authority:
      "apps/web/src/lib/productTelemetry.ts:190-194, 209-212: SEARCH_FIELDS.has('query') → sanitizeSearchTerm(value).",
    limits: "Non-string query values return undefined from sanitizeSearchTerm → key dropped.",
  },
  owns: ["src/lib/productTelemetry.ts"],
  histories: {
    arbitrary: fc
      .record({
        kind: fc.constantFrom("section_searched", "section_zero_results", "search_zero_results"),
        query: fc.oneof(
          fc.string({ unit: "grapheme", maxLength: 100 }),
          fc.integer(),
          fc.boolean(),
        ),
        extra: fc.dictionary(
          fc.string({ unit: "grapheme", minLength: 1, maxLength: 20 }),
          fc.string(),
          { maxKeys: 5 },
        ),
      })
      .map(({ kind, query, extra }) => ({
        kind,
        props: { ...extra, query },
      })),
    runs: 40,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: { kind: TelemetryEventKind; props: Record<string, unknown> }) =>
    modelSanitize(plan.kind, plan.props),
  driver: async (
    plan: { kind: TelemetryEventKind; props: Record<string, unknown> },
    observe: (checkpoint: string, value: unknown) => void,
  ) => {
    observe("out", sanitizeTelemetryProps(plan.kind, plan.props));
  },
  check: (
    plan: { kind: TelemetryEventKind; props: Record<string, unknown> },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Record<string, unknown> | undefined,
  ) =>
    differs(
      "out",
      "search-term-sanitize",
      observations[0]?.value,
      expected,
      "sanitizeTelemetryProps mishandled query sanitization",
    ) ?? pass,
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 3 — empty result: when no props survive, returns undefined (not {})
//
// Authority: apps/web/src/lib/productTelemetry.ts:217 — return hasProps ? out : undefined.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "productTelemetry-empty-is-undefined",
  law: {
    statement:
      "For every kind, when no props survive allowlist + sanitization, sanitizeTelemetryProps returns undefined — never an empty object.",
    authority: "apps/web/src/lib/productTelemetry.ts:217: return hasProps ? out : undefined.",
    limits: "Kinds with empty allowlists always return undefined regardless of props.",
  },
  owns: ["src/lib/productTelemetry.ts"],
  histories: {
    arbitrary: fc.record({
      kind: fc.constantFrom(...KINDS),
      props: fc.dictionary(
        fc.string({ unit: "grapheme", minLength: 1, maxLength: 20 }),
        fc.string(),
        { maxKeys: 8 },
      ),
    }),
    runs: 40,
    fixedSeeds: [1],
    fixed: [],
  },
  model: (plan: { kind: TelemetryEventKind; props: Record<string, unknown> }) =>
    modelSanitize(plan.kind, plan.props),
  driver: async (
    plan: { kind: TelemetryEventKind; props: Record<string, unknown> },
    observe: (checkpoint: string, value: unknown) => void,
  ) => {
    observe("out", sanitizeTelemetryProps(plan.kind, plan.props));
  },
  check: (
    plan: { kind: TelemetryEventKind; props: Record<string, unknown> },
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: Record<string, unknown> | undefined,
  ) =>
    differs(
      "out",
      "empty-is-undefined",
      observations[0]?.value,
      expected,
      "sanitizeTelemetryProps returned {} instead of undefined when no props survive",
    ) ?? pass,
});
