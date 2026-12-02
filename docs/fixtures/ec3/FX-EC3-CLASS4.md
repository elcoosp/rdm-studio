# FX-EC3-CLASS4 — Sections de classe 4 — NF EN 1993-1-5:2006 §4.4 (4.1)-(4.4), Tableaux 4.1/4.2, §4.3(3).

I soudé 620x300x8x10, S235, flexion y-y pure : itération des largeurs efficaces (semelles enConsole, âme fléchie) jusqu'à convergence du psi, décentrement eN. Fixture de la session M22.04 (tolérance 1 %).

- Données et valeurs attendues : [`FX-EC3-CLASS4.json`](FX-EC3-CLASS4.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993-1-5:2006 §4.4 (4.1)-(4.4), Tableaux 4.1/4.2, §4.3(3) eN, §4.6 (4.14).

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
