# FX-EC3-ENDPLATE — Assemblage par platine d'extrémité — NF EN 1993-1-8:2005 §6.2.4 (Tableau 6.2), Tableaux 6.4/6.6, §6.2.6.1-6.2.6.7, Tableau 6.11, §6.3.3 (6.29)-(6.31), §5.2.2.5.

Réplique de l'exemple publié du workshop JRC (Weynand et al., Bruxelles 16-17 oct. 2014) : HEB140 / IPE220 / M16 8.8, platine 15 mm. Valeurs publiées Mj,Rd = 22,91 kN·m et Sj,ini = 6234 kN·m/rad reproduites à moins de 0,1 %. Fixture de la session M22.14.

- Données et valeurs attendues : [`FX-EC3-ENDPLATE.json`](FX-EC3-ENDPLATE.json) (générées, déterministes, par `tools/ref/m22_fixture_ref.py`).
- Standard : NF EN 1993-1-8:2005 6.2.4 (Table 6.2), Tableaux 6.4/6.6, 6.2.6.1-6.2.6.7, Tableau 6.11, 6.3.3 (6.29)-(6.31), 5.2.2.5.
- Valeurs publiées à reproduire : `{'m_j_rd_kNm': 22.91, 's_j_ini_kNm_per_rad': 6234}`

## Tolérances de test

Chaque session associe une tolérance explicite (1 % sur les résistances, 1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur propre pour le LTB). Les tests Rust comparent la sortie des crates à ce JSON — jamais l'inverse.
