import { expect, test, type Page } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * M10 — RDM7 solver contracts (Session 2/3 follow-up): elastic springs,
 * imposed settlements, tension-only axial behaviour, the 49/49
 * analytical benchmark certificate (RDM6/RDM7 filter) and the EN 1990
 * Min/Max envelope views. Runs on chromium + firefox.
 */

/** Expands an ExpandablePanel contract block (`data-open` attribute). */
async function expandPanel(page: Page, testId: string): Promise<void> {
  const panel = page.getByTestId(testId);
  const trigger = panel.locator("button[aria-expanded]").first();
  if ((await trigger.getAttribute("aria-expanded")) !== "true") {
    await trigger.click();
  }
  await expect(panel).toHaveAttribute("data-open", "true");
}

test("elastic spring support: kz preset reaches the support row", async ({ page }) => {
  await page.goto("/supports?node=1");
  await expect(page.getByTestId(TEST_IDS.springSection)).toBeVisible();
  await expandPanel(page, "elastic-springs-panel");
  // 1-click preset seeds kz = 1000 kN/m, then the explicit apply commits it.
  await page.getByTestId(TEST_IDS.presetElastic).click();
  await page.getByTestId(TEST_IDS.applySprings1).click();
  await expect(page.getByTestId(TEST_IDS.supportRow1)).toBeVisible();
});

test("imposed settlement applies on the locked DOFs (Δ badge)", async ({ page }) => {
  await page.goto("/supports?node=1");
  await expect(page.getByTestId(TEST_IDS.settlementSection)).toBeVisible();
  await expandPanel(page, "support-settlement-panel");
  // Node 1 locks Ux / Uz / Ry in the demo model: Δuz is editable.
  const uzField = page
    .getByTestId(TEST_IDS.settlementFields1)
    .locator("label")
    .nth(2)
    .locator('input[type="text"]');
  await expect(uzField).toBeEditable();
  await uzField.fill("5");
  await page.getByTestId(TEST_IDS.applySettlement1).click();
  await expect(page.getByTestId(TEST_IDS.settlementBadge1)).toBeVisible();
});

test("tension-only / compression-only axial behaviour toggle", async ({ page }) => {
  await page.goto("/geometry?beam=1");
  const control = page.getByTestId(TEST_IDS.beamAxialBehavior);
  await expect(control).toBeVisible();
  // SegmentedControl exposes overlaid role=radio buttons (aria-checked).
  await control.getByRole("radio", { name: "Tirant" }).click();
  await expect(control.getByRole("radio", { name: "Tirant" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  // Back to the standard frame element: the model still solves.
  await control.getByRole("radio", { name: "Standard" }).click();
  await expect(control.getByRole("radio", { name: "Standard" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await page.goto("/results");
  await expect(page.getByTestId(TEST_IDS.combinationSelector)).toBeVisible();
});

test("validation certificate shows 49/49 with the RDM6/RDM7 filter pill", async ({ page }) => {
  await page.goto("/results");
  await expect(page.getByTestId(TEST_IDS.combinationSelector)).toBeVisible();
  await page.evaluate(() => window.dispatchEvent(new Event("rdm-open-validation")));
  const modal = page.getByTestId(TEST_IDS.validationModal);
  await expect(modal).toBeVisible();
  // The 8 Debard RDM6/RDM7 closed-form benchmarks join the 41 legacy ones.
  await expect(modal.getByText("49/49")).toBeVisible();
  await modal.getByTestId(TEST_IDS.filterRdm6).click();
  await expect(modal.getByRole("radio", { name: "RDM6 / RDM7 (8)" })).toBeVisible();
  await expect(modal.getByText("RDM6 / RDM7 (Debard)")).toBeVisible();
});

test("EN 1990 Min/Max envelope view renders the callout overlays", async ({
  page,
  browserName,
}) => {
  test.skip(browserName === "firefox", "WebGL disabled on Firefox in playwright.config.ts");
  await page.goto("/results");
  const selector = page.getByTestId(TEST_IDS.combinationSelector);
  await expect(selector).toBeVisible();
  await selector.click();
  await page.getByText("Enveloppe ELU (Min/Max)").click();
  // Floating extremum pills pin the members under the envelope view.
  await expect(page.locator('[data-testid^="envelope-callout-"]').first()).toBeVisible();
});

test("load-case manager adds an elementary case and generates combinations", async ({ page }) => {
  await page.goto("/loads");
  await expect(page.getByTestId(TEST_IDS.loadCaseManager)).toBeVisible();
  await expandPanel(page, "load-case-manager-panel");
  await page.getByTestId(TEST_IDS.addLoadCase).click();
  // The default new-case code is Q2 (EN 1990 Annex A1 ψ presets).
  await expect(page.getByTestId(TEST_IDS.loadCaseManager)).toContainText("Exploitation (Q)");
  await page.getByTestId(TEST_IDS.generateCombinations).click();
  await expect(page.getByTestId(TEST_IDS.loadCaseManager)).toContainText("1.35G + 1.50Q");
});

test("beam-theory toggle switches Timoshenko / Bernoulli", async ({ page }) => {
  await page.goto("/results");
  // Open SettingsPopover via the Réglages trigger (the rdm-open-settings
  // event is not reliably delivered in headless).
  await page.getByRole("button", { name: /Réglages/ }).click();
  const toggle = page.getByTestId(TEST_IDS.shearDeformationToggle);
  await expect(toggle).toBeVisible();
  await toggle.getByRole("radio", { name: "Bernoulli" }).click();
  await expect(toggle.getByRole("radio", { name: "Bernoulli" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  await toggle.getByRole("radio", { name: "Timoshenko" }).click();
  await expect(toggle.getByRole("radio", { name: "Timoshenko" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
});
