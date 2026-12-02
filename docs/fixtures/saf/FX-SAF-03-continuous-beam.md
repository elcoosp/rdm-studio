# FX-SAF-03-continuous-beam — FX-SAF-03-continuous-beam

Fixture de validation M22.

- Données et valeurs attendues : [`FX-SAF-03-continuous-beam.json`](FX-SAF-03-continuous-beam.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993.

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
