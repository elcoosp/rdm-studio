# FX-EC2-WOODARMER — Wood–Armer design-moment fixtures (M15.36)

Textbook verification cases for `rdm_shell::mixed::wood_armer` (M15.35/36).
The formulation: bottom steel takes `mx + mxy`, `my + mxy`; top steel the
same on the negated field; a single negative component is zeroed and its
magnitude transferred to the orthogonal direction; when both sums are
negative the design uses the maximum principal moment
`m_avg + sqrt(((mx−my)/2)² + mxy²)` when it sags, else zero. All values
N·m/m, sagging positive; the tests assert to 1e-9 (exact arithmetic).

| Case | mx | my | mxy | Bottom mxb | Bottom myb | Top mxt | Top myt |
|---|---|---|---|---|---|---|---|
| A pure twist | 0 | 0 | +5 | 5 | 5 | 5 | 5 |
| B pure sagging | +10 | +6 | 0 | 10 | 6 | 0 | 0 |
| C pure hogging | −8 | −4 | +1 | 0 | 0 | 7 | 3 |
| D sagging + twist (top both-negative) | +3 | +2 | +5 | 8 | 7 | 2.52 | 2.52 |
| E twist dominating | +3 | +2 | −5 | 7.52 | 7.52 | 2 | 3 |

Implementation notes:

- Case A exercises the twist-only branch: both Wood–Armer sums are `±mxy`,
  the bottom keeps `+5` and the top re-derives `5` through the
  max-principal branch (the principal field of `(0, 0, −5)` sags at +5).
- Case C: the hogging field transfers entirely to the top with the twist
  subtracted; the bottom's both-negative branch evaluates the principal
  `−6 ± 2.236 < 0` and correctly returns zero.
- Case D: the top Wood–Armer sums of the negated field `(−3, −2, −5)` are
  both negative (`−8`, `−7`); the max principal `−2.5 + 5.025 = +2.525`
  sags, so the top carries `(2.525, 2.525)` — the moment ellipse of the
  original field has a hogging lobe of 2.52 (principal `7.52 / −2.52`).
- Case E: the bottom sums are both negative (`−2`, `−3`) and the max
  principal `2.5 + 5.025 = 7.525` sags → `(7.525, 7.525)`; the top sums of
  the negated field stay positive → `(2, 3)`.
- The Wood–Armer ellipse condition `X c² + Y s² ≥ M(θ)` is verified for
  the positive-design cases on 1° increments in the test suite.
