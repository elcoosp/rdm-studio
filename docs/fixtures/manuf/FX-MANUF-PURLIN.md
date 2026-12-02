# FX-MANUF-PURLIN — Pack fabricant — pannes Z/ZC froide-formées, table publique Steelway SBS (2004 NAS Canada, convertie en SI).

w_allow(L) = 8·Mr(Lu = L)/L² avec interpolation linéaire de Mr entre longueurs non-bridées tabulées ; cas d'interpolation 09Z10 à Lu = 9 ft. Pack en mode brouillon. Fixture de la session M22.29.

- Données et valeurs attendues : [`FX-MANUF-PURLIN.json`](FX-MANUF-PURLIN.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : Steelway Building Systems, 'Z-Section Load Table' (LIMIT STATES DESIGN - 2004 NAS Canada), https://steelway.com/wp-content/uploads/SBS_Z-Section-Load-Table-1.pdf (imperial -> SI: 1 kip-ft = 1.35582 kN·m, 1 lb/ft = 1.48816 kg/m, 1 ft = 0.3048 m).
- **Mode brouillon** : PROVISOIRE — à signer par un ingénieur structure avant tout usage en production

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
