#!/usr/bin/env node
// scripts/sync-brand.mjs — propagate the canonical brand.config.json to every
// static brand-bearing artifact that cannot import the config at runtime.
//
// Usage: pnpm run brand:sync
//
// Deterministic + idempotent: every rewrite is a pure function of
// brand.config.json, running the script twice produces a zero diff.
// Pattern misses abort with exit 1 (fail loudly, never silently skip).
//
// The runtime brand identity for TS/Rust consumers flows through
// packages/ui/src/brand.ts and crates/rdm-model/src/brand.rs (both read
// brand.config.json directly); this script handles the artifacts below.

import { copyFileSync, existsSync, readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const CONFIG_PATH = join(ROOT, "brand.config.json");

function fail(message) {
  console.error(`brand:sync ✗ ${message}`);
  process.exit(1);
}

if (!existsSync(CONFIG_PATH)) fail("brand.config.json not found at repo root");
/** @type {Record<string, string>} */
const BRAND = JSON.parse(readFileSync(CONFIG_PATH, "utf8"));

// Deployment hosts derived from the brand slug (the three Vercel projects).
// Custom domains (`domain`, `appDomain`) live in brand.config.json and are
// baked in verbatim; the slug-derived hosts keep the current deployment URLs.
const SITE_HOST = `${BRAND.slug}-site.vercel.app`;
const APP_HOST = `${BRAND.slug}-app.vercel.app`;
const DOCS_HOST = `${BRAND.slug}-docs.vercel.app`;

/** Read a UTF-8 file or fail. */
function read(path) {
  if (!existsSync(path)) fail(`missing file: ${path}`);
  return readFileSync(path, "utf8");
}

let changes = 0;
/** Rewrite a file only when its content actually changes. */
function writeIfChanged(path, next) {
  const current = read(path);
  if (current !== next) {
    writeFileSync(path, next);
    changes += 1;
    console.log(`brand:sync · updated ${path.replace(`${ROOT}/`, "")}`);
  }
}

// ---------------------------------------------------------------------------
// 1. apps/desktop/src-tauri/tauri.conf.json (structured JSON rewrite)
// ---------------------------------------------------------------------------
const TAURI_CONF = join(ROOT, "apps/desktop/src-tauri/tauri.conf.json");
{
  const conf = JSON.parse(read(TAURI_CONF));
  conf.productName = BRAND.name;
  conf.identifier = BRAND.bundleId;
  if (!conf.app?.windows?.[0]) fail("tauri.conf.json: app.windows[0] missing");
  conf.app.windows[0].title = BRAND.name;
  conf.bundle.publisher = BRAND.publisher;
  conf.bundle.copyright = `© ${BRAND.copyrightYear} ${BRAND.copyrightHolder}`;
  const associations = conf.bundle.fileAssociations;
  if (!Array.isArray(associations) || associations.length !== 2) {
    fail("tauri.conf.json: bundle.fileAssociations must list the 2 project types");
  }
  const [rdm, rdmx] = associations;
  if (rdm.ext?.[0] !== "rdm" || rdmx.ext?.[0] !== "rdmx") {
    fail("tauri.conf.json: unexpected fileAssociations order");
  }
  rdm.name = `${BRAND.name} project`;
  rdm.description = `Projet ${BRAND.name}`;
  rdmx.name = `${BRAND.name} encrypted project`;
  rdmx.description = `Projet ${BRAND.name} chiffré`;
  writeIfChanged(TAURI_CONF, JSON.stringify(conf, null, 2) + "\n");
}

// ---------------------------------------------------------------------------
// 2. apps/web/index.html (<title>, favicon, apple-touch-icon)
// ---------------------------------------------------------------------------
const WEB_INDEX = join(ROOT, "apps/web/index.html");
{
  let html = read(WEB_INDEX);
  const titlePattern = /<title>RDM Studio — 3D Structural Engineering Workstation<\/title>/;
  if (!titlePattern.test(html)) fail("apps/web/index.html: canonical <title> not found");
  html = html.replace(
    titlePattern,
    `<title>${BRAND.name} — 3D Structural Engineering Workstation</title>`,
  );
  const iconPattern = /<link rel="icon" href="(\/logo-rdm-studio|\/logo-brand)\.png" type="image\/png" \/>/;
  if (!iconPattern.test(html)) fail('apps/web/index.html: <link rel="icon"> not found');
  html = html.replace(iconPattern, `<link rel="icon" href="${BRAND.logoPath}" type="image/png" />`);
  const touchPattern = /<link rel="apple-touch-icon" href="(\/logo-rdm-studio|\/logo-brand)\.png" \/>/;
  if (!touchPattern.test(html))
    fail('apps/web/index.html: <link rel="apple-touch-icon"> not found');
  html = html.replace(touchPattern, `<link rel="apple-touch-icon" href="${BRAND.logoPath}" />`);
  writeIfChanged(WEB_INDEX, html);
}

// ---------------------------------------------------------------------------
// 3. apps/site/public/robots.txt (header + sitemap host)
// ---------------------------------------------------------------------------
const ROBOTS = join(ROOT, "apps/site/public/robots.txt");
{
  let txt = read(ROBOTS);
  const headerPattern = /# robots\.txt — RDM Studio marketing site/;
  if (!headerPattern.test(txt)) fail("robots.txt: header comment not found");
  txt = txt.replace(headerPattern, `# robots.txt — ${BRAND.name} marketing site`);
  const sitemapPattern = /Sitemap: https:\/\/rdm-studio-site\.vercel\.app\/sitemap\.xml/;
  if (!sitemapPattern.test(txt)) fail("robots.txt: sitemap line not found");
  txt = txt.replace(sitemapPattern, `Sitemap: https://${SITE_HOST}/sitemap.xml`);
  writeIfChanged(ROBOTS, txt);
}

// ---------------------------------------------------------------------------
// 4. apps/site/public/llms.txt + llms-full.txt (brand name + host links)
// ---------------------------------------------------------------------------
{
  let txt = read(join(ROOT, "apps/site/public/llms.txt"));
  const headerPattern = /^# RDM Studio$/m;
  if (!headerPattern.test(txt)) fail("llms.txt: '# RDM Studio' heading not found");
  txt = txt.replace(headerPattern, `# ${BRAND.name}`);
  const bodyPattern = /^RDM Studio fuses Swiss metrological precision/m;
  if (!bodyPattern.test(txt)) fail("llms.txt: intro sentence not found");
  txt = txt.replace(bodyPattern, `${BRAND.name} fuses Swiss metrological precision`);
  txt = txt.replaceAll(`https://rdm-studio-site.vercel.app`, `https://${SITE_HOST}`);
  txt = txt.replaceAll(`https://rdm-studio-docs.vercel.app`, `https://${DOCS_HOST}`);
  txt = txt.replaceAll(`https://rdm-studio-app.vercel.app`, `https://${APP_HOST}`);
  writeIfChanged(join(ROOT, "apps/site/public/llms.txt"), txt);

  let full = read(join(ROOT, "apps/site/public/llms-full.txt"));
  const fullHeaderPattern = /^# RDM Studio — Full Capabilities & Route Map \(for LLM crawlers\)$/m;
  if (!fullHeaderPattern.test(full)) fail("llms-full.txt: heading not found");
  full = full.replace(
    fullHeaderPattern,
    `# ${BRAND.name} — Full Capabilities & Route Map (for LLM crawlers)`,
  );
  const fullBodyPattern = /^RDM Studio is a local-first 3D finite-element/m;
  if (!fullBodyPattern.test(full)) fail("llms-full.txt: intro sentence not found");
  full = full.replace(fullBodyPattern, `${BRAND.name} is a local-first 3D finite-element`);
  full = full.replaceAll(`https://rdm-studio-app.vercel.app`, `https://${APP_HOST}`);
  full = full.replaceAll(`https://rdm-studio-docs.vercel.app`, `https://${DOCS_HOST}`);
  full = full.replaceAll(`https://rdm-studio-site.vercel.app`, `https://${SITE_HOST}`);
  writeIfChanged(join(ROOT, "apps/site/public/llms-full.txt"), full);
}

// ---------------------------------------------------------------------------
// 5. Canonical logo copies (docs/logo.png → apps/*/public/logo-brand.png)
// ---------------------------------------------------------------------------
const CANONICAL_LOGO = join(ROOT, "docs/logo.png");
if (!existsSync(CANONICAL_LOGO)) fail("docs/logo.png (canonical logo asset) not found");
for (const target of [
  join(ROOT, "apps/web/public/logo-brand.png"),
  join(ROOT, "apps/site/public/logo-brand.png"),
]) {
  copyFileSync(CANONICAL_LOGO, target);
  console.log(`brand:sync · logo → ${target.replace(`${ROOT}/`, "")}`);
}

// ---------------------------------------------------------------------------
// 6. Verify the runtime consumers still read the config (fail on drift)
// ---------------------------------------------------------------------------
for (const consumer of [
  "packages/ui/src/brand.ts",
  "crates/rdm-model/src/brand.rs",
  "packages/brand-studio/src/compositor.ts",
]) {
  const path = join(ROOT, consumer);
  if (!existsSync(path)) fail(`runtime brand consumer missing: ${consumer}`);
  const content = read(path);
  if (!content.includes("brand.config.json")) {
    fail(`${consumer} no longer reads brand.config.json`);
  }
}

console.log(`brand:sync ✓ ${changes} file(s) rewritten, logo copies verified`);
