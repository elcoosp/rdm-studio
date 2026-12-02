# FX-EC3-LTB — Déversement (LTB) — NF EN 1993-1-1:2005 §6.3.2.2 (6.56) et §6.3.2.3 (6.57)-(6.58).

Quatre cas : moment uniforme (vérifié par un calcul propre en valeurs propres), gradient ψ = 0 (C1 = 1,77), effet de position de charge (C2·zg), méthode spéciale avec fz. Fixture des sessions M22.01–M22.02.

- Données et valeurs attendues : [`FX-EC3-LTB.json`](FX-EC3-LTB.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993-1-1:2005 §6.3.2.2 (6.56), §6.3.2.3 (6.57)-(6.58), Tableaux 6.3-6.6.

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
