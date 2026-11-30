/**
 * M17.19 — error catalogue exhaustiveness (web side).
 *
 * The committed Rust snapshot `crates/rdm-solver/data/error_kinds.json` is
 * the contract: every kind it lists must have a FR/EN guide with a
 * "what to do" line here, and every guide here must exist on the engine
 * side. A new typed engine error without a mapped human message fails this
 * test — the same guarantee the Rust `error_catalogue` tests give natively.
 */
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

import { describe, expect, it } from "vitest";

import { ERROR_GUIDES, guideForFault, guideForKind, guideText } from "./errorCatalogue";

const REPO_ROOT = resolve(__dirname, "../../../..");
const ENGINE_KINDS: string[] = JSON.parse(
  readFileSync(resolve(REPO_ROOT, "crates/rdm-solver/data/error_kinds.json"), "utf-8"),
).kinds as string[];

describe("M17.19 error catalogue exhaustiveness", () => {
  it("covers every engine kind from the Rust catalogue snapshot", () => {
    for (const kind of ENGINE_KINDS) {
      const guide = guideForKind(kind);
      expect(guide, `kind ${kind} has no web guide`).toBeDefined();
      expect(guide?.titleFr, `${kind}: FR title`).toBeTruthy();
      expect(guide?.titleEn, `${kind}: EN title`).toBeTruthy();
      expect(guide?.actionFr.length, `${kind}: FR what-to-do`).toBeGreaterThan(20);
      expect(guide?.actionEn.length, `${kind}: EN what-to-do`).toBeGreaterThan(20);
    }
  });

  it("lists no kind the engine does not know", () => {
    expect(ERROR_GUIDES.map((g) => g.kind).sort()).toEqual([...ENGINE_KINDS].sort());
  });

  it("has unique kinds with bilingual pairs", () => {
    const kinds = ERROR_GUIDES.map((g) => g.kind);
    expect(new Set(kinds).size).toBe(kinds.length);
    for (const guide of ERROR_GUIDES) {
      expect(guide.titleFr).not.toBe(guide.titleEn);
    }
  });

  it("never renders a blank card: unknown kinds fall back to the internal guide", () => {
    const fallback = guideForFault("some_future_engine_kind", "fr");
    expect(fallback.kind).toBe("some_future_engine_kind");
    expect(fallback.titleFr).toBe("Erreur interne");
    expect(fallback.actionFr).toContain("exportez le projet");
    const en = guideForFault("some_future_engine_kind", "en");
    expect(en.titleEn).toBe("Internal error");
  });

  it("picks the language from the locale", () => {
    const mechanism = guideForKind("mechanism");
    expect(guideText(mechanism!, "fr").title).toBe("Mécanisme instable");
    expect(guideText(mechanism!, "fr-FR").title).toBe("Mécanisme instable");
    expect(guideText(mechanism!, "en").title).toBe("Unstable mechanism");
  });
});
