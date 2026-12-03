import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { parseHTML } from "linkedom";
import { createRoot } from "react-dom/client";
import { act, createElement, type ReactNode } from "react";
import { i18n } from "@lingui/core";
import { I18nProvider } from "@lingui/react";
i18n.load("fr", {});
i18n.activate("fr");

vi.mock("@lingui/react/macro", () => ({
  Trans: ({ children }: { children: ReactNode }) => createElement("span", null, children),
}));

import { DesktopUpdateBanner, UpdatePrompt } from "./UpdatePrompt";

class FakeServiceWorker extends EventTarget {
  state: ServiceWorkerState;
  scriptURL = "http://localhost/sw.js";
  postedMessages: unknown[];

  constructor(state: ServiceWorkerState, postedMessages: unknown[] = []) {
    super();
    this.state = state;
    this.postedMessages = postedMessages;
  }

  postMessage(msg: unknown) {
    this.postedMessages.push(msg);
  }
}

/**
 * Minimal W3C ServiceWorker / ServiceWorkerRegistration / ServiceWorkerContainer
 * EventTarget harness so the REAL `workbox-window` state machine executes end-to-end
 * under Node 24 + linkedom without mocking `workbox-window`.
 */
function createServiceWorkerHarness(withInitialController: boolean) {
  const postedMessages: unknown[] = [];
  const initialController = withInitialController
    ? new FakeServiceWorker("activated", postedMessages)
    : null;

  const registration = Object.assign(new EventTarget(), {
    scope: "http://localhost/",
    installing: null as FakeServiceWorker | null,
    waiting: null as FakeServiceWorker | null,
    active: initialController,
    update: vi.fn(async () => undefined),
    unregister: vi.fn(async () => true),
  });

  const container = Object.assign(new EventTarget(), {
    controller: initialController,
    ready: Promise.resolve(registration),
    register: vi.fn(async () => registration),
    getRegistration: vi.fn(async () => registration),
    getRegistrations: vi.fn(async () => [registration]),
    startMessages: vi.fn(),
  });

  return {
    FakeServiceWorker,
    registration,
    container,
    postedMessages,
    simulateWaitingWorker() {
      const nextWorker = new FakeServiceWorker("installing", postedMessages);
      registration.installing = nextWorker;
      registration.dispatchEvent(new Event("updatefound"));

      registration.installing = null;
      registration.waiting = nextWorker;
      nextWorker.state = "installed";
      nextWorker.dispatchEvent(new Event("statechange"));
      return nextWorker;
    },
    simulateControllerChange(nextWorker: FakeServiceWorker) {
      nextWorker.state = "activated";
      registration.waiting = null;
      registration.active = nextWorker;
      container.controller = nextWorker;
      container.dispatchEvent(new Event("controllerchange"));
    },
  };
}

async function flushMicrotasks(turns = 10) {
  for (let i = 0; i < turns; i++) {
    await Promise.resolve();
  }
}

function mountWithRealWorkbox(withInitialController: boolean) {
  const dom = parseHTML("<!doctype html><html><body><div id='root'></div></body></html>");
  Object.defineProperty(dom.window.document, "readyState", {
    configurable: true,
    value: "complete",
  });
  Object.assign(dom.window, {
    setTimeout: globalThis.setTimeout.bind(globalThis),
    clearTimeout: globalThis.clearTimeout.bind(globalThis),
    setInterval: globalThis.setInterval.bind(globalThis),
    clearInterval: globalThis.clearInterval.bind(globalThis),
  });

  const fakeLocation = Object.assign(new URL("http://localhost/"), {
    reload: vi.fn(),
  });
  Object.defineProperty(dom.window, "location", {
    configurable: true,
    value: fakeLocation,
  });

  const prevWin = globalThis.window;
  const prevSelf = (globalThis as unknown as { self?: unknown }).self;
  const prevDoc = globalThis.document;
  const origLocDesc = Object.getOwnPropertyDescriptor(globalThis, "location");
  const origSwDesc = Object.getOwnPropertyDescriptor(globalThis.navigator, "serviceWorker");

  const sw = createServiceWorkerHarness(withInitialController);
  (globalThis as unknown as { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  (globalThis as unknown as { window: unknown }).window = dom.window;
  (globalThis as unknown as { self: unknown }).self = dom.window;
  (globalThis as unknown as { document: unknown }).document = dom.window.document;
  Object.defineProperty(globalThis, "location", {
    configurable: true,
    value: fakeLocation,
  });
  Object.defineProperty(globalThis.navigator, "serviceWorker", {
    configurable: true,
    value: sw.container,
  });

  const container = dom.window.document.getElementById("root")!;
  const root = createRoot(container);
  act(() => {
    root.render(createElement(I18nProvider, { i18n }, createElement(UpdatePrompt)));
  });

  return {
    window: dom.window,
    location: fakeLocation,
    container,
    sw,
    unmount() {
      act(() => root.unmount());
      (globalThis as unknown as { window: unknown }).window = prevWin;
      if (prevSelf === undefined) {
        delete (globalThis as unknown as { self?: unknown }).self;
      } else {
        (globalThis as unknown as { self: unknown }).self = prevSelf;
      }
      (globalThis as unknown as { document: unknown }).document = prevDoc;
      if (origLocDesc) {
        Object.defineProperty(globalThis, "location", origLocDesc);
      } else {
        delete (globalThis as unknown as Record<string, unknown>).location;
      }
      if (origSwDesc) {
        Object.defineProperty(globalThis.navigator, "serviceWorker", origSwDesc);
      } else {
        delete (globalThis.navigator as unknown as Record<string, unknown>).serviceWorker;
      }
    },
  };
}

describe("UpdatePrompt (real workbox-window)", () => {
  const prevProd = import.meta.env.PROD;

  beforeEach(() => {
    vi.useFakeTimers();
    (import.meta.env as { PROD: boolean }).PROD = true;
  });

  afterEach(() => {
    (import.meta.env as { PROD: boolean }).PROD = prevProd;
    vi.useRealTimers();
    vi.restoreAllMocks();
  });

  it("registers /sw.js via workbox-window without flashing an update toast on first install", async () => {
    const h = mountWithRealWorkbox(false);
    await act(async () => {
      await flushMicrotasks();
    });

    expect(h.sw.container.register).toHaveBeenCalledWith("/sw.js", {});

    // First-time SW activation when controller was initially null must NOT show update toast
    const firstWorker = new h.sw.FakeServiceWorker("activating", h.sw.postedMessages);
    act(() => {
      h.sw.simulateControllerChange(firstWorker);
    });
    expect(h.container.querySelector('[data-testid="update-prompt"]')).toBeNull();
    h.unmount();
  });

  it("shows update toast via real workbox-window on waiting/controlling and posts SKIP_WAITING on reload", async () => {
    const h = mountWithRealWorkbox(true);
    await act(async () => {
      await flushMicrotasks();
    });

    // New SW finishes installing and enters waiting state (workbox-window debounces 'waiting' by 100ms)
    const nextWorker = await act(async () => {
      const worker = h.sw.simulateWaitingWorker();
      await vi.advanceTimersByTimeAsync(200);
      await flushMicrotasks();
      return worker;
    });

    const promptEl = h.container.querySelector('[data-testid="update-prompt"]');
    expect(promptEl).not.toBeNull();

    // Online reconnect triggers real registration.update()
    await act(async () => {
      h.window.dispatchEvent(new h.window.Event("online"));
      await flushMicrotasks();
    });
    expect(h.sw.registration.update).toHaveBeenCalledTimes(1);

    // Clicking Reload triggers workbox-window messageSkipWaiting() -> { type: "SKIP_WAITING" }
    const btn = promptEl!.querySelector("button")!;
    await act(async () => {
      btn.click();
      await flushMicrotasks();
    });
    expect(h.sw.postedMessages).toContainEqual({ type: "SKIP_WAITING" });
    expect(nextWorker.state).toBe("installed");
    h.unmount();
  });
});

describe("DesktopUpdateBanner", () => {
  afterEach(() => {
    delete (globalThis as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__;
  });

  function mountBanner(signedManifestB64?: string | null) {
    const dom = parseHTML("<!doctype html><html><body><div id='root'></div></body></html>");
    const prevWin = globalThis.window;
    const prevDoc = globalThis.document;
    (globalThis as unknown as { IS_REACT_ACT_ENVIRONMENT: boolean }).IS_REACT_ACT_ENVIRONMENT =
      true;
    (globalThis as unknown as { window: unknown }).window = dom.window;
    (globalThis as unknown as { document: unknown }).document = dom.window.document;
    const container = dom.window.document.getElementById("root")!;
    const root = createRoot(container);
    act(() => {
      root.render(
        createElement(
          I18nProvider,
          { i18n },
          createElement(DesktopUpdateBanner, { signedManifestB64, currentVersion: "3.0.0" }),
        ),
      );
    });
    return {
      container,
      unmount() {
        act(() => root.unmount());
        (globalThis as unknown as { window: unknown }).window = prevWin;
        (globalThis as unknown as { document: unknown }).document = prevDoc;
      },
    };
  }

  it("renders verified update metadata from desktop_check_update_manifest in Tauri mode", async () => {
    (globalThis as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ = {
      invoke: async (cmd: string) => {
        expect(cmd).toBe("desktop_check_update_manifest");
        return {
          version: "3.1.0",
          notes: "Release",
          artifact_name: "rdm-studio_3.1.0_aarch64.dmg",
          artifact_sha256: "deadbeef",
          artifact_platform: "darwin-aarch64",
        };
      },
    };
    const h = mountBanner();
    await act(async () => {
      await flushMicrotasks();
    });
    const banner = h.container.querySelector('[data-testid="desktop-update-prompt"]');
    expect(banner).not.toBeNull();
    expect(banner!.textContent).toContain("3.1.0");
    expect(banner!.textContent).toContain("rdm-studio_3.1.0_aarch64.dmg");
    h.unmount();
  });

  it("surfaces a clean error alert when verification rejects a downgrade or wrong-platform manifest", async () => {
    (globalThis as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ = {
      invoke: async () =>
        Promise.reject({
          kind: "update",
          message: "update version 2.0.0 is not greater than the running version 3.0.0",
        }),
    };
    const h = mountBanner();
    await act(async () => {
      await flushMicrotasks();
    });
    const alert = h.container.querySelector('[data-testid="desktop-update-error"]');
    expect(alert).not.toBeNull();
    expect(alert!.textContent).toContain("2.0.0");
    h.unmount();
  });

  it("stays hidden when desktop_check_update_manifest returns null (updates disabled or none staged)", async () => {
    (globalThis as unknown as { __TAURI_INTERNALS__?: unknown }).__TAURI_INTERNALS__ = {
      invoke: async () => null,
    };
    const h = mountBanner();
    await act(async () => {
      await flushMicrotasks();
    });
    expect(h.container.querySelector('[data-testid="desktop-update-prompt"]')).toBeNull();
    expect(h.container.querySelector('[data-testid="desktop-update-error"]')).toBeNull();
    h.unmount();
  });
});
