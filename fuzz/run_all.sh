#!/usr/bin/env bash
# M17.08 — run every fuzz target for the given number of seconds (the
# nightly workflow passes 600 for the full 10 CPU-minute budget per target,
# or 60 for the smoke pass). Any crash fails the job; artifacts land in
# fuzz/artifacts/ and become regression tests.
set -uo pipefail
SECS="${1:-60}"
cd "$(dirname "$0")"
export RUSTFLAGS=""
status=0
targets="$(cargo fuzz list 2>/dev/null)"
if [ -z "$targets" ]; then
  echo "error: cargo fuzz list returned 0 targets" >&2
  exit 1
fi
for target in $targets; do
  echo "== fuzz target: $target (${SECS}s) =="
  HOST_TARGET="$(rustc -vV | awk '/^host:/ {print $2}')"
  if ! cargo fuzz run --target "$HOST_TARGET" "$target" -- -max_total_time="$SECS" -rss_limit_mb=4096; then
    echo "CRASH in $target"
    status=1
  fi
done
exit "$status"
