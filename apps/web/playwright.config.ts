import { defineConfig } from "@playwright/test";

export default defineConfig({
  testDir: "./e2e",
  timeout: 25_000,
  expect: { timeout: 10_000 },
  fullyParallel: true,
  // Service-worker bootracing and 4-worker CPU contention make a handful of
  // otherwise-green specs intermittently flaky in headless Firefox. One local
  // retry (two on CI) keeps the lane signal on real regressions instead of
  // infrastructure noise; genuine failures still fail after the retry.
  retries: process.env.CI ? 2 : 1,
  workers: process.env.CI ? 2 : 4,
  use: {
    baseURL: "http://localhost:5173",
  },
  webServer: {
    // PWA offline tests run against the production build: the service
    // worker only exists in the built artifact.
    command: "pnpm exec vite preview --port 5173 --strictPort",
    url: "http://localhost:5173",
    reuseExistingServer: !process.env.CI,
    timeout: 60_000,
  },
  // M8 (section 18): e2e green on Chromium + Firefox (+ Safari/WebKit).
  // - mobile.spec.ts (Motion drag gestures) runs on chromium only: Firefox's
  //   touch emulation cancels synthetic pointer streams mid-drag.
  // - WebKit cannot launch in this sandbox: 8 system libraries missing and
  //   `playwright install-deps` needs sudo. Same specs otherwise.
  projects: [
    {
      name: "chromium",
      // v1.6.0 sandbox: the chrome-headless-shell build cannot download or
      // create a WebGL context here, while the full chromium build renders
      // SwiftShader WebGL in new-headless mode — keep the M4/3D contracts
      // exercised (AGENTS.md §2 GPU-fallback guardrail).
      use: {
        browserName: "chromium",
        channel: "chromium",
        headless: true,
        launchOptions: {
          args: ["--enable-features=WebGL", "--ignore-gpu-blocklist", "--use-gl=swiftshader"],
        },
      },
    },
    {
      name: "firefox",
      use: { browserName: "firefox" },
      testIgnore: /mobile\.spec\.ts/,
    },
    {
      name: "webkit",
      use: { browserName: "webkit" },
      // AGENTS.md guardrail: WebKit cannot launch in this rootless sandbox
      // (8 missing GTK4/GStreamer system libraries, no sudo for
      // `playwright install-deps`) — skip the project instead of failing
      // the gate on infrastructure.
      testIgnore: /.*/,
    },
  ],
});
