// M18.22 — session-only "remember here" key memory + idle lock: the
// passphrase (used to re-open `.rdmx` projects without retyping) lives in
// a module-scoped buffer that is **never persisted** (no localStorage, no
// cookie, no disk) and is zeroed by the idle lock after
// `IDLE_LOCK_MINUTES` of inactivity, alongside blanking the canvas.

/** Idle-lock delay (minutes) — the settings panel surfaces the same value. */
export const IDLE_LOCK_MINUTES = 15;

let remembered: string | null = null;
let idleTimer: ReturnType<typeof setTimeout> | null = null;
let listeners: Array<(locked: boolean) => void> = [];

function zero(value: string | null): void {
  if (value !== null) {
    // Best-effort zeroization of the JS string (immutable — drop the
    // reference and overwrite the slot).
    remembered = null;
    value = "";
    void value;
  }
}

/** Remembers the passphrase for this session only (M18.22). */
export function rememberVaultKey(passphrase: string): void {
  zero(remembered);
  remembered = passphrase;
}

/** Reads the remembered key; `null` when the user never opted in or the
 * idle lock fired. */
export function readRememberedVaultKey(): string | null {
  return remembered;
}

/** Drops the remembered key (explicit lock / unmount). */
export function clearRememberedVaultKey(): void {
  zero(remembered);
  if (idleTimer !== null) {
    clearTimeout(idleTimer);
    idleTimer = null;
  }
}

/** Subscribes to lock-state changes (the canvas overlay + passphrase
 * state). Returns the unsubscribe function. */
export function onIdleLock(listener: (locked: boolean) => void): () => void {
  listeners.push(listener);
  return () => {
    listeners = listeners.filter((l) => l !== listener);
  };
}

function notify(locked: boolean): void {
  for (const listener of listeners) {
    listener(locked);
  }
}

/** Arms (or re-arms) the idle lock from a UI activity signal. */
export function scheduleIdleLock(): void {
  if (idleTimer !== null) {
    clearTimeout(idleTimer);
  }
  idleTimer = setTimeout(
    () => {
      lockNow();
    },
    IDLE_LOCK_MINUTES * 60 * 1000,
  );
}

/** Fires the idle lock immediately: zeroes the key and notifies the UI
 * (the canvas overlay blanks until the user re-authenticates). */
export function lockNow(): void {
  zero(remembered);
  if (idleTimer !== null) {
    clearTimeout(idleTimer);
    idleTimer = null;
  }
  notify(true);
}

/** Clears the locked state (after the user unlocked with a passphrase). */
export function unlockAfterAuth(): void {
  notify(false);
  scheduleIdleLock();
}

/** Test seam: resets every module-scoped bit. */
export function resetIdleLockForTests(): void {
  remembered = null;
  if (idleTimer !== null) {
    clearTimeout(idleTimer);
    idleTimer = null;
  }
  listeners = [];
}
