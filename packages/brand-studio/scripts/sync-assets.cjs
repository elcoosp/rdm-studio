const fs = require("node:fs");
const path = require("node:path");
const root = path.resolve(__dirname, "..", "assets");
const cwd = process.cwd();
const app = path.basename(cwd);
fs.mkdirSync(path.join(cwd, "public", "illustrations"), { recursive: true });
fs.cpSync(path.join(root, "illustrations"), path.join(cwd, "public", "illustrations"), {
  recursive: true,
});
if (app === "docs") {
  fs.copyFileSync(path.join(root, "logo.png"), path.join(cwd, "public", "logo.png"));
  fs.mkdirSync(path.join(cwd, "src", "assets"), { recursive: true });
  fs.copyFileSync(path.join(root, "logo.png"), path.join(cwd, "src", "assets", "logo.png"));
} else {
  fs.copyFileSync(path.join(root, "logo.png"), path.join(cwd, "public", "logo-brand.png"));
  // Backward-compatible alias for stale caches/bookmarks.
  fs.copyFileSync(path.join(root, "logo.png"), path.join(cwd, "public", "logo-rdm-studio.png"));
}

// DRY_SITE_VERSION_SYNC: keep apps/site fallback version & JSON-LD softwareVersion aligned with root package.json
(() => {
  const rootPkg = JSON.parse(
    fs.readFileSync(path.join(path.resolve(__dirname, "../../.."), "package.json"), "utf8"),
  );
  const ver = String(rootPkg.version || "").replace(/^v/, "");
  if (!ver) return;
  const siteEnv = path.join(path.resolve(__dirname, "../../.."), "apps/site/src/lib/env.ts");
  if (fs.existsSync(siteEnv)) {
    const raw = fs.readFileSync(siteEnv, "utf8");
    const next = raw.replace(
      /(export const SITE_VERSION = readEnv\("PUBLIC_SITE_VERSION", readEnv\("npm_package_version", )"[^"]+"(\)\);)/,
      "$1" + JSON.stringify(ver) + "$2",
    );
    if (next !== raw) fs.writeFileSync(siteEnv, next);
  }
  // A3-H5: schema.ts now derives SOFTWARE_VERSION from SITE_VERSION, so a
  // stale hardcoded literal there would drift — assert none remains.
  const schemaTs = path.join(path.resolve(__dirname, "../../.."), "apps/site/src/lib/schema.ts");
  if (fs.existsSync(schemaTs)) {
    const raw = fs.readFileSync(schemaTs, "utf8");
    if (/const SOFTWARE_VERSION = "\d+\.\d+\.\d+"/.test(raw)) {
      throw new Error(
        "schema.ts still hardcodes SOFTWARE_VERSION — import SITE_VERSION from ./env instead",
      );
    }
  }
})();
