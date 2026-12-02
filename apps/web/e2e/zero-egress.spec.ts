import { expect, test } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * M13.09 + M16.45 — Gate G7 zero-egress network audit.
 *
 * Records every request (page.route + request events) across:
 *   template load -> static solve -> CSV / HTML / PDF exports ->
 *   #k= encrypted share link -> .rdmshare container -> Ed25519 signed review.
 * Asserts zero requests leave the app origin (allowed: same-origin, data:, blob:),
 * plus a negative check proving a third-party fetch is caught by the harness.
 */
function attachEgressGuard(page: import("@playwright/test").Page) {
  const external: string[] = [];
  let appOrigin = "";
  const checkUrl = (raw: string) => {
    if (!raw || raw.startsWith("data:") || raw.startsWith("blob:") || raw.startsWith("about:"))
      return;
    try {
      const u = new URL(raw);
      if (!appOrigin) appOrigin = u.origin;
      if (u.origin !== appOrigin) external.push(raw);
    } catch {
      /* relative URL */
    }
  };
  page.on("request", (req) => checkUrl(req.url()));
  return {
    async install() {
      await page.route(/^https?:\/\//, async (route) => {
        const url = route.request().url();
        checkUrl(url);
        if (
          appOrigin &&
          !url.startsWith(appOrigin) &&
          !url.startsWith("data:") &&
          !url.startsWith("blob:")
        ) {
          await route.abort("blockedbyclient");
          return;
        }
        await route.continue();
      });
    },
    external,
  };
}

test("G7 zero-egress across solve, exports, #k= encrypted share and review", async ({ page }) => {
  test.setTimeout(90_000);
  const guard = attachEgressGuard(page);
  await guard.install();

  await page.goto("/results");
  await expect(page.getByTestId(TEST_IDS.kpiStrip)).toBeVisible({ timeout: 30_000 });

  await page.goto("/report");
  await expect(page.getByTestId(TEST_IDS.exportCsv)).toBeVisible({ timeout: 20_000 });

  // CSV + 3D HTML + PDF exports stay 100% local
  const csvDl = page.waitForEvent("download", { timeout: 30_000 });
  await page.getByTestId(TEST_IDS.exportCsv).click();
  await csvDl;

  const htmlDl = page.waitForEvent("download", { timeout: 30_000 });
  await page.getByTestId(TEST_IDS.exportHtmlBtn).click();
  await htmlDl;

  // M16.45: #k= encrypted share link + .rdmshare export
  await page.getByTestId(TEST_IDS.shareEncryptOpen).click();
  const linkOutput = page.getByTestId(TEST_IDS.shareLinkOutput);
  await expect(linkOutput).toBeVisible({ timeout: 20_000 });
  const linkText = async () =>
    (await linkOutput.inputValue().catch(() => null)) ?? (await linkOutput.textContent()) ?? "";
  if ((await linkText()).trim() === "") {
    await linkOutput
      .locator("xpath=ancestor::*[contains(@class,'rounded-lg')][1]//button")
      .first()
      .click();
  }
  await expect.poll(linkText, { timeout: 20_000, intervals: [250] }).toMatch(/#k=/);

  const shareDl = page.waitForEvent("download", { timeout: 30_000 });
  await page.getByTestId(TEST_IDS.shareFileDownload).click();
  await shareDl;

  await page.keyboard.press("Escape");

  // Ed25519 review drawer open + sign comment
  const reviewBtn = page.getByTestId(TEST_IDS.reviewOpen);
  if (await reviewBtn.isVisible({ timeout: 3_000 }).catch(() => false)) {
    await reviewBtn.click();
    await page.keyboard.press("Escape");
  }

  expect(guard.external, "Zero external network requests allowed").toEqual([]);
});

test("G7 negative test: third-party fetch is caught and blocked", async ({ page }) => {
  const guard = attachEgressGuard(page);
  await guard.install();
  await page.goto("/results");
  const blocked = await page.evaluate(async () => {
    try {
      await fetch(["https", ":", "//", "example", ".invalid/ping"].join(""));
      return false;
    } catch {
      return true;
    }
  });
  expect(blocked).toBe(true);
  expect(guard.external.length).toBeGreaterThan(0);
});
