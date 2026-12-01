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
const EYEBALL_DIR = "/tmp/eyeball";
const WEB_DIR = path.join(REPO_ROOT, "apps/web");

type CaptureLocale = "en" | "fr";

function withLocaleParam(route: string, locale: CaptureLocale): string {
  const sep = route.includes("?") ? "&" : "?";
  return `${APP_URL}${route}${sep}lang=${locale}`;
}

async function waitForStudioLocale(page: Page, locale: CaptureLocale): Promise<void> {
  await page.waitForFunction(
    (expected) => document.documentElement.lang === expected,
    locale,
    { timeout: 10_000 },
  ).catch(() => {});
}

async function loadLinguiTranslator(locale: CaptureLocale): Promise<(enText: string | undefined) => string | undefined> {
  const catalogSrc = fs.readFileSync(path.join(WEB_DIR, "src/i18n/directorCatalog.ts"), "utf8");
  const enToFr = new Map<string, string>();
  const re = /"([^"]+)"\s*:\s*msg`([^`]+)`/g;
  for (const m of catalogSrc.matchAll(re)) {
    const enKey = m.at(1);
    const frSource = m.at(2);
    if (enKey && frSource) enToFr.set(enKey, frSource);
  }
  const modUrl = new URL(`file://${path.join(WEB_DIR, `src/i18n/locales/${locale}.mjs`)}`).href;
  const mod = (await import(modUrl)) as { messages?: Record<string, string> };
  const messages = mod.messages ?? {};

  return (enText: string | undefined): string | undefined => {
    if (!enText) return enText;
    const frSource = enToFr.get(enText) ?? enText;
    if (locale === "fr") return frSource;
    for (const val of Object.values(messages)) {
      if (typeof val === "string" && val === enText) return val;
    }
    return enText;
  };
}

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
 * - Anti-collision top/bottom HUD pill (never over the stepper bar or the target)
 *
 * v2.3.1 AUTO-CLEAR CONTRACT: the highlight box can never stay frozen over a
 * newly opened modal, behind an overlay, or at a stale position after a layout
 * shift. `__rdmDirector.highlightRect(rect)` remembers the rect AND the element
 * it came from; a MutationObserver + ResizeObserver pair re-checks on every
 * DOM mutation / resize and calls `highlightRect(null)` when
 *   (a) the highlighted element is no longer connected (route change,
 *       unmount, modal replacing the page content),
 *   (b) an overlaying dialog / popover / menu now INTERSECTS the highlight
 *       rect (the box would sit behind the overlay), or
 *   (c) the document body resized (layout shift → the rect points at the
 *       wrong pixels).
 * A plain `highlightRect(null)` right after the click still runs first — the
 * observers only catch the shifts the click causes asynchronously (dialog
 * animations, React re-mounts).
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

    interface DirectorRect {
      left: number;
      top: number;
      width: number;
      height: number;
    }
    interface Director {
      moveTo: (x: number, y: number) => void;
      pulseClick: (x: number, y: number) => void;
      highlightRect: (rect: DirectorRect | null) => void;
      setHud: (badge: string | undefined, label: string | undefined, targetTop?: number) => void;
    }
    const cursorEl = document.getElementById("rdm-director-cursor") as HTMLElement | null;
    const highlightEl = document.getElementById("rdm-director-highlight") as HTMLElement | null;
    const hudEl = document.getElementById("rdm-director-hud") as HTMLElement | null;
    const hudBadgeEl = document.getElementById("rdm-director-hud-badge") as HTMLElement | null;
    const hudTextEl = document.getElementById("rdm-director-hud-text") as HTMLElement | null;

    const director: Director = {
      moveTo: (x: number, y: number) => {
        if (!cursorEl) return;
        cursorEl.style.transform = `translate3d(${Math.round(x)}px, ${Math.round(y)}px, 0)`;
      },
      pulseClick: (x: number, y: number) => {
        if (cursorEl) {
          cursorEl.classList.add("clicking");
          window.setTimeout(() => cursorEl.classList.remove("clicking"), 160);
        }
        const r1 = document.createElement("div");
        r1.className = "rdm-click-ripple";
        r1.style.left = `${Math.round(x)}px`;
        r1.style.top = `${Math.round(y)}px`;
        const r2 = document.createElement("div");
        r2.className = "rdm-click-ripple-outer";
        r2.style.left = `${Math.round(x)}px`;
        r2.style.top = `${Math.round(y)}px`;
        root.appendChild(r1);
        root.appendChild(r2);
        window.setTimeout(() => {
          r1.remove();
          r2.remove();
        }, 800);
      },
      highlightRect: (rect: DirectorRect | null) => {
        if (!highlightEl) return;
        if (!rect || rect.width <= 0 || rect.height <= 0) {
          highlightEl.style.opacity = "0";
          return;
        }
        const pad = 4;
        highlightEl.style.left = `${Math.round(rect.left - pad)}px`;
        highlightEl.style.top = `${Math.round(rect.top - pad)}px`;
        highlightEl.style.width = `${Math.round(rect.width + pad * 2)}px`;
        highlightEl.style.height = `${Math.round(rect.height + pad * 2)}px`;
        highlightEl.style.opacity = "1";
      },
      setHud: (badge: string | undefined, label: string | undefined, targetTop?: number) => {
        if (!hudEl || !hudBadgeEl || !hudTextEl) return;
        if (!badge && !label) {
          hudEl.classList.remove("visible");
          return;
        }
        hudBadgeEl.textContent = badge ?? "RDM STUDIO";
        hudTextEl.textContent = label ?? "";
        if (targetTop !== undefined && targetTop < 130) {
          hudEl.style.top = "auto";
          hudEl.style.bottom = "44px";
        } else {
          hudEl.style.bottom = "auto";
          hudEl.style.top = "56px";
        }
        hudEl.classList.add("visible");
      },
    };

    // --- v2.3.1 highlight auto-clear observers ---------------------------
    // The overlay remembers the live rect + the element it was drawn for;
    // any DOM mutation / body resize re-checks and clears a box that would
    // otherwise freeze over a modal, hide behind an overlay, or point at
    // stale pixels.
    let liveRect: DirectorRect | null = null;
    let liveElement: Element | null = null;
    let scheduled = false;
    const clearNow = (): void => {
      liveRect = null;
      liveElement = null;
      director.highlightRect(null);
    };
    const rectIntersectsOverlay = (rect: DirectorRect): boolean => {
      const overlays = document.querySelectorAll(
        '[role="dialog"], [role="menu"], [role="listbox"], [data-radix-popper-content-wrapper], .driver-popover-rdm, [data-testid="climatic-loads-modal"], [data-testid="whats-new-modal"], [data-testid="parametric-generator-modal"], [data-testid="command-palette"]',
      );
      for (const ov of overlays) {
        const b = ov.getBoundingClientRect();
        if (b.width <= 0 || b.height <= 0) continue;
        const style = getComputedStyle(ov);
        if (style.visibility === "hidden" || style.display === "none") continue;
        const intersects =
          rect.left < b.right &&
          b.left < rect.right &&
          rect.top < b.bottom &&
          b.top < rect.bottom;
        if (intersects) return true;
      }
      return false;
    };
    const recheck = (): void => {
      scheduled = false;
      if (liveRect === null) return;
      if (liveElement !== null && !liveElement.isConnected) {
        clearNow();
        return;
      }
      if (rectIntersectsOverlay(liveRect)) {
        clearNow();
        return;
      }
    };
    const schedule = (): void => {
      if (liveRect === null || scheduled) return;
      scheduled = true;
      window.requestAnimationFrame(recheck);
    };
    const mo = new MutationObserver(schedule);
    mo.observe(document.body, { childList: true, subtree: true });
    const ro = new ResizeObserver(() => {
      if (liveRect !== null) {
        clearNow();
      }
    });
    ro.observe(document.body);

    // Wrap the injected director so every highlightRect() call refreshes
    // the tracked rect/element the observers validate.
    const wrapped: Director = {
      moveTo: director.moveTo,
      pulseClick: director.pulseClick,
      highlightRect: (rect) => {
        if (rect === null) {
          liveRect = null;
          liveElement = null;
        } else {
          liveRect = rect;
          liveElement = document.elementFromPoint(rect.left + rect.width / 2, rect.top + rect.height / 2);
        }
        director.highlightRect(rect);
      },
      setHud: director.setHud,
    };
    (window as unknown as { __rdmDirector?: Director }).__rdmDirector = wrapped;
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
  await page.mouse.move(cx, cy, { steps: 10 }).catch(() => {});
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

async function runSteps(page: Page, steps: DemoStep[], tr: (s: string | undefined) => string | undefined, locale: CaptureLocale): Promise<void> {
  for (const step of steps) {
    if (step.action === "goto" && step.value) {
      await page.goto(withLocaleParam(step.value, locale), { waitUntil: "networkidle" });
      await waitForStudioLocale(page, locale);
      await installDirectorOverlay(page);
    } else if (step.action === "wait" && step.selector) {
      await page.locator(step.selector).first().waitFor({ state: "visible", timeout: 10_000 }).catch(() => {});
    } else if (step.action === "highlight" && step.selector) {
      await highlightAndMoveTo(page, step.selector, tr(step.badge), tr(step.label));
      await page.waitForTimeout(step.ms ?? 650);
    } else if (step.action === "click" && step.selector) {
      const pt = await highlightAndMoveTo(page, step.selector, tr(step.badge), tr(step.label));
      if (pt) {
        await page.evaluate(({ x, y }) => {
            const d = (window as unknown as { __rdmDirector?: { pulseClick: (x: number, y: number) => void } }).__rdmDirector;
            d?.pulseClick(x, y);
          }, pt);
        await page.locator(step.selector).first().click({ force: true }).catch(() => {});
        // v2.3.1: the click's first effect (dialog opening, route change,
        // popover mounting) invalidates the highlight at once — drop the
        // box BEFORE the settle wait so it never freezes over the modal.
        // The MutationObserver/ResizeObserver pair installed with the
        // overlay catches the asynchronous shifts after that.
        await page.evaluate(() => {
          const d = (window as unknown as { __rdmDirector?: { highlightRect: (rect: unknown) => void } }).__rdmDirector;
          d?.highlightRect(null);
        });
        await page.waitForTimeout(step.ms ?? 550);
      }
    } else if (step.action === "event" && step.value) {
      await page.evaluate(
        ({ evName, b, l }) => {
          const d = (window as unknown as { __rdmDirector?: { setHud: (b?: string, l?: string) => void } }).__rdmDirector;
          d?.setHud(b, l);
          window.dispatchEvent(new CustomEvent(evName));
        },
        { evName: step.value, b: tr(step.badge), l: tr(step.label) },
      );
      await page.waitForTimeout(step.ms ?? 650);
    } else if (step.action === "type" && step.selector && step.value !== undefined) {
      await highlightAndMoveTo(page, step.selector, tr(step.badge), tr(step.label));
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
            { rect: { left: box.x, top: box.y, width: box.width, height: box.height }, b: tr(step.badge), l: tr(step.label) },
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
          await page.evaluate(() => {
            const d = (window as unknown as { __rdmDirector?: { highlightRect: (rect: unknown) => void } }).__rdmDirector;
            d?.highlightRect(null);
          });
        }
      }
    } else if (step.action === "pause") {
      await page.waitForTimeout(step.ms ?? 700);
    }
  }
}

async function captureItem(
  browser: Awaited<ReturnType<typeof chromium.launch>>,
  item: MediaManifestItem,
  defaultViewport: [number, number],
  encodeMp4: boolean,
  locale: CaptureLocale,
  tr: (s: string | undefined) => string | undefined,
): Promise<void> {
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
      window.localStorage.setItem("rdm-tour-done", "1");
      window.localStorage.setItem("rdm-onboarding-dismissed", "1");
      window.localStorage.setItem("rdm-whats-new-seen", "v2.8.0");
  });
  const page = await context.newPage();
  const targetUrl = withLocaleParam(item.capture.route, locale);
  await page.goto(targetUrl, { waitUntil: "networkidle" });
  await waitForStudioLocale(page, locale);
  if (item.capture.wait) {
    await page.locator(item.capture.wait).first().waitFor({ state: "visible", timeout: 12_000 }).catch(() => {});
  }
  await page.waitForTimeout(250);
  await installDirectorOverlay(page);
  const readyElapsedSec = Math.max(0, (Date.now() - recordStartedAt - 120) / 1000);
  if (item.capture.steps && item.capture.steps.length > 0) {
    await runSteps(page, item.capture.steps, tr, locale);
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
  const localeOutDir = path.join(MEDIA_OUT_DIR, locale);
  fs.mkdirSync(localeOutDir, { recursive: true });
  const outMp4 = path.join(localeOutDir, `${item.id}.mp4`);
  const outPoster = path.join(localeOutDir, `${item.id}-poster.png`);
  if (encodeMp4) {
    // `-ss` BEFORE `-i` trims the cold-start frames: every video starts
    // at 00:00 on the crisp, fully loaded studio (zero blank frames).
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
    if (locale === "en") {
      fs.copyFileSync(outMp4, path.join(MEDIA_OUT_DIR, `${item.id}.mp4`));
      fs.copyFileSync(outPoster, path.join(MEDIA_OUT_DIR, `${item.id}-poster.png`));
    }
    console.log(`  [video:${locale}]   ${locale}/${item.id}.mp4 + ${locale}/${item.id}-poster.png`);
  } else {
    fs.copyFileSync(rawWebm, path.join(MEDIA_OUT_DIR, item.id + ".webm"));
    console.log("  [video]      " + item.id + ".webm (ffmpeg not found)");
  }

  fs.rmSync(TMP_VIDEO_DIR, { recursive: true, force: true });
}

/** Eyeball verification: evenly spaced keyframes per captured video into
 * /tmp/eyeball/<id>-NN.png for the visual inspection pass. */
function eyeballKeyframes(ids: string[]): void {
  fs.rmSync(EYEBALL_DIR, { recursive: true, force: true });
  fs.mkdirSync(EYEBALL_DIR, { recursive: true });
  for (const id of ids) {
    const mp4 = path.join(MEDIA_OUT_DIR, `${id}.mp4`);
    if (!fs.existsSync(mp4)) {
      console.log(`  [eyeball] ${id}: no mp4, skipped`);
      continue;
    }
    execFileSync(
      FFMPEG_BIN,
      ["-y", "-i", mp4, "-vf", "fps=1", path.join(EYEBALL_DIR, `${id}-%02d.png`)],
      { stdio: "ignore" },
    );
    const frames = fs
      .readdirSync(EYEBALL_DIR)
      .filter((f) => f.startsWith(`${id}-`)).length;
    console.log(`  [eyeball] ${id}: ${frames} keyframes -> ${EYEBALL_DIR}`);
  }
}

async function main(): Promise<void> {
  const args = process.argv.slice(2);
  const onlyArg = args.find((a) => a.startsWith("--only="))?.slice("--only=".length);
  const localeArg = (args.find((a) => a.startsWith("--locale="))?.slice("--locale=".length) ?? "all") as "en" | "fr" | "all";
  const videosOnly = args.includes("--videos-only");
  const screenshotsOnly = args.includes("--screenshots-only");
  const eyeballOnly = args.includes("--eyeball");
  const manifest = JSON.parse(fs.readFileSync(MANIFEST_PATH, "utf8")) as MediaManifest;
  const defaultViewport: [number, number] = manifest.defaultViewport ?? (new Array(1440, 900) as [number, number]);
  let items = manifest.items;
  if (onlyArg) items = items.filter((i) => i.id === onlyArg);
  if (videosOnly) items = items.filter((i) => i.type === "video");
  if (screenshotsOnly) items = items.filter((i) => i.type === "screenshot");
  const encodeMp4 = hasFfmpeg();
  if (eyeballOnly) {
    const ids = items.filter((i) => i.type === "video").map((i) => i.id);
    eyeballKeyframes(ids);
    return;
  }
  const spawnedServer = await ensureAppServer();
  const browser = await chromium.launch({ headless: true });
  try {
    console.log(`[capture-media] Capturing ${items.length} item(s) from ${APP_URL} (ffmpeg=${encodeMp4})...`);
    const locales: CaptureLocale[] = localeArg === "all" ? ["en", "fr"] : [localeArg];
    const translators = new Map<CaptureLocale, (s: string | undefined) => string | undefined>();
    for (const loc of locales) {
      translators.set(loc, await loadLinguiTranslator(loc));
    }
    for (const item of items) {
      const targetLocales: CaptureLocale[] = item.type === "video" ? locales : [locales.at(0) ?? "en"];
      for (const loc of targetLocales) {
        await captureItem(browser, item, defaultViewport, encodeMp4, loc, translators.get(loc)!);
      }
    }
    console.log("[capture-media] done.");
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
