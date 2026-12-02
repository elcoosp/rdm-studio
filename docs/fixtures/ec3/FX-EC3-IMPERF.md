# FX-EC3-IMPERF — Imperfections — NF EN 1993-1-1:2005 §5.3.2 (5.5)-(5.7), Tableau 5.1.

phi = phi0·alpha_h·alpha_m pour deux halls, forces horizontales équivalentes, et flèches initiales e0/L du Tableau 5.1. Fixture des sessions M22.21-M22.22.

- Données et valeurs attendues : [`FX-EC3-IMPERF.json`](FX-EC3-IMPERF.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993-1-1:2005 5.3.2 (5.5)-(5.7), Tableau 5.1.

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
