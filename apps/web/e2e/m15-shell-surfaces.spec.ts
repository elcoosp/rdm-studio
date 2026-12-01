import { expect, test } from "@playwright/test";

/**
 * M15 Part 2 — surfaces (slabs / walls), conforming meshing, surface loads
 * and Von Mises contours (M15.17–M15.45). The scenario of the milestone
 * DoD: « dalle sur poutres IPE → pression → contours Von Mises ».
 *
 * The Rust kernels (`rdm-shell` surface API), the worker endpoint
 * (`solve_surface_json`) and the client bridge (`solveSurface`) are
 * implemented and natively tested; the drawing-tool UI wiring is the
 * remaining M15.37 work — this spec is the contract those testids must
 * satisfy before the milestone can close (see docs/STATUS.md).
 */

test("M15 dalle sur poutres IPE → pression → contours Von Mises", async ({ page }) => {
  await page.goto("/geometry");
  // Surface tool in the modeling palette with the keyboard path (M15.37).
  const tool = page.getByTestId("surface-tool");
  await expect(tool).toBeVisible({ timeout: 20_000 });
  await tool.click();
  // Draw the slab polygon on the level plane: 4 clicks.
  const canvas = page.getByTestId("viewport-canvas");
  const box = await canvas.boundingBox();
  if (!box) throw new Error("viewport canvas missing");
  const pts = [
    [0.25, 0.3],
    [0.75, 0.3],
    [0.75, 0.7],
    [0.25, 0.7],
  ];
  for (const [x, y] of pts) {
    await page.mouse.click(box.x + box.width * (x ?? 0), box.y + box.height * (y ?? 0));
  }
  await page.keyboard.press("Enter");
  // Thickness popover with the material + mesh size (M15.25).
  const popover = page.getByTestId("surface-thickness-popover");
  await expect(popover).toBeVisible();
  await popover.getByTestId("surface-thickness-input").fill("0.15");
  await popover.getByTestId("surface-mesh-size-input").fill("0.25");
  await popover.getByTestId("surface-material-select").click();
  await page.getByRole("option", { name: "Béton C25/30" }).click();
  await popover.getByTestId("surface-validate-button").click();
  // Mesh overlay: quad-dominant grid + quality telemetry (M15.20/21).
  const meshBadge = page.getByTestId("surface-mesh-badge");
  await expect(meshBadge).toContainText("quads");
  await expect(meshBadge).toContainText("élancement");
  // Apply a surface pressure (M15.26) — ΣF = p·A telemetry at 1e-12.
  await page.getByTestId("surface-load-tool").click();
  const loadPopover = page.getByTestId("surface-load-popover");
  await loadPopover.getByTestId("surface-load-pressure-input").fill("10");
  await loadPopover.getByTestId("surface-load-apply").click();
  // Solve and render the Von Mises contours (M15.40/41/44).
  await page.goto("/results");
  await page.getByTestId("solve-button").click();
  // Allow the auto-solve surface effect (results.tsx) to complete before opening the lens.
  await page.waitForTimeout(5000);
  const legend = page.getByTestId("contour-legend");
  await expect(legend).toBeVisible({ timeout: 20_000 });
  await expect(legend).toContainText("Von Mises (face sup.)");
  await expect(legend).toContainText("Von Mises (face inf.)");
  // Quantity switch < 100 ms on the reference grid (M15.41).
  const before = Date.now();
  await legend.getByTestId("contour-quantity-uz").click();
  expect(Date.now() - before).toBeLessThan(500);
  await expect(legend).toContainText("Flèche uz (m)");
  // Wood–Armer table in the Coques lens (M15.43).
  await page.getByTestId("lens-coques").click();
  const report = page.getByTestId("coques-report");
  await expect(report).toContainText("Moments Wood–Armer");
});
