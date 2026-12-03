import { expect, test } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { BRAND } from "@rdm-studio/ui/brand";

/**
 * E2E of the 5-step workflow with the real WASM solver in the worker
 * (G6): navigation via the type-safe stepper, real calculation, results.
 */
test("5-step workflow runs a real FE calculation", async ({ page }) => {
  await page.goto("/geometry");
  await expect(page.getByRole("link", { name: new RegExp(BRAND.name) })).toBeVisible();

  // The demo project ships 3 nodes / 2 beams.
  await expect(page.getByTestId(TEST_IDS.dataDock)).toBeVisible();

  // Step navigation via <Link> (compile-time checked routes).
  await page.getByRole("link", { name: /Étape 4/ }).click();
  await expect(page).toHaveURL(/\/results/);
  await expect(page.getByRole("button", { name: /Calculer/ })).toBeVisible();

  // Run the calculation in the worker and wait for ULS/SLS results.
  await page.getByRole("button", { name: /Calculer/ }).click();
  // v1.6.0: combinations render in the cockpit selector (rail carries the
  // EC3 diagnosis heading).
  const combo = page.getByTestId(TEST_IDS.combinationSelector);
  await expect(combo).toBeVisible({ timeout: 15_000 });
  // v2.1.2: the combinations live in the Base UI Select popup (the closed
  // trigger shows the ACTIVE combination label).
  await combo.click();
  const comboPopup = page.getByRole("listbox");
  await expect(comboPopup.getByRole("option").filter({ hasText: "1.35G + 1.50Q" })).toBeVisible();
  await expect(comboPopup.getByRole("option").filter({ hasText: "1.00G + 1.00Q" })).toBeVisible();
  await comboPopup.getByRole("option").filter({ hasText: "1.35G + 1.50Q" }).click();
  await expect(combo).toContainText("1.35G + 1.50Q");
  await expect(page.getByTestId(TEST_IDS.ec3Rail)).toBeVisible();

  // Step 5: the report shows the model summary and a share URL.
  await page.getByRole("link", { name: /Étape 5/ }).click();
  await expect(page).toHaveURL(/\/report/);
  await expect(page.getByTestId(TEST_IDS.projectTitle)).toHaveText("Poutre démo");
});
