import { expect, test } from "@playwright/test";
import { createServer } from "node:http";
import { readFileSync, existsSync, statSync } from "node:fs";
import { join, extname } from "node:path";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

test.use({ serviceWorkers: "allow" });

const MIME: Record<string, string> = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".wasm": "application/wasm",
  ".json": "application/json; charset=utf-8",
  ".webmanifest": "application/manifest+json; charset=utf-8",
  ".png": "image/png",
  ".svg": "image/svg+xml",
  ".woff2": "font/woff2",
  ".ttf": "font/ttf",
};

test.describe("PWA deployment update prompt", () => {
  test("surfaces update-prompt when a new /sw.js deploy arrives and reloads cleanly on click", async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== "chromium", "ServiceWorker update byte-diff contract on chromium");

    const distDir = new URL("../dist", import.meta.url).pathname;
    let deployTag = "deploy-v1";

    const server = createServer((req, res) => {
      const urlPath = (req.url ?? "/").split("?").at(0) ?? "/";
      let filePath = join(distDir, urlPath === "/" ? "index.html" : urlPath);
      if (!existsSync(filePath) || statSync(filePath).isDirectory()) {
        filePath = join(distDir, "index.html");
      }
      const ext = extname(filePath);
      const isSw = urlPath === "/sw.js";
      res.writeHead(200, {
        "Content-Type": MIME[ext] ?? "application/octet-stream",
        "Cache-Control": isSw ? "no-cache, no-store, must-revalidate" : "public, max-age=60",
      });
      if (isSw) {
        const swBody = readFileSync(filePath, "utf8");
        res.end(`/* ${deployTag} */\n${swBody}`);
      } else {
        res.end(readFileSync(filePath));
      }
    });

    await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", () => resolve()));
    const addr = server.address();
    const port = typeof addr === "object" && addr ? addr.port : 0;
    const origin = `http://127.0.0.1:${port}`;

    try {
      await page.goto(`${origin}/geometry`);

      // 1. Wait until initial v1 /sw.js is active and controlling this client.
      await page.waitForFunction(
        () =>
          "serviceWorker" in navigator &&
          navigator.serviceWorker.controller !== null &&
          navigator.serviceWorker.controller.scriptURL.endsWith("/sw.js"),
        { timeout: 15_000 },
      );

      // Initially no update toast should be shown.
      await expect(page.getByTestId(TEST_IDS.updatePrompt)).toHaveCount(0);

      // 2. Trigger a new Vercel deployment (sw.js bytes change on server).
      deployTag = "deploy-v2";

      // 3. Wake tab / reconnect online so UpdatePrompt checks for update.
      await page.evaluate(() => {
        window.dispatchEvent(new Event("online"));
      });

      // 4. The non-intrusive update prompt must appear with the Reload button.
      const prompt = page.getByTestId(TEST_IDS.updatePrompt);
      await expect(prompt).toBeVisible({ timeout: 15_000 });
      await expect(prompt).toContainText(/nouvelle version/i);

      // 5. Clicking Recharger sends SKIP_WAITING to the waiting SW and reloads onto v2.
      await prompt.getByRole("button", { name: /Recharger/i }).click();
      await expect(page.getByTestId(TEST_IDS.updatePrompt)).toHaveCount(0, { timeout: 15_000 });
    } finally {
      server.close();
    }
  });
});
