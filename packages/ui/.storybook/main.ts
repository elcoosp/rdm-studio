import type { StorybookConfig } from "@storybook/react-vite";

/**
 * Storybook 11 for `@rdm-studio/ui` — the Swiss Metrology design-system
 * workbench. Every primitive, interior micro-interaction, engineering icon,
 * viewport helper and design token of `@rdm-studio/ui` gets an exhaustive
 * story under `src/stories/`.
 */
const config: StorybookConfig = {
  framework: {
    name: "@storybook/react-vite",
    options: {},
  },
  stories: ["../src/**/*.stories.@(ts|tsx)"],
  addons: [
    "@storybook/addon-docs",
    "@storybook/addon-a11y",
    "@storybook/addon-themes",
    "@storybook/addon-vitest",
  ],
  async viteFinal(config) {
    const { mergeConfig } = await import("vite");
    const tailwindcss = await import("@tailwindcss/vite").then((m) => m.default);
    return mergeConfig(config, {
      plugins: [tailwindcss()],
      esbuild: {
        // keep the automatic JSX runtime for .tsx stories
        jsx: "automatic",
      },
    });
  },
};

export default config;
