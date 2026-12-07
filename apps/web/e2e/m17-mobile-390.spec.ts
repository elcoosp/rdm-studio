import { test, expect } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * M17.18 — 390×844 review of every new panel and lens: a screenshot set
 * committed under docs/reviews/m17-mobile/.
 */
const SHOTS = "docs/reviews/m17-mobile";

test("mobile screenshot set of the M14–M16 panels", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto("/");
  await page.waitForLoadState("domcontentloaded");
  await page.screenshot({ path: `${SHOTS}/01-studio.png`, fullPage: false });
  const rail = page.locator(`[data-testid="${TEST_IDS.railTabAdvanced}"]`).first();
  if (await rail.count()) {
    await rail.click();
  }
  await page.screenshot({ path: `${SHOTS}/02-advanced.png`, fullPage: false });
  // Share lens.
  const share = page
    .locator(`[data-testid="${TEST_IDS.launchShare}"], [data-testid="${TEST_IDS.shareTrigger}"]`)
    .first();
  if (await share.count()) {
    await share.click();
    await page.screenshot({ path: `${SHOTS}/03-share.png`, fullPage: false });
    await page.keyboard.press("Escape");
  }
  // Dynamics lens.
  const dyn = page
    .locator(
      `[data-testid="${TEST_IDS.launchDynamics}"], [data-testid="${TEST_IDS.dynamicsTrigger}"]`,
    )
    .first();
  if (await dyn.count()) {
    await dyn.click();
    await page.screenshot({ path: `${SHOTS}/04-dynamics.png`, fullPage: false });
    await page.keyboard.press("Escape");
  }
});

test("no horizontal scroll at 390px on every studio route", async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  for (const route of ["/geometry", "/modeling", "/supports", "/loads"]) {
    await page.goto(route);
    if (route === "/") await page.waitForURL("**/geometry");
    await page.waitForLoadState("domcontentloaded");
    await page.waitForTimeout(200);
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow, `${route} overflows at 390px`).toBeLessThanOrEqual(2);
  }
});
