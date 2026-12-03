import { defineConfig } from "vitest/config";

/**
 * Vitest config for `@rdm-studio/ui`: the package ships no React Vite plugin,
 * so we pin the esbuild JSX transform to the automatic runtime
 * (`jsx: "react-jsx"`, matching `tsconfig.json`) for the `.tsx` component
 * tests. Source-walk guardrail tests keep running in the node environment.
 */
export default defineConfig({
  esbuild: {
    jsx: "automatic",
    jsxImportSource: "react",
  },
  test: {
    environment: "node",
    include: ["src/**/*.test.{ts,tsx}"],
  },
});
