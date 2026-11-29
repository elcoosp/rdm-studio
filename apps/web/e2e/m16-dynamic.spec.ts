import { expect, test, type Page } from "@playwright/test";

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
  await page.goto("/results?template=portique-simple");
  await expect(page.getByTestId("calculate-button")).toBeVisible({ timeout: 20_000 });
  await page.getByTestId("calculate-button").click();
  await expect(page.getByTestId("combination-selector")).toBeVisible({
    timeout: 30_000,
  });
}

test("M16.1 dynamics lens solves a synthesized record and completes progress", async ({
  page,
}) => {
  await solvePortique(page);

  // Open the time-history lens: the trigger lives in the advanced rail
  // (house M14 pattern: rail-tab-advanced first).
  await page.getByTestId("rail-tab-advanced").click();
  await page.getByTestId("dynamics-lens-open").click();

  // Record picker: pick the first synthesized record (index 0 is the
  // placeholder / import entry).
  const recordSelect = page.getByTestId("dynamics-record-select");
  await expect(recordSelect).toBeVisible({ timeout: 20_000 });
  await recordSelect.selectOption({ index: 1 });

  // Start the solve; the determinate progress element appears immediately
  // (chunked DYN_PROGRESS messages, default 250-step windows).
  await page.getByTestId("dynamics-solve-start").click();
  const progress = page.getByTestId("dynamics-progress");
  await expect(progress).toBeVisible({ timeout: 15_000 });

  // Completion = determinate state: 100 / terminé, or the progress element
  // unmounts when the job is done. Poll either exit (house wait style).
  await expect
    .poll(
      async () => {
        const text = (await progress.textContent().catch(() => "")) ?? "";
        const visible = await progress.isVisible().catch(() => false);
        return !visible || /100|termin/i.test(text) ? "done" : "running";
      },
      { timeout: 50_000, intervals: [250] },
    )
    .toBe("done");
});

test("M16.2 playback scrubber, envelope overlay and probe plot render", async ({
  page,
}) => {
  await solvePortique(page);
  await page.getByTestId("dynamics-lens-open").click();

  const recordSelect = page.getByTestId("dynamics-record-select");
  await expect(recordSelect).toBeVisible({ timeout: 20_000 });
  await recordSelect.selectOption({ index: 1 });
  await page.getByTestId("dynamics-solve-start").click();
  // Wait for the same determinate completion as M16.1 before playback.
  const progress = page.getByTestId("dynamics-progress");
  await expect
    .poll(
      async () => {
        const text = (await progress.textContent().catch(() => "")) ?? "";
        const visible = await progress.isVisible().catch(() => false);
        return !visible || /100|termin/i.test(text) ? "done" : "running";
      },
      { timeout: 50_000, intervals: [250] },
    )
    .toBe("done");

  // Playback: the scrubber must advance while playing (determinate
  // position, M16.15 Do "scrubber at 60 fps").
  const scrubber = page.getByTestId("dynamics-scrubber");
  await expect(scrubber).toBeVisible();
  await page.getByTestId("dynamics-play").click();
  const initial = await scrubber.inputValue().catch(() => null);
  if (initial !== null) {
    await expect
      .poll(() => scrubber.inputValue(), { timeout: 5_000, intervals: [150] })
      .not.toBe(initial);
    await page.getByTestId("dynamics-play").click(); // pause
  }

  // Envelope overlay toggle (peaks over the deformed shape).
  const envelopeToggle = page.getByTestId("dynamics-envelope-toggle");
  await expect(envelopeToggle).toBeVisible();
  await envelopeToggle.click();
  await expect(envelopeToggle).toHaveAttribute("aria-pressed", "true");

  // Probe history plot renders actual ink: an SVG with children or a
  // sized canvas (uPlot canvas, same assertion style as M14 pushover).
  const probePlot = page.getByTestId("dynamics-probe-plot");
  await expect(probePlot.locator("svg, canvas").first()).toBeVisible({
    timeout: 20_000,
  });
  const hasInk = await probePlot.evaluate((el) => {
    const svgNodes = el.querySelectorAll("svg *").length;
    const canvases = Array.from(el.querySelectorAll("canvas"));
    return (
      svgNodes > 0 ||
      canvases.some((c) => c.width > 0 && c.height > 0)
    );
  });
  expect(hasInk).toBe(true);
});
