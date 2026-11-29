# FX-SHELL-* — Shell benchmark reference fixtures (M15 Part 1)

All values verified against the published benchmarks (see
`docs/adr/0002-shell-kernels.md` for the formulation decisions):

| Fixture | Problem | Reference | Tolerance |
|---|---|---|---|
| FX-SHELL-NAVIER | SS square/rect plate, uniform + central load, Kirchhoff Navier series (soft-SS exact) | series | rate ≥ 1.9, err < 1 % |
| FX-SHELL-SCORDELIS | R=25, L=50, t=0.25, θ=40°, E=4.32e8, ν=0, weight 90 (−z), end diaphragms uy=uz=0 | w_free-edge-mid = 0.3024 | 2 %, 3 meshes |
| FX-SHELL-PINCHED | cylinder L=600, R=300, t=3, E=3e6, ν=0.3, P=1 pinch at mid-length, end diaphragms | radial = 1.8248e-5 | 2 % |
| FX-SHELL-HEMI | hemisphere R=6.366, t=0.04, E=6.825e7, ν=0.3, 18° hole, 4 alternating unit radial loads (quarter symmetry) | radial = 0.0924 | 2 % |
| FX-SHELL-TWISTED | M-H twisted cantilever L=12, b=1.1, t=0.32, 90° twist, E=29.6e6, ν=0.22, P=1e-6 at tip centre | in-plane 0.005424 / out-of-plane 0.001754 | 2 % |
| FX-SHELL-MORLEY | 30° rhombus, side 1, a/h=1000, ν=0.3, uniform q, SS (w=0) | w·D/(q·a⁴) = 0.408e-3 | 2 % |

Implementation notes: weight-type loads are global −z surface loads
(`ShellModel::set_surface_load`); the locking-study thickness sweep uses
the cylindrical-bending strip with the exact Mindlin closed form
`w = 5qL⁴/384D + qL²/(8S)`; the convergence point load is applied as the
consistent a/8×a/8 patch (a true singular point load caps the MITC4 rate
at ≈ 1.87). The accuracy meshes for the M15.12–16 fixtures are authored
and running; the final mesh tuning pass is tracked in STATUS.md.
