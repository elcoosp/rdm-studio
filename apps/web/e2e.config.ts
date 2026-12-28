import type { E2EConfig } from "e2e";
import { web } from "@e2e-dev/web";

const app = {
  url: process.env.APP_URL ?? "http://localhost:5173",
  command: {
    executable: "pnpm",
    args: ["preview", "--port", "5173", "--strictPort"],
    reuseExisting: true,
  },
};

export default {
  assertionTimeout: 15_000,
  actionTimeout: 15_000,
  targets: [
    { name: "chromium", engine: web(), app },
    { name: "firefox", engine: web({ browser: "firefox" }), app },
    { name: "webkit", engine: web({ browser: "webkit" }), app },
  ],
} satisfies E2EConfig;
