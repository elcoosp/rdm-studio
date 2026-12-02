# FX-JRC-EC3 — Banc de validation B — workshop JRC 2014 (assemblages, feu) + flambement recalculé.

Renvois vers FX-EC3-ENDPLATE et FX-EC3-FIRE (valeurs publiées) et cas HEA 200 recalculé. Fixture de la session M22.38 (Validation Book).

- Données et valeurs attendues : [`FX-JRC-EC3.json`](FX-JRC-EC3.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : JRC workshop 'Design of steel buildings with worked examples' (Brussels, 16-17 Oct 2014) - joints (Weynand) et fire (Zhao) modules.

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
