// M18.06 — EngineTransport (ADR docs/adr/0004-desktop.md): the UI talks
// to an engine abstraction, never to a worker directly. `WasmWorkerTransport`
// implements the seam over the existing `ENGINE_CALL` worker lane (the
// exact v2.0.1 callId routing); the Tauri desktop shell implements the
// same interface over Tauri IPC (`TauriTransport`, M18.11). Every engine
// call site funnels through `call`, so switching transports is a
// constructor-time decision, not a call-site change.

import type { EngineFn, SolveFault } from "./workerClient";
import type { EngineCallRequest } from "./fea.worker";

/** Shape of the `ENGINE_RESULT` reply routed by callId. */
export interface EngineResultMessage {
  type: "ENGINE_RESULT";
  callId: number;
  fn: string;
  result: unknown;
}

function isEngineResult(data: unknown): data is EngineResultMessage {
  return (
    typeof data === "object" &&
    data !== null &&
    (data as { type?: unknown }).type === "ENGINE_RESULT" &&
    typeof (data as { callId?: unknown }).callId === "number"
  );
}

/** Result payload carrying an engine fault (rejected as an Error). */
function isFaultPayload(value: unknown): value is { error: string } {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { error?: unknown }).error === "string"
  );
}

/**
 * The engine seam: one method per lifecycle, `call` for every endpoint
 * (the function ids are the wasm export names, mirrored 1:1 by the
 * desktop command layer).
 */
export interface EngineTransport {
  /** Diagnostic tag (`wasm-worker` | `tauri` | `mock`). */
  readonly kind: string;
  /** One engine call; resolves with the parsed payload, rejects on a
   * fault-shaped payload or a transport failure. */
  call(fn: EngineFn, ...args: unknown[]): Promise<unknown>;
  /** Feeds a transport-bound message in; true when consumed. */
  handleMessage(data: unknown): boolean;
  /** Rejects every in-flight call (worker teardown / page unload). */
  dispose(): void;
}

/** Pending slot of one in-flight engine call. */
interface Pending {
  resolve: (value: unknown) => void;
  reject: (reason: unknown) => void;
}

/**
 * `ENGINE_CALL` lane over an injectable `postMessage` — the FeaClient
 * wires it to the real Worker; tests wire it to a spy. The callId
 * routing (v2.0.1: concurrent calls never collide) lives here.
 */
export class WasmWorkerTransport implements EngineTransport {
  readonly kind = "wasm-worker";

  private readonly pending = new Map<number, Pending>();
  private callCounter = 0;
  private disposed = false;

  constructor(private readonly post: (request: EngineCallRequest) => void) {}

  call(fn: EngineFn, ...args: unknown[]): Promise<unknown> {
    if (this.disposed) {
      return Promise.reject(new Error("engine transport disposed"));
    }
    return new Promise<unknown>((resolve, reject) => {
      const callId = ++this.callCounter;
      this.pending.set(callId, { resolve, reject });
      this.post({ type: "ENGINE_CALL", callId, fn, args });
    });
  }

  handleMessage(data: unknown): boolean {
    if (!isEngineResult(data)) {
      return false;
    }
    const pending = this.pending.get(data.callId);
    if (pending === undefined) {
      return true; // a late reply to a disposed call — swallow it.
    }
    this.pending.delete(data.callId);
    if (isFaultPayload(data.result)) {
      pending.reject(new Error(data.result.error));
      return true;
    }
    pending.resolve(data.result);
    return true;
  }

  dispose(): void {
    this.disposed = true;
    for (const pending of this.pending.values()) {
      pending.reject(new Error("engine transport disposed"));
    }
    this.pending.clear();
  }

  /** In-flight call count (diagnostics / tests). */
  get inflight(): number {
    return this.pending.size;
  }
}

/**
 * In-memory transport for unit tests and offline tooling: records every
 * call and answers from programmable handlers. Also the reference
 * implementation the future `TauriTransport` unit tests clone.
 */
export class MockEngineTransport implements EngineTransport {
  readonly kind = "mock";

  /** Every call in arrival order (`{fn, args}`), for assertions. */
  readonly calls: { fn: EngineFn; args: unknown[] }[] = [];

  private readonly handlers = new Map<EngineFn, (...args: unknown[]) => unknown>();
  private readonly faults = new Map<EngineFn, SolveFault>();

  /** Programs the reply of one engine function. */
  reply(fn: EngineFn, handler: (...args: unknown[]) => unknown): this {
    this.handlers.set(fn, handler);
    this.faults.delete(fn);
    return this;
  }

  /** Programs a fault reply (the `{kind, message}` payload shape). */
  fault(fn: EngineFn, fault: SolveFault): this {
    this.faults.set(fn, fault);
    this.handlers.delete(fn);
    return this;
  }

  async call(fn: EngineFn, ...args: unknown[]): Promise<unknown> {
    this.calls.push({ fn, args });
    const fault = this.faults.get(fn);
    if (fault !== undefined) {
      throw new Error(fault.message);
    }
    const handler = this.handlers.get(fn);
    if (handler === undefined) {
      throw new Error(`MockEngineTransport: no programmed reply for ${fn}`);
    }
    return handler(...args);
  }

  /** Non-worker transport: consumes nothing. */
  handleMessage(): boolean {
    return false;
  }

  dispose(): void {
    this.handlers.clear();
    this.faults.clear();
  }

  /** Number of calls recorded for one function id. */
  count(fn: EngineFn): number {
    return this.calls.filter((c) => c.fn === fn).length;
  }
}
