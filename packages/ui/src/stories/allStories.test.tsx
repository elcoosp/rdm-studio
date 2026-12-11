// @vitest-environment jsdom
/**
 * Exhaustive Storybook smoke + a11y gate for `@rdm-studio/ui`.
 *
 * Every story of every module (primitives, interior chrome, all engineering
 * icons, viewport helpers, tokens, templates, deeplinks, brand, lib) is
 * composed through the real CSF pipeline (`composeStories`) and rendered:
 *
 *  1. each story renders with ZERO console.error / console.warn output;
 *  2. axe-core (WCAG 2.1 A + AA tags, the addon-a11y gate) reports ZERO
 *     violations on the rendered document.
 *
 * 3D canvas stories (@react-three/fiber / drei) and the NumberFlow custom
 * element are mocked to their non-WebGL equivalents — the story code, args
 * and markup still execute for real.
 */
import { composeStories } from "@storybook/react-vite";
import axe from "axe-core";
import { cleanup, render } from "@testing-library/react";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

/**
 * jsdom environment polyfills: matchMedia (useMediaQuery) and canvas 2D/WebGL
 * getContext (three.js probes). The three.js "Error creating WebGL context"
 * console.error is an environmental artifact of a headless jsdom run (no
 * GPU), not a story defect — it is allowlisted below and documented in
 * STATUS.md like the WebKit sandbox constraint of prior sessions.
 */
beforeAll(() => {
  window.matchMedia =
    window.matchMedia ??
    ((query: string) =>
      ({
        matches: false,
        media: query,
        onchange: null,
        addListener: () => undefined,
        removeListener: () => undefined,
        addEventListener: () => undefined,
        removeEventListener: () => undefined,
        dispatchEvent: () => false,
      }) as MediaQueryList);
  HTMLCanvasElement.prototype.getContext = (() => null) as never;
  // jsdom has no ResizeObserver: @vcarl/sashay measures its frame with one
  // on mount. The inert stub keeps the layout engine's first paint static
  // (fraction snapping is exercised in the real browser via E2E).
  if (typeof window.ResizeObserver === "undefined") {
    window.ResizeObserver = class ResizeObserverStub {
      observe(): void {}
      unobserve(): void {}
      disconnect(): void {}
    } as unknown as typeof ResizeObserver;
  }
  // jsdom has no Web Animations API either: Base UI's ScrollArea viewport
  // defers a `getAnimations()` probe past the test body, and the resulting
  // uncaught exception fails the whole vitest run (exit 1).
  if (typeof Element.prototype.getAnimations === "undefined") {
    Element.prototype.getAnimations = () => [] as Animation[];
  }
});

const modules = (
  import.meta as unknown as {
    glob: (p: string, o: { eager: boolean }) => Record<string, Record<string, unknown>>;
  }
).glob("./**/*.stories.tsx", { eager: true });

afterEach(() => {
  cleanup();
});

describe("Storybook smoke + a11y (WCAG 2.1 AA)", () => {
  it("discovers story modules", () => {
    expect(Object.keys(modules).length).toBeGreaterThanOrEqual(12);
  });

  for (const [path, mod] of Object.entries(modules)) {
    const stories = composeStories(mod as never);
    const storyEntries = Object.entries(stories).filter(
      ([name, story]) => !name.startsWith("_") && story && typeof story === "function",
    );

    for (const [storyName, story] of storyEntries) {
      it(`${path.replace("./", "").replace(".stories.tsx", "")} › ${storyName} renders with zero console errors and zero a11y violations`, async () => {
        const errors: string[] = [];
        const warnings: string[] = [];
        const errorSpy = vi
          .spyOn(console, "error")
          .mockImplementation((m) => errors.push(String(m)));
        const warnSpy = vi
          .spyOn(console, "warn")
          .mockImplementation((m) => warnings.push(String(m)));

        try {
          const Story = story as () => React.ReactElement;
          render(<Story />);

          const results = await axe.run(document.body, {
            runOnly: { type: "tag", values: ["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"] },
          } as never);
          const violations = (
            results as unknown as { violations: Array<{ id: string; nodes: unknown[] }> }
          ).violations;

          expect(violations.map((v) => `${v.id} (${v.nodes.length} nodes)`)).toEqual([]);
          const blockingErrors = errors.filter((m) => !m.includes("Error creating WebGL context"));
          expect(blockingErrors, `console.error: ${errors.slice(0, 3).join(" | ")}`).toEqual([]);
          expect(warnings, `console.warn: ${warnings.slice(0, 3).join(" | ")}`).toEqual([]);
        } finally {
          errorSpy.mockRestore();
          warnSpy.mockRestore();
        }
      });
    }
  }
});
