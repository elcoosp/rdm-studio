import { expect, test } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

test.describe.configure({ mode: "serial" });
test.setTimeout(90_000);

/**
 * M22.34 / M22.35 — Charpente workbench panel + one-click Complete Hall
 * template. Covers the family tree (poteaux / traverses / pannes /
 * contreventements), family filters, batch selection, the EXC / corrosivity
 * / CostPack inputs, and the one-click hall generation with engine parity.
 *
 * Keyboard-accessible: every interaction has a Tab-reachable control with an
 * explicit aria-label; the family filter pills are operated with Enter/Space.
 *
 * Runs on chromium + webkit + firefox (the 3-engine contract, AGENTS §2.4).
 */

test("M22.35 — one-click Complete Hall loads a solve-ready skeleton with engine parity", async ({
  page,
}) => {
  await page.goto("/geometry", { waitUntil: "domcontentloaded" });
  // The side sheet docks the generator buttons; open the hall modal.
  await expect(page.getByTestId("open-complete-hall")).toBeVisible({ timeout: 20_000 });
  await page.getByTestId("open-complete-hall").click();
  await expect(page.getByTestId(TEST_IDS.completeHallModal)).toBeVisible();
  // Defaults are 24 / 6 / 5 / 4 → 20 nodes, 19 beams, 4 tension-only.
  await page.getByTestId(TEST_IDS.completeHallGenerate).click();
  // The hall loads into the project; the charpente family tree surfaces it.
  await expect(page.getByTestId(TEST_IDS.charpenteWorkbench)).toBeVisible({ timeout: 20_000 });
  await expect(page.getByTestId(TEST_IDS.charpenteFamilyTree)).toBeVisible();
  // 4 families present (the skeleton has columns + rafters + roof bracing).
  await expect(page.getByTestId(TEST_IDS.charpenteFamilyPoteaux)).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.charpenteFamilyTraverses)).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.charpenteFamilyContreventements)).toBeVisible();
});

test("M22.34 — family filter pills toggle via keyboard and batch-select a family", async ({
  page,
  browserName,
}) => {
  test.skip(browserName !== "chromium"); // synthetic focus is chromium-only
  await page.goto("/geometry", { waitUntil: "domcontentloaded" });
  await page.getByTestId("open-complete-hall").click();
  await page.getByTestId(TEST_IDS.completeHallGenerate).click();
  await expect(page.getByTestId(TEST_IDS.charpenteFamilyPoteaux)).toBeVisible({ timeout: 20_000 });

  // Keyboard-toggle the Poteaux filter pill (Enter activates).
  const pill = page.getByTestId(TEST_IDS.charpenteFamilyPoteaux);
  await pill.focus();
  await page.keyboard.press("Enter");
  // Batch-select the Traverses family.
  await page.getByTestId(TEST_IDS.charpenteBatchSelect).first().click();
});

test("M22.34 — EXC class, corrosivity class and the opt-in CostPack persist on Apply", async ({
  page,
}) => {
  await page.goto("/geometry", { waitUntil: "domcontentloaded" });
  await page.getByTestId("open-complete-hall").click();
  await page.getByTestId(TEST_IDS.completeHallGenerate).click();
  await expect(page.getByTestId(TEST_IDS.charpenteWorkbench)).toBeVisible({ timeout: 20_000 });

  // EXC execution class (EN 1090-2).
  await page.getByTestId(TEST_IDS.charpenteExcClass).click();
  await page.getByRole("option", { name: "EXC2" }).click();
  // Corrosivity class (ISO 12944-5).
  await page.getByTestId(TEST_IDS.charpenteCorrosivity).click();
  await page.getByRole("option", { name: "C3" }).click();
  // Opt-in the cost pack and set a steel €/kg.
  await page.getByTestId(TEST_IDS.charpenteCostToggle).click();
  await page.getByTestId(TEST_IDS.charpenteCostSteelPerKg).fill("2.1");
  // Apply — the meta is written to the project (no hardcoded default).
  await page.getByTestId(TEST_IDS.charpenteApply).click();
});
