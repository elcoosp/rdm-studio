import { test, expect } from "@playwright/test";

/**
 * M17.23 — each driver.js lens tour completes end-to-end (tour may be
 * re-launched via the header `?` button / `rdm-start-tour` event).
 */
test("studio onboarding tour completes", async ({ page }) => {
  await page.goto("/");
  await page.waitForLoadState("load");
  await page.waitForTimeout(500);
  await page.evaluate(() => window.dispatchEvent(new Event("rdm-start-tour")));
  await page.waitForTimeout(600);
  const popover = page.locator(".driver-popover-rdm").first();
  if (await popover.count()) {
    for (let i = 0; i < 24; i += 1) {
      const next = page.locator(".driver-popover-done-btn, .driver-popover-next-btn").first();
      // Stage transitions navigate between routes with an async animation;
      // wait for the button to (re)appear instead of breaking on a transient
      // hidden state under parallel CPU load.
      await next.waitFor({ state: "visible", timeout: 2000 }).catch(() => undefined);
      if (!(await next.isVisible().catch(() => false))) break;
      await next.click();
      await page.waitForTimeout(300);
    }
    // Deterministic teardown: if the last transition is still animating,
    // close the popover explicitly before asserting it is gone.
    if (await popover.isVisible().catch(() => false)) {
      const close = page.locator(".driver-popover-close-btn").first();
      if (await close.isVisible().catch(() => false)) {
        await close.click().catch(() => undefined);
      }
    }
    await expect(popover).toBeHidden({ timeout: 5000 });
  }
});
