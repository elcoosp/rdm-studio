import { expect, test } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { BRAND_URLS } from "@rdm-studio/ui/brand";

/**
 * v2.1.0 commercial layer E2E (G6): the legal surface at `/legal` and the
 * Offline Pro licence modal with 1-click demo activation, both served by
 * apps/web. The landing page (`/`) and pricing (`#tarifs`) moved to
 * `apps/site` — `/` in the studio PWA redirects to `/geometry`.
 */

test("the studio header Réglages popover opens over the 3D stage", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/geometry");
  // v2.1.2: the portal SettingsPopover is reliably clickable above the
  // persistent 3D stage (519229b audit fix).
  await page.getByRole("button", { name: /Réglages/ }).click();
  await expect(page.getByTestId(TEST_IDS.settingsPopover)).toBeVisible();
  await expect(page.getByText("Annexe nationale")).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.settingsPDelta).getByRole("switch")).toBeVisible();
  await page.keyboard.press("Escape");
});

test("licence badge opens the Open Source & firm branding modal", async ({ page }) => {
  await page.setViewportSize({ width: 1920, height: 900 });
  await page.goto("/legal");
  await expect(page.getByTestId(TEST_IDS.licenseBadge)).toContainText("Open Source");
  await page.getByTestId(TEST_IDS.licenseBadge).click();
  await expect(page.getByTestId(TEST_IDS.licenseModal)).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.licenseEdition)).toContainText("0 €");
});

test("legal page covers LCEN, CGU/CGV, RGPD and the responsibility clause", async ({ page }) => {
  await page.setViewportSize({ width: 1440, height: 900 });
  await page.goto("/legal");
  await expect(page.getByText("Mentions légales (LCEN)").first()).toBeVisible();
  await expect(
    page.getByText("Conditions Générales d'Utilisation & de Vente").first(),
  ).toBeVisible();
  await expect(page.getByText("Politique de Confidentialité RGPD").first()).toBeVisible();
  await expect(
    page.getByText("Clause de Responsabilité Technique Ingénieur").first(),
  ).toBeVisible();
  // The header hands documentation off to the Starlight package (NOT
  // bundled inside the PWA) — an external link to the docs host.
  await expect(page.getByTestId(TEST_IDS.docsLink)).toHaveAttribute(
    "href",
    `${BRAND_URLS.docs.replace(/\/+$/, "")}/`,
  );
  // The RGPD anchor from the footer scrolls to the section.
  await page.goto("/legal");
  await page.getByRole("link", { name: "Confidentialité RGPD" }).first().click();
  await expect(page).toHaveURL(/rgpd/);
});
