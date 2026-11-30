// M18.13 DoD — negative test: an injected non-allowlisted URL must FAIL
// the lint (and allowlisted / URL-free content must pass).

import { describe, expect, it } from "vitest";
import { mkdtempSync, mkdirSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
// @ts-expect-error untyped .mjs build script
import { lintAll } from "../../scripts/egress-lint.mjs";

function fixture(files: Record<string, string>) {
  const dir = mkdtempSync(join(tmpdir(), "egress-lint-"));
  for (const [name, content] of Object.entries(files)) {
    const path = join(dir, name);
    mkdirSync(join(path, ".."), { recursive: true });
    writeFileSync(path, content);
  }
  return dir;
}

describe("egress lint (M18.13)", () => {
  it("passes a fully offline bundle", () => {
    const dir = fixture({
      "index.html": '<link rel="stylesheet" href="/assets/app.css">',
      "assets/app.css": "body { background: #F8FAFC; }",
      "assets/app.js": "console.log('local only');",
    });
    try {
      expect(lintAll([dir])).toEqual([]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("fails on an injected CDN URL (negative test)", () => {
    const dir = fixture({
      "assets/injected.js":
        "import { font } from 'https://cdn.example.com/fonts/inter.js';",
    });
    try {
      const violations = lintAll([dir]);
      expect(violations).toHaveLength(1);
      expect(violations[0]?.host).toBe("cdn.example.com");
      expect(violations[0]?.url).toContain("https://cdn.example.com/fonts/inter.js");
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("catches every remote class: analytics beacons, remote images, dev APIs", () => {
    const dir = fixture({
      "assets/beacon.js": "fetch('https://umami.cloud/api/send');",
      "assets/img.js": "const logo = 'https://static.example.org/logo.png';",
      "assets/api.js": "const API = `http://api.studio.example/v1`;",
    });
    try {
      const hosts = lintAll([dir]).map((v: { host: string }) => v.host).sort();
      expect(hosts).toEqual([
        "api.studio.example",
        "static.example.org",
        "umami.cloud",
      ]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });

  it("tolerates localhost development URLs", () => {
    const dir = fixture({
      "assets/dev.js": "const dev = 'http://localhost:5173/@vite/client';",
    });
    try {
      expect(lintAll([dir])).toEqual([]);
    } finally {
      rmSync(dir, { recursive: true, force: true });
    }
  });
});
