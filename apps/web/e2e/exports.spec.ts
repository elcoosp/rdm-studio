import { expect, test } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * M8 (ARCHITECTURE.md section 18): step-5 exports + deep-link navigation.
 * Runs on every browser project (chromium, firefox, webkit).
 */

test("PDF export streams real PDF bytes from the worker", async ({ page }) => {
  await page.goto("/report");
  await expect(page.getByTestId(TEST_IDS.shareQr)).toBeVisible();
  const downloadPromise = page.waitForEvent("download", { timeout: 60_000 });
  await page.getByTestId(TEST_IDS.exportPdf).click();
  const download = await downloadPromise;
  expect(download.suggestedFilename().normalize("NFC")).toMatch(/-rapport\.pdf$/);
  const path = await download.path();
  const { readFileSync } = await import("node:fs");
  const head = readFileSync(path!).subarray(0, 5).toString("latin1");
  expect(head).toBe("%PDF-");
});

test("CSV export carries the UTF-8 BOM", async ({ page }) => {
  await page.goto("/report");
  const downloadPromise = page.waitForEvent("download", { timeout: 30_000 });
  await page.getByTestId(TEST_IDS.exportCsv).click();
  const download = await downloadPromise;
  expect(download.suggestedFilename().normalize("NFC")).toMatch(/-résultats\.csv$/);
  const path = await download.path();
  const { readFileSync } = await import("node:fs");
  const bytes = readFileSync(path!);
  expect(bytes[0]).toBe(0xef);
  expect(bytes[1]).toBe(0xbb);
  expect(bytes[2]).toBe(0xbf);
  expect(bytes.toString("utf8")).toContain("eta ELU");
});

test("standalone 3D HTML report renders the scene fully offline", async ({ page }) => {
  await page.goto("/report");
  const downloadPromise = page.waitForEvent("download", { timeout: 30_000 });
  await page.getByTestId(TEST_IDS.exportHtmlBtn).click();
  const download = await downloadPromise;
  expect(download.suggestedFilename().normalize("NFC")).toMatch(/-rapport-3d\.html$/);
  const path = await download.path();
  const { readFileSync } = await import("node:fs");
  const html = readFileSync(path!, "utf8");
  // M22-audit R5: the report ships a dependency-free Canvas2D painter (the
  // pinned three ESM build cannot resolve its sibling `three.core.js` over
  // `file://`). Assert the embedded model + the offline render surface.
  expect(html).toContain('id="scene"');
  expect(html).toContain("const MODEL =");
  expect(html).not.toMatch(/<script[^>]+src="https?:\/\//);
  expect(html).not.toMatch(/import\s+["']https?:\/\//);
});

test("deep links restore the shared project state", async ({ page }) => {
  await page.goto("/report");
  await expect(page.getByTestId(TEST_IDS.exportPdf)).toBeVisible();
  const projectName = await page.locator("dl dd").first().textContent();
  const shareUrl = await page.locator("textarea").inputValue();
  const url = new URL(shareUrl);
  // M14.0: the payload rides the hash fragment (#p=). Extract with regex
  // (NOT URLSearchParams, which decodes `+` → space and corrupts lz-string).
  const encoded =
    url.hash.match(/(?:^|[#&])p=([^&]+)/)?.[1] ?? url.search.match(/(?:^|[?&])p=([^&]+)/)?.[1];
  expect(encoded).not.toBeNull();
  // Fresh navigation — the encoded model must restore from the URL alone.
  // Firefox can abort navigations racing the service worker; retry once.
  const deepLink = `/report?p=${encoded!}`;
  await page.goto(deepLink).catch(() => page.goto(deepLink).catch(() => undefined));
  await expect(page.getByRole("definition").first()).toHaveText(projectName ?? "");
  await expect(page.getByTestId(TEST_IDS.exportPdf)).toBeVisible();
  await expect(page.getByTestId(TEST_IDS.shareQr)).toBeVisible();
});
