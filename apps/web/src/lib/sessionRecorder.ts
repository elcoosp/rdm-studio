import { recordSanitizedLog } from "./flightRecorder";

export type SessionEvent = { type: number; data: unknown; timestamp: number; delay?: number };

export interface DiagnosticLogEntry {
  ts: string;
  level: "error" | "warn" | "unhandled";
  message: string;
}

const MAX_EVENTS = 1500;
const MAX_LOGS = 120;
const SESSION_STORAGE_KEY = "rdm:rrweb:session:v1";

function loadPersistedEvents(): SessionEvent[] {
  if (typeof window === "undefined") return [];
  try {
    const raw = window.sessionStorage.getItem(SESSION_STORAGE_KEY);
    if (!raw) return [];
    const parsed = JSON.parse(raw) as unknown;
    return Array.isArray(parsed) ? (parsed as SessionEvent[]) : [];
  } catch {
    return [];
  }
}

let persistTimer: ReturnType<typeof setTimeout> | null = null;
function schedulePersist(list: SessionEvent[]): void {
  if (typeof window === "undefined" || persistTimer !== null) return;
  persistTimer = setTimeout(() => {
    persistTimer = null;
    try {
      const slice = list.length > 600 ? list.slice(list.length - 600) : list;
      window.sessionStorage.setItem(SESSION_STORAGE_KEY, JSON.stringify(slice));
    } catch {
      /* ignore quota exceeded */
    }
  }, 800);
}

let started = false;
let blockedByClient = false;
let events: SessionEvent[] = loadPersistedEvents();
let previousCheckout: SessionEvent[] = events;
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

export function startSessionRecorder(forceRestart = false): void {
  if (typeof window === "undefined") return;
  if (started && !forceRestart) return;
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
        checkoutEveryNth: 200,
        maskAllInputs: false,
        recordCanvas: false,
        blockSelector: "canvas",
        emit(event: SessionEvent, isCheckout?: boolean) {
          if (isCheckout) {
            previousCheckout = currentCheckout;
            currentCheckout = [];
          }
          currentCheckout.push(event);
          const merged = [...previousCheckout, ...currentCheckout];
          events = merged.length > MAX_EVENTS ? merged.slice(merged.length - MAX_EVENTS) : merged;
          schedulePersist(events);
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
  try {
    window.sessionStorage.removeItem(SESSION_STORAGE_KEY);
  } catch {
    /* ignore */
  }
}
