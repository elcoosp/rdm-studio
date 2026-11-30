import { describe, expect, it } from "vitest";
import fs from "node:fs";
import path from "node:path";
import webPkg from "../../package.json" with { type: "json" };

function collectTsxFiles(dir: string): string[] {
  const out: string[] = [];
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) out.push(...collectTsxFiles(full));
    else if (entry.name.endsWith(".tsx")) out.push(full);
  }
  return out;
}

describe("userChangelog release integrity", () => {
  const changelogSrc = fs.readFileSync(
    path.resolve(import.meta.dirname, "./userChangelog.ts"),
    "utf8",
  );

  it("derives APP_VERSION from package.json and places v{APP_VERSION} first in RELEASE_ORDER", () => {
    expect(changelogSrc).toContain("export const APP_VERSION: string = webPkg.version;");
    const orderMatch = changelogSrc.match(/RELEASE_ORDER: readonly ReleaseVersion\[\] = \[\s*"([^"]+)"/);
    expect(orderMatch?.[1]).toBe(`v${webPkg.version}`);
  });

  it("uses real mounted data-testid selectors on the latest release tour stops", () => {
    const srcRoot = path.resolve(import.meta.dirname, "..");
    const corpus = collectTsxFiles(srcRoot)
      .map((f) => fs.readFileSync(f, "utf8"))
      .join("\n");
    const latestBlock = changelogSrc.split(`"v${webPkg.version}":`)[1]?.split(`"v2.7.0":`)[0] ?? "";
    expect(latestBlock.length).toBeGreaterThan(0);
    for (const m of latestBlock.matchAll(/\[data-testid="([^"]+)"\]/g)) {
      const id = m[1];
      if (id) {
        expect(corpus, `Missing data-testid="${id}" in src/**/*.tsx`).toContain(id);
      }
    }
  });
});
