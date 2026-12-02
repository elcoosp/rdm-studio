# FX-SCI-WORKED — Banc de validation A — méthodologie SCI P399 (portiques EN 1993-1-1).

Exemples recalculés par le script N-version (flexion du chevron, §6.3.2.4, longueurs stables BB en renvoi). Fixture de la session M22.37 (Validation Book).

- Données et valeurs attendues : [`FX-SCI-WORKED.json`](FX-SCI-WORKED.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : SCI P399 'Design of steel portal frame buildings to Eurocode 3' (2015), sections 8-9 et annexe C ; exemple recalculé (valeurs N-version).
- Source publique : https://steelconstruction.info/upload/Wiki-Files/4/45/SCI_P399.pdf

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
