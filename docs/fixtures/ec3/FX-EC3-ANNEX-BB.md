# FX-EC3-ANNEX-BB — Longueurs stables — NF EN 1993-1-1:2005 Annexe BB.3.1.1 (BB.5), BB.3.1.2 (BB.6)-(BB.7), BB.3.3.1 (BB.13) ; NcrT conforme à SCI P399 Annexe C.4.

Chevron de portique IPE 450 (S275) avec rotule plastique et refent de la semelle tendue par les pannes : Lm, Lk, Ls. Fixture de la session M22.09 (tolérance 1 %).

- Données et valeurs attendues : [`FX-EC3-ANNEX-BB.json`](FX-EC3-ANNEX-BB.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993-1-1:2005 Annexe BB.3.1.1 (BB.5), BB.3.1.2 (BB.6)-(BB.7), BB.3.3.1 (BB.13); NcrT verifie SCI P399 Annexe C.4.

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
