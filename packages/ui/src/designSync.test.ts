/**
 * M19 — Total DRY & Design Sync guardrail: the apps must consume the
 * canonical `@rdm-studio/ui` tokens/components instead of hand-styling.
 *
 * Enforced invariants (the measured duplication this test pins to zero):
 * 1. ZERO arbitrary `rounded-[...]` classes inside `apps/` — every corner
 *    radius resolves from the canonical `--radius-xs/sm/md/lg` scale of
 *    `@rdm-studio/ui/tokens.css`.
 * 2. ZERO direct `@base-ui/react` imports inside `apps/` — the headless
 *    primitives are wrapped once in `packages/ui/src/primitives/*`; app
 *    code composes `@rdm-studio/ui` exports.
 *
 * The walk is source-only (`.ts/.tsx/.css/.html`), skipping build output,
 * dependencies and the generated wasm package.
 */
import { describe, expect, it } from "vitest";
import { readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";

const repoRoot = new URL("../../../", import.meta.url).pathname;
const appsRoot = join(repoRoot, "apps");
const SKIP_DIRS = new Set([
  "node_modules",
  "dist",
  "build",
  "target",
  "wasm-pkg",
  ".turbo",
  ".oxide",
  ".astro",
  ".vite",
  "coverage",
  "test-results",
  "playwright-report",
]);

function walk(dir: string): string[] {
  const out: string[] = [];
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    const st = statSync(full);
    if (st.isDirectory()) {
      if (!SKIP_DIRS.has(entry)) {
        out.push(...walk(full));
      }
    } else if (
      /\.(ts|tsx|css|html|mjs)$/.test(entry) &&
      !entry.endsWith(".d.ts") &&
      !/\.test\.(ts|tsx)$/.test(entry)
    ) {
      out.push(full);
    }
  }
  return out;
}

function readSources(): { path: string; content: string }[] {
  return walk(appsRoot).map((path) => ({
    path,
    content: readFileSync(path, "utf8"),
  }));
}

describe("design sync guardrail (M19)", () => {
  it("enforces zero arbitrary rounded-[...] classes inside apps/", () => {
    const offenders = readSources().filter((source) => /rounded-\[[^\]]+\]/.test(source.content));
    expect(
      offenders.map((source) => source.path.replace(`${repoRoot}`, "")),
      "arbitrary rounded-[...] classes must map onto the canonical radius tokens",
    ).toEqual([]);
  });

  it("enforces zero direct @base-ui/react imports inside apps/", () => {
    const offenders = readSources().filter((source) =>
      /from\s+["']@base-ui\/react\//.test(source.content),
    );
    expect(
      offenders.map((source) => source.path.replace(`${repoRoot}`, "")),
      "headless primitives must be imported through @rdm-studio/ui",
    ).toEqual([]);
  });

  it("enforces zero pill-shaped functional buttons inside apps/web/src/components (DESIGN.md §5)", () => {
    const offenders = readSources().filter(
      (source) =>
        source.path.includes("apps/web/src/components/") &&
        /<button[^>]*rounded-full/.test(source.content),
    );
    expect(
      offenders.map((source) => source.path.replace(`${repoRoot}`, "")),
      "functional buttons must use canonical control radii (rounded-sm), never rounded-full",
    ).toEqual([]);
  });
});
