import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react-swc";
import { lingui } from "@lingui/vite-plugin";

export default defineConfig({
  plugins: [react({ plugins: [["@lingui/swc-plugin", {}]] }), lingui()],
  resolve: {
    alias: {
      "@": fileURLToPath(new URL("./src", import.meta.url)),
      // Subpath entries resolve through the package source (same mapping
      // as the tsconfig paths — vitest does not read tsconfig paths; the
      // bare specifier stays unaliased so subpath keys keep prefixing).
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
    },
  },
  test: {
    environment: "node",
    include: ["src/**/*.test.ts"],
  },
});
