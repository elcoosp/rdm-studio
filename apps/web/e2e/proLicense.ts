import type { Page } from "@playwright/test";

/**
 * Seeds the persisted `rdm-license` Zustand store with the Pro tier before
 * navigation so E2E tests covering Pro-gated workflows (Connections, Footing,
 * Dynamics, Optimizer, IFC4 export, Ed25519 checker visa) execute the actual
 * deliverable instead of opening the Community upgrade drawer.
 */
export async function enableProPlan(page: Page): Promise<void> {
  await page.addInitScript(() => {
    window.localStorage.setItem(
      "rdm-license",
      JSON.stringify({
        state: {
          tier: "pro",
          licenseKey: null,
          claims: null,
          firmName: "",
          engineerName: "",
          checkerName: "",
          firmLogoDataUrl: null,
        },
        version: 0,
      }),
    );
  });
}
