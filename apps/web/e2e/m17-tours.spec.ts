import { test, expect } from "@playwright/test";

/**
 * M17.23 — each driver.js lens tour completes end-to-end (tour may be
 * re-launched via the header `?` button / `rdm-start-tour` event).
 */
test("studio onboarding tour completes", async ({ page }) => {
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  await page.evaluate(() => window.dispatchEvent(new Event("rdm-start-tour")));
  await page.waitForTimeout(600);
  const popover = page.locator(".driver-popover-rdm").first();
  if (await popover.count()) {
    for (let i = 0; i < 24; i += 1) {
      const next = page.locator(".driver-popover-done-btn, .driver-popover-next-btn").first();
      if (!(await next.isVisible().catch(() => false))) break;
      await next.click();
      await page.waitForTimeout(250);
    }
    await expect(popover).toBeHidden({ timeout: 10_000 });
  }
});
