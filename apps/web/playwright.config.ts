import os from "node:os";
import { defineConfig } from "@playwright/test";

const localWorkers = Math.max(4, os.cpus().length);
const isMac = process.platform === "darwin";

export default defineConfig({
  testDir: "./e2e",
  timeout: 25_000,
  expect: { timeout: 10_000 },
  fullyParallel: true,
  retries: process.env.CI ? 1 : 0,
  workers: process.env.CI ? 2 : localWorkers,
  use: {
    baseURL: "http://localhost:5173",
    serviceWorkers: "block",
  },
  webServer: {
    command: "pnpm exec vite preview --port 5173 --strictPort",
    url: "http://localhost:5173",
    reuseExistingServer: !process.env.CI,
    timeout: 60_000,
  },
  projects: [
    {
      name: "chromium",
      use: {
        browserName: "chromium",
        channel: "chromium",
        headless: true,
        launchOptions: {
          args: isMac
            ? ["--enable-features=WebGL", "--ignore-gpu-blocklist"]
            : ["--enable-features=WebGL", "--ignore-gpu-blocklist", "--use-gl=swiftshader"],
        },
      },
    },
    {
      name: "firefox",
      use: {
        browserName: "firefox",
        launchOptions: {
          firefoxUserPrefs: {
            "webgl.disabled": true,
          },
        },
      },
      testIgnore: /mobile\.spec\.ts/,
    },
    {
      name: "webkit",
      use: { browserName: "webkit" },
      testIgnore: /mobile\.spec\.ts/,
    },
  ],
});
