# docs/INVARIANTS.md — Formula-Independent Mechanical Invariants (Gate G3)

Every property in this catalogue holds **regardless of which normative formula or finite-element formulation is used**. New elements, cross-sections, resistance checks, solvers, and CAD commands must satisfy all applicable invariants via property tests (`proptest`) before any numeric worked-example test is added (`AGENTS.md` R5).

---

## 1. Finite-Element Kernels (`rdm-solver`, `rdm-shell`, `rdm-dyn`)

1. **Stiffness Symmetry:** `K == Kᵀ` to machine precision (`|K_ij - K_ji| ≤ 1e-12 * ||K||`).
2. **Positive Semi-Definiteness:** `xᵀ K x ≥ -1e-12 * ||K|| * ||x||²` for every displacement vector `x`.
3. **Rigid-Body Zero-Energy Modes:** `K · r == 0` (to `1e-11`) for all 6 independent 3D rigid-body modes `r` (3 translations + 3 infinitesimal rotations).
4. **Constant-Strain Patch Test:** Under any uniform strain state `ε₀`, total strain energy satisfies `U = ½ ε₀ᵀ D ε₀ · t · A` to `1e-10` relative error.
5. **Consistent Load & Mass Conservation:**
   - Sum of consistent nodal forces equals total applied pressure load: `Σ F_consistent == p · A`.
   - Sum of translational nodal masses in each axis equals total element mass: `Σ m_trans == ρ · t · A`.
6. **Mesh Refinement Monotonicity:** Under uniform `h`-refinement of a conforming displacement-based element, strain energy converges monotonically toward the closed-form solution.

---

## 2. Cross-Section Properties (`rdm-cad`, `rdm-eurocode`)

1. **Area & Plastic-Elastic Ordering:** `0 < A_v ≤ A` and `W_el ≤ W_pl` along every principal axis.
2. **Principal Inertia Invariants:**
   - Trace invariant: `I_u + I_v == I_y + I_z` (to `1e-12`).
   - Determinant invariant: `I_u · I_v == I_y · I_z − I_yz²` (to `1e-12`).
3. **Homogeneous Geometric Scaling (`λ > 0`):** Scaling all linear dimensions by `λ` scales `A ∝ λ²`, `I ∝ λ⁴`, `W ∝ λ³`, `I_t ∝ λ⁴`, `I_w ∝ λ⁶` (to `1e-12`).
4. **Tensor Covariance Under Rotation:** `rotate(θ₁) ∘ rotate(θ₂) == rotate(θ₁ + θ₂)` (to `1e-12`).
5. **Mirror Symmetry:** Any section symmetric about `y` or `z` satisfies `I_yz == 0` (to `1e-12`).

---

## 3. Normative Resistance & Stability Checks (`rdm-eurocode`, `rdm-foundation`)

1. **Zero-Demand Identity:** `η(0 demand) == 0.0`.
2. **Demand Monotonicity:** `η` is monotonically non-decreasing in every internal demand (`|N|`, `|V|`, `|M|`, `|T|`).
3. **Buckling Length Monotonicity:** `N_b,Rd(L)` and `M_b,Rd(L)` are monotonically decreasing as buckling length `L` increases.
4. **Frame Rotation & Mirror Invariance:** Rotating a planar frame in 3D space or mirroring geometry + loads leaves governing utilization `η` invariant (`1e-10`).
5. **Partial Safety Factor Direction & Homogeneity:**
   - Material partial factors `γ_M ≥ 1.0` divide resistance (never multiply).
   - Degree-1 homogeneous checks satisfy `η(k · D, k · R) == η(D, R)` for `k > 0`.

---

## 4. Load Paths & Global Solvers (`rdm-solver`, `rdm-climate`, `rdm-api`)

1. **Global Static Equilibrium:** `Σ F_applied + Σ R_support == 0` to `1e-6` relative to total applied force/moment in **every** load case and **every** analysis mode.
2. **Linear Superposition:** In linear static analysis, `solve(α F₁ + β F₂) == α · solve(F₁) + β · solve(F₂)` to `1e-11`.
3. **Subdivision Invariance:** Subdividing an unloaded or uniformly loaded Euler-Bernoulli member preserves total applied load, end reactions, and end-release placement (`1e-10`).
4. **Maxwell–Betti Reciprocity:** For any linear elastic structure, `u_ij == u_ji` to `1e-11`.

---

## 5. CAD & Parametric Geometry Commands (`rdm-cad`)

1. **Linear Array Cardinality:** `array_linear(n)` produces `n ×` entity count with uniform pitch.
2. **Non-Destructive Copy:** `copy` never mutates or deletes source entities.
3. **Non-Destructive Isolate:** `isolate` changes visibility/selection state only and never deletes entities.
