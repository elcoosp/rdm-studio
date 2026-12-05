import { recordSanitizedLog } from "./flightRecorder";

export type SessionEvent = { type: number; data: unknown; timestamp: number; delay?: number };

export interface DiagnosticLogEntry {
  ts: string;
  level: "error" | "warn" | "unhandled";
  message: string;
}

const MAX_EVENTS = 3000;
const MAX_LOGS = 120;

let started = false;
let paused = false;
let blockedByClient = false;
let events: SessionEvent[] = [];
let previousCheckout: SessionEvent[] = [];
let currentCheckout: SessionEvent[] = [];
const logs: DiagnosticLogEntry[] = [];

function pushLog(level: DiagnosticLogEntry["level"], parts: unknown[]): void {
  const message = parts
    .map((p) => {
      if (p instanceof Error) return `${p.name}: ${p.message}\n${p.stack ?? ""}`.trim();
      if (typeof p === "string") return p;
      try {
        return JSON.stringify(p);
      } catch {
        return String(p);
      }
    })
    .join(" ")
    .slice(0, 2000);
  logs.push({ ts: new Date().toISOString(), level, message });
  recordSanitizedLog(level, message);
  if (logs.length > MAX_LOGS) {
    logs.splice(0, logs.length - MAX_LOGS);
  }
}

export function isSessionRecorderBlocked(): boolean {
  return blockedByClient;
}

export function setSessionRecorderPaused(nextPaused: boolean): void {
  paused = nextPaused;
}

export function startSessionRecorder(): void {
  if (started || typeof window === "undefined") return;
  started = true;

  const origError = console.error.bind(console);
  const origWarn = console.warn.bind(console);
  console.error = (...args: unknown[]) => {
    pushLog("error", args);
    origError(...args);
  };
  console.warn = (...args: unknown[]) => {
    pushLog("warn", args);
    origWarn(...args);
  };

  window.addEventListener("error", (ev) => {
    pushLog("unhandled", [
      ev.message,
      ev.filename ? `${ev.filename}:${ev.lineno}:${ev.colno}` : "",
      ev.error,
    ]);
  });
  window.addEventListener("unhandledrejection", (ev) => {
    pushLog("unhandled", ["UnhandledPromiseRejection:", ev.reason]);
  });

  void import("rrweb")
    .then((mod) => {
      blockedByClient = false;
      const record =
        typeof mod.record === "function"
          ? mod.record
          : (mod as unknown as { default?: { record?: typeof mod.record } }).default?.record;
      if (typeof record !== "function") return;
      record({
        checkoutEveryNth: 1500,
        maskAllInputs: false,
        recordCanvas: false,
        blockSelector: "canvas",
        emit(event: SessionEvent, isCheckout?: boolean) {
          if (paused) return;
          if (isCheckout) {
            previousCheckout = currentCheckout;
            currentCheckout = [];
          }
          currentCheckout.push(event);
          const merged = [...previousCheckout, ...currentCheckout];
          events = merged.length > MAX_EVENTS ? merged.slice(merged.length - MAX_EVENTS) : merged;
        },
      });
    })
    .catch(() => {
      blockedByClient = true;
    });
}

export function getSessionSnapshot(): {
  events: SessionEvent[];
  logs: DiagnosticLogEntry[];
  durationSec: number;
} {
  const copy = [...events];
  const firstTs = copy[0]?.timestamp ?? 0;
  const lastTs = copy[copy.length - 1]?.timestamp ?? firstTs;
  const durationSec = firstTs > 0 ? Math.max(0, Math.round((lastTs - firstTs) / 1000)) : 0;
  return {
    events: copy,
    logs: [...logs],
    durationSec,
  };
}

export function clearSessionBuffer(): void {
  events = [];
  previousCheckout = [];
  currentCheckout = [];
  logs.length = 0;
}
