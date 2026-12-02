# FX-EC3-ANNEX-AB — Facteurs d'interaction N + M — NF EN 1993-1-1:2005 Annexes A (Tableaux A.1/A.2) et B (Tableaux B.1-B.3), éqs. (6.61)/(6.62).

Poteau HEA 240 sous NEd = -800 kN, MyEd = 120 kN·m, MzEd = 12 kN·m : kyy, kyz, kzy, kzz des deux annexes avec Cm issus du diagramme de moments. Fixture de la session M22.06 (tolérance 1e-4).

- Données et valeurs attendues : [`FX-EC3-ANNEX-AB.json`](FX-EC3-ANNEX-AB.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993-1-1:2005 Annexe A (Tableaux A.1/A.2) et Annexe B (Tableaux B.1-B.3), §6.3.3 (6.61)/(6.62).

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
