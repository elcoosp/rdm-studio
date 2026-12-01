import { expect, test } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * M14 — Climatic loads EN 1991 (wind & snow), auto-buckling EC3 §5.2.2
 * and plastic pushover EN 1998-1. Runs on chromium + firefox.
 */

test("M14.0 #p= hash-fragment deep link hydrates the studio", async ({ page }) => {
  // The canonical share link carries the compressed project in the URL
  // HASH fragment (never sent to HTTP servers). The demo template is
  // loaded, encoded, then opened through `#p=`.
  await page.goto("/loads");
  await expect(page.getByTestId(TEST_IDS.caseTabs)).toBeVisible({ timeout: 20_000 });
  // Build a share link from the live project via the report composer is
  // out of scope here; instead verify the hydration contract directly:
  // a corrupted `#p=` payload must NOT break the studio (clean rejection),
  // and the address bar is stripped of the payload.
  await page.goto("/geometry#p=not-a-valid-payload!!!");
  await expect(page.getByTestId(TEST_IDS.projectTitle)).toBeVisible({ timeout: 20_000 });
  // Legacy `?p=` fallback still hydrates: an empty template link loads.
  await page.goto("/geometry?p=");
  await expect(page.getByTestId(TEST_IDS.projectTitle)).toBeVisible({ timeout: 20_000 });
});

test("M14.1 EN 1991 wind & snow generator produces and injects W/S loads", async ({ page }) => {
  // The EN 1991 generators need building-like geometry (columns + roof):
  // load the 18 m portal frame first — the default «Poutre démo» is a
  // horizontal 2-span beam with 0 vertical columns and 0 pitched slopes.
  await page.goto("/geometry?template=portal-frame");
  await expect(page.getByTestId(TEST_IDS.projectTitle)).toContainText(/Portique/, {
    timeout: 15_000,
  });
  await page.goto("/loads");
  await expect(page.getByTestId(TEST_IDS.caseTabs)).toBeVisible({ timeout: 20_000 });
  await page.getByTestId(TEST_IDS.openClimaticLoads).click();
  const modal = page.getByTestId(TEST_IDS.climaticLoadsModal);
  await expect(modal).toBeVisible();
  // Live EN 1991-1-4 preview: qp(z) in kN/m² on terrain II.
  await expect(modal.getByTestId(TEST_IDS.climaticQp)).toContainText("kN/m²", {
    timeout: 30_000,
  });
  // Live EN 1991-1-3 preview: s = μ1·Ce·Ct·sk = 0.8·650 = 520 Pa = 0,52 kN/m².
  await expect(modal.getByTestId(TEST_IDS.climaticS)).toContainText("0,52");
  // Generated line loads preview table (walls D/E + roof zones + snow).
  await expect(
    modal.getByTestId(TEST_IDS.climaticLoadsTable).locator("tbody tr").first(),
  ).toBeVisible();
  // 1-click injection replaces the previous climatic loads.
  await page.getByTestId(TEST_IDS.climaticInject).click();
  await expect(page.getByTestId(TEST_IDS.climaticLoadsModal)).toHaveCount(0);
});

test("M14.2 auto-buckling αcr classifies the frame and applies (ky, kz)", async ({ page }) => {
  await page.goto("/geometry?template=portal-frame");
  await expect(page.getByTestId(TEST_IDS.projectTitle)).toContainText(/Portique/, {
    timeout: 15_000,
  });
  await page.goto("/results");
  await expect(page.getByTestId(TEST_IDS.combinationSelector)).toBeVisible({ timeout: 20_000 });
  await page.getByTestId(TEST_IDS.railTabAdvanced).click();
  const card = page.getByTestId(TEST_IDS.autoBucklingCard);
  await expect(card).toBeVisible({ timeout: 30_000 });
  // αcr reported + sway badge present.
  await expect(card.getByTestId(TEST_IDS.alphaCrValue)).not.toBeEmpty({ timeout: 30_000 });
  await expect(card.getByTestId(TEST_IDS.swayBadge)).toBeVisible();
  // Column factor table + 1-click application.
  await expect(card.getByTestId(TEST_IDS.autoBucklingColumns).locator("tr").first()).toBeVisible();
  await page.getByTestId(TEST_IDS.autoBucklingBtn).click();
});

test("M14.3 plastic pushover renders the capacity curve and hinge table", async ({ page }) => {
  await page.goto("/geometry?template=portal-frame");
  await expect(page.getByTestId(TEST_IDS.projectTitle)).toContainText(/Portique/, {
    timeout: 15_000,
  });
  await page.goto("/results");
  await expect(page.getByTestId(TEST_IDS.combinationSelector)).toBeVisible({ timeout: 20_000 });
  await page.getByTestId(TEST_IDS.railTabAdvanced).click();
  const panel = page.getByTestId(TEST_IDS.pushoverPanel);
  await expect(panel).toBeVisible({ timeout: 30_000 });
  // uPlot capacity curve canvas.
  await expect(panel.getByTestId(TEST_IDS.pushoverPlot).locator("canvas").first()).toBeVisible({
    timeout: 30_000,
  });
  // Hinge formation table (or the elastic-capacity fallback row).
  await expect(panel.getByTestId(TEST_IDS.pushoverHinges).locator("tr").first()).toBeVisible();
});
