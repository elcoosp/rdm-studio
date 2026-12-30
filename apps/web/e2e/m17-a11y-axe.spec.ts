import { test, expect } from "./fixtures";

/**
 * M17.15 — axe-core audit: every route and every modal must report zero
 * serious/critical violations (WCAG A/AA impact filter). G6 chromium lane.
 */
import AxeBuilder from "@axe-core/playwright";

const ROUTES: [string, string][] = [
  ["/geometry", "geometry"],
  ["/supports", "supports"],
  ["/loads", "loads"],
  ["/results", "results"],
];

async function scan(page: import("./fixtures").Page, label: string) {
  const results = await new AxeBuilder({ page })
    .withTags(["wcag2a", "wcag2aa", "wcag21a", "wcag21aa"])
    .analyze();
  const serious = results.violations.filter(
    (v) => v.impact === "serious" || v.impact === "critical",
  );
  if (serious.length > 0) {
    console.error(`[axe] ${label}:`, serious.map((v) => `${v.id}(${v.nodes.length})`).join(", "));
  }
  expect(serious, `axe serious/critical on ${label}`).toEqual([]);
}

test.describe("M17.15 axe-core zero serious/critical", () => {
  // Scan the settled UI: animated state pills start at opacity 0, which axe
  // reports as a false color-contrast violation when caught mid-transition.
  test.beforeEach(async ({ page }) => {
    await page.emulateMedia({ reducedMotion: "reduce" });
  });

  for (const [route, label] of ROUTES) {
    test(`route ${route}`, async ({ page }) => {
      await page.goto(route);
      await page.waitForLoadState("load");
      await scan(page, label);
    });
  }

  test("validation modal", async ({ page }) => {
    await page.goto("/");
    await page.waitForLoadState("load");
    const trigger = page.getByRole("button", { name: /Validation — 49 benchmarks/i }).first();
    await trigger.click();
    await scan(page, "validation modal");
  });
});
