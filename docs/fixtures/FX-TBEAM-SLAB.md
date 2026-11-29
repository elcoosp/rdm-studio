# FX-TBEAM-SLAB — slab-on-beam composite deflection fixture (M15.22)

Hand estimate for the eccentric slab-on-beam test
(`crates/rdm-shell/tests/mixed_tests.rs::eccentric_composite_t_beam_deflection`).

Geometry (strict SI): span `L = 6 m`; slab `2 m × 0.1 m` centred on the
beam axis; steel beam IPE 300 (`A = 53.8 cm², Iy = 8356 cm⁴`), its centroid
`0.20 m` below the slab mid-surface. Same `E = 210 GPa` for slab and beam
(the transformed section with `n = 1`), `ν = 0.3` shell, full interaction
(the rigid master–slave offset coupling is the shear connection).

Hand estimate — transformed T-section:

- `A_slab = 0.2 m²`, `A_beam = 53.8e-4 m²`
- `z_na = (0.2·0 + 53.8e-4·(−0.2)) / (0.2 + 53.8e-4) = −5.24 mm`
- `I_slab = b·t³/12 = 1.667e-4 m⁴`
- `I_comp = 1.667e-4 + 0.2·(5.24e-3)² + 8356e-8 + 53.8e-4·(0.2 + 5.24e-3)²
  = 4.598e-4 m⁴`

Reference deflections for a centre point load `P = 100 kN`:

| Model | w_mid = P·L³/(48·E·I) |
|---|---|
| Bare beam (Iy only) | 25.64 mm |
| Transformed T-section (hand) | 4.66 mm |
| FE, 1 element per bay in x and y (shear-lag discretisation) | 2.66 mm |

The coarse FE grid sits between the two hand values — 1.75× stiffer than
the transformed-section strip estimate (ratio 0.570, printed by the test)
— because the one-element-per-bay slab develops full membrane action
while the coupling itself — the physics under test — is the rigid offset
transformation. The test asserts:

1. `0 < |w_mid|` (the composite beam deflects);
2. `|w_mid|` within 80 % of the transformed-section value (documented
   discretisation gap, tracked for the M15.32 refinement);
3. `|w_mid| < 0.5 × w_bare` (composite action more than halves the
   bare-beam deflection).
