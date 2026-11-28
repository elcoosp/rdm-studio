import { expect, test } from "@playwright/test";

/**
 * M13 — `Nouveautés` (What's New) dialog with driver.js spotlight tours and
 * the Visual 2D FEM studio (plane stress/strain + DKT plate bending).
 * Runs on chromium + firefox.
 */

test("M13.1 Nouveautés dialog: timeline, GitHub pill, watermark & spotlight tour", async ({
  page,
}) => {
  await page.goto("/geometry");
  // The 48px header trigger is visible with the pulsing cobalt dot
  // (fresh E2E browser → localStorage["rdm-whats-new-seen"] unset).
  const trigger = page.getByTestId("whats-new-trigger");
  await expect(trigger).toBeVisible({ timeout: 20_000 });
  await expect(page.getByTestId("whats-new-dot")).toBeVisible();
  await trigger.click();
  const modal = page.getByTestId("whats-new-modal");
  await expect(modal).toBeVisible();
  // The timeline lists the five surfaced releases, newest marked Actuelle.
  const timeline = page.getByTestId("whats-new-timeline");
  await expect(timeline).toContainText("v2.5.0");
  await expect(timeline).toContainText("Actuelle");
  await expect(timeline).toContainText("v2.4.0");
  await expect(timeline).toContainText("v2.1.0");
  // Switching v2.5.0 → v2.4.0 re-renders the hero + cards.
  await page.getByTestId("whats-new-version-v2.4.0").click();
  await expect(modal).toContainText("Sections composées, diagramme σ(z) & notes .docx");
  await expect(modal.getByTestId("whats-new-card")).toHaveCount(4);
  // Monospace GitHub tag pill with the short sha, clickable.
  const pill = page.getByTestId("whats-new-release-pill");
  await expect(pill).toBeVisible();
  const href = await pill.getAttribute("href");
  expect(href).toContain("github.com/elcoosp/rdm-studio/releases/tag/v2.4.0");
  // Semi-transparent isometric illustration watermark on the hero pane.
  const watermark = page.getByTestId("whats-new-illustration");
  await expect(watermark).toBeAttached();
  await expect(watermark).toHaveClass(/opacity-15/);
  // Back to the current release: `Voir dans l'interface →` on the grouped
  // optimizer card closes the modal, navigates to /results?modal=optim and
  // launches the 2-step driver.js spotlight popover.
  await page.getByTestId("whats-new-version-v2.5.0").click();
  const card = modal.locator('[data-testid="whats-new-card"]', {
    hasText: "Groupes de membres",
  });
  await card.getByTestId("whats-new-cta").click();
  await expect(modal).toHaveCount(0);
  await expect(page.locator(".driver-popover-rdm")).toBeVisible({ timeout: 20_000 });
  const popover = page.locator(".driver-popover-rdm");
  await expect(popover).toContainText("Étape 1 / 2");
  await expect(popover).toContainText("Suivant →");
  // Step 2 spotlights the header ⌘K palette button.
  await popover.getByText("Suivant →").click();
  await expect(popover).toContainText("Étape 2 / 2");
  await popover.getByText("Terminer").click();
  await expect(page.locator(".driver-popover-rdm")).toHaveCount(0);
  // The dialog marks the release seen: the dot is gone on next mount.
  await page.reload();
  await expect(page.getByTestId("whats-new-dot")).toHaveCount(0);
});

test("M13.3 2D FEM studio: Kirsch perforated plate fringe + Kt telemetry", async ({
  page,
}) => {
  await page.goto("/geometry");
  const trigger = page.getByTestId("open-fem2d-studio");
  await expect(trigger).toBeVisible({ timeout: 20_000 });
  await trigger.click();
  const studio = page.getByTestId("fem2d-studio");
  await expect(studio).toBeVisible();
  // Kirsch preset: uniaxial traction on the perforated plate.
  await expect(studio).toContainText("Plaque trouée (Kt Kirsch)");
  const viewport = page.getByTestId("fem2d-viewport");
  await expect(viewport).toBeVisible();
  // The fringe renders as colored SVG triangles once the solve returns.
  const triangles = viewport.locator("polygon");
  await expect(triangles.first()).toBeAttached({ timeout: 30_000 });
  const count = await triangles.count();
  expect(count).toBeGreaterThan(50);
  // Telemetry: nodes/elements + Kirsch Kt in the 2–3.85 band (CST mesh).
  const telemetry = page.getByTestId("fem2d-telemetry");
  await expect(telemetry).toContainText("Kt", { timeout: 20_000 });
  await expect(telemetry).toContainText("CST");
  // Wireframe toggle flips triangle strokes.
  await expect(viewport.locator("polygon").first()).toHaveAttribute("stroke", /rgba/);
  await page.getByTestId("fem2d-wireframe").click();
  await expect(viewport.locator("polygon").first()).toHaveAttribute("stroke", "none");
  // Legend colorbar renders the 5 thermal tiers.
  await expect(page.getByTestId("fem2d-legend-tiers").locator("span")).toHaveCount(5);
});

test("M13.3 2D FEM studio: simply-supported slab bending preset (w, m_x)", async ({
  page,
}) => {
  await page.goto("/geometry");
  await page.getByTestId("open-fem2d-studio").click();
  const studio = page.getByTestId("fem2d-studio");
  await expect(studio).toBeVisible();
  await page.getByTestId("fem2d-preset").click();
  await page.getByRole("option", { name: /Dalle rectangulaire appuyée/ }).click();
  // The theory switches to plate bending and the w fringe becomes available.
  await expect(studio).toContainText("Flexion de plaque");
  const viewport = page.getByTestId("fem2d-viewport");
  const triangles = viewport.locator("polygon");
  await expect(triangles.first()).toBeAttached({ timeout: 30_000 });
  // Field selector exposes the plate fields; pick m_x and re-render.
  await page.getByTestId("fem2d-field").click();
  await page.getByRole("option", { name: "Moment m_x", exact: true }).click();
  await expect(viewport.locator("polygon").first()).toBeAttached({ timeout: 20_000 });
  // Telemetry: peak moment in N·m/m + DKT tag.
  const telemetry = page.getByTestId("fem2d-telemetry");
  await expect(telemetry).toContainText("m_max", { timeout: 20_000 });
  await expect(telemetry).toContainText("DKT");
  await expect(page.getByTestId("fem2d-legend-tiers").locator("span")).toHaveCount(5);
});
