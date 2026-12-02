import { expect, test, type Page } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * M16.33 / M16.34 / M16.36 — footing studio fed by solver reactions,
 * foundation table ("descente de charges") with one-click batch design,
 * and the reactions → footing → note (report chapter) DoD path.
 *
 * Contract spec: the data-testid hooks are the footing studio contract
 * (M16.33 Swiss-Metrology dialog: plan/section SVG + inputs + utilisation
 * pills + copy TSV; M16.34 batch design + summary).
 *
 * Model: `?template=portique-simple` — 2 support nodes (nœuds 1 & 4),
 * the minimum for the ≥2-support batch design. The WASM `design_footing`
 * kernel (M16.19) solves one footing round-trip in microseconds, so a
 * 2-support batch is far inside the timeout.
 *
 * Runs on chromium + firefox (webkit project disabled in the config).
 */

/** Loads the portique template and runs the static solve. */
async function solvePortique(page: Page): Promise<void> {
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

/** Opens the footing studio and waits for the design to be computed. */
async function openFootingStudioReady(page: Page): Promise<void> {
  await page.getByTestId(TEST_IDS.footingStudioOpen).click();
  await expect(page.getByText("Studio Semelles").first()).toBeVisible({ timeout: 20_000 });

  // Wait for the support selector to be visible.
  const supportSelect = page.getByTestId(TEST_IDS.footingSupportSelect);
  await expect(supportSelect).toBeVisible({ timeout: 20_000 });

  // Wait for the footing design to be computed (design !== null).
  // The utilisation pill only renders when design is ready.
  await expect(page.getByTestId(TEST_IDS.footingUtilisationPill).first()).toBeVisible({
    timeout: 20_000,
  });
}

/** Opens the foundation table and runs batch design, waits for summary. */
async function runFoundationBatchDesign(page: Page): Promise<void> {
  await page.keyboard.press("Escape");
  const overlay = page.locator('[role="presentation"].fixed.inset-0');
  if ((await overlay.count()) > 0) {
    await expect(overlay).toHaveCount(0, { timeout: 10_000 });
  }
  await page.getByTestId(TEST_IDS.foundationTableOpen).click();
  const batchBtn = page.getByTestId(TEST_IDS.foundationBatchDesign);
  await expect(batchBtn).toBeVisible({ timeout: 20_000 });
  await batchBtn.click();
  await expect(page.getByTestId(TEST_IDS.foundationSummary)).toBeVisible({
    timeout: 30_000,
  });
}

/** Installs a write-only clipboard stub (deterministic in both browsers:
 * Firefox does not support Playwright clipboard permission grants). */
async function stubClipboard(page: Page): Promise<void> {
  await page.evaluate(() => {
    (window as unknown as { __m16Tsv?: string }).__m16Tsv = undefined;
    Object.defineProperty(navigator, "clipboard", {
      value: {
        writeText: async (text: string) => {
          (window as unknown as { __m16Tsv?: string }).__m16Tsv = text;
        },
      },
      configurable: true,
    });
  });
}

test.beforeEach(async ({ page }) => {
  await solvePortique(page);
});

test("M16.3 footing studio renders plan + section SVGs and a numeric utilisation pill", async ({
  page,
}) => {
  test.setTimeout(40_000);
  await openFootingStudioReady(page);

  // Dimensioned plan and section drawings (SVG with real ink, not an
  // empty placeholder — same hasInk pattern as the probe plot).
  for (const testId of ["footing-plan-svg", "footing-section-svg"] as const) {
    const svg = page.getByTestId(testId);
    await expect(svg).toBeVisible({ timeout: 20_000 });
    const hasInk = await svg.evaluate((el) => el.querySelectorAll("svg *").length > 0);
    expect(hasInk).toBe(true);
  }

  // One utilisation pill shows a numeric utilisation (η ≤ 1 for the demo
  // portique on the default soil, but the contract here is numeric).
  const pill = page.getByTestId(TEST_IDS.footingUtilisationPill).first();
  await expect(pill).toBeVisible();
  await expect(pill).toContainText(/\d/);
});

test("M16.4 copy TSV writes a tab-separated payload to the clipboard", async ({ page }) => {
  test.setTimeout(40_000);
  await openFootingStudioReady(page);
  await stubClipboard(page);

  // NOTE: the contract testid `footing-copy-tsv` is not landed yet — the
  // studio ships the house CopyButton labelled «Copier TSV» (FootingStudioModal).
  await page.getByRole("button", { name: /Copier TSV/ }).click();

  const tsv = await page.evaluate(() => (window as unknown as { __m16Tsv?: string }).__m16Tsv);
  expect(tsv, "copy-TSV must write the clipboard payload").toBeTruthy();
  expect(tsv!).toContain("\t"); // TSV = tab-separated
  expect(tsv!).toMatch(/\d/); // carries the design numbers
});

test("M16.5 foundation table batch-designs ≥2 supports and shows the summary", async ({ page }) => {
  test.setTimeout(60_000);
  await openFootingStudioReady(page);
  await runFoundationBatchDesign(page);

  // Summary (volume, steel, utilisation) must show real numbers.
  const summary = page.getByTestId(TEST_IDS.foundationSummary);
  const numbers = (await summary.textContent())?.match(/[\d]+(?:[.,]\d+)?/g) ?? [];
  expect(numbers.length, "volume / steel / utilisation numbers").toBeGreaterThanOrEqual(3);
});

test("M16.6 reactions → footing → note: the report carries the footing chapter", async ({
  page,
}) => {
  test.setTimeout(60_000);
  // Full M16.36 path on one browser run: design the footings, then the
  // "note" (Step 5 report) renders the footing chapter with traces.
  await openFootingStudioReady(page);
  await runFoundationBatchDesign(page);

  await page.goto("/report");
  const chapter = page.getByTestId(TEST_IDS.reportFootingChapter);
  await expect(chapter).toBeVisible({ timeout: 20_000 });
  await expect(chapter).toContainText(/Semelle|Fondation/);
  // Utilisation table rows with clause traces (M16.35 Do "with traces").
  await expect(chapter.locator("tbody tr").first()).toBeVisible();
  await expect(chapter).toContainText(/EN 199/);
});
