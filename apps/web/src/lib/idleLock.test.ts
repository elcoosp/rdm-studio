// M18.21–M18.23 — vault UX unit tests: passphrase strength bands and the
// idle-lock zeroing contract (the .rdmx byte-format itself is pinned in
// Rust — crates/rdm-vault — and wasm-tested there).

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  IDLE_LOCK_MINUTES,
  clearRememberedVaultKey,
  lockNow,
  onIdleLock,
  readRememberedVaultKey,
  rememberVaultKey,
  resetIdleLockForTests,
  scheduleIdleLock,
  unlockAfterAuth,
} from "./idleLock";
import { passphraseStrengthBits, strengthBand } from "./passphraseStrength";

beforeEach(() => {
  resetIdleLockForTests();
  vi.useFakeTimers();
});

afterEach(() => {
  resetIdleLockForTests();
  vi.useRealTimers();
});

describe("passphrase strength meter (M18.21)", () => {
  it("scores short numeric passwords as very weak", () => {
    const bits = passphraseStrengthBits("1234");
    expect(strengthBand(bits)).toBe("very-weak");
  });

  it("scores a 12-char mixed passphrase at least acceptable", () => {
    const bits = passphraseStrengthBits("P0utre-B33m#2026");
    expect(bits).toBeGreaterThanOrEqual(40);
    expect(["acceptable", "strong"]).toContain(strengthBand(bits));
  });

  it("scores a long diceware-style passphrase as strong", () => {
    const bits = passphraseStrengthBits("correct horse battery staple");
    expect(strengthBand(bits)).toBe("strong");
  });

  it("penalizes keyboard sequences and repeats", () => {
    // Same length: a sequence-heavy numeric password scores far below a
    // mixed random one, and below its own raw entropy (penalty applied).
    const sequential = passphraseStrengthBits("12341234");
    const random = passphraseStrengthBits("aZb#9cKd");
    expect(sequential).toBeLessThan(random);
    expect(sequential).toBeLessThan(Math.round(8 * Math.log2(10)));
    const repeated = passphraseStrengthBits("aaaaaaaa");
    expect(repeated).toBeLessThan(Math.round(8 * Math.log2(26)));
  });

  it("empty passphrase scores zero", () => {
    expect(passphraseStrengthBits("")).toBe(0);
    expect(strengthBand(0)).toBe("empty");
  });
});

describe("idle lock (M18.22)", () => {
  it("remembers the key for the session only", () => {
    rememberVaultKey("secret-phrase");
    expect(readRememberedVaultKey()).toBe("secret-phrase");
    clearRememberedVaultKey();
    expect(readRememberedVaultKey()).toBe(null);
  });

  it("zeroes the key after the idle delay and notifies the UI", () => {
    rememberVaultKey("secret-phrase");
    const events: boolean[] = [];
    onIdleLock((locked) => events.push(locked));
    scheduleIdleLock();
    vi.advanceTimersByTime(IDLE_LOCK_MINUTES * 60 * 1000 + 1);
    expect(readRememberedVaultKey()).toBe(null);
    expect(events).toContain(true);
  });

  it("activity re-arms the timer (no premature lock)", () => {
    rememberVaultKey("k");
    scheduleIdleLock();
    vi.advanceTimersByTime((IDLE_LOCK_MINUTES * 60 * 1000) / 2);
    scheduleIdleLock(); // user activity
    vi.advanceTimersByTime((IDLE_LOCK_MINUTES * 60 * 1000) / 2);
    expect(readRememberedVaultKey()).toBe("k");
    lockNow();
    expect(readRememberedVaultKey()).toBe(null);
  });

  it("unlockAfterAuth clears the locked state", () => {
    let locked = false;
    onIdleLock((v) => {
      locked = v;
    });
    lockNow();
    expect(locked).toBe(true);
    unlockAfterAuth();
    expect(locked).toBe(false);
  });
});
