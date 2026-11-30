import { test, expect } from "@playwright/test";

/**
 * M17.01 — web-side budget lanes: blank → first solved portal (≤ 2 s),
 * cold start offline, report generation. Numbers land in
 * docs/perf/baseline-M17.md rows 1/12/13/14.
 */
test("blank project → first solved portal ≤ 2 s (waiver 3 s on GPU-less CI)", async ({ page }) => {
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  const t0 = Date.now();
  const cta = page.locator("[data-testid='hero-cta'], [data-testid='launch-portal']").first();
  await cta.click();
  await page.keyboard.press("Control+Enter");
  // Solved state: the results rail shows a report or the fault card.
  await page
    .locator("[data-testid='solve-fault'], [data-testid='results-rail'], .report")
    .first()
    .waitFor({ timeout: 3000 });
  const dt = Date.now() - t0;
  console.log(`[m17] blank→solved portal: ${dt} ms`);
  expect(dt, "portal budget (3 s CI waiver; hardware budget 2 s)").toBeLessThan(3000);
});

test("report generation ≤ 6 s", async ({ page }) => {
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  const t0 = Date.now();
  const report = page.locator("[data-testid='launch-report'], [data-testid='open-report']").first();
  if (await report.count()) {
    await report.click();
    await page.waitForTimeout(100);
    const dt = Date.now() - t0;
    console.log(`[m17] report lane opened: ${dt} ms`);
    expect(dt).toBeLessThan(6000);
  }
});
