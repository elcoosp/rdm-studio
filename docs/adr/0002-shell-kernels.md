# ADR 0002 — Shell kernels extracted into `crates/rdm-shell`

- **Status:** accepted (M15.01–M15.05, session 2026-11-29)
- **Deciders:** rdm-studio autonomous engineering session
- **Related:** `docs/roadmap/M15.md` §A/§B, `ARCHITECTURE.md` §5

## Context

M13 shipped the 2D continuum/plate solvers (CST/LST plane elasticity, DKT
plate bending) inside `crates/rdm-solver/src/fem2d.rs`. M15 adds slabs,
shear walls and shells to the 3D scene, so the element technology must be
reusable by a new shell solver without rewriting it (roadmap: "M13's 2D
kernels are extracted into `crates/rdm-shell` and reused, not rewritten").

## Decision

1. **New workspace crate `crates/rdm-shell`** (8th member). The M13 kernels
   moved verbatim: `plane.rs` (CST/LST), `dkt.rs` (DKT). `rdm-solver`
   depends on `rdm-shell`, `fem2d.rs` delegates construction/stress
   recovery to the kernels; the `Fem2dSpec`/`Fem2dReport`/WASM JSON
   contract is unchanged (M13 tests + snapshots green, UI untouched).
2. **`ElementKernel<const N_DOF: usize>` trait** — `stiffness`, `mass`,
   `consistent_load`, `recover_stress` as pure functions writing into
   caller-provided fixed-size arrays. No `Vec`/`Box` in element loops
   (M15.03/15.04; `benches/elements.rs` documents the hot path with
   criterion).
3. **Local frames & transforms (M15.02).** `ShellFrame (e1, e2, n)`:
   `n` from the element diagonal cross products (best-fit for warped
   quads), `e1` from the user reference direction projected on the element
   plane, `e2 = n × e1`. Rotation convention: shell rotational DOFs follow
   the extracted M13 plate slope convention (θx = −∂w/∂y, θy = +∂w/∂x,
   θz likewise = the NEGATIVE of the physical right-hand rotation); the
   element transform therefore applies `R` to translations and `−R` to
   rotations. Frame indifference is verified as `K' = Q·K·Qᵀ` (block
   rotation over 6-DOF nodes) to 1e-10 over 100 random orientations.
4. **MITC4 (M15.06).** Assumed covariant shear field (Dvorkin–Bathe):
   γx linear in η / constant in ξ, γy linear in ξ / constant in η,
   collocated at the tying points (±√3/5, ±√3/5); 2×2 Gauss stiffness.
   Shear rigidity κs·G·t with κs = 5/6. Thin limit verified to t/L = 1e-6.
5. **Drilling membrane (M15.07).** Q4 with Allman edge-bubble enhancement
   driven by the nodal drilling rotations, plus the Hughes–Brezzi
   stabilisation penalty `α·∫(ω + ΣNi·θz_i)² dA` with
   `α = DRILL_STABILISATION · E · t`, `DRILL_STABILISATION = 0.05`
   (5 % of the membrane stiffness scale: keeps the global system
   conditioned while leaving Cook's-membrane accuracy unchanged — test
   evidence in `crates/rdm-shell/tests/patch_locking.rs`).
6. **24×24 flat shell (M15.08).** Local isotropic flat frame: membrane
   (ux, uy, θz) block + MITC4 bending (uz, θx, θy) block, no local
   membrane–bending coupling (exact for isotropic flat shells), then the
   per-node frame transform. Warped quads are projected onto the local
   plane (standard faceting practice; converges with mesh size). Free
   element: exactly 6 zero-energy eigenvalues (dense test).
7. **Triangular shell (M15.15).** Chosen DKT bending + CST membrane +
   Hughes–Brezzi drilling (18 DOF) over a genuine MITC3: the DKT kernel is
   already exact-integrated and benchmark-proven from M13, the CST
   membrane passes the constant-strain patch test by construction, and the
   same drilling penalty removes the spurious mode — one new formulation
   instead of two. Test evidence: patch tests 1e-10, exactly 6 zero modes,
   Navier/Scordelis–Lo/Morley triangle runs (M15.16).
8. **Benchmark references (M15.11–M15.14, `docs/fixtures/`).** Scordelis–Lo
   0.3024; pinched cylinder (L=600, R=300, t=3, E=3e6, ν=0.3, P=1)
   1.8248e-5 (Belytschko); pinched hemisphere w/ 18° hole (R=6.366, t=0.04,
   E=6.825e7, ν=0.3) 0.0924; M-H twisted cantilever (L=12, b=1.1, t=0.32,
   90°, E=29.6e6, ν=0.22, P=1e-6) 0.005424 / 0.001754; Morley 30° skew
   (side 1, a/h=1000, ν=0.3) w·D/(q·a⁴) = 0.408e-3. Load-case notes:
   roof weight loads are global −z surface loads (`set_surface_load`);
   end diaphragms = uy = uz = 0 at the end sections.
9. **Locking-study references.** Cylindrical-bending strip with the exact
   Mindlin closed form `w = 5qL⁴/384D + qL²/(8S)` for the thickness sweep
   (the classical MITC locking test), and the Kirchhoff Navier series for
   the thin aspect sweep (transverse shear < 0.1 % at t/L = 1e-5; the
   Kirchhoff Navier mode solution is exact for the soft-SS plate). A true
   singular point load caps the MITC4 rate at ≈ 1.87; the benchmark
   applies the point load as the consistent a/8×a/8 patch (sinc-factor
   reference), yielding rates ≥ 2.

## Consequences

- `rdm-solver` no longer contains element math; M15.31 (mixed beam–shell
  assembly) reuses `ShellModel` directly.
- The rotation sign convention is crate-local; M15.31 must translate at
  the 6-DOF node boundary (documented in `frames.rs`).
- WASM/TS layers unchanged in Part 1 (kernel extraction is internal).
