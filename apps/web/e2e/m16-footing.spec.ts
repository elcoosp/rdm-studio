import { expect, test, type Page } from "@playwright/test";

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

/** Loads the portique template, solves, and opens the footing studio. */
async function openFootingStudio(page: Page): Promise<void> {
  // Template hydration runs in the _studio beforeLoad — one navigation,
  // no cross-reload store assumptions (house url-first pattern).
  await page.goto("/results?template=portique-simple");
  const calcBtn = page.getByTestId("calculate-button");
  if (await calcBtn.isVisible({ timeout: 5_000 }).catch(() => false)) {
    // Reactions come from the real worker solve (M16.19 contract).
    await calcBtn.click();
  }
  await expect(page.getByTestId("combination-selector")).toBeVisible({
    timeout: 30_000,
  });
  await page.getByTestId("footing-studio-open").click();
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

test("M16.3 footing studio renders plan + section SVGs and a numeric utilisation pill", async ({
  page,
}) => {
  await openFootingStudio(page);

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
  const pill = page.getByTestId("footing-utilisation-pill").first();
  await expect(pill).toBeVisible();
  await expect(pill).toContainText(/\d/);
});

test("M16.4 copy TSV writes a tab-separated payload to the clipboard", async ({
  page,
}) => {
  await openFootingStudio(page);
  await stubClipboard(page);

  // NOTE: the contract testid `footing-copy-tsv` is not landed yet — the
  // studio ships the house CopyButton labelled «Copier TSV» (FootingStudioModal).
  await page.getByRole("button", { name: /Copier TSV/ }).click();

  const tsv = await page.evaluate(
    () => (window as unknown as { __m16Tsv?: string }).__m16Tsv,
  );
  expect(tsv, "copy-TSV must write the clipboard payload").toBeTruthy();
  expect(tsv!).toContain("\t"); // TSV = tab-separated
  expect(tsv!).toMatch(/\d/); // carries the design numbers
});

test("M16.5 foundation table batch-designs ≥2 supports and shows the summary", async ({
  page,
}) => {
  await openFootingStudio(page);
  // Leave the single-footing studio (Escape closes the Swiss-Metrology
  // dialog if it is modal; a no-op when the table entry is on the page).
  await page.keyboard.press("Escape");
  await page.getByTestId("foundation-table-open").click();

  // Batch design: portique-simple has 2 support nodes.
  const batchBtn = page.getByTestId("foundation-batch-design");
  await expect(batchBtn).toBeVisible({ timeout: 20_000 });
  await batchBtn.click();

  // Summary (volume, steel, utilisation) must show real numbers.
  const summary = page.getByTestId("foundation-summary");
  await expect(summary).toBeVisible({ timeout: 30_000 });
  const numbers = (await summary.textContent())?.match(/[\d]+(?:[.,]\d+)?/g) ?? [];
  expect(numbers.length, "volume / steel / utilisation numbers").toBeGreaterThanOrEqual(3);
});

test("M16.6 reactions → footing → note: the report carries the footing chapter", async ({
  page,
}) => {
  // Full M16.36 path on one browser run: design the footings, then the
  // "note" (Step 5 report) renders the footing chapter with traces.
  await openFootingStudio(page);
  await page.keyboard.press("Escape");
  await page.getByTestId("foundation-table-open").click();
  await page.getByTestId("foundation-batch-design").click();
  await expect(page.getByTestId("foundation-summary")).toBeVisible({
    timeout: 30_000,
  });

  await page.goto("/report");
  const chapter = page.getByTestId("report-footing-chapter");
  await expect(chapter).toBeVisible({ timeout: 20_000 });
  await expect(chapter).toContainText(/Semelle|Fondation/);
  // Utilisation table rows with clause traces (M16.35 Do "with traces").
  await expect(chapter.locator("tbody tr").first()).toBeVisible();
  await expect(chapter).toContainText(/EN 199/);
});
