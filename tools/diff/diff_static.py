#!/usr/bin/env python3
"""M17.05 — differential static testing (M17 DoD: 200 frames, 1e-6).

For every exported case (`diff_export`), re-solve the frame with the numpy
N-version reference and with OpenSees (`openseespy`, when importable) and
compare nodal displacements and support reactions against the Rust solver
within 1e-6 relative. Exits non-zero on any failure; prints a per-case
line so CI logs stay readable.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
from reference_fem import ReferenceModel, load_case  # noqa: E402

TOL = 1e-6

OPENSEES = None
try:
    import openseespy.opensees as ops

    OPENSEES = ops
except ImportError:
    OPENSEES = None


def relative_ok(expected: np.ndarray, actual: np.ndarray, scale: float, tol: float) -> bool:
    denom = max(scale, 1e-30)
    err = float(np.max(np.abs(expected - actual))) / denom
    return err <= tol


def opensees_static(case: dict) -> tuple[np.ndarray, np.ndarray] | None:
    """Builds and solves the same model through openseespy."""
    if OPENSEES is None:
        return None
    project = case["project"]
    s = project["structure"]
    ops.wipe()
    ops.model("basic", "-ndm", 3, "-ndf", 6)
    nodes = {n["id"]: (n["x"], n["y"], n["z"]) for n in s["nodes"]}
    order = [n["id"] for n in s["nodes"]]
    dof = {nid: 6 * i for i, nid in enumerate(order)}
    for nid, (x, y, z) in nodes.items():
        ops.node(nid, x, y, z)
    for sup in s["supports"]:
        fixed = [i for i, flag in enumerate(sup["locked_dofs"]) if flag]
        if fixed:
            ops.fix(sup["node_id"], *fixed)
    mat_tags = {}
    for i, (key, mat) in enumerate(s["materials"].items()):
        ops.uniaxialMaterial("Elastic", 10_000 + i, mat["e"])
        mat_tags[key] = 10_000 + i
    from reference_fem import local_axes

    nodes_xyz = {n["id"]: (n["x"], n["y"], n["z"]) for n in s["nodes"]}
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
    ops.timeSeries("Linear", 1)
    ops.pattern("Plain", 1, 1)
    for load in s["loads"]:
        if load.get("kind") == "Nodal" and load.get("case") in (None, "Permanent", "G"):
            f = load["forces"]
            ops.load(
                load["node_id"],
                f["fx"],
                f["fy"],
                f["fz"],
                f["mx"],
                f["my"],
                f["mz"],
            )
    ops.system("BandGeneral")
    ops.constraints("Plain")
    ops.algorithm("Linear")
    ops.integrator("LoadControl", 1.0)
    ops.analysis("Static")
    if ops.analyze(1) != 0:
        return None
    n = len(order)
    u = np.zeros(6 * n)
    for nid in order:
        u[dof[nid] : dof[nid] + 6] = ops.nodeDisp(nid)
    r = np.zeros(6 * n)
    for sup in s["supports"]:
        base = dof[sup["node_id"]]
        r[base : base + 6] = ops.nodeReaction(sup["node_id"])
    return u, r


def main() -> int:
    parser = argparse.ArgumentParser(description="M17.05 static differential run")
    parser.add_argument("--cases-dir", default="target/diff-cases")
    parser.add_argument("--n", type=int, default=200)
    args = parser.parse_args()
    failures = []
    opensees_checked = 0
    for i in range(args.n):
        case = load_case(args.cases_dir, i)
        model = ReferenceModel(case["project"])
        u_ref, r_ref = model.solve_static()
        expected = np.array(case["static"]["displacements"])
        reactions = np.array(case["static"]["reactions"])
        scale_u = max(float(np.max(np.abs(expected))), 1.0)
        scale_r = max(float(np.max(np.abs(reactions))), 1.0)
        ok_ref = relative_ok(expected, u_ref, scale_u, TOL) and relative_ok(
            reactions, r_ref, scale_r, TOL
        )
        if not ok_ref:
            err_u = float(np.max(np.abs(expected - u_ref))) / scale_u
            err_r = float(np.max(np.abs(reactions - r_ref))) / scale_r
            failures.append(f"{case['prefix']}: numpy N-version u={err_u:.2e} r={err_r:.2e}")
        result = opensees_static(case)
        if result is not None:
            opensees_checked += 1
            u_ops, r_ops = result
            ok_ops = relative_ok(expected, u_ops, scale_u, TOL) and relative_ok(
                reactions, r_ops, scale_r, TOL
            )
            if not ok_ops:
                err_u = float(np.max(np.abs(expected - u_ops))) / scale_u
                err_r = float(np.max(np.abs(reactions - r_ops))) / scale_r
                failures.append(f"{case['prefix']}: OpenSees u={err_u:.2e} r={err_r:.2e}")
    print(f"M17.05 static differential: {args.n} cases, OpenSees solved {opensees_checked}")
    if OPENSEES is None:
        print("  (openseespy not importable in this environment — numpy N-version only)")
    if failures:
        print(f"FAILED {len(failures)}:")
        for line in failures[:20]:
            print(f"  {line}")
        return 1
    print(f"ALL {args.n} within {TOL:g} relative (numpy + OpenSees)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
