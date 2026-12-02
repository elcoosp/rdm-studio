# FX-EC3-FIRE — Résistance au feu — NF EN 1993-1-2:2004 §4.2.4 (4.22), §4.2.5.1 (4.25), §4.2.5.2 (4.27), courbe ISO 834.

IPE 360 non protégé (ksh = 0,706) et protégé (floc 10 mm, phi = 0,145), intégration pas à pas 3 s ; température critique theta_cr(mu0 = 0,308) = 660 °C. Valeurs de référence du workshop JRC fire design (Zhao, 2012). Fixture de la session M22.27.

- Données et valeurs attendues : [`FX-EC3-FIRE.json`](FX-EC3-FIRE.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993-1-2:2004 4.2.4 (4.22), 4.2.5.1 (4.25), 4.2.5.2 (4.27), courbe ISO 834.

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
