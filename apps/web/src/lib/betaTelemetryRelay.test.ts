// apps/web/src/lib/betaTelemetryRelay.test.ts — M24 relay recording cadence:
// the 60 s `.rdmrec` attachment (scrubbed + geometry-stripped through the
// WASM bridge) and the `visibilitychange === "hidden"` sendBeacon path.
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as telemetry from "./productTelemetry";
import {
  beaconBetaTelemetry,
  isBetaTelemetryEnabled,
  markBetaMutation,
  queuedBetaRecordsForTests,
  resetBetaTelemetryRelayForTests,
  startBetaTelemetryRelay,
} from "./betaTelemetryRelay";
import { recordModelKeyframe, resetFlightRecorderForTests } from "./flightRecorder";
import type { ProjectData } from "@/state/projectStore";

function stubStorage(): Storage {
  const map = new Map<string, string>();
  return {
    get length() {
      return map.size;
    },
    clear: () => map.clear(),
    getItem: (key: string) => (map.has(key) ? (map.get(key) as string) : null),
    key: (index: number) => [...map.keys()][index] ?? null,
    removeItem: (key: string) => map.delete(key),
    setItem: (key: string, value: string) => map.set(key, value),
  };
}

describe("beta relay recording cadence", () => {
  let fetchSpy: ReturnType<typeof vi.fn>;
  let beaconSpy: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    vi.unstubAllEnvs();
    vi.unstubAllGlobals();
    resetFlightRecorderForTests();
    resetBetaTelemetryRelayForTests();
    telemetry.setTelemetryOptOut(false);
    fetchSpy = vi.fn(() => Promise.resolve(new Response("{}", { status: 200 })));
    beaconSpy = vi.fn(() => true);
    vi.stubGlobal("fetch", fetchSpy);
    vi.stubGlobal("navigator", { sendBeacon: beaconSpy, userAgent: "Vitest/1" });
    const stub = stubStorage();
    vi.stubGlobal("window", { localStorage: stub, addEventListener() {}, removeEventListener() {} });
    vi.stubGlobal("localStorage", stub);
    vi.stubGlobal("document", { visibilityState: "visible", addEventListener() {} });
    vi.stubGlobal("crypto", { randomUUID: () => "fb-uuid" });
    vi.stubEnv("VITE_BETA_TELEMETRY", "1");
  });

  afterEach(() => {
    resetBetaTelemetryRelayForTests();
    resetFlightRecorderForTests();
    vi.unstubAllEnvs();
    vi.unstubAllGlobals();
  });

  it("beacons the batch on the hidden-tab path without third-party origins", () => {
    telemetry.trackProductEvent("studio_opened");
    beaconBetaTelemetry();
    expect(beaconSpy).toHaveBeenCalledTimes(1);
    const [url, blob] = beaconSpy.mock.calls[0] as [string, Blob];
    expect(url).toBe("/api/beta-telemetry");
    expect(blob).toBeInstanceOf(Blob);
    expect(beaconSpy.mock.calls[0]?.[0]).not.toMatch(/^https?:\/\//);
  });

  it("keeps the queue local when the beacon fires in a disabled environment", () => {
    vi.stubEnv("VITE_BETA_TELEMETRY", "");
    expect(isBetaTelemetryEnabled()).toBe(false);
    telemetry.trackProductEvent("studio_opened");
    expect(queuedBetaRecordsForTests()).toEqual([]);
    beaconBetaTelemetry();
    expect(beaconSpy).not.toHaveBeenCalled();
  });

  it("starts timers only inside the beta gate (no-op otherwise)", () => {
    vi.stubEnv("VITE_BETA_TELEMETRY", "");
    startBetaTelemetryRelay();
    telemetry.trackProductEvent("studio_opened");
    expect(fetchSpy).not.toHaveBeenCalled();
  });

  it("marks mutations for the 60 s recording cadence", async () => {
    vi.stubEnv("VITE_BETA_TELEMETRY", "1");
    recordModelKeyframe(
      "load_project",
      {
        version: 3,
        name: "R",
        structure: {
          nodes: [],
          beams: [],
          supports: [],
          loads: [],
          sections: {},
          materials: {},
          load_cases: [],
          groups: [],
          levels: [],
          custom_sections: [],
          surfaces: [],
        },
      } as unknown as ProjectData,
      "",
    );
    markBetaMutation();
    telemetry.trackProductEvent("studio_opened");
    // No encode here (the 60 s tick owns it) — the queue still flushes.
    const { flushBetaTelemetry } = await import("./betaTelemetryRelay");
    await flushBetaTelemetry();
    expect(fetchSpy).toHaveBeenCalledTimes(1);
    const [url] = fetchSpy.mock.calls[0] as [string];
    expect(url).toBe("/api/beta-telemetry");
  });
});
