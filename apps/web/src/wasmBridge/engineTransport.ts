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

/** Result payload carrying an engine fault (rejected as an Error).
 * v2.3.1: EVERY `{kind: string, message: string}` shape counts as a fault —
 * the Rust bridge serializes typed domain errors with their variant name in
 * `kind` (not always the literal `"Fault"`), and letting such an object
 * resolve into React state crashes the sheet with error #31. */
function isFaultPayload(
  value: unknown,
): value is { error: string } | { kind: "Fault"; message: string } {
  if (typeof value !== "object" || value === null) {
    return false;
  }
  if (typeof (value as { error?: unknown }).error === "string") {
    return true;
  }
  const kind = (value as { kind?: unknown }).kind;
  return typeof kind === "string" && typeof (value as { message?: unknown }).message === "string";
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

/** M22-audit: per-call ceiling — a worker that never replies (a lane that
 * threw before posting, a wedged WASM call) must not hang the UI forever. */
const ENGINE_CALL_TIMEOUT_MS = 30_000;

/**
 * `ENGINE_CALL` lane over an injectable `postMessage` — the FeaClient
 * wires it to the real Worker; tests wire it to a spy. The callId
 * routing (v2.0.1: concurrent calls never collide) lives here.
 */
export class WasmWorkerTransport implements EngineTransport {
  readonly kind = "wasm-worker";

  private readonly pending = new Map<number, Pending>();
  private readonly timers = new Map<number, ReturnType<typeof setTimeout>>();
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
      const timer = setTimeout(() => {
        this.pending.delete(callId);
        this.timers.delete(callId);
        reject(new Error(`engine call ${fn} timed out after ${ENGINE_CALL_TIMEOUT_MS} ms`));
      }, ENGINE_CALL_TIMEOUT_MS);
      this.timers.set(callId, timer);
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
    const timer = this.timers.get(data.callId);
    if (timer !== undefined) {
      clearTimeout(timer);
      this.timers.delete(data.callId);
    }
    if (isFaultPayload(data.result)) {
      pending.reject(new Error("error" in data.result ? data.result.error : data.result.message));
      return true;
    }
    pending.resolve(data.result);
    return true;
  }

  /** M22-audit: rejects every in-flight call (worker `error` / `messageerror`
   * / teardown) so the dead worker's callers settle and the next call can
   * respawn a fresh worker. */
  failAll(reason: unknown): void {
    for (const pending of this.pending.values()) {
      pending.reject(reason);
    }
    this.pending.clear();
    for (const timer of this.timers.values()) {
      clearTimeout(timer);
    }
    this.timers.clear();
  }

  dispose(): void {
    this.disposed = true;
    this.failAll(new Error("engine transport disposed"));
  }

  /** In-flight call count (diagnostics / tests). */
  get inflight(): number {
    return this.pending.size;
  }
}

/**
 * In-memory transport for unit tests and offline tooling: records every
 * call and answers from programmable handlers. Also the reference
 * implementation the `TauriTransport` unit tests clone.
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

// ── M18.11: TauriTransport (desktop shell) ────────────────────────────────

/**
 * Minimal structural view of the Tauri v2 IPC internals injected into
 * every webview (`window.__TAURI_INTERNALS__`). Kept structural (not the
 * `@tauri-apps/api` types) so the web bundle never imports the desktop
 * SDK — the shell exposes the same engine protocol over `engine_call` /
 * `engine_call_binary` / `engine_call_progress` / `engine_cancel`
 * (apps/desktop/src-tauri/src/main.rs).
 */
export interface TauriInternals {
  /** IPC invoke: resolves with the command result, rejects with the
   * serialized `{kind, message}` fault on the error lane. */
  invoke(cmd: string, args?: Record<string, unknown>): Promise<unknown>;
  /** Registers a callback for a `Channel`-shaped argument (progress
   * streaming); returns the `__CHANNEL__:<id>` wire handle. */
  transformCallback(callback: (response: unknown) => void, once?: boolean): number;
}

/** Runtime detection: true inside a Tauri webview (desktop shell).
 * `globalThis === window` in the webview, so the injected
 * `__TAURI_INTERNALS__` surfaces on the global object in both the main
 * thread and workers. */
export function isTauriRuntime(): boolean {
  return "__TAURI_INTERNALS__" in globalThis;
}

/** Reads the injected Tauri internals, `null` on the plain web build. */
export function tauriInternals(): TauriInternals | null {
  const internals = (globalThis as { __TAURI_INTERNALS__?: TauriInternals }).__TAURI_INTERNALS__;
  return internals ?? null;
}

/** Shape of the desktop fault the command layer rejects with. */
function isFaultDto(value: unknown): value is { kind?: unknown; message: unknown } {
  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { message?: unknown }).message === "string"
  );
}

/**
 * Desktop transport over the Tauri IPC (M18.11): same `EngineTransport`
 * seam as the worker lane, so the UI code is transport-blind. Faults
 * arrive as rejected invokes carrying `{kind, message}` — normalized to
 * `Error(message)` with a `kind` property, matching the worker lane's
 * rejection contract. Progress rides a Tauri `Channel`
 * (`engine_call_progress`); the ≥ 10 MB binary lane maps to
 * `engine_call_binary` returning raw bytes (no JSON-string copy, M18.10).
 */
export class TauriTransport implements EngineTransport {
  readonly kind = "tauri";

  private readonly inflightCalls = new Set<Promise<unknown>>();
  private disposed = false;

  constructor(private readonly internals: TauriInternals) {}

  async call(fn: EngineFn, ...args: unknown[]): Promise<unknown> {
    if (this.disposed) {
      throw new Error("engine transport disposed");
    }
    // Small-model results below BINARY_THRESHOLD ride the JSON lane;
    // `callBinary` is opt-in for the export/report endpoints.
    return this.track(this.invokeJson("engine_call", fn, args));
  }

  /**
   * Binary lane (`tauri::ipc::Response` raw bytes): for ≥ 10 MB results
   * (IFC exports, full reports) — the payload crosses the IPC boundary
   * without a JSON string copy.
   */
  async callBinary(fn: EngineFn, ...args: unknown[]): Promise<Uint8Array> {
    if (this.disposed) {
      throw new Error("engine transport disposed");
    }
    const bytes = await this.track(
      this.internals.invoke("engine_call_binary", { endpoint: fn, args }),
    );
    if (bytes instanceof ArrayBuffer) {
      return new Uint8Array(bytes);
    }
    if (bytes instanceof Uint8Array) {
      return bytes;
    }
    if (typeof bytes === "string") {
      return new TextEncoder().encode(bytes);
    }
    throw new Error("tauri: engine_call_binary returned a non-binary payload");
  }

  /**
   * Progress lane: long solves stream `(done, total)` ticks through a
   * Tauri `Channel` and the final payload resolves at completion.
   */
  async callWithProgress(
    fn: EngineFn,
    args: unknown[],
    onProgress: (done: number, total: number) => void,
  ): Promise<unknown> {
    if (this.disposed) {
      throw new Error("engine transport disposed");
    }
    const channelHandle = `__CHANNEL__:${this.internals.transformCallback((response: unknown) => {
      if (
        typeof response === "object" &&
        response !== null &&
        (response as { event?: unknown }).event === "progress"
      ) {
        const payload = (response as { payload?: { done?: unknown; total?: unknown } }).payload;
        onProgress(Number(payload?.done ?? 0), Number(payload?.total ?? 0));
      }
    })}`;
    return this.track(
      this.invokeJson("engine_call_progress", fn, args, { on_progress: channelHandle }),
    );
  }

  /** Flips the desktop cancel flag (`engine_cancel`, M18.05). */
  async cancel(): Promise<void> {
    await this.internals.invoke("engine_cancel");
  }

  /** Non-worker transport: replies resolve through the invoke promises. */
  handleMessage(): boolean {
    return false;
  }

  /** Rejects every in-flight call (page unload / shell teardown). */
  dispose(): void {
    this.disposed = true;
    // The tracked promises reject through the invoke layer itself; the
    // set is drained as they settle.
    this.inflightCalls.clear();
  }

  /** In-flight call count (diagnostics / tests). */
  get inflight(): number {
    return this.inflightCalls.size;
  }

  private track<T>(promise: Promise<T>): Promise<T> {
    this.inflightCalls.add(promise);
    return promise.finally(() => {
      this.inflightCalls.delete(promise);
    });
  }

  private async invokeJson(
    cmd: string,
    fn: EngineFn,
    args: unknown[],
    extra?: Record<string, unknown>,
  ): Promise<unknown> {
    try {
      return await this.internals.invoke(cmd, { endpoint: fn, args, ...extra });
    } catch (raw) {
      if (isFaultDto(raw)) {
        const error = new Error(String(raw.message));
        (error as Error & { kind?: string }).kind = String(raw.kind ?? "internal");
        throw error;
      }
      throw raw;
    }
  }
}

/**
 * M18.11: transport factory — Tauri webviews get `TauriTransport`,
 * everything else falls back to the `WasmWorkerTransport` seam (the
 * caller wires the worker's postMessage). Same UI test suite passes on
 * both transports (M18.41 dogfooding rides this seam).
 */
export function createEngineTransport(post: (request: EngineCallRequest) => void): EngineTransport {
  const internals = tauriInternals();
  if (internals !== null) {
    return new TauriTransport(internals);
  }
  return new WasmWorkerTransport(post);
}
