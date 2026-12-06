import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";
import { fastForks } from "vitest-pool-fastforks";
import react from "@vitejs/plugin-react-swc";
import { lingui } from "@lingui/vite-plugin";

export default defineConfig({
  plugins: [react({ plugins: [["@lingui/swc-plugin", {}]] }), lingui()],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
      // Subpath entries resolve through the package source (same mapping as
      // the tsconfig paths — vitest does not read tsconfig paths). The bare
      // `@rdm-studio/ui` specifier is aliased LAST so the subpath keys above
      // prefix-match first (a bare string key would otherwise shadow them).
      "@rdm-studio/ui/tokens.css": fileURLToPath(
        new URL("../../packages/ui/src/tokens.css", import.meta.url),
      ),
      "@rdm-studio/ui/tour.css": fileURLToPath(
        new URL("../../packages/ui/src/tour.css", import.meta.url),
      ),
      "@rdm-studio/ui/icons": fileURLToPath(
        new URL("../../packages/ui/src/icons/index.ts", import.meta.url),
      ),
      "@rdm-studio/ui/interior": fileURLToPath(
        new URL("../../packages/ui/src/interior/index.ts", import.meta.url),
      ),
      "@rdm-studio/ui/primitives": fileURLToPath(
        new URL("../../packages/ui/src/primitives/index.ts", import.meta.url),
      ),
      "@rdm-studio/ui/viewport": fileURLToPath(
        new URL("../../packages/ui/src/viewport/index.ts", import.meta.url),
      ),
      "@rdm-studio/ui/brand": fileURLToPath(
        new URL("../../packages/ui/src/brand.ts", import.meta.url),
      ),
      // M22-audit R4 (Part 4): the bare `@rdm-studio/ui` specifier
      // (formatNumber / formatNumberWithUnit) resolves to the package source
      // entry. Placed LAST so the subpath keys above prefix-match first.
      "@rdm-studio/ui": fileURLToPath(new URL("../../packages/ui/src/index.ts", import.meta.url)),
    },
  },
  test: {
    environment: "node",
    include: ["src/**/*.test.ts", "api/**/*.test.ts"],
    pool: fastForks(),
  },
});
