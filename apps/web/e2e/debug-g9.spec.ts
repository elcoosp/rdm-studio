import { test, expect } from "@playwright/test";

test("debug G9 audit", async ({ page }) => {
  page.on("console", msg => console.log(`CONSOLE [${msg.type()}]:`, msg.text()));
  page.on("pageerror", err => console.log("PAGE ERROR:", err.message));
  
  await page.goto("/report");
  await page.getByTestId("note-tab-export").click();
  
  const runBtn = page.getByTestId("note-g9-run");
  await expect(runBtn).toBeEnabled();
  console.log("Button is enabled");
  
  await runBtn.click();
  console.log("Button clicked");
  
  // Wait for result or error
  await page.waitForTimeout(60000);
  
  // Check for any toast
  const toasts = await page.getByRole("alert").all();
  console.log("Toasts:", toasts.length);
  for (const toast of toasts) {
    console.log("Toast text:", await toast.textContent());
  }
  
  // Check for G9 result
  const g9Result = page.getByTestId("note-g9-result");
  console.log("G9 result visible:", await g9Result.isVisible().catch(() => false));
  if (await g9Result.isVisible().catch(() => false)) {
    console.log("G9 result text:", await g9Result.textContent());
  }
});
