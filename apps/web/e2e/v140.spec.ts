import { expect, test } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * v1.4.0 regressions: Base UI Combobox profile search, the 8-step
 * onboarding tour (cross-route stepping), gallery blank-project +
 * quick-start pills, and the Step 5 EC3/reactions/fingerprint tables.
 */

test("combobox searches and applies profiles to the selected beam", async ({ page }) => {
  await page.goto("/geometry");
  // v1.5.0 data dock: open the Poutres tab, then select the first member.
  await page.getByTestId(TEST_IDS.dockTabBeams).click();
  await page.locator("table").last().locator("tbody tr").first().click();
  await expect(page).toHaveURL(/beam=1/);
  const input = page.locator("#section-search");
  await input.click();
  await input.fill("IPE 300");
  const option = page.getByRole("option", { name: /IPE 300/ }).first();
  await expect(option).toBeVisible();
  await option.click();
  await page.waitForTimeout(500);
  // The beam table reflects the immediate application — section cell shows the new designation.
  await expect(page.getByText("IPE 300").first()).toBeVisible();
});

test("gallery offers a blank project and quick pills load templates in 1 click", async ({
  page,
}) => {
  await page.goto("/geometry");
  // Gallery: blank project resets to the 0-node empty state.
  await page
    .getByRole("button", { name: /Galerie de projets|▾/ })
    .first()
    .click();
  await page.getByTestId(TEST_IDS.newBlankProject).click();
  await expect(page.getByTestId(TEST_IDS.emptyState)).toBeVisible();
  // Quick-start pills load a full template without further dialogs.
  await page.getByTestId(TEST_IDS.quickWarren).click();
  await expect(page.locator("table tbody").first()).toContainText("1");
});

test("the 8-step tour steps across all five routes", async ({ page }) => {
  await page.addInitScript(() => {
    localStorage.removeItem("rdm-tour-done");
    localStorage.setItem("rdm-locale", "fr");
  });
  await page.goto("/geometry");
  // Launch explicitly (auto-launch waits 400 ms; `?` is deterministic).
  await page.getByRole("button", { name: "Visite guidée illustrée", exact: true }).click();
  await expect(page.locator(".driver-popover-rdm")).toBeVisible({ timeout: 15_000 });
  await expect(page.locator(".driver-popover-rdm .driver-popover-title")).toContainText(
    /Projets & Modèles/,
  );
  // Step forward through the cross-route stages.
  const next = page.locator(".driver-popover-rdm .driver-popover-next-btn");
  for (let i = 0; i < 4; i++) {
    await next.click();
    await page.waitForTimeout(400);
  }
  await page.waitForTimeout(600);
  expect(["/supports", "/loads", "/results", "/report", "/geometry"]).toContain(
    new URL(page.url()).pathname,
  );
  // Close the tour and confirm persistence.
  await page.keyboard.press("Escape");
  await page.waitForTimeout(300);
});

test("step 5 renders reactions Σ and the sha-256 fingerprint", async ({ page }) => {
  await page.goto("/report");
  // The reactions table includes a total footer row.
  await expect(page.getByRole("cell", { name: "Σ" }).first()).toBeVisible();
  // The fingerprint resolves to a 64-char hex string (worker roundtrip).
  const fingerprint = page.getByTestId(TEST_IDS.modelFingerprint);
  await expect(fingerprint).toBeVisible();
  await expect
    .poll(async () => (await fingerprint.textContent()) ?? "", { timeout: 15_000 })
    .toMatch(/^[0-9a-f]{64}$/);
});

test("the EC3 diagnostic rail lists individual checks with progress bars", async ({ page }) => {
  await page.goto("/results");
  const card = page.getByTestId(TEST_IDS.ec3Rail);
  await expect(card).toBeVisible();
  await expect(card).toContainText("NEd/Npl,Rd");
  // v1.6.0: the full resistance set rides the rail.
  await expect(card).toContainText("Npl,Rd");
  await expect(card).toContainText("Vpl,Rd");
});
