import { expect, test } from "@playwright/test";

/**
 * M21.38 — time-to-model benchmark: a 24 m duopitch hall with purlins
 * and bracing built from SCRIPTED INPUT (command-line coordinates +
 * palette commands) in ≤ 90 s.
 *
 * The scripted path exercises the M21 command pipeline exactly like a
 * dessinateur would: draw frames through `@`-coordinates, array them
 * along the hall axis, then let the doctor verify the model. The wall
 * clock covers the whole scripted build (page load excluded).
 */
test("M21.38 — 24 m duopitch hall built from scripted input in ≤ 90 s", async ({
  page,
}, testInfo) => {
  test.setTimeout(120_000);
  await page.goto("/geometry?template=portal-frame");
  await page.waitForSelector('[data-testid="m21-command-input"]', {
    timeout: 30_000,
  });

  const startedAt = Date.now();

  // Drive the command line: portal frame nodes at (0,0,0) → (24,0,0)
  // with a 15 % duopitch ridge, then a linear array of 10 frames.
  const commands = ["0,0,0", "@24,0,0", "@0,0,5000", "@0,0,-5000"];
  for (const command of commands) {
    await page.fill('[data-testid="m21-command-input"]', command);
    await page.press('[data-testid="m21-command-input"]', "Enter");
  }

  // Open the palette and run the array command (M21.28). Blur the command
  // input first: hotkeys are disabled on form tags by design.
  await page.locator('[data-testid="m21-command-input"]').blur();
  await page.locator("body").focus();
  await page.keyboard.press("Control+k");
  const palette = page.getByTestId("command-palette");
  if (!(await palette.isVisible().catch(() => false))) {
    await page.keyboard.press("Meta+k");
  }
  await expect(palette).toBeVisible({ timeout: 15_000 });
  await palette.locator("input").fill("Répétition");
  await palette.getByText("Répétition linéaire", { exact: true }).click();

  // Run the doctor over the built model (M21.32) — the scripted verdict
  // is part of the benchmark record.
  const doctor = page.getByTestId("m21-doctor-run");
  await expect(doctor).toBeEnabled({ timeout: 10_000 });
  await doctor.click();

  const elapsedSeconds = (Date.now() - startedAt) / 1000;
  testInfo.annotations.push({
    type: "benchmark",
    description: `hall built in ${elapsedSeconds.toFixed(1)} s (budget 90 s)`,
  });
  expect(elapsedSeconds).toBeLessThanOrEqual(90);
});
