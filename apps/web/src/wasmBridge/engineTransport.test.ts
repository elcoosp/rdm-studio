// M18.06 — EngineTransport unit tests: the wasm-worker callId routing
// and the mock transport contract, with zero real workers involved.

import { describe, expect, it, vi } from "vitest";
import {
  MockEngineTransport,
  TauriTransport,
  WasmWorkerTransport,
  createEngineTransport,
  isTauriRuntime,
  tauriInternals,
  type EngineResultMessage,
} from "./engineTransport";
import type { SolveFault } from "./workerClient";

function result(callId: number, fn: string, payload: unknown): EngineResultMessage {
  return { type: "ENGINE_RESULT", callId, fn, result: payload };
}

describe("WasmWorkerTransport (M18.06)", () => {
  it("posts ENGINE_CALL with an incrementing callId and resolves the matching reply", async () => {
    const posted: unknown[] = [];
    const transport = new WasmWorkerTransport((request) => {
      posted.push(request);
    });
    const promise = transport.call("buckling_analysis_json", { project: 1 }, 3);
    expect(posted).toHaveLength(1);
    expect(posted[0]).toMatchObject({
      type: "ENGINE_CALL",
      callId: 1,
      fn: "buckling_analysis_json",
    });
    // The reply arrives before the call — callId routing resolves it.
    expect(transport.handleMessage(result(1, "buckling_analysis_json", { modes: [] }))).toBe(true);
    await expect(promise).resolves.toEqual({ modes: [] });
    expect(transport.inflight).toBe(0);
  });

  it("routes concurrent calls independently by callId (v2.0.1 contract)", async () => {
    const posted: { callId: number }[] = [];
    const transport = new WasmWorkerTransport((request) => {
      posted.push(request);
    });
    const first = transport.call("member_calc_trace", { project: 1 }, 0);
    const second = transport.call("member_calc_trace", { project: 1 }, 1);
    // Replies arrive OUT OF ORDER — the second call answers first.
    transport.handleMessage(result(2, "member_calc_trace", { index: 1 }));
    transport.handleMessage(result(1, "member_calc_trace", { index: 0 }));
    await expect(first).resolves.toEqual({ index: 0 });
    await expect(second).resolves.toEqual({ index: 1 });
    expect(posted.map((p) => p.callId)).toEqual([1, 2]);
  });

  it("rejects on the {error} fault payload and ignores foreign messages", async () => {
    const transport = new WasmWorkerTransport(() => undefined);
    const promise = transport.call("pushover_analysis_json", {}, "{}");
    // A non-ENGINE_RESULT message is not consumed by the transport.
    expect(transport.handleMessage({ type: "DYN_PROGRESS", token: 1 })).toBe(false);
    transport.handleMessage(
      result(1, "pushover_analysis_json", { error: "malformed pushover params" }),
    );
    await expect(promise).rejects.toThrow("malformed pushover params");
  });

  it("dispose rejects every in-flight call and late replies are swallowed", async () => {
    const transport = new WasmWorkerTransport(() => undefined);
    const pending = transport.call("storey_drift_json", {});
    transport.dispose();
    await expect(pending).rejects.toThrow("disposed");
    // A late reply for a disposed callId does not throw.
    expect(transport.handleMessage(result(1, "storey_drift_json", {}))).toBe(true);
    await expect(transport.call("storey_drift_json", {})).rejects.toThrow("disposed");
  });
});

describe("MockEngineTransport (M18.06 reference mock)", () => {
  const fault: SolveFault = { kind: "invalid_model", message: "unknown section" };

  it("routes typed replies and records the call log", async () => {
    const mock = new MockEngineTransport();
    mock
      .reply("buckling_analysis_json", () => ({ modes: [{ lambda_cr: 4.2 }] }))
      .reply(
        "migrate_project_json",
        (payload: unknown) => `migrated-${JSON.stringify(payload).length}`,
      );
    await expect(mock.call("buckling_analysis_json", {})).resolves.toEqual({
      modes: [{ lambda_cr: 4.2 }],
    });
    await expect(mock.call("migrate_project_json", { nodes: [1, 2] })).resolves.toBe("migrated-15");
    expect(mock.calls).toHaveLength(2);
    expect(mock.count("buckling_analysis_json")).toBe(1);
  });

  it("rejects with the programmed fault message", async () => {
    const mock = new MockEngineTransport();
    mock.fault("storey_drift_json", fault);
    await expect(mock.call("storey_drift_json", { project: {} })).rejects.toThrow(
      "unknown section",
    );
  });

  it("rejects unknown functions instead of silently answering", async () => {
    const mock = new MockEngineTransport();
    await expect(mock.call("optimize_sections_json", {}, "[]")).rejects.toThrow(
      "no programmed reply for optimize_sections_json",
    );
  });
});

describe("transport seam over a client-shaped consumer", () => {
  it("every engine call site funnels through the injected transport", async () => {
    // A minimal client-shaped consumer: the same shape FeaClient exposes
    // (engineCall delegating to the transport) proves call sites cannot
    // bypass the seam.
    const mock = new MockEngineTransport();
    const callSite = (transport: typeof mock) => transport.call("storey_drift_json", {}, 500);
    mock.reply("storey_drift_json", (_project, limit) => ({ limit, levels: [] }));
    const report = (await callSite(mock)) as { limit: number };
    expect(report.limit).toBe(500);
    expect(mock.count("storey_drift_json")).toBe(1);
  });

  it("the wasm transport answers a scripted worker round-trip", async () => {
    // A fake worker: echoes every ENGINE_CALL back with a computed reply.
    const onMessage = vi.fn();
    const transport = new WasmWorkerTransport((request) => {
      const reply = result(request.callId, request.fn, `${String(request.fn)}#${request.callId}`);
      onMessage(reply);
      transport.handleMessage(reply);
    });
    await expect(transport.call("custom_section_preview", "WeldedI", 0.3)).resolves.toBe(
      "custom_section_preview#1",
    );
    expect(onMessage).toHaveBeenCalledTimes(1);
  });
});

// ── M18.11 — TauriTransport (desktop shell) ──────────────────────────────

/** Scriptable fake of `window.__TAURI_INTERNALS__`. */
function fakeInternals(responder: (cmd: string, args: Record<string, unknown>) => unknown) {
  const invokes: { cmd: string; args: Record<string, unknown> }[] = [];
  let callbackCounter = 0;
  const callbacks = new Map<number, (response: unknown) => void>();
  return {
    invokes,
    callbacks,
    invoke: (cmd: string, args?: Record<string, unknown>) => {
      invokes.push({ cmd, args: args ?? {} });
      const outcome = responder(cmd, args ?? {});
      if (outcome instanceof Error) {
        return Promise.reject(outcome);
      }
      return Promise.resolve(outcome);
    },
    transformCallback: (cb: (response: unknown) => void) => {
      callbackCounter += 1;
      callbacks.set(callbackCounter, cb);
      return callbackCounter;
    },
  };
}

describe("TauriTransport (M18.11 desktop shell)", () => {
  it("routes engine calls through the JSON invoke lane", async () => {
    const internals = fakeInternals((cmd, args) => {
      expect(cmd).toBe("engine_call");
      return { endpoint: args.endpoint, solved: true };
    });
    const transport = new TauriTransport(internals);
    await expect(transport.call("build_combinations_v2_json", { project: 1 })).resolves.toEqual({
      endpoint: "build_combinations_v2_json",
      solved: true,
    });
    expect(internals.invokes[0]?.cmd).toBe("engine_call");
    expect(internals.invokes[0]?.args).toMatchObject({ endpoint: "build_combinations_v2_json" });
    expect(transport.inflight).toBe(0);
  });

  it("normalizes the desktop fault to an Error carrying the fault kind", async () => {
    const internals = fakeInternals(() => {
      throw Object.assign(new Error("unstable mechanism: 1 unrestrained node"), {
        kind: "UnstableMechanism",
      });
    });
    const transport = new TauriTransport(internals);
    const error = await transport.call("build_combinations_v2_json", {}).catch((e: unknown) => e);
    expect(error).toBeInstanceOf(Error);
    expect((error as Error).message).toBe("unstable mechanism: 1 unrestrained node");
    expect((error as Error & { kind?: string }).kind).toBe("UnstableMechanism");
  });

  it("non-fault rejections propagate unchanged", async () => {
    const internals = fakeInternals(() => {
      throw new Error("ipc channel closed");
    });
    const transport = new TauriTransport(internals);
    await expect(transport.call("export_bim")).rejects.toThrow("ipc channel closed");
  });

  it("the binary lane returns raw bytes without a JSON string copy", async () => {
    const payload = new Uint8Array([0x49, 0x46, 0x43]); // "IFC"
    const internals = fakeInternals((_cmd, args) => {
      expect(args.endpoint).toBe("export_bim");
      return payload;
    });
    const transport = new TauriTransport(internals);
    const bytes = await transport.callBinary("export_bim", { project: 1 }, "ifc");
    expect(bytes).toEqual(payload);
  });

  it("the binary lane accepts ArrayBuffer and string payloads", async () => {
    const arrayBuffer = new TauriTransport(
      fakeInternals(() => new TextEncoder().encode("ab").buffer as ArrayBuffer),
    );
    await expect(arrayBuffer.callBinary("export_bim", {})).resolves.toEqual(
      new TextEncoder().encode("ab"),
    );
    const asString = new TauriTransport(fakeInternals(() => "csv,text"));
    await expect(asString.callBinary("export_bim", {})).resolves.toEqual(
      new TextEncoder().encode("csv,text"),
    );
    const bogus = new TauriTransport(fakeInternals(() => 42));
    await expect(bogus.callBinary("export_bim", {})).rejects.toThrow("non-binary");
  });

  it("the progress lane streams Channel ticks and resolves the final payload", async () => {
    const internals = fakeInternals((cmd, args) => {
      if (cmd !== "engine_call_progress") {
        return {};
      }
      // Fire two progress ticks through the registered channel, then the
      // invoke resolves with the final report.
      const handle = String(args.on_progress);
      const id = Number(handle.slice("__CHANNEL__:".length));
      const channel = internals.callbacks.get(id);
      channel?.({ event: "progress", payload: { done: 1, total: 12 } });
      channel?.({ event: "progress", payload: { done: 12, total: 12 } });
      return { cases: 5 };
    });
    const transport = new TauriTransport(internals);
    const ticks: [number, number][] = [];
    const reply = await transport.callWithProgress(
      "build_combinations_v2_json",
      [{}],
      (done, total) => {
        ticks.push([done, total]);
      },
    );
    expect(reply).toEqual({ cases: 5 });
    expect(ticks).toEqual([
      [1, 12],
      [12, 12],
    ]);
  });

  it("cancel flips the desktop flag through engine_cancel", async () => {
    const internals = fakeInternals((cmd) => (cmd === "engine_cancel" ? null : {}));
    const transport = new TauriTransport(internals);
    await transport.cancel();
    expect(internals.invokes.map((i) => i.cmd)).toContain("engine_cancel");
  });

  it("dispose rejects subsequent calls", async () => {
    const internals = fakeInternals(() => ({}));
    const transport = new TauriTransport(internals);
    transport.dispose();
    await expect(transport.call("build_combinations_v2_json", {})).rejects.toThrow("disposed");
  });

  it("isTauriRuntime is false in the plain vitest DOM and null internals fall back to the worker lane", () => {
    expect(isTauriRuntime()).toBe(false);
    expect(tauriInternals()).toBe(null);
    const posted: unknown[] = [];
    const transport = createEngineTransport((request) => {
      posted.push(request);
    });
    expect(transport.kind).toBe("wasm-worker");
    transport.call("build_combinations_v2_json", {});
    expect(posted).toHaveLength(1);
  });

  it("createEngineTransport picks the Tauri transport when the internals are injected", () => {
    // The vitest suite runs in the node env (no window); the runtime
    // detection guard handles the absence — injecting a fake window with
    // the Tauri internals proves the positive branch.
    const internals = fakeInternals(() => ({}));
    const fakeWindow = globalThis as unknown as { __TAURI_INTERNALS__?: unknown };
    fakeWindow.__TAURI_INTERNALS__ = internals;
    try {
      const transport = createEngineTransport(() => undefined);
      expect(transport.kind).toBe("tauri");
    } finally {
      delete fakeWindow.__TAURI_INTERNALS__;
    }
  });
});
