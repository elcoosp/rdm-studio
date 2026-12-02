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
    const idx = changelogSrc.indexOf("export const RELEASE_ORDER");
    const slice = changelogSrc.slice(idx, idx + 120);
    expect(slice).toContain(`"v${webPkg.version}"`);
    const firstQuote = slice.indexOf('"v');
    expect(slice.slice(firstQuote, firstQuote + webPkg.version.length + 3)).toBe(
      `"v${webPkg.version}"`,
    );
  });

  it("uses only real mounted data-testid selectors across ALL releases", () => {
    const srcRoot = path.resolve(import.meta.dirname, "..");
    const corpus = collectTsxFiles(srcRoot)
      .map((f) => fs.readFileSync(f, "utf8"))
      .join("\n");
    const needle = 'data-testid="';
    let pos = 0;
    while ((pos = changelogSrc.indexOf(needle, pos)) !== -1) {
      const start = pos + needle.length;
      const end = changelogSrc.indexOf('"', start);
      const id = changelogSrc.slice(start, end);
      expect(corpus, `Missing data-testid="${id}" in src/**/*.tsx`).toContain(id);
      pos = end + 1;
    }
  });
});
