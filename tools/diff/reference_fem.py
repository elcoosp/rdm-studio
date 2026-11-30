#!/usr/bin/env python3
"""N-version reference FEM for the M17 differential suite (ROADMAP §5).

A compact numpy port of the 12-DOF Euler-Bernoulli frame element exactly as
`crates/rdm-solver` defines it (same local-axis convention, same DOF order
`[ux, uy, uz, rx, ry, rz]`, same EIy/EIz plane mapping, same consistent
mass and geometric-stiffness matrices) — written from the formulas, not by
importing the Rust. It provides static, modal (generalized eigen) and
buckling (K / Kg pencil) solvers over the canonical `.rdm` project JSON the
`diff_export` bin writes, so `diff_static.py` and `diff_eigen.py` can check
the Rust solver against a fully independent implementation.
"""

from __future__ import annotations

import json
import math

import numpy as np


def _norm(v: np.ndarray) -> np.ndarray:
    n = float(np.linalg.norm(v))
    if n < 1e-12:
        return np.zeros(3)
    return v / n


def local_axes(p1, p2):
    """(ex, ey, ez) exactly as `crates/rdm-solver/src/stiffness.rs`."""
    p1 = np.asarray(p1, dtype=float)
    p2 = np.asarray(p2, dtype=float)
    axis = p2 - p1
    length = float(np.linalg.norm(axis))
    if length < 1e-12:
        raise ValueError("degenerate member")
    ex = axis / length
    reference = np.array([1.0, 0.0, 0.0]) if abs(ex[2]) > 0.999_999 else np.array([0.0, 0.0, 1.0])
    ez = _norm(reference - ex * float(reference @ ex))
    ey = np.cross(ez, ex)
    return ex, ey, ez, length


def rotation(ex, ey, ez):
    t = np.zeros((12, 12))
    r = np.vstack([ex, ey, ez])
    for block in range(4):
        t[3 * block : 3 * block + 3, 3 * block : 3 * block + 3] = r
    return t


def timoshenko_block(length, phi):
    """Dimensionless bending block, same as `timoshenko_block` in Rust."""
    if phi <= 0.0:
        return np.array(
            [
                [12.0, 6 * length, -12.0, 6 * length],
                [6 * length, 4 * length**2, -6 * length, 2 * length**2],
                [-12.0, -6 * length, 12.0, -6 * length],
                [6 * length, 2 * length**2, -6 * length, 4 * length**2],
            ]
        )
    d = 1.0 + phi
    k11 = 12.0 / d
    k12 = 6.0 * length / d
    k22 = length**2 * (4.0 + phi) / d
    k24 = length**2 * (2.0 - phi) / d
    return np.array(
        [
            [k11, k12, -k11, k12],
            [k12, k22, -k12, k24],
            [-k11, -k12, k11, -k12],
            [k12, k24, -k12, k22],
        ]
    )


def shear_areas(section):
    """Same 1.7.0 mapping as `crates/rdm-solver/src/loads.rs`."""
    a = section["a"]
    shape = section["shape"]
    if shape in ("DoubleSymmetricI", "Channel"):
        h, tw, b, tf = section.get("h") or 0.0, section.get("tw") or 0.0, section.get("b") or 0.0, section.get("tf") or 0.0
        av_y, av_z = 2 * b * tf, h * tw
    elif shape == "RectangularHollow":
        av_y = av_z = 0.6 * a
    elif shape == "CircularHollow":
        av_y = av_z = 0.53 * a
    else:
        av_y = av_z = 2.0 * a / 3.0
    clamp = lambda v: min(max(v, 0.1 * a), a)  # noqa: E731
    return clamp(av_y), clamp(av_z)


def local_stiffness(ea, gj, eiy, eiz, length, phi_y=0.0, phi_z=0.0):
    """Frame kernel with optional shear flexibility, same layout as Rust."""
    k = np.zeros((12, 12))
    ax = ea / length
    k[0, 0] = ax
    k[0, 6] = -ax
    k[6, 0] = -ax
    k[6, 6] = ax
    tr = gj / length
    k[3, 3] = tr
    k[3, 9] = -tr
    k[9, 3] = -tr
    k[9, 9] = tr

    def block(c4, idx):
        for i, ii in enumerate(idx):
            for j, jj in enumerate(idx):
                k[ii, jj] += c4[i, j]

    # Bending x-y (uy, rz) with EIz.
    kz = eiz / length**3
    c = timoshenko_block(length, phi_z)
    block(kz * c, [1, 5, 7, 11])
    # Bending x-z (uz, ry) with EIy; the ry convention flips the 8
    # rotation-adjacent couplings.
    ky = eiy / length**3
    b = timoshenko_block(length, phi_y)
    b2 = b.copy()
    flip_pairs = {(0, 1), (1, 0), (0, 3), (3, 0), (1, 2), (2, 1), (2, 3), (3, 2)}
    for i in range(4):
        for j in range(4):
            if (i, j) in flip_pairs:
                b2[i, j] = -b2[i, j]
    block(ky * b2, [2, 4, 8, 10])
    return k


def local_mass(rho, a, iy, iz, it, length):
    m = np.zeros((12, 12))
    axial = rho * a * length / 6.0
    m[0, 0] = m[6, 6] = 2 * axial
    m[0, 6] = m[6, 0] = axial
    torsion = rho * it * length / 6.0
    m[3, 3] = m[9, 9] = 2 * torsion
    m[3, 9] = m[9, 3] = torsion
    translational = rho * a * length / 420.0
    for t1, t2, r1, r2, inertia in [(2, 8, 4, 10, iy), (1, 7, 5, 11, iz)]:
        coupling = translational * inertia * length
        rotary = coupling * length
        m[t1, t1] = m[t2, t2] = 156.0 * translational
        m[t1, t2] = m[t2, t1] = 54.0 * translational
        m[t1, r1] = m[r1, t1] = 22.0 * coupling
        m[t1, r2] = m[r2, t1] = -13.0 * coupling
        m[t2, r1] = m[r1, t2] = 13.0 * coupling
        m[t2, r2] = m[r2, r2] = -22.0 * coupling
        m[r1, r1] = m[r2, r2] = 4.0 * rotary
        m[r1, r2] = m[r2, r1] = -3.0 * rotary
    return m


def local_geometric(n_axial, length):
    """Same signs as `geometric_stiffness_local` (n tension-positive)."""
    g = np.zeros((12, 12))
    if length <= 0.0 or n_axial == 0.0:
        return g
    p = -n_axial / length  # compression positive factor
    ky = p / 30.0
    c = np.array(
        [
            [36.0, 3 * length, -36.0, 3 * length],
            [3 * length, 4 * length**2, -3 * length, -length**2],
            [-36.0, -3 * length, 36.0, -3 * length],
            [3 * length, -length**2, -3 * length, 4 * length**2],
        ]
    )
    for i, ii in enumerate([1, 5, 7, 11]):
        for j, jj in enumerate([1, 5, 7, 11]):
            g[ii, jj] += ky * c[i, j]
    idx2 = [2, 4, 8, 10]
    flip_pairs = {(0, 1), (1, 0), (0, 3), (3, 0), (1, 2), (2, 1), (2, 3), (3, 2)}
    for i, ii in enumerate(idx2):
        for j, jj in enumerate(idx2):
            value = ky * c[i, j]
            if (i, j) in flip_pairs:
                value = -value
            g[ii, jj] += value
    return g


class ReferenceModel:
    """N-version assembly of one case project (canonical `.rdm` JSON)."""

    def __init__(self, project: dict):
        s = project["structure"]
        self.nodes = {n["id"]: (n["x"], n["y"], n["z"]) for n in s["nodes"]}
        self.sections = s["sections"]
        self.materials = s["materials"]
        self.beams = s["beams"]
        self.loads = s["loads"]
        self.supports = s["supports"]
        n = 6 * len(s["nodes"])
        self.ndof = n
        self.settings = s.get("settings", {})
        self.node_order = [n_["id"] for n_ in s["nodes"]]
        self.node_dof = {nid: 6 * i for i, nid in enumerate(self.node_order)}
        locked = np.zeros(n, dtype=bool)
        for sup in self.supports:
            base = self.node_dof[sup["node_id"]]
            for i, flag in enumerate(sup["locked_dofs"]):
                locked[base + i] = bool(flag)
        self.locked = locked
        self.free = np.flatnonzero(~locked)
        self.k = np.zeros((n, n))
        self.m = np.zeros((n, n))
        self._assemble()

    def _props(self, beam):
        sec = self.sections[beam["section_id"]]
        mat = self.materials[beam["material_id"]]
        return sec, mat

    def _assemble(self):
        shear_on = self.settings.get("shear_deformation", False)
        for beam in self.beams:
            sec, mat = self._props(beam)
            p1 = self.nodes[beam["n1"]]
            p2 = self.nodes[beam["n2"]]
            ex, ey, ez, length = local_axes(p1, p2)
            t = rotation(ex, ey, ez)
            ea = mat["e"] * sec["a"]
            gj = mat["g"] * sec["it"]
            if shear_on:
                av_y, av_z = shear_areas(sec)
                phi_y = 12.0 * mat["e"] * sec["iy"] / (mat["g"] * av_z * length**2)
                phi_z = 12.0 * mat["e"] * sec["iz"] / (mat["g"] * av_y * length**2)
            else:
                phi_y = phi_z = 0.0
            k_loc = local_stiffness(
                ea, gj, mat["e"] * sec["iy"], mat["e"] * sec["iz"], length, phi_y, phi_z
            )
            m_loc = local_mass(mat["rho"], sec["a"], sec["iy"], sec["iz"], sec["it"], length)
            k_glb = t.T @ k_loc @ t
            m_glb = t.T @ m_loc @ t
            base1 = self.node_dof[beam["n1"]]
            base2 = self.node_dof[beam["n2"]]
            dofs = list(range(base1, base1 + 6)) + list(range(base2, base2 + 6))
            for i in range(12):
                for j in range(12):
                    self.k[dofs[i], dofs[j]] += k_glb[i, j]
                    self.m[dofs[i], dofs[j]] += m_glb[i, j]

    def load_vector(self):
        f = np.zeros(self.ndof)
        for load in self.loads:
            if load.get("case") not in (None, "Permanent", "G"):
                continue
            if load.get("kind") == "Nodal":
                forces = load["forces"]
                base = self.node_dof[load["node_id"]]
                f[base : base + 6] += [
                    forces["fx"],
                    forces["fy"],
                    forces["fz"],
                    forces["mx"],
                    forces["my"],
                    forces["mz"],
                ]
        return f

    def solve_static(self):
        f = self.load_vector()
        ff = f[self.free]
        u = np.zeros(self.ndof)
        u[self.free] = np.linalg.solve(self.k[np.ix_(self.free, self.free)], ff)
        reactions = self.k @ u - f
        reactions[~self.locked] = 0.0
        return u, reactions

    def axial_forces(self, u):
        forces = {}
        for beam in self.beams:
            sec, mat = self._props(beam)
            p1 = self.nodes[beam["n1"]]
            p2 = self.nodes[beam["n2"]]
            ex, _ey, _ez, length = local_axes(p1, p2)
            base1 = self.node_dof[beam["n1"]]
            base2 = self.node_dof[beam["n2"]]
            du = np.array([u[base1 : base1 + 3] @ ex, u[base2 : base2 + 3] @ ex])
            local = np.array([du[0], 0, 0, 0, 0, 0, du[1], 0, 0, 0, 0, 0])
            n_tension = mat["e"] * sec["a"] / length * (local[6] - local[0])
            forces[beam["id"]] = n_tension
        return forces

    def solve_modal(self, n_modes=5):
        kf = self.k[np.ix_(self.free, self.free)]
        mf = self.m[np.ix_(self.free, self.free)]
        # Generalized eigen via the Cholesky-based symmetric transform.
        l = np.linalg.cholesky(mf)
        linv = np.linalg.inv(l)
        a = linv @ kf @ linv.T
        a = 0.5 * (a + a.T)
        w2 = np.sort(np.linalg.eigvalsh(a))
        w2 = w2[w2 > 1e-12 * max(w2.max(), 1.0)]
        return [math.sqrt(w) / (2 * math.pi) for w in w2[:n_modes]]

    def solve_buckling(self, u, n_modes=3):
        kfree = self.k[np.ix_(self.free, self.free)]
        g = np.zeros((self.ndof, self.ndof))
        axial = self.axial_forces(u)
        for beam in self.beams:
            p1 = self.nodes[beam["n1"]]
            p2 = self.nodes[beam["n2"]]
            ex, ey, ez, length = local_axes(p1, p2)
            t = rotation(ex, ey, ez)
            g_loc = local_geometric(axial[beam["id"]], length)
            g_glb = t.T @ g_loc @ t
            base1 = self.node_dof[beam["n1"]]
            base2 = self.node_dof[beam["n2"]]
            dofs = list(range(base1, base1 + 6)) + list(range(base2, base2 + 6))
            for i in range(12):
                for j in range(12):
                    g[dofs[i], dofs[j]] += g_glb[i, j]
        gf = g[np.ix_(self.free, self.free)]
        # smallest positive λ of K φ = −λ G φ  →  eigenvalues of K⁻¹(−G).
        vals = np.linalg.eigvals(np.linalg.solve(kfree, -gf))
        vals = np.sort_complex(vals)
        real = np.array([v.real for v in vals if v.imag == 0 and v.real > 1e-12])
        return sorted(real)[:n_modes]


def load_case(case_dir: str, index: int) -> dict:
    prefix = f"case_{index:03d}"
    with open(f"{case_dir}/{prefix}.project.json", encoding="utf-8") as fh:
        project = json.load(fh)
    out = {"project": project, "prefix": prefix}
    try:
        with open(f"{case_dir}/{prefix}.static.json", encoding="utf-8") as fh:
            out["static"] = json.load(fh)
    except FileNotFoundError:
        pass
    try:
        with open(f"{case_dir}/{prefix}.eigen.json", encoding="utf-8") as fh:
            out["eigen"] = json.load(fh)
    except FileNotFoundError:
        pass
    return out
