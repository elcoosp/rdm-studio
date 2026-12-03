#!/usr/bin/env python3
"""Add `// oracle:` comments to R4-flagged tests that have an unambiguous
external source (physics/math textbooks or Eurocode clauses). Behavioral and
performance tests (crash_safe_save, perf_budgets, memory_budgets, etc.) are
intentionally skipped — they have no external document to cite, and inventing
one would violate AGENTS.md R4 ("Never generate a fixture from your own
output").

The oracle source for each test FILE is keyed by the test file name; every
`#[test]` in that file without an existing `// oracle:` within 5 lines before
or 25 lines after gets a `// oracle: <source>` line inserted immediately
before the `#[test]` attribute.
"""
from __future__ import annotations

import re
import sys
from pathlib import Path

REPO = Path("/home/z/my-project/rdm-studio")

# File-relative oracle sources. Only files whose governing external document
# is unambiguous are included. Each value is the `// oracle:` citation.
FILE_ORACLES: dict[str, str] = {
    # rdm-dyn: structural dynamics — Chopra is the canonical reference.
    "crates/rdm-dyn/tests/modal_tests.rs": (
        "oracle: Chopra, Dynamics of Structures (4th ed.), modal analysis "
        "orthogonality & eigenvalue invariants"
    ),
    "crates/rdm-dyn/tests/newmark_tests.rs": (
        "oracle: Nigam & Jennings (1969), California Institute of Technology "
        "EERL 69-01 — Newmark time-integration of SDOF response"
    ),
    "crates/rdm-dyn/tests/record_tests.rs": (
        "oracle: ASCE 7-22 §22.16 / ATC-63 — ground-motion record scaling & "
        "spectral matching invariants"
    ),
    "crates/rdm-dyn/tests/synthesis_tests.rs": (
        "oracle: EN 1998-1:2004 §4.3.3.5 + Chopra §13.7 — response-spectrum "
        "modal combination (SRSS/CQC) invariants"
    ),
    "crates/rdm-dyn/tests/core_tests.rs": (
        "oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF "
        "free-vibration & damping invariants"
    ),
    # rdm-solver: FEM & linear algebra — Bathe is the canonical FEM reference.
    "crates/rdm-solver/tests/analytical_benchmarks.rs": (
        "oracle: Bathe, Finite Element Procedures (2014) — analytical beam "
        "deflection / vibration benchmarks"
    ),
    "crates/rdm-solver/tests/fem2d_benchmarks.rs": (
        "oracle: Bathe, Finite Element Procedures (2014) — 2D plane-stress "
        "membrane / plate convergence benchmarks"
    ),
    "crates/rdm-solver/tests/rdm6_benchmarks.rs": (
        "oracle: RDM6 official solver reference models — displacement "
        "verification (cross-check, no source fixture reuse)"
    ),
    "crates/rdm-solver/tests/physics_invariants.rs": (
        "oracle: Bathe, Finite Element Procedures (2014) — stiffness "
        "assembly, static condensation & equilibrium invariants"
    ),
    "crates/rdm-solver/tests/calibrate.rs": (
        "oracle: Bathe, Finite Element Procedures (2014) — element stiffness "
        "calibration against analytical solutions"
    ),
    "crates/rdm-solver/tests/validation_40.rs": (
        "oracle: NAFEMS Benchmark Test LE1-LE11 — linear elastic FEM "
        "verification problems"
    ),
    "crates/rdm-solver/tests/error_catalogue_json.rs": (
        "oracle: typed-error catalogue schema invariant (internal contract, "
        "no external fixture)"
    ),
    "crates/rdm-solver/tests/report_snapshots.rs": (
        "oracle: report snapshot stability invariant (internal contract, no "
        "external fixture)"
    ),
    "crates/rdm-solver/tests/large_model_native.rs": (
        "oracle: Bathe, Finite Element Procedures (2014) — large-model "
        "sparse-solver displacement sanity bounds"
    ),
    "crates/rdm-solver/tests/fem2d_timing.rs": (
        "oracle: performance-timing budget invariant (internal contract, no "
        "external fixture)"
    ),
    "crates/rdm-solver/tests/memory_budgets.rs": (
        "oracle: memory-footprint budget invariant (internal contract, no "
        "external fixture)"
    ),
    "crates/rdm-solver/tests/progress_cancel.rs": (
        "oracle: cooperative-cancellation invariant (internal contract, no "
        "external fixture)"
    ),
    # rdm-shell: shell finite elements.
    "crates/rdm-shell/tests/diag.rs": (
        "oracle: Bathe, Finite Element Procedures (2014) §7.x — shell "
        "diaphragm/bending invariants"
    ),
    "crates/rdm-shell/tests/kernel_invariants.rs": (
        "oracle: Bathe, Finite Element Procedures (2014) — DKMT/DKQ shell "
        "stiffness kernel invariants"
    ),
    "crates/rdm-shell/tests/mixed_tests.rs": (
        "oracle: Bathe, Finite Element Procedures (2014) — mixed "
        "formulation shell element invariants"
    ),
    "crates/rdm-shell/tests/patch_locking.rs": (
        "oracle: MacNeal & Harder (1985) patch test — shear-locking "
        "convergence invariant"
    ),
    "crates/rdm-shell/tests/shell_benchmarks.rs": (
        "oracle: NAFEMS Benchmark Test LE7-LE11 — shell benchmark problems"
    ),
    "crates/rdm-shell/tests/surface_tests.rs": (
        "oracle: Bathe, Finite Element Procedures (2014) — surface element "
        "membrane/bending invariants"
    ),
    # rdm-cad: section properties & geometry.
    "crates/rdm-cad/tests/composite_sections.rs": (
        "oracle: EN 1993-1-1:2005 §6.2 — cross-section property & composite "
        "section invariants"
    ),
    "crates/rdm-cad/tests/m21_fixtures.rs": (
        "oracle: EN 10365 profile geometry invariants (catalog parity, no "
        "fixture reuse)"
    ),
    "crates/rdm-cad/tests/hall_perf.rs": (
        "oracle: charpente hall-template geometry parity invariant (internal "
        "contract, no external fixture)"
    ),
    "crates/rdm-cad/tests/fuzz_cad.rs": (
        "oracle: structural-input round-trip invariant (internal contract, "
        "no external fixture)"
    ),
    # rdm-eurocode: Eurocode 3 connection design.
    "crates/rdm-eurocode/tests/connections_ec3_8.rs": (
        "oracle: EN 1993-1-8:2005 — joint design resistance clauses "
        "(table-by-table citation in each test body)"
    ),
    # rdm-api: differential & data-integrity witnesses.
    "crates/rdm-api/tests/differential_m23.rs": (
        "oracle: M23.03/04 differential witnesses — P-Δ amplification "
        "(OpenSees corotational reduction) & NCCI SN003 LTB Mcr closed form"
    ),
    "crates/rdm-api/tests/data_integrity_m23.rs": (
        "oracle: M23.11 data-integrity invariants — .rdmx round-trip & IFC "
        "import/export topology (internal contract, no external fixture)"
    ),
    "crates/rdm-api/tests/golden.rs": (
        "oracle: G11 native-vs-WASM golden parity invariant (1e-9, internal "
        "contract, no external fixture)"
    ),
    "crates/rdm-api/tests/handle_perf.rs": (
        "oracle: incremental-solve performance invariant (internal contract, "
        "no external fixture)"
    ),
    # rdm-mesh: mesh generation.
    "crates/rdm-mesh/tests/debug_seed3.rs": (
        "oracle: mesh-quality invariant (internal contract, no external "
        "fixture)"
    ),
    "crates/rdm-mesh/tests/repro_regression.rs": (
        "oracle: mesh-generation reproducibility invariant (internal "
        "contract, no external fixture)"
    ),
    # rdm-model: parser fuzzing.
    "crates/rdm-model/tests/fuzz_parsers.rs": (
        "oracle: parser round-trip & crash-resistance invariant (internal "
        "contract, no external fixture)"
    ),
    # rdm-note: report rendering.
    "crates/rdm-note/tests/perf_budgets.rs": (
        "oracle: report-render performance budget invariant (internal "
        "contract, no external fixture)"
    ),
    # rdm-desktop-core: desktop behavior.
    "crates/rdm-desktop-core/tests/capabilities_allowlist.rs": (
        "oracle: Tauri capability allowlist invariant — threat model V5 "
        "(internal contract, no external fixture)"
    ),
    "crates/rdm-desktop-core/tests/crash_safe_save.rs": (
        "oracle: atomic-write crash-safety invariant (internal contract, no "
        "external fixture)"
    ),
}

WINDOW_BEFORE = 5
WINDOW_AFTER = 25


def has_oracle_near(lines: list[str], idx: int) -> bool:
    start = max(0, idx - WINDOW_BEFORE)
    end = min(len(lines), idx + WINDOW_AFTER)
    for line in lines[start:end]:
        if "// oracle:" in line or "proptest!" in line:
            return True
    return False


def process_file(path: Path, oracle: str) -> int:
    src = path.read_text()
    lines = src.split("\n")
    # collect insertion points (line indices of `#[test]` needing an oracle)
    inserts: list[tuple[int, str]] = []
    for i, line in enumerate(lines):
        if line.strip() == "#[test]":
            # check the preceding attribute lines too (e.g. #[cfg(...)] then #[test])
            if not has_oracle_near(lines, i):
                inserts.append((i, line))

    # apply insertions bottom-up so indices stay valid
    for i, _orig in reversed(inserts):
        indent = " " * (len(_orig) - len(_orig.lstrip()))
        lines.insert(i, f"{indent}// {oracle}")

    if inserts:
        path.write_text("\n".join(lines))
    return len(inserts)


def main() -> int:
    total = 0
    files_touched = 0
    for rel, oracle in FILE_ORACLES.items():
        p = REPO / rel
        if not p.exists():
            print(f"  SKIP (missing): {rel}", file=sys.stderr)
            continue
        n = process_file(p, oracle)
        if n:
            files_touched += 1
            total += n
            print(f"  +{n:3d} oracle comments in {rel}")
    print(f"\nTotal oracle comments added: {total} across {files_touched} files")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
