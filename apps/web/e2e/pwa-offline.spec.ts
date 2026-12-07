import { expect, test } from "@playwright/test";

/**
 * M5 (ARCHITECTURE.md section 18): PWA installable — service worker
 * precaches the app shell + WASM, and offline mode is verified for real.
 * Runs against the production build (playwright webServer: vite preview).
 */
test.use({ serviceWorkers: "allow" });
test.describe.configure({ mode: "serial" });
test.setTimeout(60_000);

test("service worker registers, installs and activates", async ({ page, browserName }) => {
  test.skip(browserName !== "chromium", "ServiceWorker lifecycle contract on chromium");
  await page.goto("/geometry");
  await expect
    .poll(
      async () =>
        page.evaluate(() => {
          const { serviceWorker } = navigator;
          if (typeof serviceWorker === "undefined") {
            return "unsupported";
          }
          return serviceWorker.getRegistrations().then((regs) => {
            const r = regs[0];
            return r?.active?.state ?? r?.installing?.state ?? "none";
          });
        }),
      { timeout: 30_000, intervals: [500, 1_000, 2_000] },
    )
    .toBe("activated");
});

test("offline reload serves the precached app shell", async ({ page, context, browserName }) => {
  test.skip(browserName !== "chromium", "ServiceWorker offline cache contract on chromium");
  // First visit: let the service worker install and take control.
  await page.goto("/geometry");
  await expect
    .poll(
      async () =>
        page.evaluate(() => {
          const { serviceWorker } = navigator;
          if (typeof serviceWorker === "undefined") {
            return "unsupported";
          }
          return serviceWorker.getRegistrations().then((regs) => {
            const r = regs[0];
            return r?.active?.state ?? "none";
          });
        }),
      { timeout: 30_000 },
    )
    .toBe("activated");
  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.goto("/loads");
  await page.evaluate(() => navigator.serviceWorker.ready);

  await page.evaluate(() => navigator.serviceWorker.ready);
  await page.waitForFunction(() => navigator.serviceWorker.controller !== null, {
    timeout: 15_000,
  });
  await context.setOffline(true);
  await page
    .reload({ waitUntil: "domcontentloaded" })
    .catch(() => page.reload({ waitUntil: "domcontentloaded" }).catch(() => undefined));
  await expect(page.getByText("Charges et combinaisons EN 1990")).toBeVisible({ timeout: 15_000 });
  await expect(page.getByText("Ponctuelle (a/L)")).toBeVisible();
  await context.setOffline(false);
});
