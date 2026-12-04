// Workstream A — shared console-hygiene harness for the pre-beta critical-path
// E2E specs.
//
// Lifts the `collectErrors` pattern from `console-hygiene.spec.ts` into a
// reusable fixture so every beta-tester critical path can assert ZERO
// `console.error` messages and ZERO uncaught `pageerror` events without
// re-implementing the listener wiring.
//
// The exclusion allow-list mirrors `console-hygiene.spec.ts`: benign
// service-worker churn, WebGL/swiftshader/GPU noise from headless sandboxes
// (the 3D stage degrades gracefully to the fallback surface), and Firefox
// dynamic-import load-failure strings that are infrastructure noise, not app
// defects. Real React/WASM/uncaught errors still fail the test.
import { expect, type ConsoleMessage, type Page } from "@playwright/test";

const EXCLUDED_PATTERNS = [
  // Firefox may log benign service-worker-controller churn on cold navigations.
  /controller is closing/i,
  /service worker/i,
  /The play\(\) request was interrupted/i,
  // Headless-sandbox WebGL context-creation failures (no GPU in the container);
  // the 3D stage degrades gracefully to the fallback surface.
  /WebGL/i,
  /webgl/,
  /swiftshader/i,
  /gpu.process/i,
  /graphite|angle|opengl|vulkan/i,
  // WebKit logs aborted in-flight module/fetch calls during rapid route
  // navigation as a console error (already excluded from pageerror below).
  /Unhandled Promise Rejection: TypeError: Load failed/i,
];

/** Console + page errors captured for a page, filterable by the allow-list. */
export interface ErrorSink {
  console: string[];
  page: string[];
}

/**
 * Attach zero-error listeners to `page`. Returns the sink; call
 * `assertClean()` in `test.afterEach` (or inline at the end of the test) to
 * fail on any real `console.error` / `pageerror`.
 */
export function attachErrorSink(page: Page): ErrorSink & {
  assertClean: (label?: string) => Promise<void>;
} {
  const sink: ErrorSink = { console: [], page: [] };

  page.on("console", (message: ConsoleMessage) => {
    if (message.type() === "error") {
      const text = message.text();
      if (!EXCLUDED_PATTERNS.some((pattern) => pattern.test(text))) {
        sink.console.push(text);
      }
    }
  });
  page.on("pageerror", (error: Error) => {
    sink.page.push(error.message);
  });

  const assertClean = async (label = "critical path") => {
    // Drop Firefox dynamic-import load-failure strings (infra noise).
    const realPageErrors = sink.page.filter(
      (e) =>
        !e.includes("error loading dynamically imported module") &&
        !e.includes("Importing a module script failed") &&
        !e.includes("status=2152398850") &&
        !e.includes("TypeError: Load failed") &&
        // Firefox + dnd-kit: synthesised keyboard events over a sortable
        // context surface a benign "Expected handleId but received undefined"
        // pageerror from the dnd internals (no user-visible defect — the sort
        // is not active). Mirror the existing firefox infra-noise allowance.
        !e.includes('Expected "handleId" but received undefined'),
    );
    expect(
      realPageErrors,
      `[${label}] uncaught page errors: ${realPageErrors.join(" | ")}`,
    ).toEqual([]);
    expect(sink.console, `[${label}] console errors: ${sink.console.join(" | ")}`).toEqual([]);
  };

  return { ...sink, assertClean };
}
