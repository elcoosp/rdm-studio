// M18.06 — EngineTransport unit tests: the wasm-worker callId routing
// and the mock transport contract, with zero real workers involved.

import { describe, expect, it, vi } from "vitest";
import {
  MockEngineTransport,
  WasmWorkerTransport,
  type EngineResultMessage,
} from "./engineTransport";
import type { EngineFn, SolveFault } from "./workerClient";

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
    expect(transport.handleMessage(result(1, "buckling_analysis_json", { modes: [] }))).toBe(
      true,
    );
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
    transport.handleMessage(result(1, "pushover_analysis_json", { error: "malformed pushover params" }));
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
      .reply("migrate_project_json", (payload: unknown) => `migrated-${JSON.stringify(payload).length}`);
    await expect(mock.call("buckling_analysis_json", {})).resolves.toEqual({
      modes: [{ lambda_cr: 4.2 }],
    });
    await expect(mock.call("migrate_project_json", { nodes: [1, 2] })).resolves.toBe(
      "migrated-15",
    );
    expect(mock.calls).toHaveLength(2);
    expect(mock.count("buckling_analysis_json")).toBe(1);
  });

  it("rejects with the programmed fault message", async () => {
    const mock = new MockEngineTransport();
    mock.fault("storey_drift_json", fault);
    await expect(mock.call("storey_drift_json", { project: {} })).rejects.toThrow("unknown section");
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
      const reply = result(
        request.callId,
        request.fn,
        `${String(request.fn)}#${request.callId}`,
      );
      onMessage(reply);
      transport.handleMessage(reply);
    });
    await expect(transport.call("custom_section_preview", "WeldedI", 0.3)).resolves.toBe(
      "custom_section_preview#1",
    );
    expect(onMessage).toHaveBeenCalledTimes(1);
  });
});
