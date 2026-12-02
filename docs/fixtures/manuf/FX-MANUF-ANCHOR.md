# FX-MANUF-ANCHOR — Pack fabricant — ancrages (résistances acier uniquement, dérivées des formules publiées EN 1993-1-8 §3.6.1 et §6.2.2 ; aucune valeur inventée).

Pack en mode brouillon (reviseur humain requis) : M16/M20/M24/M30 en 4.6 et 8.8. Fixture de la session M22.13.

- Données et valeurs attendues : [`FX-MANUF-ANCHOR.json`](FX-MANUF-ANCHOR.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : Résistances acier dérivées des formules publiées EN 1993-1-8:2005 §3.6.1 ( Ft,Rd = 0.9 fub As / gamma_M2 ; Fv,Rd = 0.5 fub As / gamma_M2 ) et §6.2.2 (6.2) (alpha_b = 0.44 - 0.0003 fyb pour les ancrages). Aucune valeur inventée..
- **Mode brouillon** : PROVISOIRE — à signer par un ingénieur structure avant tout usage en production

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
