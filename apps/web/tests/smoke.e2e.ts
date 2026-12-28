import { test } from "@e2e-dev/web";
import { expect } from "e2e";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

test("app opens", async ({ app, screen }) => {
  await app.open("/");
  await expect(screen.getByRole("main")).toBeVisible();
});

test("supports mounts the 3D viewport and RDM 7 presets", async ({ app, screen }) => {
  await app.open("/supports");
  await expect(screen.getByTestId(TEST_IDS.viewportCanvas)).toBeVisible();
  await expect(screen.getByTestId(TEST_IDS.presetEncastrement)).toBeVisible();
  await expect(screen.getByTestId(TEST_IDS.presetRotule)).toBeVisible();
  await expect(screen.getByTestId(TEST_IDS.presetAppuiSimpleZ)).toBeVisible();
  await expect(screen.getByTestId(TEST_IDS.presetGlissiere)).toBeVisible();
  await expect(screen.getByTestId(TEST_IDS.kinematicStatus)).toContainText(
    /Isostatique|Hyperstatique/,
  );
});
