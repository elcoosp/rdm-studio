#!/usr/bin/env node
// scripts/verify-release-bundle.mjs — Commercial Desktop Release Readiness
// local + CI gate. Validates that the four release-bundle artifacts are
// present, structurally sound and mutually consistent *before* the
// release-desktop.yml workflow builds a signed bundle:
//
//   1. apps/desktop/src-tauri/tauri.conf.json — production signing wired
//      (macOS hardenedRuntime + entitlements + signingIdentity env var,
//      Windows digestAlgorithm + timestampUrl + offlineInstaller,
//      updater pubkey env var + GitHub-releases endpoint,
//      createUpdaterArtifacts: true).
//   2. apps/desktop/src-tauri/entitlements.plist — Hardened Runtime on,
//      JIT + unsigned-executable-memory + network.client granted,
//      disable-library-validation + allow-dyld-environment-variables
//      explicitly false.
//   3. .github/workflows/release-desktop.yml — multi-OS matrix
//      (macos-latest aarch64 + x86_64, windows-latest, ubuntu-24.04),
//      notarization + stapling step, Authenticode env, latest.json
//      publish step.
//   4. brand.config.json parity — every brand literal in tauri.conf.json
//      (productName, identifier, publisher, copyright, fileAssociations)
//      resolves to brand.config.json (the SSOT). This catches a manual
//      edit that bypassed `pnpm run brand:sync`.
//
// Run: `node scripts/verify-release-bundle.mjs` (registered in
// package.json as `verify:release-bundle`). Exit 1 on any failure.

import { readFileSync, existsSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join, resolve } from "node:path";

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), "..");

function fail(message) {
  console.error(`verify:release-bundle ✗ ${message}`);
  process.exit(1);
}

function readJson(path) {
  if (!existsSync(path)) fail(`missing file: ${path}`);
  try {
    return JSON.parse(readFileSync(path, "utf8"));
  } catch (e) {
    fail(`${path}: not valid JSON: ${e.message}`);
  }
}

const violations = [];
function check(condition, message) {
  if (!condition) violations.push(message);
}

// ---------------------------------------------------------------------------
// 1. tauri.conf.json — production signing + updater wiring
// ---------------------------------------------------------------------------
const TAURI_PATH = join(ROOT, "apps/desktop/src-tauri/tauri.conf.json");
const tauri = readJson(TAURI_PATH);

check(
  tauri.bundle?.createUpdaterArtifacts === true,
  "tauri.conf.json: bundle.createUpdaterArtifacts must be true (auto-updater artifacts are published)",
);

// macOS signing.
const mac = tauri.bundle?.macOS;
check(mac?.hardenedRuntime === true, "tauri.conf.json: bundle.macOS.hardenedRuntime must be true");
check(
  mac?.entitlements === "entitlements.plist",
  "tauri.conf.json: bundle.macOS.entitlements must point at entitlements.plist",
);
check(
  typeof mac?.signingIdentity === "string" && mac.signingIdentity.includes("APPLE_SIGNING_IDENTITY"),
  "tauri.conf.json: bundle.macOS.signingIdentity must be driven from ${APPLE_SIGNING_IDENTITY} (no hardcoded personal cert)",
);
check(
  mac?.minimumSystemVersion === "12.0",
  "tauri.conf.json: bundle.macOS.minimumSystemVersion must be 12.0",
);

// Windows Authenticode.
const win = tauri.bundle?.windows;
check(win?.digestAlgorithm === "sha256", "tauri.conf.json: bundle.windows.digestAlgorithm must be sha256");
check(
  typeof win?.timestampUrl === "string" && win.timestampUrl.startsWith("http"),
  "tauri.conf.json: bundle.windows.timestampUrl must be an http(s) RFC 3161 timestamp URL",
);
check(
  win?.webviewInstallMode?.type === "offlineInstaller" || win?.webviewInstallMode?.type === "embedBootstrapper",
  "tauri.conf.json: bundle.windows.webviewInstallMode must be offlineInstaller or embedBootstrapper (air-gapped BET workstations)",
);

// Updater plugin.
const updater = tauri.plugins?.updater;
check(
  typeof updater?.pubkey === "string" && updater.pubkey.includes("TAURI_SIGNING_PUBLIC_KEY"),
  "tauri.conf.json: plugins.updater.pubkey must be driven from ${TAURI_SIGNING_PUBLIC_KEY}",
);
check(
  Array.isArray(updater?.endpoints) && updater.endpoints.length > 0,
  "tauri.conf.json: plugins.updater.endpoints must list at least one URL",
);
check(
  updater.endpoints?.some((e) => typeof e === "string" && e.includes("github.com") && e.endsWith("latest.json")),
  "tauri.conf.json: plugins.updater.endpoints must include the GitHub Releases latest.json URL",
);

// ---------------------------------------------------------------------------
// 2. entitlements.plist — Hardened Runtime + JIT + network.client
// ---------------------------------------------------------------------------
const ENT_PATH = join(ROOT, "apps/desktop/src-tauri/entitlements.plist");
if (!existsSync(ENT_PATH)) {
  violations.push("missing file: apps/desktop/src-tauri/entitlements.plist");
} else {
  const plist = readFileSync(ENT_PATH, "utf8");
  // Minimal plist structural check (the runner's /usr/bin/plutil validates
  // the XML formally; here we assert the entitlement set is wired).
  check(plist.includes("<key>com.apple.security.cs.allow-jit</key>"), "entitlements.plist: missing allow-jit");
  check(
    plist.includes("<key>com.apple.security.cs.allow-unsigned-executable-memory</key>"),
    "entitlements.plist: missing allow-unsigned-executable-memory",
  );
  check(
    plist.includes("<key>com.apple.security.network.client</key>"),
    "entitlements.plist: missing network.client (scoped to optional update checks)",
  );
  // Defense-in-depth: these two must be explicitly false.
  check(
    plist.includes("<key>com.apple.security.cs.disable-library-validation</key>\n  <false/>"),
    "entitlements.plist: disable-library-validation must be false",
  );
  check(
    plist.includes("<key>com.apple.security.cs.allow-dyld-environment-variables</key>\n  <false/>"),
    "entitlements.plist: allow-dyld-environment-variables must be false",
  );
}

// ---------------------------------------------------------------------------
// 3. .github/workflows/release-desktop.yml — multi-OS matrix + notarization
// ---------------------------------------------------------------------------
const WF_PATH = join(ROOT, ".github/workflows/release-desktop.yml");
if (!existsSync(WF_PATH)) {
  violations.push("missing file: .github/workflows/release-desktop.yml");
} else {
  const wf = readFileSync(WF_PATH, "utf8");
  check(wf.includes("macos-latest"), "release-desktop.yml: matrix must include macos-latest");
  check(wf.includes("aarch64-apple-darwin"), "release-desktop.yml: matrix must build aarch64-apple-darwin");
  check(wf.includes("x86_64-apple-darwin"), "release-desktop.yml: matrix must build x86_64-apple-darwin");
  check(wf.includes("windows-latest"), "release-desktop.yml: matrix must include windows-latest");
  check(wf.includes("x86_64-pc-windows-msvc"), "release-desktop.yml: matrix must build x86_64-pc-windows-msvc");
  check(wf.includes("ubuntu-24.04"), "release-desktop.yml: matrix must include ubuntu-24.04");
  check(wf.includes("x86_64-unknown-linux-gnu"), "release-desktop.yml: matrix must build x86_64-unknown-linux-gnu");
  // Apple notarization + stapling.
  check(wf.includes("xcrun notarytool submit"), "release-desktop.yml: missing xcrun notarytool submit step");
  check(wf.includes("xcrun stapler staple"), "release-desktop.yml: missing xcrun stapler staple step");
  // Authenticode signing env.
  check(
    wf.includes("TAURI_SIGNING_PRIVATE_KEY"),
    "release-desktop.yml: missing TAURI_SIGNING_PRIVATE_KEY env (Ed25519 updater signing)",
  );
  // latest.json publish.
  check(wf.includes("latest.json"), "release-desktop.yml: missing latest.json publish step");
  // Brand sync runs before the build (the bundle is brand-driven).
  check(wf.includes("pnpm run brand:sync"), "release-desktop.yml: must run pnpm run brand:sync before building");
  check(wf.includes("pnpm run brand:check"), "release-desktop.yml: must run pnpm run brand:check before building");
  // WASM + web build steps.
  check(wf.includes("pnpm run build:wasm"), "release-desktop.yml: must build WASM (pnpm run build:wasm)");
  check(wf.includes("pnpm --filter web build"), "release-desktop.yml: must build the web bundle");
}

// ---------------------------------------------------------------------------
// 4. brand.config.json parity — tauri.conf.json brand fields resolve to SSOT
// ---------------------------------------------------------------------------
const BRAND_PATH = join(ROOT, "brand.config.json");
const brand = readJson(BRAND_PATH);

check(
  tauri.productName === brand.name,
  `tauri.conf.json productName "${tauri.productName}" != brand.config.json name "${brand.name}"`,
);
check(
  tauri.identifier === brand.bundleId,
  `tauri.conf.json identifier "${tauri.identifier}" != brand.config.json bundleId "${brand.bundleId}"`,
);
check(
  tauri.bundle?.publisher === brand.publisher,
  `tauri.conf.json publisher "${tauri.bundle?.publisher}" != brand.config.json publisher "${brand.publisher}"`,
);
const expectedCopyright = `© ${brand.copyrightYear} ${brand.copyrightHolder}`;
check(
  tauri.bundle?.copyright === expectedCopyright,
  `tauri.conf.json copyright "${tauri.bundle?.copyright}" != expected "${expectedCopyright}"`,
);
const [rdm, rdmx] = tauri.bundle?.fileAssociations ?? [];
check(
  rdm?.name === `${brand.name} project` && rdmx?.name === `${brand.name} encrypted project`,
  "tauri.conf.json fileAssociations names must resolve to brand.config.json name",
);
check(
  rdm?.description === `Projet ${brand.name}` && rdmx?.description === `Projet ${brand.name} chiffré`,
  "tauri.conf.json fileAssociations descriptions must resolve to brand.config.json name",
);

// ---------------------------------------------------------------------------
// Report
// ---------------------------------------------------------------------------
if (violations.length > 0) {
  console.error(`verify:release-bundle ✗ ${violations.length} failure(s):`);
  for (const v of violations) console.error(`  - ${v}`);
  process.exit(1);
}
console.log("verify:release-bundle ✓ tauri.conf.json, entitlements.plist, release-desktop.yml, brand parity all valid");
