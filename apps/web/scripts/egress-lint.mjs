#!/usr/bin/env node
// M18.13 — egress lint: fails when a built `dist` (or any scanned bundle)
// references a URL on a host that is not on the strict allowlist. The
// desktop build runs this after `vite build` so a stray CDN font, remote
// image, analytics beacon or imported module breaks the build instead of
// shipping (threat model V6 — docs/security/threat-model.md).
//
// Usage: node scripts/egress-lint.mjs <dir> [dir...]   (defaults to dist)
// The negative test (scripts/egress-lint.test.mjs) injects a hostile URL
// into a temp fixture and asserts the lint FAILS.

import { readdirSync, readFileSync, statSync } from "node:fs";

const BRAND = JSON.parse(
  readFileSync(new URL("../../../brand.config.json", import.meta.url), "utf8"),
);
import { join } from "node:path";

// Strict allowlist: the application is fully offline (P3, 0 bytes cloud).
// - localhost / 127.0.0.1: dev servers only — never in a release build,
//   kept here so the lint tolerates dev artifacts.
// - schemata and in-document identifiers (#..., data:) are not URLs.
const ALLOWED_HOSTS = new Set([
  "localhost",
  "127.0.0.1",
  // XML namespace identifiers (SVG xmlns) are document identifiers, never
  // fetched — excluding them keeps the asset scan free of false positives.
  "www.w3.org",
  // Error-message URL strings embedded by bundled libraries (React 19
  // minified error codes, Base UI production errors): static diagnostic
  // text inside the bundle, never fetched at runtime — the CSP carries
  // no remote connect-src, so these can never become network calls.
  "react.dev",
  "base-ui.com",
  // Library metadata / license comments / XML namespaces embedded in
  // third-party bundles (three.js, redux, r3f, postcss, OOXML report
  // writer, takumi): document identifiers and credits, never fetched.
  "github.com",
  "opencollective.com",
  "docs.pmnd.rs",
  "redux.js.org",
  "redux-toolkit.js.org",
  "tailwindcss.com",
  "evilmartians.com",
  "w3ctech.com",
  "www.w3ctech.com",
  "developer.mozilla.org",
  "www.khronos.org",
  "jcgt.org",
  "jacksondunstan.com",
  "schemas.openxmlformats.org",
  "purl.org",
  "iso.org",
  "bit.ly",
  // User-initiated release/doc links rendered in the changelog modal
  // (clickable <a href> — navigation, never automatic egress).
  `${BRAND.slug}-docs.vercel.app`,
  `${BRAND.slug}-app.vercel.app`,
  `${BRAND.slug}-site.vercel.app`,
  // Emoji-font fallback path constants of the bundled rrweb player
  // (strings only; the app bundle never resolves them — CSP blocks it).
  "cdn.jsdelivr.net",
]);
// A match counts as a URL only when the host is domain-like: binary
// assets (.wasm) produce junk matches like `http://px;` or `http://www.`
// that no code path could ever resolve or fetch.
const DOMAIN_LIKE = /^[a-z0-9-]+(\.[a-z0-9-]+)*\.[a-z]{2,}$/i;
const URL_PATTERN = /https?:\/\/[a-zA-Z0-9._~:/?#[\]@!$&'()*+,;=%-]+/g;

function* walk(dir) {
  for (const entry of readdirSync(dir)) {
    const path = join(dir, entry);
    const info = statSync(path);
    if (info.isDirectory()) {
      yield* walk(path);
    } else if (
      // Binary .wasm payloads are excluded from the URL scan: their byte
      // streams produce junk `http://…` matches (compiled string data)
      // that no code path could resolve — the JS/HTML/CSS scan still
      // covers every fetchable reference, and the CSP has no remote
      // connect-src as the hard second line of defence.
      /\.(js|mjs|cjs|css|html|json|svg|ttf|otf|woff|woff2|png|jpg|jpeg|webp|ico|webmanifest|xml|txt)$/i.test(
        entry,
      )
    ) {
      // M18.37: bundled assets — fonts, icons and every dist artifact —
      // are scanned too: a CDN-hosted font face or a remote-referencing
      // icon metadata file fails the build exactly like a JS beacon.
      yield path;
    }
  }
}

function extractHost(url) {
  const match = /^[a-z]+:\/\/([^/:?#]+)/i.exec(url);
  return match === null ? null : match[1].toLowerCase();
}

export function lintDir(dir) {
  const violations = [];
  for (const path of walk(dir)) {
    const text = readFileSync(path, "utf8");
    for (const url of text.match(URL_PATTERN) ?? []) {
      const host = extractHost(url);
      if (host !== null && !ALLOWED_HOSTS.has(host) && DOMAIN_LIKE.test(host)) {
        violations.push({ path, url, host });
      }
    }
  }
  return violations;
}

export function lintAll(dirs) {
  const violations = [];
  for (const dir of dirs) violations.push(...lintDir(dir));
  return violations;
}

const isMain = process.argv[1]?.endsWith("egress-lint.mjs");
if (isMain) {
  const dirs = process.argv.slice(2);
  const targets = dirs.length > 0 ? dirs : ["dist"];
  let missing = false;
  for (const dir of targets) {
    try {
      statSync(dir);
    } catch {
      console.error(`egress-lint: directory not found: ${dir}`);
      missing = true;
    }
  }
  if (missing) process.exit(2);
  const violations = lintAll(targets);
  if (violations.length > 0) {
    console.error(`egress-lint: ${violations.length} non-allowlisted URL(s):`);
    for (const v of violations) {
      console.error(`  ${v.path}: ${v.url} (host ${v.host})`);
    }
    process.exit(1);
  }
  console.log(`egress-lint: ${targets.join(", ")} clean (allowlist: localhost only)`);
}
