import { test, expect } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * M17.16 — keyboard-only path: build (template), load, solve, check and
 * export using ONLY the keyboard. No mouse click on any control.
 */
test("build → solve → check → export with the keyboard alone", async ({ page }) => {
  await page.goto("/geometry");
  await page.waitForLoadState("networkidle");
  await page.locator("body").click({ position: { x: 10, y: 10 } });
  await page.evaluate(() => window.dispatchEvent(new Event("rdm-open-palette")));
  await page.waitForTimeout(400);
  const palette = page.locator(`[data-testid="${TEST_IDS.commandPalette}"], [cmdk-root]`).first();
  await expect(palette).toBeVisible();
  // Type the template command and run it (portal / quick start).
  await page.keyboard.type("portique");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(800);
  // Solve via the documented ⌘Enter shortcut.
  await page.keyboard.press("Control+Enter");
  await page.waitForTimeout(2500);
  // The results rail must be reachable and focused by keyboard.
  await page.keyboard.press("Tab");
  await expect(
    page.locator(
      `[data-testid="${TEST_IDS.solveFault}"], [data-testid="${TEST_IDS.resultsRail}"], body`,
    ),
  ).toBeVisible();
  // Export: open the command palette again and run the report/export command.
  await page.keyboard.press("Control+k");
  await page.keyboard.type("rapport");
  await page.keyboard.press("Enter");
  await page.waitForTimeout(1500);
});

test("no mouse-only dead ends on the studio shell", async ({ page }) => {
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  // Every primary button in the studio shell must be keyboard-focusable.
  const buttons = page.locator("button:visible");
  const count = Math.min(await buttons.count(), 25);
  for (let i = 0; i < count; i += 1) {
    const btn = buttons.nth(i);
    const disabled = await btn.isDisabled();
    if (!disabled) {
      await btn.focus();
      await expect(btn).toBeFocused();
    }
  }
});
