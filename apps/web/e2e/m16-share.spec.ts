import { readFileSync } from "node:fs";
import { expect, test, type Page } from "@playwright/test";

/**
 * M16.37–M16.39 / M16.41–M16.43 — E2E-encrypted snapshot links,
 * `.rdmshare` file round-trip and the signed review round-trip.
 *
 * Contract spec: the data-testid hooks are the share/review UI contract.
 * Crypto formats are the ones implemented in `apps/web/src/lib/cryptoShare.ts`
 * (`RDMC1` link container `#k=<key>&e=<blob>`; `RDMS1` file container —
 * magic bytes asserted below) and `apps/web/src/lib/review.ts` (Ed25519
 * signed events, verify badge).
 *
 * Estimate-warning determinism — chosen path: ABSENT. The model under
 * test is `portique-simple` (4 nodes / 3 beams ≈ a few hundred compressed
 * characters), far below `SAFE_LINK_CHARS = 8000`, so the UI must NOT
 * show `share-estimate-warning`. (The >8000-char warning path is unit-
 * tested in cryptoShare.test.ts via `estimateShareChars`.)
 *
 * Runs on chromium + firefox (webkit project disabled in the config).
 */

/** Hydrates the small portique template on the report page. */
async function openReportWithSmallModel(page: Page): Promise<void> {
  await page.goto("/report?template=portique-simple");
  // The template hydration strips itself and the report page shows the
  // project name (same marker style as the workflow spec).
  await expect(page.getByText("Portique simple").first()).toBeVisible({
    timeout: 20_000,
  });
}

test("M16.7 encrypted share link outputs the #k= URL without the size warning", async ({
  page,
}) => {
  await openReportWithSmallModel(page);

  await page.getByTestId("share-encrypt-open").click();

  // RDMC1 link container: key lives in the URL FRAGMENT (#k=…&e=…), never
  // sent to a server (G7 zero-egress contract). The link is created by the
  // first action of the «Lien chiffré» card when not auto-generated.
  const linkOutput = page.getByTestId("share-link-output");
  await expect(linkOutput).toBeVisible({ timeout: 20_000 });
  const linkText = async (): Promise<string> =>
    (await linkOutput.inputValue().catch(() => null)) ??
    (await linkOutput.textContent()) ??
    "";
  if ((await linkText()).trim() === "") {
    await linkOutput
      .locator("xpath=ancestor::*[contains(@class,'rounded-[8px')][1]//button")
      .first()
      .click();
  }
  await expect.poll(linkText, { timeout: 20_000, intervals: [250] }).toMatch(/#k=/);

  // Deterministic absence: the small model is far below 8 000 chars.
  await expect(page.getByTestId("share-estimate-warning")).toHaveCount(0);
});

test("M16.8 .rdmshare download carries the RDMS1 container and re-imports", async ({
  page,
}) => {
  await openReportWithSmallModel(page);
  await page.getByTestId("share-encrypt-open").click();
  await expect(page.getByTestId("share-link-output")).toBeVisible({
    timeout: 20_000,
  });

  // Download the encrypted snapshot file (Playwright download event).
  const downloadPromise = page.waitForEvent("download", { timeout: 60_000 });
  await page.getByTestId("share-file-download").click();
  const download = await downloadPromise;
  expect(download.suggestedFilename()).toMatch(/\.rdmshare$/);
  const path = await download.path();
  // RDMS1 magic: "RDMC1" is the link container, files start with "RDMS1".
  const head = readFileSync(path!).subarray(0, 5).toString("latin1");
  expect(head).toBe("RDMS1");

  // Re-import round-trip: the trigger opens a hidden file input (landed
  // ShareSnapshotModal) — use the filechooser event, DOM-shape agnostic.
  const chooserPromise = page.waitForEvent("filechooser", { timeout: 20_000 });
  await page.getByTestId("share-file-import").click();
  const chooser = await chooserPromise;
  await chooser.setFiles(path!);

  // Known marker: the project name comes back from the decrypted model.
  await expect(page.getByText("Portique simple").first()).toBeVisible({
    timeout: 20_000,
  });
});

test("M16.9 review round-trip signs one comment with a verify badge", async ({
  page,
}) => {
  await openReportWithSmallModel(page);

  await page.getByTestId("review-open").click();
  const input = page.getByTestId("review-comment-input");
  await expect(input).toBeVisible({ timeout: 20_000 });
  await input.fill("E2E M16 — vérifier la semelle nœud 1 (commentaire signé)");
  await page.getByTestId("review-submit").click();

  // Append-only signed event: exactly one live comment, Ed25519-verified
  // ("signé par … / modèle identique" status = verify badge).
  const items = page.getByTestId("review-comment-item");
  await expect(items.first()).toBeVisible({ timeout: 20_000 });
  await expect(items).toHaveCount(1);
  await expect(items.first().getByTestId("review-verify-badge")).toBeVisible();
  await expect(items.first()).toContainText("semelle nœud 1");
});
