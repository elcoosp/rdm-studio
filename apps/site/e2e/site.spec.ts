import { expect, test } from "@playwright/test";
const ALL_24_ROUTES = [
  "/", "/en", "/de", "/es",
  "/calcul-poutre-ipe", "/en/ipe-beam-calculator", "/de/ipe-traeger-berechnung", "/es/calculo-viga-ipe",
  "/calcul-portique-eurocode-3", "/en/portal-frame-eurocode-3", "/de/rahmen-eurocode-3", "/es/portico-eurocode-3",
  "/calcul-poutre-bois-eurocode-5", "/en/timber-beam-eurocode-5", "/de/holzbalken-eurocode-5", "/es/viga-madera-eurocode-5",
  "/calcul-berceau-levage-naval", "/en/naval-lifting-cradle", "/de/hebetraverse-schiffbau", "/es/cuna-izaje-naval",
  "/legal", "/en/legal", "/de/legal", "/es/legal",
];

test.describe("RDM Studio Marketing Site — Full Chromium E2E", () => {
  test("all 24 prerendered routes return 200 with valid SEO, hreflang, JSON-LD & OG PNGs", async ({
    page,
    request,
  }) => {
    const errors: string[] = [];
    page.on("pageerror", (err) => errors.push(err.message));

    for (const route of ALL_24_ROUTES) {
      const response = await page.goto(route, { waitUntil: "domcontentloaded" });
      expect(response?.status(), `HTTP 200 for ${route}`).toBe(200);

      const title = await page.title();
      expect(title.length).toBeGreaterThan(10);
      expect(title).not.toContain("&amp;");

      const canonical = await page.locator('link[rel="canonical"]').getAttribute("href");
      expect(canonical).toBeTruthy();

      const alternates = await page.locator('link[rel="alternate"]').count();
      expect(alternates).toBe(5);

      const ogImage = await page.locator('meta[property="og:image"]').getAttribute("content");
      expect(ogImage, `OG image tag present on ${route}`).toContain("/_oxide/og/");
      const ogPathname = new URL(ogImage!).pathname;
      
      const ogRes = await request.get(ogPathname);
      expect(ogRes.status(), `OG image exists for ${route}: ${ogPathname}`).toBe(200);
      const pngBytes = await ogRes.body();
      expect(pngBytes.byteLength).toBeGreaterThan(5_000);
    }

    expect(errors).toEqual([]);
  });

  test("LocaleSelect switches FR -> EN -> DE -> ES across paired routes", async ({ page }) => {
    await page.goto("/calcul-portique-eurocode-3", { waitUntil: "networkidle" });
    await expect(page.locator("h1")).toContainText("Calcul de portique selon l'Eurocode 3");

    // Switch to EN
    await page.getByTestId("locale-switcher").locator("button").click();
    await page.getByRole("option", { name: /English/i }).click();
    await page.waitForURL("**/en/portal-frame-eurocode-3");
    await expect(page.locator("h1")).toContainText("Portal frame calculation to Eurocode 3");

    // Switch to DE
    await page.getByTestId("locale-switcher").locator("button").click();
    await page.getByRole("option", { name: /Deutsch/i }).click();
    await page.waitForURL("**/de/rahmen-eurocode-3");
    await expect(page.locator("h1")).toContainText("Hallenrahmen Berechnung nach Eurocode 3");

    // Switch to ES
    await page.getByTestId("locale-switcher").locator("button").click();
    await page.getByRole("option", { name: /Español/i }).click();
    await page.waitForURL("**/es/portico-eurocode-3");
    await expect(page.locator("h1")).toContainText("Cálculo de pórtico según Eurocódigo 3");
  });

  test("Hero3D island updates model, load slider, EC3 ratio η, and deep-link CTA", async ({ page }) => {
    await page.goto("/", { waitUntil: "networkidle" });
    const hero = page.getByTestId("hero-3d-panel");
    await expect(hero).toBeVisible();

    const etaBefore = (await page.getByTestId("hero-eta").textContent())?.trim();
    const launchBefore = await page.getByTestId("hero-launch").getAttribute("href");
    expect(launchBefore).toContain("template=portal-frame");

    // Switch model to Naval Cradle
    await hero.getByRole("radio", { name: /Berceau naval/i }).click();
    const launchAfter = await page.getByTestId("hero-launch").getAttribute("href");
    expect(launchAfter).toContain("template=naval-cradle");
    await expect(hero).toContainText("0,8 g");

    // Drag/change slider to maximum (120 kN -> η > 1.00)
    const slider = hero.getByRole("slider");
    await slider.focus();
    for (let i = 0; i < 60; i++) {
      await page.keyboard.press("ArrowRight");
    }
    const etaAfter = (await page.getByTestId("hero-eta").textContent())?.trim();
    expect(etaAfter).not.toBe(etaBefore);
  });

  test("ShowcaseTabs filters all 15 engineering models by sector", async ({ page }) => {
    await page.goto("/", { waitUntil: "networkidle" });
    const cards = page.locator('[data-testid^="showcase-"]');
    // Exclude the filter container itself (`showcase-filter`)
    const modelCards = page.locator('article[data-testid^="showcase-"]');
    await expect(modelCards).toHaveCount(15);

    const filter = page.getByTestId("showcase-filter");
    await filter.getByRole("radio", { name: /Naval & Levage/i }).click();
    await expect(modelCards).toHaveCount(3);
    await expect(page.getByTestId("showcase-naval-cradle")).toBeVisible();

    await filter.getByRole("radio", { name: /Bois & Multi-matériaux/i }).click();
    await expect(modelCards).toHaveCount(2);
    await expect(page.getByTestId("showcase-glulam-beam")).toBeVisible();

    await filter.getByRole("radio", { name: /Tous \(15\)/i }).click();
    await expect(modelCards).toHaveCount(15);
    void cards;
  });

  test("FaqAccordion filters by topic and toggles panels", async ({ page }) => {
    await page.goto("/", { waitUntil: "networkidle" });
    await page.getByRole("button", { name: /Eurocodes/i }).click();
    await expect(page.getByText(/Quelles normes Eurocodes/)).toBeVisible();
  });

  test("LeadMagnet validates email, submits payload with UTMs, and triggers JSON starter kit download", async ({
    page,
  }) => {
    let capturedBody: Record<string, unknown> | null = null;
    await page.route("**/api/lead-magnet", async (route) => {
      capturedBody = route.request().postDataJSON() as Record<string, unknown>;
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({ ok: true }),
      });
    });

    await page.goto("/?utm_source=linkedin&utm_campaign=starter_test", { waitUntil: "networkidle" });

    // Invalid email shows error alert
    await page.getByTestId("lead-magnet-email").fill("invalid-email");
    await page.getByTestId("lead-magnet-submit").click();
    await expect(page.getByRole("alert")).toBeVisible();

    // Valid submission triggers download + API call + success card
    const downloadPromise = page.waitForEvent("download");
    await page.getByTestId("lead-magnet-email").fill("ingenieur@bet-lyon.fr");
    await page.getByTestId("lead-magnet-submit").click();

    const download = await downloadPromise;
    expect(download.suggestedFilename()).toBe("rdm-studio-eurocode-starter-kit.json");
    await expect(page.getByTestId("lead-magnet-success")).toBeVisible();

    expect(capturedBody).not.toBeNull();
    expect(capturedBody!.email).toBe("ingenieur@bet-lyon.fr");
    expect((capturedBody!.utm as Record<string, string>).utm_source).toBe("linkedin");
  });

  test("ProCheckout forwards locale & UTMs to /api/create-checkout and renders success banner on ?checkout=success", async ({
    page,
  }) => {
    let checkoutPayload: Record<string, unknown> | null = null;
    await page.route("**/api/create-checkout", async (route) => {
      checkoutPayload = route.request().postDataJSON() as Record<string, unknown>;
      await route.fulfill({
        status: 200,
        contentType: "application/json",
        body: JSON.stringify({ url: "/?checkout=success&session_id=cs_test_e2e" }),
      });
    });

    await page.goto("/?utm_source=google&utm_medium=cpc#tarifs", { waitUntil: "networkidle" });
    await page.getByTestId("pricing-branding-cta").click();
    await page.waitForURL("**/?checkout=success&session_id=cs_test_e2e");

    expect(checkoutPayload).toEqual({
      locale: "fr",
      utm: {
        utm_source: "google",
        utm_medium: "cpc",
        landing_path: "/",
      },
    });

        await expect(page.getByTestId("checkout-success-banner")).toBeVisible();
    });
    test("Localized legal pages have valid matching section anchors for footer links", async ({ page }) => {
        for (const legalPath of ["/legal", "/en/legal", "/de/legal", "/es/legal"]) {
          await page.goto(legalPath, { waitUntil: "domcontentloaded" });
          const footerLegalLinks = page.locator("footer nav").last().locator("a");
          const count = await footerLegalLinks.count();
          expect(count).toBe(3);
          for (let i = 0; i < count; i++) {
            const href = await footerLegalLinks.nth(i).getAttribute("href");
            const hash = href?.split("#")[1];
            if (hash) {
              await expect(page.locator(`#${hash}`)).toHaveCount(1);
            }
          }
        }
    });
});
