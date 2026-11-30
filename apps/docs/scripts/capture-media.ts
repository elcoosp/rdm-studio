import fs from "node:fs";
import path from "node:path";
import { execFileSync, spawn, type ChildProcess } from "node:child_process";
import { chromium, type BrowserContext, type Page } from "@playwright/test";

export interface DemoStep {
  action: "goto" | "wait" | "highlight" | "click" | "scrub" | "event" | "type" | "press" | "pause";
  selector?: string;
  value?: string;
  label?: string;
  badge?: string;
  ms?: number;
}

export interface MediaManifestItem {
  id: string;
  type: "screenshot" | "gif" | "video";
  alt: string;
  caption?: string;
  fallback: string;
  capture: {
    route: string;
    viewport?: [number, number];
    wait?: string;
    actions?: string;
    steps?: DemoStep[];
  };
}

interface MediaManifest {
  appUrlEnv?: string;
  defaultViewport?: [number, number];
  items: MediaManifestItem[];
}

const DOCS_DIR = path.resolve(import.meta.dirname, "..");
const REPO_ROOT = path.resolve(DOCS_DIR, "../..");
const MANIFEST_PATH = path.join(DOCS_DIR, "media-manifest.json");
const MEDIA_OUT_DIR = path.join(DOCS_DIR, "public/media");
const TMP_VIDEO_DIR = path.join(DOCS_DIR, ".tmp-capture-video");

const APP_URL = (process.env.PUBLIC_APP_URL || "http://127.0.0.1:5173").replace(/\/$/, "");
const FFMPEG_BIN = fs.existsSync("/opt/homebrew/bin/ffmpeg") ? "/opt/homebrew/bin/ffmpeg" : "ffmpeg";

function hasFfmpeg(): boolean {
  try {
    execFileSync(FFMPEG_BIN, ["-version"], { stdio: "ignore" });
    return true;
  } catch {
    return false;
  }
}

async function isServerUp(url: string): Promise<boolean> {
  try {
    const res = await fetch(url, { signal: AbortSignal.timeout(1500) });
    return res.ok;
  } catch {
    return false;
  }
}

async function ensureAppServer(): Promise<ChildProcess | null> {
  if (await isServerUp(APP_URL)) {
    return null;
  }
  console.log(`[capture-media] Starting web server at ${APP_URL}...`);
  const child = spawn("pnpm", ["--filter", "web", "dev", "--host", "127.0.0.1", "--port", "5173"], {
    cwd: REPO_ROOT,
    stdio: "ignore",
    detached: true,
  });
  for (let i = 0; i < 60; i++) {
    if (await isServerUp(APP_URL)) {
      return child;
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`[capture-media] Timed out waiting for ${APP_URL}`);
}

/**
 * Injects the Swiss Metrology Director Overlay:
 * - Custom 30x30 Cobalt-accented SVG cursor with smooth ease-out glide & tilt
 * - Animated Cobalt (#1D4ED8) double-ring click ripple at exact click coordinates
 * - Highlight bounding box around active `data-testid` element
 * - Top-left step HUD pill
 */
async function installDirectorOverlay(page: Page): Promise<void> {
  await page.evaluate(() => {
    if (document.getElementById("rdm-director-root")) return;

    const style = document.createElement("style");
    style.id = "rdm-director-style";
    style.textContent = `
      #rdm-director-root {
        position: fixed;
        inset: 0;
        pointer-events: none;
        z-index: 2147483647;
        overflow: hidden;
        font-family: "Inter", -apple-system, BlinkMacSystemFont, sans-serif;
      }
      #rdm-director-highlight {
        position: fixed;
        border: 2px solid #1D4ED8;
        background: rgba(29, 78, 216, 0.10);
        box-shadow: 0 0 0 4px rgba(29, 78, 216, 0.16), 0 8px 24px rgba(15, 23, 42, 0.12);
        border-radius: 6px;
        transition: all 280ms cubic-bezier(0.22, 1, 0.36, 1);
        opacity: 0;
      }
      #rdm-director-hud {
        position: fixed;
        top: 56px;
        left: 50%;
        transform: translateX(-50%) translateY(-6px);
        display: inline-flex;
        align-items: center;
        gap: 8px;
        padding: 6px 12px;
        border-radius: 6px;
        background: rgba(15, 23, 42, 0.92);
        color: #F8FAFC;
        border: 1px solid rgba(29, 78, 216, 0.55);
        box-shadow: 0 8px 24px rgba(15, 23, 42, 0.25);
        font-size: 12px;
        font-weight: 500;
        letter-spacing: -0.01em;
        opacity: 0;
        transition: opacity 220ms ease, transform 220ms ease;
      }
      #rdm-director-hud.visible {
        opacity: 1;
        transform: translateX(-50%) translateY(0);
      }
      #rdm-director-hud-badge {
        font-family: "JetBrains Mono", monospace;
        font-size: 10px;
        font-weight: 700;
        padding: 2px 6px;
        border-radius: 3px;
        background: #1D4ED8;
        color: #FFFFFF;
        text-transform: uppercase;
        letter-spacing: 0.05em;
      }
      #rdm-director-cursor {
        position: fixed;
        top: 0;
        left: 0;
        width: 32px;
        height: 32px;
        transform: translate3d(640px, 400px, 0);
        transition: transform 380ms cubic-bezier(0.22, 1, 0.36, 1);
        filter: drop-shadow(0 4px 8px rgba(15, 23, 42, 0.35));
      }
      #rdm-director-cursor.clicking svg {
        transform: scale(0.84);
      }
      #rdm-director-cursor svg {
        transition: transform 110ms ease;
      }
      .rdm-click-ripple {
        position: fixed;
        width: 44px;
        height: 44px;
        margin-left: -22px;
        margin-top: -22px;
        border-radius: 9999px;
        border: 2.5px solid #1D4ED8;
        background: rgba(29, 78, 216, 0.22);
        animation: rdm-ripple-expand 620ms cubic-bezier(0.16, 1, 0.3, 1) forwards;
      }
      .rdm-click-ripple-outer {
        position: fixed;
        width: 64px;
        height: 64px;
        margin-left: -32px;
        margin-top: -32px;
        border-radius: 9999px;
        border: 1.5px solid #3B82F6;
        animation: rdm-ripple-outer 740ms cubic-bezier(0.16, 1, 0.3, 1) forwards;
      }
      @keyframes rdm-ripple-expand {
        0% { transform: scale(0.25); opacity: 0.95; }
        100% { transform: scale(1.75); opacity: 0; }
      }
      @keyframes rdm-ripple-outer {
        0% { transform: scale(0.3); opacity: 0.75; }
        100% { transform: scale(2.15); opacity: 0; }
      }
    `;
    document.head.appendChild(style);

    const root = document.createElement("div");
    root.id = "rdm-director-root";
    root.innerHTML = `
      <div id="rdm-director-highlight"></div>
      <div id="rdm-director-hud">
        <span id="rdm-director-hud-badge">RDM STUDIO</span>
        <span id="rdm-director-hud-text"></span>
      </div>
      <div id="rdm-director-cursor">
        <svg width="32" height="32" viewBox="0 0 32 32" fill="none">
          <path d="M5.5 3.5L25.5 14.2L16.4 17.1L12.6 26.2L5.5 3.5Z" fill="#0F172A" stroke="#FFFFFF" stroke-width="2" stroke-linejoin="round"/>
          <circle cx="21" cy="21" r="4.5" fill="#1D4ED8" stroke="#FFFFFF" stroke-width="1.5"/>
        </svg>
      </div>
    `;
    document.body.appendChild(root);

    (window as unknown as Record<string, unknown>).__rdmDirector = {
      moveTo(x: number, y: number) {
        const cursor = document.getElementById("rdm-director-cursor");
        if (cursor) {
          cursor.style.transform = `translate3d(${Math.round(x)}px, ${Math.round(y)}px, 0)`;
        }
      },
      pulseClick(x: number, y: number) {
        const cursor = document.getElementById("rdm-director-cursor");
        const container = document.getElementById("rdm-director-root");
        if (cursor) {
          cursor.classList.add("clicking");
          setTimeout(() => cursor.classList.remove("clicking"), 150);
        }
        if (container) {
          const r1 = document.createElement("div");
          r1.className = "rdm-click-ripple";
          r1.style.left = `${Math.round(x)}px`;
          r1.style.top = `${Math.round(y)}px`;
          const r2 = document.createElement("div");
          r2.className = "rdm-click-ripple-outer";
          r2.style.left = `${Math.round(x)}px`;
          r2.style.top = `${Math.round(y)}px`;
          container.appendChild(r1);
          container.appendChild(r2);
          setTimeout(() => {
            r1.remove();
            r2.remove();
          }, 800);
        }
      },
      highlightRect(rect: { left: number; top: number; width: number; height: number } | null) {
        const box = document.getElementById("rdm-director-highlight");
        if (!box) return;
        if (!rect || rect.width <= 0 || rect.height <= 0) {
          box.style.opacity = "0";
          return;
        }
        const pad = 5;
        box.style.left = `${Math.round(rect.left - pad)}px`;
        box.style.top = `${Math.round(rect.top - pad)}px`;
        box.style.width = `${Math.round(rect.width + pad * 2)}px`;
        box.style.height = `${Math.round(rect.height + pad * 2)}px`;
        box.style.opacity = "1";
      },
      setHud(badge: string | undefined, label: string | undefined, targetTop?: number) {
        const hud = document.getElementById("rdm-director-hud");
        const bEl = document.getElementById("rdm-director-hud-badge");
        const tEl = document.getElementById("rdm-director-hud-text");
        if (!hud || !bEl || !tEl) return;
        if (!label) {
          hud.classList.remove("visible");
          return;
        }
        if (typeof targetTop === "number" && targetTop < 150) {
          hud.style.top = "auto";
          hud.style.bottom = "56px";
        } else {
          hud.style.bottom = "auto";
          hud.style.top = "56px";
        }
        bEl.textContent = badge || "FLOW";
        tEl.textContent = label;
        hud.classList.add("visible");
      },
    };
  });
}

async function highlightAndMoveTo(page: Page, selector: string, badge?: string, label?: string): Promise<{ x: number; y: number } | null> {
  const loc = page.locator(selector).first();
  if ((await loc.count()) === 0) return null;
  await loc.scrollIntoViewIfNeeded().catch(() => {});
  const box = await loc.boundingBox();
  if (!box) return null;
  const cx = box.x + box.width / 2;
  const cy = box.y + box.height / 2;
  await page.evaluate(
    ({ rect, x, y, b, l }) => {
      const d = (window as unknown as { __rdmDirector?: Record<string, (...args: unknown[]) => void> }).__rdmDirector;
      if (!d) return;
      d.setHud(b, l, rect.top);
      d.highlightRect(rect);

      d.moveTo(x, y);
    },
    { rect: { left: box.x, top: box.y, width: box.width, height: box.height }, x: cx, y: cy, b: badge, l: label },
  );
  await page.waitForTimeout(430);
  return { x: cx, y: cy };
}
async function runSteps(page: Page, steps: DemoStep[]): Promise {
  for (const step of steps) {
    if (step.action === "goto" && step.value) {
      await page.goto(`${APP_URL}${step.value}`, { waitUntil: "networkidle" });
      await installDirectorOverlay(page);
    } else if (step.action === "wait" && step.selector) {
      await page.locator(step.selector).first().waitFor({ state: "visible", timeout: 10_000 }).catch(() => {});
    } else if (step.action === "highlight" && step.selector) {
      await highlightAndMoveTo(page, step.selector, step.badge, step.label);
      await page.waitForTimeout(step.ms ?? 650);
    } else if (step.action === "click" && step.selector) {
      const pt = await highlightAndMoveTo(page, step.selector, step.badge, step.label);
      if (pt) {
        await page.evaluate(({ x, y }) => {
            const d = (window as unknown as { __rdmDirector?: { pulseClick: (x: number, y: number) => void } }).__rdmDirector;
            d?.pulseClick(x, y);
          }, pt);
        await page.locator(step.selector).first().click({ force: true }).catch(() => {});
        await page.waitForTimeout(step.ms ?? 550);
      }
    } else if (step.action === "event" && step.value) {
      await page.evaluate(
        ({ evName, b, l }) => {
          const d = (window as unknown as { __rdmDirector?: { setHud: (b?: string, l?: string) => void } }).__rdmDirector;
          d?.setHud(b, l);
          window.dispatchEvent(new CustomEvent(evName));
        },
        { evName: step.value, b: step.badge, l: step.label },
      );
      await page.waitForTimeout(step.ms ?? 650);
    } else if (step.action === "type" && step.selector && step.value !== undefined) {
      await highlightAndMoveTo(page, step.selector, step.badge, step.label);
      await page.locator(step.selector).first().fill(step.value).catch(() => {});
      await page.waitForTimeout(step.ms ?? 400);
    } else if (step.action === "press" && step.value) {
      await page.keyboard.press(step.value).catch(() => {});
      await page.waitForTimeout(step.ms ?? 500);
    } else if (step.action === "scrub" && step.selector) {
      const loc = page.locator(step.selector).first();
      if ((await loc.count()) > 0) {
        const box = await loc.boundingBox();
        if (box) {
          await page.evaluate(
            ({ rect, b, l }) => {
              const d = (window as unknown as { __rdmDirector?: Record<string, (...args: unknown[]) => void> }).__rdmDirector;
              d?.setHud(b, l, rect.top);
              d?.highlightRect(rect);
            },
            { rect: { left: box.x, top: box.y, width: box.width, height: box.height }, b: step.badge, l: step.label },
          );
          for (const frac of new Array(0.2, 0.5, 0.8)) {
            const x = box.x + box.width * frac;
            const y = box.y + box.height * 0.5;
            await page.mouse.move(x, y);
            await page.evaluate(({ x, y }) => {
              const d = (window as unknown as { __rdmDirector?: { moveTo: (x: number, y: number) => void } }).__rdmDirector;
              d?.moveTo(x, y);
            }, { x, y });
            await page.waitForTimeout(280);
          }
        }
      }
    } else if (step.action === "pause") {
      await page.waitForTimeout(step.ms ?? 700);
    }
  }
}
async function captureItem(
  browser: Awaited<ReturnType>,
  item: MediaManifestItem,
  defaultViewport: [number, number],
  encodeMp4: boolean,
): Promise {
  const [width, height] = item.capture.viewport ?? defaultViewport;
  const isVideo = item.type === "video";
  fs.mkdirSync(MEDIA_OUT_DIR, { recursive: true });
  if (isVideo) {
    fs.rmSync(TMP_VIDEO_DIR, { recursive: true, force: true });
    fs.mkdirSync(TMP_VIDEO_DIR, { recursive: true });
  }
  const recordStartedAt = Date.now();
  const context: BrowserContext = await browser.newContext({
      viewport: { width, height },
      deviceScaleFactor: isVideo ? 1 : 2,
      ...(isVideo
        ? {
          recordVideo: {
            dir: TMP_VIDEO_DIR,
            size: { width, height },
          },
        }
        : {}),
  });
  // Suppress onboarding tour & set clean studio defaults
  await context.addInitScript(() => {
      window.localStorage.setItem("rdm-onboarding-dismissed", "1");
      window.localStorage.setItem("rdm-whats-new-seen", "v2.8.0");
  });
  const page = await context.newPage();
  const targetUrl = `${APP_URL}${item.capture.route}`;
  await page.goto(targetUrl, { waitUntil: "networkidle" });
  if (item.capture.wait) {
    await page.locator(item.capture.wait).first().waitFor({ state: "visible", timeout: 12_000 }).catch(() => {});
  }
  await page.waitForTimeout(250);
  await installDirectorOverlay(page);
  const readyElapsedSec = Math.max(0, (Date.now() - recordStartedAt - 120) / 1000);
  if (item.capture.steps && item.capture.steps.length > 0) {
    await runSteps(page, item.capture.steps);
  } else {
    await page.waitForTimeout(450);
  }
  if (!isVideo) {
    // Hide director cursor on static screenshots so UI stays razor-sharp
    await page.evaluate(() => {
        document.getElementById("rdm-director-root")?.remove();
    });
    const outPng = path.join(MEDIA_OUT_DIR, `${item.id}.png`);
    await page.screenshot({ path: outPng, type: "png" });
    await context.close();
    console.log(`  [screenshot] ${item.id}.png`);
    return;
  }
  const videoHandle = page.video();
  await context.close();
  const rawWebm = await videoHandle?.path();
  if (!rawWebm || !fs.existsSync(rawWebm)) {
    throw new Error(`[capture-media] No raw video written for ${item.id}`);
  }
  const outMp4 = path.join(MEDIA_OUT_DIR, `${item.id}.mp4`);
  const outPoster = path.join(MEDIA_OUT_DIR, `${item.id}-poster.png`);
  if (encodeMp4) {
    const mp4Args = new Array(
      "-y",
      "-ss",
      readyElapsedSec.toFixed(2),
      "-i",
      rawWebm,
      "-c:v",
      "libx264",
      "-preset",
      "veryfast",
      "-crf",
      "23",
      "-pix_fmt",
      "yuv420p",
      "-movflags",
      "+faststart",
      outMp4
    );
    execFileSync(FFMPEG_BIN, mp4Args, { stdio: "ignore" });
    const posterArgs = new Array("-y", "-sseof", "-0.25", "-i", rawWebm, "-frames:v", "1", outPoster);
    execFileSync(FFMPEG_BIN, posterArgs, { stdio: "ignore" });
    console.log("  [video]      " + item.id + ".mp4 + " + item.id + "-poster.png");
  } else {
    fs.copyFileSync(rawWebm, path.join(MEDIA_OUT_DIR, item.id + ".webm"));
    console.log("  [video]      " + item.id + ".webm (ffmpeg not found)");
  }

  fs.rmSync(TMP_VIDEO_DIR, { recursive: true, force: true });
      }
      async function main(): Promise {
        const args = process.argv.slice(2);
        const onlyArg = args.find((a) => a.startsWith("--only="))?.slice("--only=".length);
        const videosOnly = args.includes("--videos-only");
        const screenshotsOnly = args.includes("--screenshots-only");
        const manifest = JSON.parse(fs.readFileSync(MANIFEST_PATH, "utf8")) as MediaManifest;
        const defaultViewport: [number, number] = manifest.defaultViewport ?? (new Array(1440, 900) as [number, number]);
        let items = manifest.items;
        if (onlyArg) items = items.filter((i) => i.id === onlyArg);
        if (videosOnly) items = items.filter((i) => i.type === "video");
        if (screenshotsOnly) items = items.filter((i) => i.type === "screenshot");
        const encodeMp4 = hasFfmpeg();
        const spawnedServer = await ensureAppServer();
        const browser = await chromium.launch({ headless: true });
        try {
          console.log(`[capture-media] Capturing ${items.length} item(s) from ${APP_URL} (ffmpeg=${encodeMp4})...`);
          for (const item of items) {
            await captureItem(browser, item, defaultViewport, encodeMp4);
          }
        } finally {
          await browser.close();
          if (spawnedServer?.pid) {
            try {
              process.kill(-spawnedServer.pid);
            } catch {
              spawnedServer.kill();
            }
          }
        }
      }
      main().catch((err) => {
          console.error(err);
          process.exit(1);
});
