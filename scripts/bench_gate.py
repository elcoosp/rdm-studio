#!/usr/bin/env python3
"""M17.02 — nightly criterion bench gate.

Compares the latest criterion measurements (`target/criterion/**/new/
estimates.json`) against the stored baseline (`docs/perf/baseline-M17.json`)
and exits non-zero when any bench regresses by more than 10 % (ROADMAP §2
G8) or exceeds its §3 budget.

Usage:
  python3 scripts/bench_gate.py                 # real gate
  python3 scripts/bench_gate.py --self-test     # prove a 20 % slowdown fails

The self-test runs the comparator on two synthetic numbers — a 100 ms
baseline and a doctored measurement 20 % slower — and asserts that the gate
rejects it. The nightly workflow runs it first so the gate itself is
verified before it judges the real numbers.
"""

from __future__ import annotations

import argparse
import json
import pathlib
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent
BASELINE = REPO / "docs" / "perf" / "baseline-M17.json"
CRITERION = REPO / "target" / "criterion"

# G8: a regression above this relative threshold fails the gate.
REGRESSION_THRESHOLD = 0.10


def load_baseline() -> dict[str, dict[str, float | None]]:
    if not BASELINE.exists():
        print(f"bench-gate: missing baseline {BASELINE}")
        raise SystemExit(2)
    return json.loads(BASELINE.read_text(encoding="utf-8"))


def collect_latest() -> dict[str, float]:
    """Bench id -> mean point estimate (ns) from the newest criterion run."""
    if not CRITERION.exists():
        print(f"bench-gate: no criterion output at {CRITERION}")
        raise SystemExit(2)
    measurements: dict[str, float] = {}
    for estimates in CRITERION.glob("**/new/estimates.json"):
        bench_id = estimates.parent.parent.relative_to(CRITERION).as_posix()
        try:
            data = json.loads(estimates.read_text(encoding="utf-8"))
            mean_ns = data["mean"]["point_estimate"]
        except (json.JSONDecodeError, KeyError, TypeError) as err:
            print(f"bench-gate: unreadable {estimates}: {err}")
            continue
        measurements[bench_id] = float(mean_ns)
    return measurements


def judge(
    baseline: dict[str, dict[str, float | None]],
    latest: dict[str, float],
    threshold: float = REGRESSION_THRESHOLD,
) -> list[str]:
    """Return the list of gate failures (empty = green)."""
    failures: list[str] = []
    for bench_id, entry in baseline.items():
        if bench_id not in latest:
            continue  # bench not run in this environment (e.g. wasm-only row)
        mean_ns = latest[bench_id]
        ref = entry.get("mean_ns")
        if ref is None or ref <= 0:
            continue
        delta = (mean_ns - ref) / ref
        if delta > threshold:
            failures.append(
                f"REGRESSION {bench_id}: {mean_ns / 1e6:.1f} ms vs baseline "
                f"{ref / 1e6:.1f} ms ({delta * 100:+.1f} % > +{threshold * 100:.0f} %)"
            )
        budget_ms = entry.get("budget_ms")
        if budget_ms is not None and mean_ns / 1e6 > budget_ms:
            failures.append(
                f"BUDGET {bench_id}: {mean_ns / 1e6:.1f} ms exceeds the §3 "
                f"budget of {budget_ms:.0f} ms"
            )
    return failures


def self_test() -> int:
    """Prove the comparator catches an injected 20 % slowdown."""
    baseline: dict[str, dict[str, float | None]] = {
        "injected/slowdown": {"mean_ns": 100.0e6, "budget_ms": None}
    }
    caught = judge(baseline, {"injected/slowdown": 100.0e6 * 1.2})
    within = judge(baseline, {"injected/slowdown": 100.0e6 * 1.05})
    ok = len(caught) == 1 and "REGRESSION" in caught[0] and not within
    print(
        "bench-gate self-test: injected +20 % slowdown -> "
        + ("CAUGHT ✓" if ok else "NOT CAUGHT ✗")
        + " (a +5 % drift stays green)"
    )
    for line in caught:
        print(f"  {line}")
    return 0 if ok else 1


def main() -> int:
    parser = argparse.ArgumentParser(description="M17.02 bench gate")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        return self_test()
    failures = judge(load_baseline(), collect_latest())
    if failures:
        print("bench-gate: FAILED")
        for line in failures:
            print(f"  {line}")
        return 1
    print("bench-gate: all benches within +10 % of the stored baseline")
    return 0


if __name__ == "__main__":
    sys.exit(main())
