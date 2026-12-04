// apps/web/src/lib/idleLock.oracle.test.ts — oracle for M18.22 session-only
// "remember here" key memory + idle lock. Laws state the independent state
// machine, generated histories drive it, driver runs production, check
// compares.
//
// The model never imports production (B4). Each law carries its own `owns`.

import { oracleProperty, pass, differs } from "@tanstack/oracles";
import * as fc from "fast-check";
import {
  rememberVaultKey,
  readRememberedVaultKey,
  clearRememberedVaultKey,
  lockNow,
  unlockAfterAuth,
  resetIdleLockForTests,
} from "./idleLock";

// ─────────────────────────────────────────────────────────────────────────────
// Law 1 — remember/read round-trip
//
// Authority: apps/web/src/lib/idleLock.ts:25-34 — rememberVaultKey stores
// the passphrase in a module-scoped buffer (never persisted); readRememberedVaultKey
// returns it until the idle lock fires or it's explicitly cleared.
//
// Limits: only one remembered key at a time — remembering a second key
// overwrites the first. Out of domain: testing persistence across page
// reloads (the buffer is session-only by design).
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "idleLock-remember-read-round-trip",
  law: {
    statement:
      "For every passphrase p, rememberVaultKey(p) followed by readRememberedVaultKey() returns p — the session-only key buffer round-trips.",
    authority:
      "apps/web/src/lib/idleLock.ts:25-34: rememberVaultKey zeroes the previous remembered value then stores the new passphrase; readRememberedVaultKey returns the remembered value or null.",
    limits:
      "One key at a time — remembering overwrites. Session-only: not persisted across reloads by design.",
  },
  owns: ["src/lib/idleLock.ts"],
  histories: {
    arbitrary: fc.string({ unit: "grapheme", maxLength: 100 }),
    runs: 25,
    fixedSeeds: [1, 2],
    fixed: [
      { name: "cal-empty", history: "" },
      { name: "cal-unicode", history: "S3cret-π-🔧" },
    ],
  },
  model: (plan: string): string | null => plan,
  driver: async (
    plan: string,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      resetIdleLockForTests();
      rememberVaultKey(plan);
      observe("key", readRememberedVaultKey());
    } catch (e) {
      observe("key", String(e));
    }
  },
  check: (
    plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: string | null,
  ) =>
    differs(
      "key",
      "remember-read-round-trip",
      observations[0]?.value,
      expected,
      "readRememberedVaultKey differs from the remembered passphrase",
    ) ?? pass,
  calibrations: [
    {
      name: "wrong key is rejected",
      law: "remember-read-round-trip",
      history: { fixed: "cal-empty" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) =>
          o.checkpoint === "key" ? { ...o, value: "CORRUPTED:" + String(o.value) } : o,
        ),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 2 — clearRememberedVaultKey returns null
//
// Authority: apps/web/src/lib/idleLock.ts:37-43 — clearRememberedVaultKey
// zeroes the remembered key and stops the idle timer; subsequent
// readRememberedVaultKey returns null.
//
// Limits: only the explicit clear path; idle-lock expiry is Law 3.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "idleLock-clear-returns-null",
  law: {
    statement:
      "For every passphrase p, rememberVaultKey(p) followed by clearRememberedVaultKey() makes readRememberedVaultKey() return null — explicit clearing drops the key.",
    authority:
      "apps/web/src/lib/idleLock.ts:37-43: clearRememberedVaultKey calls zero(remembered) and clears the idle timer; readRememberedVaultKey then returns null.",
    limits:
      "Explicit clear only. Idle-lock expiry (timers) is not asserted here — requires fake timers.",
  },
  owns: ["src/lib/idleLock.ts"],
  histories: {
    arbitrary: fc.string({ unit: "grapheme", maxLength: 100 }),
    runs: 20,
    fixedSeeds: [1],
    fixed: [{ name: "cal-clear", history: "to-be-cleared" }],
  },
  model: (_plan: string): string | null => null,
  driver: async (
    plan: string,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      resetIdleLockForTests();
      rememberVaultKey(plan);
      clearRememberedVaultKey();
      observe("key", readRememberedVaultKey());
    } catch (e) {
      observe("key", String(e));
    }
  },
  check: (
    _plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: string | null,
  ) =>
    differs(
      "key",
      "clear-returns-null",
      observations[0]?.value,
      expected,
      "clearRememberedVaultKey did not drop the key",
    ) ?? pass,
  calibrations: [
    {
      name: "non-null after clear is rejected",
      law: "clear-returns-null",
      history: { fixed: "cal-clear" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "key" ? { ...o, value: "STILL-REMEMBERED" } : o)),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 3 — lockNow zeroes the key and notifies locked state
//
// Authority: apps/web/src/lib/idleLock.ts:75-82 — lockNow zeroes the
// remembered key, clears the idle timer, and notifies listeners with true.
//
// Limits: listener notification is asserted via the return of
// readRememberedVaultKey (null after lock); the listener callback mechanism
// itself is covered by unit tests.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "idleLock-lock-now-zeroes-key",
  law: {
    statement:
      "For every passphrase p, rememberVaultKey(p) followed by lockNow() makes readRememberedVaultKey() return null — the idle lock zeroes the key.",
    authority:
      "apps/web/src/lib/idleLock.ts:75-82: lockNow calls zero(remembered), clears the idle timer, and notify(true).",
    limits: "Key zeroing only. The notify(true) listener mechanism is covered by idleLock.test.ts.",
  },
  owns: ["src/lib/idleLock.ts"],
  histories: {
    arbitrary: fc.string({ unit: "grapheme", maxLength: 100 }),
    runs: 20,
    fixedSeeds: [1],
    fixed: [{ name: "cal-lock", history: "locked-away" }],
  },
  model: (_plan: string): string | null => null,
  driver: async (
    plan: string,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      resetIdleLockForTests();
      rememberVaultKey(plan);
      lockNow();
      observe("key", readRememberedVaultKey());
    } catch (e) {
      observe("key", String(e));
    }
  },
  check: (
    _plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: string | null,
  ) =>
    differs(
      "key",
      "lock-now-zeroes-key",
      observations[0]?.value,
      expected,
      "lockNow did not zero the remembered key",
    ) ?? pass,
  calibrations: [
    {
      name: "non-null after lock is rejected",
      law: "lock-now-zeroes-key",
      history: { fixed: "cal-lock" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) => (o.checkpoint === "key" ? { ...o, value: "NOT-ZEROED" } : o)),
    },
  ],
});

// ─────────────────────────────────────────────────────────────────────────────
// Law 4 — unlockAfterAuth clears locked state and re-arms timer
//
// Authority: apps/web/src/lib/idleLock.ts:85-88 — unlockAfterAuth
// notifies listeners with false and calls scheduleIdleLock (re-arms the
// idle timer). Readable effect: readRememberedVaultKey is unchanged (the
// key was already zeroed by lockNow; unlocking just clears the lock UI).
//
// Limits: the oracle asserts readRememberedVaultKey is null after
// unlockAfterAuth (the key stays zeroed until re-remembered). Timer
// re-arming is not directly observable without fake timers.
// ─────────────────────────────────────────────────────────────────────────────

oracleProperty({
  id: "idleLock-unlock-keeps-key-zeroed",
  law: {
    statement:
      "For every passphrase p, rememberVaultKey(p) → lockNow() → unlockAfterAuth() keeps readRememberedVaultKey() returning null — unlocking clears the lock UI but does not restore the zeroed key.",
    authority:
      "apps/web/src/lib/idleLock.ts:85-88: unlockAfterAuth calls notify(false) then scheduleIdleLock; the remembered key remains null until rememberVaultKey is called again.",
    limits: "Key stays zeroed after unlock. Re-remembering is a separate operation (Law 1).",
  },
  owns: ["src/lib/idleLock.ts"],
  histories: {
    arbitrary: fc.string({ unit: "grapheme", maxLength: 100 }),
    runs: 20,
    fixedSeeds: [1],
    fixed: [{ name: "cal-unlock", history: "re-locked" }],
  },
  model: (_plan: string): string | null => null,
  driver: async (
    plan: string,
    observe: (checkpoint: string, value: unknown) => void,
  ): Promise<void> => {
    try {
      resetIdleLockForTests();
      rememberVaultKey(plan);
      lockNow();
      unlockAfterAuth();
      observe("key", readRememberedVaultKey());
    } catch (e) {
      observe("key", String(e));
    }
  },
  check: (
    _plan: string,
    observations: ReadonlyArray<{ checkpoint: string; value: unknown }>,
    expected: string | null,
  ) =>
    differs(
      "key",
      "unlock-keeps-key-zeroed",
      observations[0]?.value,
      expected,
      "unlockAfterAuth unexpectedly restored the zeroed key",
    ) ?? pass,
  calibrations: [
    {
      name: "key restored after unlock is rejected",
      law: "unlock-keeps-key-zeroed",
      history: { fixed: "cal-unlock" },
      corrupt: (trace: ReadonlyArray<{ checkpoint: string; value: unknown }>, _plan: unknown) =>
        trace.map((o) =>
          o.checkpoint === "key" ? { ...o, value: "RESTORED:" + String(o.value) } : o,
        ),
    },
  ],
});
