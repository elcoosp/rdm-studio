#!/usr/bin/env python3
"""M17.06 — differential eigen testing (M17 DoD: 1e-4 relative).

Compares the first 5 natural frequencies (numpy N-version generalized
eigen + OpenSees `eigen` when available) and the first 3 buckling factors
(numpy K/Kg pencil) against the exported Rust values within 1e-4 relative.
"""

from __future__ import annotations

import argparse
import math
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from reference_fem import ReferenceModel, load_case  # noqa: E402

TOL = 1e-4

OPENSEES = None
try:
    import openseespy.opensees as ops

    OPENSEES = ops
except ImportError:
    OPENSEES = None


def rel(a: float, b: float) -> float:
    denom = max(abs(b), 1e-30)
    return abs(a - b) / denom


def opensees_frequencies(case: dict, n: int = 5):
    if OPENSEES is None:
        return None
    s = case["project"]["structure"]
    ops.wipe()
    ops.model("basic", "-ndm", 3, "-ndf", 6)
    for node in s["nodes"]:
        ops.node(node["id"], node["x"], node["y"], node["z"])
    for sup in s["supports"]:
        fixed = [i for i, flag in enumerate(sup["locked_dofs"]) if flag]
        if fixed:
            ops.fix(sup["node_id"], *fixed)
    for i, (_key, mat) in enumerate(s["materials"].items()):
        ops.uniaxialMaterial("Elastic", 10_000 + i, mat["e"])
    # OpenSees needs a mass model: use the same consistent-mass element via
    # mass() at nodes from the reference assembly (lumped consistent mass).
    model = ReferenceModel(case["project"])
    from reference_fem import local_axes

    nodes_xyz = {n["id"]: (n["x"], n["y"], n["z"]) for n in s["nodes"]}
    ops.geomTransf("Linear", 1, 0.0, 0.0, 1.0)
    for beam in s["beams"]:
        sec = s["sections"][beam["section_id"]]
        mat = s["materials"][beam["material_id"]]
        _ex, _ey, ez, _length = local_axes(nodes_xyz[beam["n1"]], nodes_xyz[beam["n2"]])
        tag = beam["id"] + 100_000
        ops.geomTransf("Linear", tag, *ez.tolist())
        ops.element(
            "elasticBeamColumn",
            beam["id"],
            beam["n1"],
            beam["n2"],
            sec["a"],
            mat["e"],
            mat["g"],
            sec["it"],
            sec["iy"],
            sec["iz"],
            tag,
        )
    # Lumped nodal mass: 1/6 of the axial-consistent mass per node per end
    # plus rotational inertia is ignored (same as a `mass()` spec).
    order = [node["id"] for node in s["nodes"]]
    dof = {nid: 6 * i for i, nid in enumerate(order)}
    for beam in s["beams"]:
        sec = s["sections"][beam["section_id"]]
        mat = s["materials"][beam["material_id"]]
        m_end = mat["rho"] * sec["a"] * model._length(beam) / 2.0
        ops.mass(beam["n1"], m_end, m_end, m_end, 0.0, 0.0, 0.0)
        ops.mass(beam["n2"], m_end, m_end, m_end, 0.0, 0.0, 0.0)
    values = ops.eigen(n)
    return [math.sqrt(v) / (2 * math.pi) for v in values]


def main() -> int:
    parser = argparse.ArgumentParser(description="M17.06 eigen differential run")
    parser.add_argument("--cases-dir", default="target/diff-cases")
    parser.add_argument("--n", type=int, default=200)
    args = parser.parse_args()
    failures = []
    opensees_checked = 0
    for i in range(args.n):
        case = load_case(args.cases_dir, i)
        model = ReferenceModel(case["project"])
        u_ref, _r = model.solve_static()
        freqs_ref = model.solve_modal(5)
        alphas_ref = model.solve_buckling(u_ref, 3)
        expected = case["eigen"]
        f_exp = expected["frequencies_hz"]
        a_exp = expected["alpha_cr"]
        for k, (f_ref, f_rust) in enumerate(zip(freqs_ref, f_exp)):
            if rel(f_ref, f_rust) > TOL:
                failures.append(
                    f"{case['prefix']} mode {k + 1}: numpy f={f_ref:.6g} rust={f_rust:.6g}"
                )
        for k, (a_ref, a_rust) in enumerate(zip(alphas_ref, a_exp)):
            if rel(a_ref, a_rust) > TOL:
                failures.append(
                    f"{case['prefix']} alpha {k + 1}: numpy={a_ref:.6g} rust={a_rust:.6g}"
                )
        f_ops = opensees_frequencies(case)
        if f_ops is not None:
            opensees_checked += 1
            for k, (f_ops_k, f_rust) in enumerate(zip(f_ops, f_exp)):
                if rel(f_ops_k, f_rust) > 2e-2:
                    # OpenSees uses a LUMPED mass model here, not the
                    # consistent mass: frequencies differ by construction,
                    # so this is a 2 % sanity band, not the 1e-4 contract.
                    failures.append(
                        f"{case['prefix']} mode {k + 1}: OpenSees-lumped f={f_ops_k:.6g} "
                        f"rust-consistent={f_rust:.6g} (outside the 2 % lumped band)"
                    )
    print(f"M17.06 eigen differential: {args.n} cases, OpenSees eigen solved {opensees_checked}")
    if failures:
        print(f"FAILED {len(failures)}:")
        for line in failures[:20]:
            print(f"  {line}")
        return 1
    print(f"ALL frequencies + alpha_cr within {TOL:g} relative")
    return 0


if __name__ == "__main__":
    sys.exit(main())
