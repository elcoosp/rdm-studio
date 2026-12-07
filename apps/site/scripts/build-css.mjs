import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const siteRoot = path.resolve(__dirname, "..");
const inputCss = path.join(siteRoot, "src/styles/app.css");
const outputCss = path.join(siteRoot, "src/styles/compiled.css");

// Resolve @tailwindcss/node and @tailwindcss/oxide from tailwindcss package
const siteRequire = createRequire(path.join(siteRoot, "package.json"));
const twPkgPath = siteRequire.resolve("tailwindcss/package.json");
const twRequire = createRequire(twPkgPath);
const { compile } = twRequire("@tailwindcss/node");
const { Scanner } = twRequire("@tailwindcss/oxide");

const cssSource = fs.readFileSync(inputCss, "utf8");
const compiler = await compile(cssSource, {
  base: path.dirname(inputCss),
  onDependency() {},
});

const scanner = new Scanner({
  sources: [
    { base: path.join(siteRoot, "src"), pattern: "**/*", negated: false },
    { base: path.resolve(siteRoot, "../../packages/ui/src"), pattern: "**/*", negated: false },
    ...compiler.sources,
  ],
});

const candidates = scanner.scan();
const built = compiler.build(candidates);
fs.writeFileSync(outputCss, built);
console.log(`build-css: wrote ${outputCss} (${built.length} bytes, ${candidates.length} candidates)`);
