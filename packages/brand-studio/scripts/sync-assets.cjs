const fs = require("node:fs");
const path = require("node:path");
const root = path.resolve(__dirname, "..", "assets");
const cwd = process.cwd();
const app = path.basename(cwd);
fs.mkdirSync(path.join(cwd, "public", "illustrations"), { recursive: true });
fs.cpSync(path.join(root, "illustrations"), path.join(cwd, "public", "illustrations"), { recursive: true });
if (app === "docs") {
  fs.copyFileSync(path.join(root, "logo.png"), path.join(cwd, "public", "logo.png"));
  fs.mkdirSync(path.join(cwd, "src", "assets"), { recursive: true });
  fs.copyFileSync(path.join(root, "logo.png"), path.join(cwd, "src", "assets", "logo.png"));
} else {
  fs.copyFileSync(path.join(root, "logo.png"), path.join(cwd, "public", "logo-rdm-studio.png"));
}
