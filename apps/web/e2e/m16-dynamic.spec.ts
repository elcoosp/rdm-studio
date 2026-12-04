import { expect, test, type Page } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { enableProPlan } from "./proLicense";

test.describe.configure({ mode: "serial" });

/**
 * M16.13–M16.16 — time-history dynamics lens (Newmark-β in the worker,
 * chunked progress, playback scrubber, envelope overlay, probe plots).
 *
 * Contract spec: the data-testid hooks are the M16.15 UI contract the
 * lens must satisfy (worker contract documented in
 * `bindings/rdm-wasm/README.md` § "Time-history dynamics").
 *
 * Model / runtime: `?template=portique-simple` (4 nodes, 3 beams, 2
 * supports) is the smallest frame that exercises base excitation with
 * real support reactions. The WASM kernel is fast enough for E2E — the
 * M16.13 note records a 4 000-step / 16-window run in 64 ms (debug
 * build), so a synthetic record solve on this frame completes well
 * inside the 60 s test timeout; no reduced-accuracy shortcut is used.
 *
 * Runs on chromium + firefox (webkit project is disabled in
 * playwright.config.ts — sandbox cannot launch it).
 */

/** Loads the portique template and runs the static solve (the lens
 * hydrates support DOFs / mass options from the solved project). */
async function solvePortique(page: Page): Promise<void> {
  // Template hydration runs in the _studio beforeLoad — one navigation,
  // no cross-reload store assumptions (house url-first pattern).
  await page.goto("/results");
  const calcBtn = page.getByTestId(TEST_IDS.solveButton);
  if (await calcBtn.isVisible({ timeout: 5_000 }).catch(() => false)) {
    await calcBtn.click();
  }
  const fix2d = page.getByTestId(TEST_IDS.fixPlane2d);
  if (await fix2d.isVisible({ timeout: 5_000 }).catch(() => false)) {
    await fix2d.click();
  }
  await expect(page.getByTestId(TEST_IDS.kpiStrip)).toBeVisible({
    timeout: 30_000,
  });
}

/** Opens the dynamics lens, generates a synthetic record, selects it, and starts the solve.
 * Starts the dynamics solve. */
async function setupDynamicsLens(page: Page) {
  await page.getByTestId(TEST_IDS.dynamicsLensOpen).click();

  // Wait for modal analysis to complete (basis becomes available).
  // The modal shows "f₁ = ... DOF modaux" when basis is ready,
  // or "Base modale indisponible" when modal analysis fails/no modes.
  await expect
    .poll(
      async () => {
        const modalText = await page.textContent('[role="dialog"]').catch(() => "");
        if (modalText?.includes("DOF modaux")) return "ready";
        if (modalText?.includes("Base modale indisponible")) return "failed";
        return "waiting";
      },
      { timeout: 30_000, intervals: [500] },
    )
    .toBe("ready");

  // Generate a synthetic EN 1998-1 accelerogram first (records list starts empty).
  const generateBtn = page.getByRole("button", { name: /Générer un signal synthétique/i });
  await expect(generateBtn).toBeVisible({ timeout: 10_000 });
  await generateBtn.click();
  // Wait for the synthesis worker round-trip to finish (button re-enables once record is stored).
  await expect(generateBtn).toBeEnabled({ timeout: 30_000 });

  // Record picker: wait for the synthesized record to appear, then pick it.
  const recordSelect = page.getByTestId(TEST_IDS.dynamicsRecordSelect);
  await expect(recordSelect).toBeVisible({ timeout: 20_000 });
  await expect
    .poll(
      async () => {
        const opt = page.getByRole("option", { name: /Synthétique/ }).first();
        if (await opt.isVisible().catch(() => false)) return true;
        await recordSelect.click();
        return opt.isVisible().catch(() => false);
      },
      { timeout: 30_000, intervals: [500] },
    )
    .toBe(true);
  await page
    .getByRole("option", { name: /Synthétique/ })
    .first()
    .click();

  // Wait for the solve button to be enabled (activeRecord + basis ready).
  await expect(page.getByTestId(TEST_IDS.dynamicsSolveStart)).toBeEnabled({ timeout: 10_000 });

  // Start the solve.
  await page.getByTestId(TEST_IDS.dynamicsSolveStart).click();
}

/** Polls until the dynamics solve completes (result rendered = playback controls visible). */
async function waitForDynamicsComplete(page: Page): Promise<void> {
  await expect(page.getByTestId(TEST_IDS.dynamicsPlay)).toBeVisible({ timeout: 120_000 });
}

test.beforeEach(async ({ page }) => {
  await enableProPlan(page);
  await solvePortique(page);
});

test("M16.1 dynamics lens solves a synthesized record and completes progress", async ({ page }) => {
  test.setTimeout(140_000);
  await setupDynamicsLens(page);
  await waitForDynamicsComplete(page);
});

test("M16.2 playback scrubber, envelope overlay and probe plot render", async ({ page }) => {
  test.setTimeout(140_000);
  await setupDynamicsLens(page);
  await waitForDynamicsComplete(page);

  // Playback: the scrubber must advance while playing (determinate
  // position, M16.15 Do "scrubber at 60 fps").
  const scrubber = page.getByTestId(TEST_IDS.dynamicsScrubber);
  await expect(scrubber).toBeVisible();
  await page.getByTestId(TEST_IDS.dynamicsPlay).click();
  const initial = await scrubber.inputValue().catch(() => null);
  if (initial !== null) {
    await expect
      .poll(() => scrubber.inputValue(), { timeout: 5_000, intervals: [150] })
      .not.toBe(initial);
    await page.getByTestId(TEST_IDS.dynamicsPlay).click(); // pause
  }

  // Envelope overlay toggle (peaks over the deformed shape).
  // showEnvelope initializes to true — verify toggle works both directions.
  const envelopeToggle = page.getByTestId(TEST_IDS.dynamicsEnvelopeToggle);
  await expect(envelopeToggle).toBeVisible();
  await expect(envelopeToggle).toHaveAttribute("aria-checked", "true");
  await envelopeToggle.click();
  await expect(envelopeToggle).toHaveAttribute("aria-checked", "false");
  await envelopeToggle.click();
  await expect(envelopeToggle).toHaveAttribute("aria-checked", "true");

  // Probe history plot renders actual ink: an SVG with children or a
  // sized canvas (uPlot canvas, same assertion style as M14 pushover).
  const probePlot = page.getByTestId(TEST_IDS.dynamicsProbePlot);
  await expect(probePlot.locator("svg, canvas").first()).toBeVisible({
    timeout: 20_000,
  });
  const hasInk = await probePlot.evaluate((el) => {
    const svgNodes = el.querySelectorAll("svg *").length;
    const canvases = Array.from(el.querySelectorAll("canvas"));
    return svgNodes > 0 || canvases.some((c) => c.width > 0 && c.height > 0);
  });
  expect(hasInk).toBe(true);
});
