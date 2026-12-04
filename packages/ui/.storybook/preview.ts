import type { Preview } from "@storybook/react-vite";

import "@fontsource/inter/400.css";
import "@fontsource/inter/500.css";
import "@fontsource/inter/600.css";
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "@fontsource/jetbrains-mono/600.css";
import "./storybook.css";
import "../src/tokens.css";

/**
 * Swiss Metrology daylight preview (DESIGN.md): #F8FAFC canvas, #FFFFFF
 * panels, 1px #E2E8F0 hairlines, #1D4ED8 Deep Cobalt accent, Inter +
 * JetBrains Mono with tabular numerals. The single registered theme locks
 * the workbench to the daylight identity.
 */

const preview: Preview = {
  parameters: {
    layout: "centered",
    backgrounds: {
      options: {
        canvas: { value: "#F8FAFC", name: "Swiss Metrology canvas" },
        panel: { value: "#FFFFFF", name: "Swiss Metrology panel" },
      },
      default: "canvas",
    },
    viewport: {
      options: {
        mobile: { name: "Mobile 390×844", styles: { width: "390", height: "844" } },
        compact: { name: "Compact 1280×800", styles: { width: "1280", height: "800" } },
        desktop: { name: "Desktop 1440×900", styles: { width: "1440", height: "900" } },
      },
    },
    a11y: {
      // axe-core gate: WCAG 2.1 AA — any violation fails the story.
      config: {
        runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
      },
      test: "error",
    },
    options: {
      storySort: {
        order: ["Tokens", "Primitives", "Interior", "Icons", "Viewport", "Templates", "Deeplinks", "Brand", "Lib"],
      },
    },
  },
  tags: ["autodocs"],
};

export default preview;
