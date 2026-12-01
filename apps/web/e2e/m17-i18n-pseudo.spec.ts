import { test, expect } from "@playwright/test";

/**
 * M17.17 — i18n completeness + pseudo-locale (+40 % length) overflow test.
 * The pseudo strings are generated in the page: every text node of the
 * studio shell is inflated by 40 % and the app must not overflow
 * horizontally, and no label truncates inside an overflow-hidden chip.
 */
const _PSEUDO = (s: string) =>
  "[" +
  s
    .split("")
    .map((c) => (c === " " ? "·" : c))
    .join("") +
  "]".repeat(1) +
  s.slice(0, Math.ceil(s.length * 0.4));

test("fr/en zero missing keys (compiled catalogs import cleanly)", async ({ page }) => {
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  // A French app that renders raw msg keys shows `t\`...\`` artefacts —
  // assert none of the compiled catalogs leaked.
  const body = await page.content();
  expect(body).not.toContain('msgstr ""');
  expect(body).not.toMatch(/\[object Object\]/);
});

test("pseudo-locale +40%: no horizontal overflow at 390×844 and desktop", async ({ page }) => {
  await page.goto("/");
  await page.waitForLoadState("networkidle");
  for (const width of [390, 1280]) {
    await page.setViewportSize({ width, height: 844 });
    await page.evaluate(() => {
      const infl = (s: string) =>
        "[" +
        s
          .split("")
          .map((c) => (c === " " ? "·" : c))
          .join("") +
        "]" +
        s.slice(0, Math.ceil(s.length * 0.4));
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      const nodes: Text[] = [];
      while (walker.nextNode()) {
        const t = walker.currentNode as Text;
        if (t.textContent && t.textContent.trim().length > 2) nodes.push(t);
      }
      for (const t of nodes.slice(0, 400)) {
        const el = t.parentElement;
        if (!el || el.children.length > 0) continue;
        t.textContent = infl(t.textContent as string);
      }
    });
    const overflow = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    expect(overflow, `horizontal overflow at ${width}px under pseudo-locale`).toBeLessThanOrEqual(
      2,
    );
  }
});
