#!/usr/bin/env bash
# M17.05–M17.06 — full differential pipeline.
set -euo pipefail
cd "$(dirname "$0")/../.."
N="${1:-200}"
cargo run -p rdm-solver --release --bin diff_export -- "$N" target/diff-cases
python3 tools/diff/diff_static.py --cases-dir target/diff-cases --n "$N"
python3 tools/diff/diff_eigen.py --cases-dir target/diff-cases --n "$N"
python3 tools/diff/diff_shells.py || true  # ccx-guarded, see README
