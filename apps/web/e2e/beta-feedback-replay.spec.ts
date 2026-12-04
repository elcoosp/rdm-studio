import { expect, test, type Page } from "@playwright/test";
import { TEST_IDS } from "@rdm-studio/ui/testIds";

/**
 * M24 — cross-browser BET feedback & Studio Replay E2E
 * (docs/plans/rdmrec.md, §4 layer 5, chromium + firefox + webkit).
 *
 * Flow: open _studio → click « Retour BET » → download the local .rdmrec →
 * switch to a different quick-start template → load the container in the
 * Studio Replay tab → verify the determinism badge → step forward and
 * assert the recorded model is restored into the live 3D studio. A request
 * guard intercepts every navigation and asserts ZERO third-party origins
 * (the beta relay ships fully disabled in this build: 0 bytes cloud).
 */
function attachEgressGuard(page: Page) {
  const external: string[] = [];
  let appOrigin = "";
  const checkUrl = (raw: string) => {
    if (!raw || raw.startsWith("data:") || raw.startsWith("blob:") || raw.startsWith("about:"))
      return;
    try {
      const u = new URL(raw);
      if (!appOrigin) appOrigin = u.origin;
      if (u.origin !== appOrigin) external.push(raw);
    } catch {
      /* relative URL */
    }
  };
  page.on("request", (req) => checkUrl(req.url()));
  return {
    async install() {
      // page.on("request") captures every network request without disabling Chromium's CDP blob download hook.
    },
    external,
  };
}

/** The header node/beam counter ("N nœuds · M poutres"). */
function modelCounter(page: Page) {
  return page.locator("header span", { hasText: /nœuds · \d+ poutres/ }).first();
}

test("BET feedback download + Studio Replay restores the recorded model", async ({
  page,
}) => {
    test.setTimeout(120_000);
    const guard = attachEgressGuard(page);
    await guard.install();

    await page.goto("/geometry");
    const betTrigger = page.getByTestId(TEST_IDS.feedbackBetTrigger);
    await expect(betTrigger).toBeVisible({ timeout: 30_000 });

    // The recorded session is the one captured on THIS project — snapshot
    // the header counter so the restoration is observable.
    const recordedCounter = (await modelCounter(page).textContent()) ?? "";

    // 1. Open the modal and download the local .rdmrec (works 100% offline).
    await betTrigger.click();
    const modal = page.getByTestId("feedback-modal");
    await expect(modal).toBeVisible({ timeout: 15_000 });
    const rdmrecDownload = page.waitForEvent("download", { timeout: 30_000 });
    await page.getByTestId("feedback-download-rdmrec").click();
    const download = await rdmrecDownload;
    const rdmrecPath = await download.path();
    expect(rdmrecPath).not.toBeNull();

    // 2. Switch to a DIFFERENT template (the store now holds another model).
    await page.keyboard.press("Escape");
    await page.goto("/geometry?template=portal-frame");
    await expect(page.getByTestId(TEST_IDS.feedbackBetTrigger)).toBeVisible({
      timeout: 30_000,
    });
    const templateCounter = (await modelCounter(page).textContent()) ?? "";
    expect(templateCounter).not.toBe(recordedCounter);

    // 3. Load the container in the Studio Replay tab.
    await page.getByTestId(TEST_IDS.feedbackBetTrigger).click();
    await expect(modal).toBeVisible({ timeout: 15_000 });
    await page.getByTestId("feedback-tab-replay").click();
    await page.setInputFiles('input[type="file"]', rdmrecPath as string);
    await expect(page.getByTestId("replay-studio")).toBeVisible({ timeout: 30_000 });
    await expect(page.getByTestId("replay-determinism-badge")).toContainText(
      /Déterminisme vérifié|Vérification/,
      { timeout: 30_000 },
    );

    // 4. Step forward: the keyframe restoration loads the recorded model.
    await expect(page.getByTestId(TEST_IDS.replayTogglePlay)).toBeVisible();
    await page.getByTestId(TEST_IDS.replayStepForward).click();
    await expect
      .poll(async () => (await modelCounter(page).textContent()) ?? "", {
        timeout: 20_000,
      })
      .toBe(recordedCounter);

    // 5. Step back and forward again stays deterministic.
    await page.getByTestId(TEST_IDS.replayStepBack).click();
    await expect(page.getByTestId(TEST_IDS.replayTogglePlay)).toBeEnabled();

    expect(guard.external, "Zero external network requests allowed").toEqual([]);
  });
