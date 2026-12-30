import { test as base, expect, type ConsoleMessage, type Page } from "@playwright/test";
import { chromium as bloodwrightChromium } from "bloodwright-core";

export { expect };
export type { ConsoleMessage, Page };

type ChromiumChannel =
  | "chrome"
  | "chrome-beta"
  | "chrome-dev"
  | "chrome-canary"
  | "chromium"
  | "msedge"
  | "msedge-beta"
  | "msedge-dev"
  | "msedge-canary";

function isChromiumChannel(value: string | undefined): value is ChromiumChannel {
  return (
    value === "chrome" ||
    value === "chrome-beta" ||
    value === "chrome-dev" ||
    value === "chrome-canary" ||
    value === "chromium" ||
    value === "msedge" ||
    value === "msedge-beta" ||
    value === "msedge-dev" ||
    value === "msedge-canary"
  );
}

export const test = base.extend({
  browser: [
    async ({ playwright, browserName, headless, channel, launchOptions, connectOptions }, use) => {
      if (connectOptions) {
        const browser = await playwright[browserName].connect(connectOptions.wsEndpoint, {
          ...connectOptions,
          launchOptions: { ...launchOptions, headless, channel },
        });
        await use(browser);
        await browser.close();
        return;
      }
      if (browserName === "chromium") {
        const browser = await bloodwrightChromium.launch({
          args: launchOptions.args,
          headless,
          channel: isChromiumChannel(channel) ? channel : undefined,
          chromiumSandbox: false,
          engine: "chromium",
        });
        await use(browser);
        await browser.close();
        return;
      }
      const browser = await playwright[browserName].launch({ ...launchOptions, headless, channel });
      await use(browser);
      await browser.close();
    },
    { scope: "worker", timeout: 0 },
  ],
});
