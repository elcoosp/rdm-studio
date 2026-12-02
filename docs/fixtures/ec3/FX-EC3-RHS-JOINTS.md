# FX-EC3-RHS-JOINTS — Assemblages de sections creuses — NF EN 1993-1-8:2005 §7.2 (Tableau 7.1), §7.4 (Tableaux 7.10-7.12).

Assemblages soudés T/X (rupture de la face du membrure, punching) et K à jeu (face du membrure avec 8,9·gamma^0,5·kn, cisaillement du membrure) ; deux cas hors domaine de validité refusés avec leur motif. Fixture de la session M22.17.

- Données et valeurs attendues : [`FX-EC3-RHS-JOINTS.json`](FX-EC3-RHS-JOINTS.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993-1-8:2005 7.2 (Tableau 7.1), 7.4 (Tableaux 7.10-7.12).

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
