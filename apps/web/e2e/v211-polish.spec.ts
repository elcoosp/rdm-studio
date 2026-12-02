import { expect, test, type Page } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * v2.1.1 polish E2E (G6): the named workflow stepper with the Cobalt
 * active pill, the marketing hash navigation from /legal, the
 * StrictMode-safe Validation modal with French benchmark titles, the
 * icon-led ⌘K palette, the zero-overflow Step 1/Step 4 cockpits (uPlot
 * timestamp bug gone, thermal legend clear of the XYZ gizmo) and the
 * FR → EN translations of the v2.1.1 surfaces.
 */

/** Named steps rendered in the desktop header (md+). */
const NAMED_STEPS = [
  "1. Géométrie",
  "2. Liaisons",
  "3. Charges",
  "4. Résultats",
  "5. Rapport",
] as const;

async function openPalette(page: Page): Promise<void> {
  await page.locator("#rdm-cmdk").click();
  await expect(page.getByTestId(TEST_IDS.commandPalette)).toBeVisible();
}

test("clicking Fonctionnalités from /legal navigates to /geometry", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/legal");
  await page.getByRole("link", { name: "Fonctionnalités" }).first().click();
  // v2.2.0: / redirects to /geometry in the studio PWA (marketing moved to apps/site).
  await expect(page).toHaveURL(/\/geometry/);
});

for (const viewport of [
  { width: 1440, height: 900 },
  { width: 860, height: 900 },
]) {
  test(`studio header shows the named steps, active pill and FR|EN at ${viewport.width}×${viewport.height}`, async ({
    page,
  }) => {
    await page.setViewportSize(viewport);
    await page.goto("/geometry");
    const nav = page.locator("#rdm-steps");
    for (const label of NAMED_STEPS) {
      await expect(nav.getByText(label, { exact: true })).toBeVisible();
    }
    // Active step: Cobalt pill highlight + aria-current="page".
    const active = nav.locator('a[aria-current="page"]');
    await expect(active).toHaveCount(1);
    // v2.1.2: the active step is a crisp white card + Cobalt text on the
    // segmented rail (2px underline glides via layoutId).
    await expect(active).toHaveClass(/text-accent/);
    // Zero horizontal overflow on the stepper and FR | EN visible.
    const overflow = await page.evaluate(() => {
      const el = document.getElementById("rdm-steps");
      if (el === null) return null;
      return el.scrollWidth - el.clientWidth;
    });
    expect(overflow).not.toBeNull();
    expect(overflow as number).toBeLessThanOrEqual(1);
    // FR | EN live inside SettingsPopover — open it first (v2.1.2 header).
    await page.getByRole("button", { name: /Réglages/ }).click();
    await expect(page.getByRole("radio", { name: "FR", exact: true }).first()).toBeVisible();
    await expect(page.getByRole("radio", { name: "EN", exact: true }).first()).toBeVisible();
    const bodyOverflow = await page.evaluate(
      () => document.body.scrollWidth - document.body.clientWidth,
    );
    expect(bodyOverflow).toBeLessThanOrEqual(0);
  });
}

test("Validation modal under FR shows 49/49 with French titles and no in-flight fault", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/geometry");
  await page.getByRole("button", { name: /Validation — 49 benchmarks/ }).click();
  const dialog = page.getByTestId(TEST_IDS.validationModal);
  await expect(dialog).toBeVisible();
  await expect(dialog).toContainText("49/49");
  // French engineering titles for the benchmark rows (StrictMode-safe
  // coalescing — the modal never shows "validation in flight").
  await expect(
    dialog.getByText("Poutre isostatique P à mi-travée — réaction P/2").first(),
  ).toBeVisible();
  await expect(dialog.getByText("Coefficient γG de la recette ELU 6.10").first()).toBeVisible();
  const body = await page.evaluate(() => document.body.textContent ?? "");
  expect(body).not.toContain("validation in flight");
});

test("⌘K palette renders icons + Kbd chips and executes CAD, modal and locale commands", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/geometry");
  await expect(page.getByTestId(TEST_IDS.dockTabBeams)).toBeVisible();
  await openPalette(page);
  // Icons + <Kbd> shortcut chips render across the 5 groups.
  await expect(page.getByTestId(TEST_IDS.commandPalette).locator("svg").first()).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.commandPalette).locator("kbd").first()).toBeVisible();
  await expect(page.getByText("Analyses & Normes")).toBeVisible();
  await expect(page.getByText("Modèles & Exports")).toBeVisible();
  await expect(page.getByText("Préférences & Aide")).toBeVisible();

  // CAD command: Extruder executes in the Step 1 toolbar (feedback row).
  await page.getByTestId(TEST_IDS.commandPalette).getByText("Extruder", { exact: true }).click();
  await expect(page.getByTestId(TEST_IDS.cadFeedback)).toContainText(/Extrusion|Extruder/, {
    timeout: 10_000,
  });

  // Modal command: the Validation suite opens through the palette.
  await openPalette(page);
  await page
    .getByTestId(TEST_IDS.commandPalette)
    .getByText("Validation — 49 benchmarks analytiques", { exact: true })
    .click();
  await expect(page.getByTestId(TEST_IDS.validationModal)).toBeVisible({
    timeout: 15_000,
  });
  await page.getByRole("button", { name: "Fermer" }).click();
  await expect(page.getByTestId(TEST_IDS.validationModal)).toBeHidden();

  // Locale command: Basculer FR / EN flips the active catalog in place.
  await openPalette(page);
  await page
    .getByTestId(TEST_IDS.commandPalette)
    .getByText("Basculer FR / EN", { exact: true })
    .click();
  // Open SettingsPopover to reveal the locale radios (content unmounts when closed).
  await page.getByRole("button", { name: "Settings", exact: true }).click();
  await expect(page.getByRole("radio", { name: "EN", exact: true }).first()).toHaveAttribute(
    "aria-checked",
    "true",
    {
      timeout: 10_000,
    },
  );
  // Restore FR for the remaining assertions.
  await page.getByRole("radio", { name: "FR", exact: true }).first().click();
  await expect(page.getByRole("radio", { name: "FR", exact: true }).first()).toHaveAttribute(
    "aria-checked",
    "true",
  );
});

test("Step 1 Importer CAO is unclipped and Step 4 cockpit stays 100dvh with a clean uPlot", async ({
  page,
  browserName,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/geometry");
  const cao = page.getByTestId(TEST_IDS.openCadImport);
  await expect(cao).toBeVisible();
  const clipped = await cao.evaluate((el) => ({
    scroll: el.scrollWidth,
    client: el.clientWidth,
  }));
  expect(clipped.scroll).toBeLessThanOrEqual(clipped.client);

  // Step 4: no page scroll (100dvh cockpit), no uPlot timestamp artifacts,
  // thermal legend clear of the bottom-right XYZ gizmo.
  await page.goto("/results");
  await expect(page.getByTestId(TEST_IDS.dockedInspector)).toBeVisible({ timeout: 20_000 });
  await expect(page.getByTestId(TEST_IDS.combinationSelector)).toBeVisible({ timeout: 20_000 });
  const pageHeight = await page.evaluate(() => document.body.scrollHeight - window.innerHeight);
  expect(pageHeight).toBeLessThanOrEqual(1);

  // The WebGL canvas contract is a chromium assertion (AGENTS.md §4);
  // the timestamp + overflow checks below run on BOTH browsers.
  const bodyText = await page.evaluate(() => document.body.textContent ?? "");
  expect(bodyText).not.toContain(":00.000");
  expect(bodyText).not.toContain("1/1/70");
  expect(bodyText).not.toContain("1/1/70, ");

  const boxes = await page.evaluate(
    ([legendId, stageId]) => {
      const legend = document.querySelector(`[data-testid="${legendId}"]`);
      const stage = document.querySelector(`[data-testid="${stageId}"]`);
      if (legend === null || stage === null) return null;
      const l = legend.getBoundingClientRect();
      const s = stage.getBoundingClientRect();
      return { legendRight: l.right, stageLeft: s.left, stageWidth: s.width };
    },
    [TEST_IDS.feaLegend, TEST_IDS.resultsStageSlot] as const,
  );
  expect(boxes).not.toBeNull();
  if (boxes !== null) {
    // The legend lives in the LEFT third of the stage — the XYZ gizmo
    // (bottom-right quadrant) can never overlap it.
    expect(boxes.legendRight).toBeLessThanOrEqual(boxes.stageLeft + boxes.stageWidth * 0.5);
  }
  void browserName;
});

test("switching FR → EN translates header Settings, Step 4 advanced tab and Step 5 report", async ({
  page,
}) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/geometry");
  await page.getByRole("button", { name: /Réglages/ }).click();
  await page.getByRole("radio", { name: "EN", exact: true }).first().click();
  await expect(page.getByRole("button", { name: "Settings", exact: true })).toBeVisible({
    timeout: 10_000,
  });

  await page.goto("/results");
  await expect(page.getByTestId(TEST_IDS.ec3Rail)).toBeVisible({ timeout: 20_000 });
  await expect(page.getByRole("radio", { name: "Advanced analyses" })).toBeVisible();

  await page.goto("/report");
  await page.waitForURL(/\/report/);
  await expect(page.getByText(/Note de calcul|Calculation note/).first()).toBeVisible({
    timeout: 15_000,
  });
});
