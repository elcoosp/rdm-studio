import { defineConfig } from "vitest/config"
import { fileURLToPath } from "node:url"

/**
 * Vitest config for `@rdm-studio/ui`: the package ships no React Vite plugin,
 * so we pin the esbuild JSX transform to the automatic runtime
 * (`jsx: "react-jsx"`, matching `tsconfig.json`) for the `.tsx` component
 * tests. Source-walk guardrail tests keep running in the node environment.
 *
 * The Storybook smoke suite (jsdom) aliases the WebGL/Shadow-DOM renderer
 * packages to placeholder stubs — the story code, args and markup execute
 * for real, only the canvas/custom element render as placeholders.
 */
export default defineConfig({
  esbuild: {
    jsx: "automatic",
    jsxImportSource: "react",
  },
  resolve: {
    alias: {
      "@react-three/fiber": fileURLToPath(new URL("./src/stories/__mocks__/three-fiber.ts", import.meta.url)),
      "@react-three/drei": fileURLToPath(new URL("./src/stories/__mocks__/three-drei.ts", import.meta.url)),
      "@number-flow/react": fileURLToPath(new URL("./src/stories/__mocks__/number-flow.ts", import.meta.url)),
    },
  },
  test: {
    environment: "node",
    include: ["src/**/*.test.{ts,tsx}"],
  },
})
