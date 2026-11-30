#!/usr/bin/env python3
"""M17.02 — bench delta table for the nightly run summary / PR comment.

Prints a GitHub-markdown table of bench id, stored baseline mean, latest
mean, delta and the §3 budget verdict. Never fails: missing benches render
as `n/a` so the nightly summary is still produced on partial runs.
"""

from __future__ import annotations

import json
import pathlib
import sys

REPO = pathlib.Path(__file__).resolve().parent.parent
BASELINE = REPO / "docs" / "perf" / "baseline-M17.json"
CRITERION = REPO / "target" / "criterion"


def latest_mean_ns(bench_id: str) -> float | None:
    estimates = CRITERION / bench_id / "new" / "estimates.json"
    if not estimates.exists():
        return None
    try:
        return float(json.loads(estimates.read_text(encoding="utf-8"))["mean"]["point_estimate"])
    except (json.JSONDecodeError, KeyError, TypeError):
        return None


def main() -> int:
    baseline = json.loads(BASELINE.read_text(encoding="utf-8")) if BASELINE.exists() else {}
    print("## Nightly bench deltas (M17.02)")
    print()
    print("| Bench | Baseline | Nightly | Δ | §3 budget | Verdict |")
    print("|---|---|---|---|---|---|")
    for bench_id, entry in baseline.items():
        mean = latest_mean_ns(bench_id)
        ref = entry.get("mean_ns")
        budget = entry.get("budget_ms")
        if mean is None or not ref:
            print(f"| `{bench_id}` | {fmt_ms(ref)} | n/a | n/a | {fmt_budget(budget)} | not run |")
            continue
        delta = (mean - ref) / ref
        verdict = "✓ within +10 %"
        if delta > 0.10:
            verdict = "✗ REGRESSION"
        if budget is not None and mean / 1e6 > budget:
            verdict += " · ✗ over budget"
        print(
            f"| `{bench_id}` | {fmt_ms(ref)} | {fmt_ms(mean)} | {delta * 100:+.1f} % "
            f"| {fmt_budget(budget)} | {verdict} |"
        )
    print()
    print("_Hardware: see `docs/perf/baseline-M17.md`; thresholds per ROADMAP §2 G8._")
    return 0


def fmt_ms(ns: float | None) -> str:
    return f"{ns / 1e6:.1f} ms" if ns else "n/a"


def fmt_budget(budget: float | None) -> str:
    return f"{budget:.0f} ms" if budget is not None else "—"


if __name__ == "__main__":
    sys.exit(main())
