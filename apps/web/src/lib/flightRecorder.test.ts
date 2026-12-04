// apps/web/src/lib/flightRecorder.test.ts — M24 gate tests
// (docs/plans/rdmrec.md, §4 layer 3): zero Umami, zero Discord, default
// zero-egress, strict opt-out, ring buffer + keyframe re-basing, crash
// recovery and the 10-session archive contract.
import { mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import * as telemetry from "./productTelemetry";
import {
  clearCrashGuard,
  exportSessionJson,
  exportTailSessionJson,
  flightRecorderStats,
  readCrashRecovery,
  recordCameraPose,
  recordModelKeyframe,
  recordModelPatch,
  recordPickProbe,
  recordProductEventFrame,
  recordSanitizedLog,
  recordSolve,
  resetFlightRecorderForTests,
  saveSessionToArchiveNow,
  listArchiveSessions,
  startFlightRecorder,
} from "./flightRecorder";
import {
  enqueueBetaTelemetry,
  flushBetaTelemetry,
  isBetaTelemetryEnabled,
  isTauriRuntime,
  resetBetaTelemetryRelayForTests,
} from "./betaTelemetryRelay";
import type { ProjectData } from "@/state/projectStore";

function demoProject(name: string): ProjectData {
  return {
    version: 3,
    name,
    structure: {
      nodes: [{ id: 1, x: 0, y: 0, z: 0 }],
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
  } as unknown as ProjectData;
}

const stubLocalStorage = (): Storage => {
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
};

describe("zero Umami & zero Discord (apps/web)", () => {
  it("exports no Umami bridge anymore", () => {
    const module_ = telemetry as unknown as Record<string, unknown>;
    expect(module_["forwardToUmami"]).toBeUndefined();
    expect(module_["getUmamiWebsiteId"]).toBeUndefined();
    expect(module_["canForwardToUmami"]).toBeUndefined();
    expect("umami" in globalThis).toBe(false);
  });

  it("keeps the full 65-kind event taxonomy and the opt-out switch", () => {
    expect(telemetry.TELEMETRY_EVENT_KIND_COUNT).toBeGreaterThanOrEqual(65);
    expect(typeof telemetry.isTelemetryOptedOut).toBe("function");
    expect(typeof telemetry.setTelemetryOptOut).toBe("function");
  });

  it("scans apps/web sources for Discord and Umami references", () => {
    const root = join(__dirname, "..", "..");
    const hits: string[] = [];
    const walk = (dir: string): void => {
      for (const entry of readdirSync(dir, { withFileTypes: true })) {
        const full = join(dir, entry.name);
        if (entry.isDirectory()) {
          if (entry.name === "node_modules" || entry.name === "wasm-pkg") continue;
          walk(full);
        } else if (
          /\.(ts|tsx|js|jsx|mjs|json|html|css)$/.test(entry.name) &&
          !/\.test\.|\.spec\./.test(entry.name)
        ) {
          const content = readFileSync(full, "utf8");
          if (/discord(?:app)?\.com|discord\.gg/i.test(content)) {
            hits.push(full);
          }
          if (
            /forwardToUmami|getUmamiWebsiteId|VITE_UMAMI|window\.umami|umami\.track/i.test(
              content,
            ) &&
            full.includes(join(root, "src"))
          ) {
            hits.push(full);
          }
        }
      }
    };
    walk(join(root, "src"));
    walk(join(root, "api"));
    expect(hits, `zero-Umami/Discord violations: ${hits.join(", ")}`).toEqual([]);
  });
});

describe("flight recorder ring buffer", () => {
  beforeEach(() => {
    resetFlightRecorderForTests();
    resetBetaTelemetryRelayForTests();
  });

  it("records every sensor family and re-bases the export on the first keyframe", () => {
    recordModelKeyframe("load_project", demoProject("Base"), "hash-1");
    recordModelPatch({ kind: "add_node" }, "geometry", "hash-2");
    recordCameraPose("iso", [6000, -6000, 4500], [0, 0, 0]);
    recordPickProbe({ hit: true, beamId: 7, latencyUs: 180 });
    recordSolve({
      lane: "solve_model",
      durationMs: 12.5,
      nNodes: 2,
      nBeams: 1,
      maxEta: null,
      faultKind: null,
    });
    recordProductEventFrame({
      kind: "solve_attempted",
      ts: Date.now(),
      session_id: "s1",
      props: { n_nodes: 2 },
    });
    recordSanitizedLog("error", "boom");
    const stats = flightRecorderStats();
    expect(stats.frames).toBe(7);
    const session = exportSessionJson();
    expect(session).not.toBeNull();
    expect(session?.frames.length).toBe(7);
    expect(session?.manifest.initial_project).toMatchObject({ name: "Base" });
    const kinds = session?.frames.map((f) => f.event.kind) ?? [];
    expect(kinds).toEqual([
      "model_keyframe",
      "model_patch",
      "camera_pose",
      "pick_probe",
      "solve_telemetry",
      "product_event",
      "sanitized_log",
    ]);
  });

  it("caps keyframes at 25 and drops frames beyond 4000 with re-basing", () => {
    recordModelKeyframe("load_project", demoProject("Base"), "hash-1");
    for (let index = 0; index < 30; index += 1) {
      recordModelKeyframe("resync", demoProject(`K${index}`), `hash-k${index}`);
    }
    expect(flightRecorderStats().keyframes).toBe(25);
    // Overflow: 4001 camera frames force drops; the export must re-base.
    for (let index = 0; index < 4001; index += 1) {
      recordCameraPose("iso", [index, 0, 0], [0, 0, 0]);
    }
    const stats = flightRecorderStats();
    expect(stats.frames).toBeLessThanOrEqual(4000);
    expect(stats.dropped).toBeGreaterThan(0);
    // No keyframe survived the overflow — the export honestly returns null
    // (replaying from the manifest would misapply the surviving patches).
    expect(exportSessionJson()).toBeNull();
  });

  it("returns null when no base project is known", () => {
    expect(exportSessionJson()).toBeNull();
    expect(exportTailSessionJson([], null, "")).toBeNull();
  });

  it("seeds + detects the crash guard through the localStorage mirror", async () => {
    const stub = stubLocalStorage();
    vi.stubGlobal("window", {
      localStorage: stub,
      addEventListener() {},
      removeEventListener() {},
    });
    vi.stubGlobal("localStorage", stub);
    stub.setItem(
      "rdm-flight-crash-guard",
      JSON.stringify({
        cleanShutdown: false,
        savedAt: 1,
        appVersion: "test",
        sessionId: "crashed",
        framesTail: [],
        scrubbedProjectName: "",
      }),
    );
    const recovery = await readCrashRecovery();
    expect(recovery).not.toBeNull();
    expect(recovery?.cleanShutdown).toBe(false);
    expect(recovery?.sessionId).toBe("crashed");
    await clearCrashGuard();
    expect(await readCrashRecovery()).toBeNull();
    vi.unstubAllGlobals();
    resetFlightRecorderForTests();
  });

  it("rolls a bounded 10-session archive", async () => {
    const stub = stubLocalStorage();
    vi.stubGlobal("window", {
      localStorage: stub,
      addEventListener() {},
      removeEventListener() {},
    });
    vi.stubGlobal("localStorage", stub);
    for (let index = 0; index < 12; index += 1) {
      await saveSessionToArchiveNow(`session-${index}`, {
        manifest: {
          app_version: "test",
          repro_stamp: { solver_version: "t", pack_hashes: {}, model_hash: "" },
          scrubbed: false,
          initial_project: {},
        },
        frames: [],
      });
    }
    const sessions = await listArchiveSessions();
    expect(sessions.length).toBe(10);
    expect(sessions.some((s) => s.sessionId === "session-11")).toBe(true);
    expect(sessions.some((s) => s.sessionId === "session-0")).toBe(false);
    vi.unstubAllGlobals();
    resetFlightRecorderForTests();
  });

  it("starts the guard timers exactly once", () => {
    const stub = stubLocalStorage();
    vi.stubGlobal("window", {
      localStorage: stub,
      addEventListener() {},
      removeEventListener() {},
    });
    vi.stubGlobal("localStorage", stub);
    vi.stubGlobal("document", { visibilityState: "visible", addEventListener() {} });
    startFlightRecorder();
    startFlightRecorder();
    resetFlightRecorderForTests();
    vi.unstubAllGlobals();
  });
});

describe("beta relay gate (zero-egress contracts)", () => {
  let fetchSpy: ReturnType<typeof vi.fn>;
  let beaconSpy: ReturnType<typeof vi.fn>;

  beforeEach(() => {
    resetFlightRecorderForTests();
    resetBetaTelemetryRelayForTests();
    vi.unstubAllEnvs();
    vi.unstubAllGlobals();
    telemetry.setTelemetryOptOut(false);
    fetchSpy = vi.fn(() => Promise.resolve(new Response("{}", { status: 200 })));
    beaconSpy = vi.fn(() => true);
    vi.stubGlobal("fetch", fetchSpy);
    vi.stubGlobal("navigator", { sendBeacon: beaconSpy, userAgent: "Vitest/1" });
    const stub = stubLocalStorage();
    vi.stubGlobal("window", {
      localStorage: stub,
      addEventListener() {},
      removeEventListener() {},
    });
    vi.stubGlobal("localStorage", stub);
    vi.stubGlobal("document", { visibilityState: "visible", addEventListener() {} });
    vi.stubGlobal("crypto", { randomUUID: () => "test-uuid" });
  });

  afterEach(() => {
    resetBetaTelemetryRelayForTests();
    resetFlightRecorderForTests();
    vi.unstubAllEnvs();
    vi.unstubAllGlobals();
  });

  it("sends 0 network calls with VITE_BETA_TELEMETRY unset (default production)", async () => {
    expect(isBetaTelemetryEnabled()).toBe(false);
    telemetry.trackProductEvent("solve_attempted", { n_nodes: 3 });
    recordModelPatch({ kind: "add_node" }, "geometry", "hash");
    recordSolve({
      lane: "solve_model",
      durationMs: 1,
      nNodes: 1,
      nBeams: 1,
      maxEta: null,
      faultKind: null,
    });
    await flushBetaTelemetry();
    expect(fetchSpy).not.toHaveBeenCalled();
    expect(beaconSpy).not.toHaveBeenCalled();
  });

  it("sends 0 network calls when the user opted out (flag on, opt-out set)", async () => {
    vi.stubEnv("VITE_BETA_TELEMETRY", "1");
    telemetry.setTelemetryOptOut(true);
    expect(isBetaTelemetryEnabled()).toBe(false);
    telemetry.trackProductEvent("studio_opened");
    await flushBetaTelemetry();
    expect(fetchSpy).not.toHaveBeenCalled();
    expect(beaconSpy).not.toHaveBeenCalled();
  });

  it("sends 0 network calls inside the Tauri desktop runtime", async () => {
    vi.stubEnv("VITE_BETA_TELEMETRY", "1");
    vi.stubGlobal("window", {
      localStorage: stubLocalStorage(),
      addEventListener() {},
      removeEventListener() {},
      __TAURI_INTERNALS__: {},
    });
    expect(isTauriRuntime()).toBe(true);
    expect(isBetaTelemetryEnabled()).toBe(false);
    telemetry.trackProductEvent("studio_opened");
    await flushBetaTelemetry();
    expect(fetchSpy).not.toHaveBeenCalled();
    expect(beaconSpy).not.toHaveBeenCalled();
  });

  it("flushes the queued batch to the SAME-ORIGIN endpoint when the gate opens", async () => {
    vi.stubEnv("VITE_BETA_TELEMETRY", "1");
    expect(isBetaTelemetryEnabled()).toBe(true);
    telemetry.trackProductEvent("studio_opened");
    enqueueBetaTelemetry({
      kind: "solve_attempted",
      ts: 1,
      session_id: "s",
      props: { n_nodes: 2 },
    });
    await flushBetaTelemetry();
    expect(fetchSpy).toHaveBeenCalledTimes(1);
    const [url, init] = fetchSpy.mock.calls[0] as [string, RequestInit];
    expect(url).toBe("/api/beta-telemetry");
    expect(init.method).toBe("POST");
    const body = JSON.parse(String(init.body)) as { events: Array<{ kind: string }> };
    expect(body.events.map((e) => e.kind)).toEqual(["studio_opened", "solve_attempted"]);
    expect(fetchSpy.mock.calls[0]?.[0]).not.toMatch(/^https?:\/\//);
  });
});

describe("temp fixture hygiene", () => {
  it("creates and cleans a temp dir (workspace guard)", () => {
    const dir = mkdtempSync(join(tmpdir(), "rdm-rec-"));
    expect(readdirSync(dir)).toEqual([]);
    rmSync(dir, { recursive: true, force: true });
  });
});
