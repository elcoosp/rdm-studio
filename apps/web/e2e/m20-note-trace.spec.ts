import { TEST_IDS } from "@rdm-studio/ui/testIds";
import { expect, test, type Page } from "./fixtures";
import { readFileSync } from "node:fs";
import { enableProPlan } from "./proLicense";

test.beforeEach(async ({ page }) => {
  await enableProPlan(page);
});

/**
 * M20 — calculation graph & BET-grade note de calcul (v3.1.0):
 * the "Why?" trace explorer drawer, the BET .docx / PDF/A exports, the
 * Ed25519 checker-visa signing and the tampered-note detection.
 */

test.describe.configure({ timeout: 180_000 });

async function openNoteExportTab(page: Page): Promise<void> {
  const tab = page.getByTestId(TEST_IDS.noteTabExport);
  await expect(tab).toBeVisible({ timeout: 30_000 });
  await expect(async () => {
    await tab.click();
    await expect(tab).toHaveAttribute("aria-checked", "true", { timeout: 2_000 });
  }).toPass({ timeout: 30_000 });
  await expect(page.getByTestId(TEST_IDS.noteG9Run)).toBeVisible({ timeout: 30_000 });
}

test("the Why drawer resolves the full traceability chain of a check ratio", async ({ page }) => {
  await page.goto("/results");
  // Wait for the auto-solve to populate the EC3 rail (checks render with
  // the why-check-N triggers once a governing member is inspected).
  const trigger = page.getByTestId(/^why-check-\d+$/).first();
  await expect(trigger).toBeVisible({ timeout: 45_000 });
  // M20.10 keyboard path: focus + Enter opens the drawer too.
  await trigger.focus();
  await page.keyboard.press("Enter");
  await expect(page.getByTestId(TEST_IDS.whyDrawer)).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.whyChain)).toBeVisible({ timeout: 90_000 });
  // The chain renders EVERY node kind of the transitive closure: the
  // check root, at least one formula, and the normative clause.
  await expect(page.getByTestId(TEST_IDS.whyNodeCheck).first()).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.whyNodeFormula).first()).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.whyNodeClause).first()).toBeVisible();
  // Escape closes (keyboard path).
  await page.keyboard.press("Escape");
  await expect(page.getByTestId(TEST_IDS.whyDrawer)).toHaveCount(0);
});

test("the Why drawer opens from the report EC3 table", async ({ page }) => {
  await page.goto("/report");
  const trigger = page.getByTestId(/^why-(report|elu)-\d+$/).first();
  await expect(trigger).toBeVisible({ timeout: 45_000 });
  await trigger.click();
  await expect(page.getByTestId(TEST_IDS.whyDrawer)).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.whyChain)).toBeVisible({ timeout: 90_000 });
});

test("BET note exports a native .docx with real OOXML bytes", async ({ page }) => {
  test.setTimeout(90_000);
  await page.goto("/report");
  await openNoteExportTab(page);
  // G9 gate first (the export is blocked while violations exist).
  await page.getByTestId(TEST_IDS.noteG9Run).click();
  await expect(page.getByTestId(TEST_IDS.noteG9Result)).toBeVisible({ timeout: 45_000 });
  const downloadPromise = page.waitForEvent("download", { timeout: 90_000 });
  await page.getByTestId(TEST_IDS.noteExportDocx).click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toMatch(/\.docx$/);
  const path = await download.path();
  // OOXML: a ZIP container starting with the PK magic.
  const bytes = readFileSync(path!);
  expect(bytes[0]).toBe(0x50);
  expect(bytes[1]).toBe(0x4b);
  const text = bytes.toString("latin1");
  expect(text).toContain("word/document.xml");
});

test("BET note exports PDF/A-oriented bytes", async ({ page }) => {
  test.setTimeout(150_000);
  await page.goto("/report");
  await openNoteExportTab(page);
  await page.getByTestId(TEST_IDS.noteG9Run).click();
  await expect(page.getByTestId(TEST_IDS.noteG9Result)).toBeVisible({ timeout: 60_000 });
  const downloadPromise = page.waitForEvent("download", { timeout: 90_000 });
  await page.getByTestId(TEST_IDS.noteExportPdf).click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toMatch(/\.pdf$/);
  const bytes = readFileSync(await download.path()!);
  expect(bytes.subarray(0, 5).toString("latin1")).toBe("%PDF-");
});

test("Ed25519 visa signs the rendered bytes and detects a tampered note", async ({ page }) => {
  test.setTimeout(90_000);
  await page.goto("/report");
  await openNoteExportTab(page);
  // Render once so the visa signs real document bytes.
  const downloadPromise = page.waitForEvent("download", { timeout: 90_000 });
  await page.getByTestId(TEST_IDS.noteExportDocx).click();
  const download = await downloadPromise;
  const intactPath = await download.path();

  await page.getByTestId(TEST_IDS.noteVisaSign).click();
  await expect(page.getByTestId(TEST_IDS.noteVisaPubkey)).toBeVisible({ timeout: 30_000 });

  // Verify the INTACT note (drag & drop via the file input).
  await page.locator('input[type="file"][accept=".docx,.pdf"]').setInputFiles(intactPath!);
  const result = page.getByTestId(TEST_IDS.noteVerifyResult);
  await expect(result).toBeVisible({ timeout: 30_000 });
  await expect(result).toContainText(/Note vérifiée/);

  // TAMPER one byte of the OOXML package → « visa invalide » + mismatch.
  const original = readFileSync(intactPath!);
  const tampered = Buffer.from(original);
  const offset = tampered.length - 2;
  tampered[offset] = tampered[offset]! ^ 0xff;
  const tamperedPath = `${intactPath}-tampered.docx`;
  const { writeFileSync } = await import("node:fs");
  writeFileSync(tamperedPath, tampered);
  await page.locator('input[type="file"][accept=".docx,.pdf"]').setInputFiles(tamperedPath);
  await expect(result).toContainText(/Échec de vérification/, { timeout: 30_000 });
});

test("the chapter registry loads the engine layout and applies trade presets", async ({ page }) => {
  await page.goto("/report");
  await page.getByTestId(TEST_IDS.noteTabChapitres).click();
  // The canonical 13-chapter BET registry comes from note_layout_json.
  await expect(page.getByTestId(TEST_IDS.noteChapterList)).toBeVisible();
  await expect(
    page.getByTestId(TEST_IDS.noteChapterList).getByTestId(/^note-chapter-/),
  ).toHaveCount(13, {
    timeout: 60_000,
  });
  // Standards chapter carries the « en tête » (first) badge (M20.22).
  await expect(page.getByTestId(TEST_IDS.noteChapterNormesPacks)).toContainText(
    "Normes et référentiel",
  );
  // Applying the naval preset disables assemblages + fondations.
  await page.getByTestId(TEST_IDS.notePresetNaval).click();
  await expect(page.getByTestId(TEST_IDS.noteChapterAssemblages)).toBeVisible();
  const checkbox = page.getByTestId(TEST_IDS.noteChapterAssemblages).locator('[role="checkbox"]');
  await expect(checkbox).not.toBeChecked({ timeout: 30_000 });
});
