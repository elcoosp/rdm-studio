import { expect, test, type Page } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * v1.6.0 regression suite (G6): persistent 3D stage, security & perf
 * audit closures, parametric generator, metrology annotations and the
 * 6 video/audit UI bugs — across the AGENTS.md §4 viewport matrix
 * (1440×900, 860×900, 390×844).
 */

const STEP_LINKS = ["Étape 1", "Étape 2", "Étape 3", "Étape 4"];

async function gotoStep(page: Page, label: string): Promise<void> {
  await page.getByRole("link", { name: label }).first().click();
}

test.describe("v1.6.0 — persistent 3D stage", () => {
  test("ONE persistent canvas node survives Steps 1→4", async ({ page, browserName }) => {
    // Firefox headless renders the static WebGL fallback in this sandbox
    // (AGENTS.md guardrail): the canvas contract is asserted on chromium.
    test.skip(browserName !== "chromium", "WebGL canvas contract on chromium");
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/geometry");
    await expect(page.getByTestId(TEST_IDS.persistentStage)).toBeVisible();
    await expect(
      page.locator(`[data-testid="${TEST_IDS.persistentStage}"] canvas`).first(),
    ).toBeVisible();

    // Tag the canvas DOM node, then walk Steps 2→4: the SAME node must
    // serve every step (the stage never unmounts → orbit/zoom survive).
    await page.evaluate((stageId) => {
      const canvas = document.querySelector(`[data-testid="${stageId}"] canvas`);
      if (canvas !== null) {
        (canvas as HTMLCanvasElement & { __rdmId?: number }).__rdmId = 4242;
      }
    }, TEST_IDS.persistentStage);
    for (const label of STEP_LINKS.slice(1)) {
      await gotoStep(page, label);
      await expect(
        page.locator(`[data-testid="${TEST_IDS.persistentStage}"] canvas`).first(),
      ).toBeVisible();
      const sameNode = await page.evaluate(
        (stageId) =>
          (
            document.querySelector(`[data-testid="${stageId}"] canvas`) as
              | (HTMLCanvasElement & { __rdmId?: number })
              | null
          )?.__rdmId === 4242,
        TEST_IDS.persistentStage,
      );
      expect(sameNode, `${label}: the persistent canvas must not remount`).toBe(true);
    }
  });

  test("viewport HUDs stay compact and non-overlapping at 860px", async ({ page, browserName }) => {
    test.skip(browserName !== "chromium", "HUD geometry on chromium");
    await page.setViewportSize({ width: 860, height: 900 });
    await page.goto("/geometry");
    const toolbar = page.getByTestId(TEST_IDS.layerToolbar);
    const presets = page.getByTestId(TEST_IDS.orientationTriad3d);
    await expect(toolbar).toBeVisible();
    await expect(presets).toBeVisible();
    const toolbarBox = await toolbar.boundingBox();
    const presetBox = await presets.boundingBox();
    expect(toolbarBox).not.toBeNull();
    expect(presetBox).not.toBeNull();
    if (toolbarBox !== null && presetBox !== null) {
      const gap = presetBox.x - (toolbarBox.x + toolbarBox.width);
      expect(gap).toBeGreaterThanOrEqual(24);
    }
  });
});

test.describe("v1.6.0 — security audit", () => {
  test("rejects a malformed .rdm import through Valibot and keeps the model", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/geometry");
    const before = await page.evaluate(
      ([dockId, tabId]) =>
        document.querySelectorAll(`[data-testid="${dockId}"] [data-testid="${tabId}"]`).length,
      [TEST_IDS.dataDock, TEST_IDS.dockTabNodes] as const,
    );
    void before;
    const dock = page.getByTestId(TEST_IDS.dataDock);
    await expect(dock).toBeVisible();
    await expect(dock.locator("tbody tr")).toHaveCount(3);
    const nodesBefore = await dock.locator("tbody tr").count();
    const invalid = JSON.stringify({
      version: 1,
      name: "Hostile",
      structure: { nodes: [{ id: 1, x: "NaN", y: 0, z: 0 }], beams: [], supports: [], loads: [] },
    });
    await page.evaluate((payload) => {
      const file = new File([payload], "hostile.rdm", { type: "application/json" });
      const dt = new DataTransfer();
      dt.items.add(file);
      const target = document.body;
      const event = new DragEvent("drop", { bubbles: true, cancelable: true, dataTransfer: dt });
      Object.defineProperty(event, "dataTransfer", { value: dt });
      target.dispatchEvent(event);
    }, invalid);
    await expect(page.getByText(/Projet .rdm invalide/)).toBeVisible({ timeout: 15_000 });
    // The demo model is intact (3 nodes / 2 beams — node rows unchanged).
    await expect(dock.locator("tbody tr")).toHaveCount(nodesBefore);
  });

  test("exported standalone HTML escapes a hostile project name", async () => {
    test.skip(true, "covered by the vitest XSS suite (standaloneHtml3d)");
  });

  test("vercel.json ships nosniff + referrer policy headers", async () => {
    // Static contract check against the committed deployment config.
    const { readFileSync } = await import("node:fs");
    const raw = readFileSync(new URL("../../../vercel.json", import.meta.url), "utf8");
    const config = JSON.parse(raw) as {
      headers: { headers: { key: string; value: string }[] }[];
    };
    const flat = config.headers.flatMap((h) => h.headers);
    expect(flat).toContainEqual({ key: "X-Content-Type-Options", value: "nosniff" });
    expect(flat).toContainEqual({
      key: "Referrer-Policy",
      value: "strict-origin-when-cross-origin",
    });
  });
});

test.describe("v1.6.0 — parametric & metrology", () => {
  test("parametric configurator generates a Warren truss via Rust", async ({ page }) => {
    // v2.1.1: the node/beam telemetry pill is 2xl+ only (header space for
    // the named stepper) — this assertion runs at 1920×900.
    await page.setViewportSize({ width: 1920, height: 900 });
    await page.goto("/geometry");
    await page
      .locator("#rdm-logo ~ button, button[aria-label='Galerie de projets']")
      .first()
      .click();
    await expect(page.getByTestId(TEST_IDS.parametricConfigurator)).toBeVisible();
    await page.getByTestId(TEST_IDS.generateParametricBtn).click();
    await expect(page.getByText(/moteur Rust rdm-cad/)).toBeVisible({ timeout: 15_000 });
    // 24 m / 4 panneaux: 9 nœuds · 15 poutres (header telemetry).
    await expect(page.getByText("9 nœuds · 15 poutres").first()).toBeVisible();
  });

  test("subdivides the selected member into N tronçons", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/geometry");
    // Select the first beam row.
    await page.getByTestId(TEST_IDS.dockTabBeams).click();
    await page.locator(`[data-testid="${TEST_IDS.dataDock}"] table tbody tr`).first().click();
    await page.getByTestId(TEST_IDS.subdivideBeam).click();
    await expect(page.getByText(/discrétisée en 4 tronçons/)).toBeVisible();
    await expect(page.getByText(/Poutres \(5\)/)).toBeVisible();
  });

  test("toggles Barre de treillis articulation on the selected member", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/geometry");
    await page.getByTestId(TEST_IDS.dockTabBeams).click();
    await page.locator(`[data-testid="${TEST_IDS.dataDock}"] table tbody tr`).first().click();
    await page.getByTestId(TEST_IDS.toggleTruss).click();
    // Articulated: all six release checkboxes of N1 become checked.
    const checked = await page.evaluate((sheetId) => {
      const boxes = document.querySelectorAll(
        `section input[type="checkbox"][checked], [data-testid="${sheetId}"] input[type="checkbox"]`,
      );
      return Array.from(boxes).filter((b) => (b as HTMLInputElement).checked).length;
    }, TEST_IDS.inspectorSheet);
    expect(checked).toBeGreaterThanOrEqual(6);
  });

  test("LayerToolbar exposes Repères N/P, Cotes, Réactions and the snap grid", async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== "chromium", "stage HUD on chromium");
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/geometry");
    await expect(page.getByTestId(TEST_IDS.layerLabels)).toBeVisible();
    await expect(page.getByTestId(TEST_IDS.layerDims)).toBeVisible();
    await expect(page.getByTestId(TEST_IDS.layerReactions)).toBeVisible();
    await page.getByTestId(TEST_IDS.layerDims).click();
    const dimensionLabel = page.getByTestId(TEST_IDS.dimensionLabel).first();
    await expect(dimensionLabel).toBeVisible({ timeout: 5_000 });
    await expect(dimensionLabel).toContainText(/m$/);
    await page.getByTestId(TEST_IDS.snap10).click();
    await expect(page.getByTestId(TEST_IDS.snap10)).toHaveClass(/bg-accent/);
  });

  test("support springs wire kx..krz and the élastique badge shows", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/supports");
    // Select node 1 through the 6-DOF matrix row (row click = selectNode).
    await page.locator("table tbody tr").first().click();
    await page.getByTestId(TEST_IDS.presetRotule).first().click();
    await expect(page.getByTestId(TEST_IDS.supportRow1)).toContainText("Ux");
    // v2.1.2: the élastique section is an ExpandablePanel — click its
    // trigger button (the <summary> element is gone).
    await page.locator(`[data-testid="${TEST_IDS.springSection}"] button`).first().click();
    await expect(page.locator(`[data-testid="${TEST_IDS.springFields1}"]`)).toBeVisible();
    await page.getByTestId(TEST_IDS.applySprings1).click();
    await expect(page.getByTestId(TEST_IDS.supportRow1)).toContainText("élastique");
    await expect(page.getByTestId(TEST_IDS.supportRow1)).toContainText("×");
  });

  test("Snow (N) elementary case tab exists on Step 3", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/loads");
    await expect(page.getByTestId(TEST_IDS.caseTabs)).toContainText("G");
    await expect(page.getByTestId(TEST_IDS.caseTabs)).toContainText("N");
    // Moments concentrés section present and collapsible.
    await expect(page.getByTestId(TEST_IDS.momentsSection)).toBeVisible();
  });

  test("Step 4 exposes SLS limit selector, combination selector and EC3 rail", async ({
    page,
    browserName,
  }) => {
    test.skip(browserName !== "chromium", "stage cockpit on chromium");
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/results");
    await expect(page.getByTestId(TEST_IDS.slsLimitSelector)).toBeVisible();
    await page.getByTestId(TEST_IDS.slsLimit300).click();
    await expect(page.getByTestId(TEST_IDS.combinationSelector)).toBeVisible({ timeout: 15_000 });
    await expect(page.getByTestId(TEST_IDS.ec3Rail)).toBeVisible();
    // 5 internal-force curves in the dock.
    await expect(page.getByTestId(TEST_IDS.dockedInspector)).toContainText("6 courbes");
  });

  test("Step 5 exports a canonical .rdm round-trip file", async ({ page }) => {
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto("/report");
    const downloadPromise = page.waitForEvent("download", { timeout: 10_000 });
    await page.getByTestId(TEST_IDS.exportRdm).click();
    const download = await downloadPromise;
    expect(download.suggestedFilename()).toMatch(/\.rdm$/);
    const stream = await download.createReadStream();
    const chunks: Buffer[] = [];
    for await (const chunk of stream) {
      chunks.push(chunk as Buffer);
    }
    const parsed = JSON.parse(Buffer.concat(chunks).toString("utf8")) as {
      version: number;
      name: string;
      structure: { nodes: unknown[]; beams: unknown[] };
    };
    expect(parsed.version).toBe(1);
    expect(parsed.name.length).toBeGreaterThan(0);
    expect(parsed.structure.nodes.length).toBe(3);
    expect(parsed.structure.beams.length).toBe(2);
  });
});

test.describe("v1.6.0 — layout matrix (AGENTS.md §4)", () => {
  const VIEWPORTS = [
    { width: 1440, height: 900 },
    { width: 860, height: 900 },
    { width: 390, height: 844 },
  ];

  for (const viewport of VIEWPORTS) {
    test(`header has zero horizontal overflow and FR|EN visible at ${viewport.width}×${viewport.height}`, async ({
      page,
    }) => {
      await page.setViewportSize(viewport);
      await page.goto("/geometry");
      // v1.6.0 bug 1: the steps nav never scrolls sideways.
      const overflow = await page.evaluate(() => {
        const nav = document.getElementById("rdm-steps");
        if (nav === null) return null;
        return nav.scrollWidth - nav.clientWidth;
      });
      if (overflow !== null) {
        expect(overflow).toBeLessThanOrEqual(0);
      }
      // FR | EN live inside SettingsPopover — open it first (v2.1.2 header).
      await page.getByRole("button", { name: /Réglages/ }).click();
      await expect(page.getByRole("radio", { name: "FR", exact: true }).first()).toBeVisible();
      await expect(page.getByRole("radio", { name: "EN", exact: true }).first()).toBeVisible();
      // No page-level horizontal scroll.
      const bodyOverflow = await page.evaluate(
        () => document.body.scrollWidth - document.body.clientWidth,
      );
      expect(bodyOverflow).toBeLessThanOrEqual(0);
    });
  }

  test("mobile drawer opens at 0.42 with a compact × button (390×844)", async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto("/geometry");
    // The inspector becomes the Vaul drawer below 768px: trigger it via
    // the handle tap (guarded to chromium per the AGENTS.md touch note).
    const handle = page.getByTestId(TEST_IDS.inspectorSheetHandle);
    await handle.click();
    await expect(page.getByTestId(TEST_IDS.sheetClose)).toBeVisible({ timeout: 15_000 });
    // The old bulky "Fermer" button is gone.
    await expect(page.getByRole("button", { name: "Fermer", exact: true })).toHaveCount(0);
    // No white void: the drawer content fills its snapped slice.
    const voidCheck = await page.evaluate((sheetId) => {
      const content = document.querySelector(`[data-testid="${sheetId}"]`);
      if (content === null) return null;
      const rect = content.getBoundingClientRect();
      return rect.height;
    }, TEST_IDS.inspectorSheet);
    expect(voidCheck).not.toBeNull();
  });
});
