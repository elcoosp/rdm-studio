# FX-EC3-BASE — Pieds de poteaux — NF EN 1993-1-8:2005 §6.2.2 (6.2)/(6.3), §6.2.4 Tableau 6.2, §6.2.5 (6.4)-(6.6), §6.2.6.9-6.2.6.12.

Cas articulé (T-stub en compression, fjd, semelle 320x240x20) et cas encastré (méthode du bras de levier, 2 ancrages M24). Fixtures des sessions M22.11-M22.12 (tolérance 1 %).

- Données et valeurs attendues : [`FX-EC3-BASE.json`](FX-EC3-BASE.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993-1-8:2005 6.2.2 (6.2)/(6.3), 6.2.4 Table 6.2, 6.2.5 (6.4)-(6.6), 6.2.6.9-6.2.6.12.

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
