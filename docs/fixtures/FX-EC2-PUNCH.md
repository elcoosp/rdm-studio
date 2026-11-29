# FX-EC2-PUNCH — Poinçonnement des semelles (§6.4) / Punching shear

Fixture de validation pour `rdm-foundation::ec2` + `rdm-foundation::design` (M16.28–M16.31).
Valeurs vérifiées par les tests `punching_example_geometry_and_beta_match_reference`,
`punching_example_stresses_match_reference`, `punching_shear_reinforcement_follows_eq_6_52`
et les assertions de `pad_flexure_and_shear_match_reference`
(`cargo test -p rdm-foundation --all-features`).

Références : **EN 1992-1-1 §6.4.2** (périmètres de contrôle, u1 à 2d),
**§6.4.3** (W1, expression 6.41 ; k, Table 6.1 ; beta, expression 6.43),
**§6.4.4** (vRd,c), **§6.4.5(3)** (vRd,max = 0.4 nu fcd, nu = 0.6(1 − fck/250)),
**expression 6.52** (armature de poinçonnement, fywd,ef = 250 + 0.25 d <= fywd).
CRd,c = 0.18/gamma_c = 0.12.

---

## Exemple 1 — semelle P1 du pipeline (pad 2.5 × 2.5 × 0.55 m, C30/37, colonne 0.4 × 0.4)

Combinaison C1 : V_Ed = 1800 kN ; M_Ed,y = 67.5 kN·m ; q_Ed = 296.9072165 kPa ;
d moyen = 509 mm ; périmètre de base à 2d = 1.018 m (non tronqué par le bord).

### Trace vérifiée (sortie du code)

| Grandeur | Expression | Valeur |
| --- | --- | --- |
| u0 | 2 (c1 + c2) = 2 (400 + 400) | **1600 mm** |
| u1 | 2 (c1 + c2) + 2 pi (2d) | **7996.2826 mm** |
| W1 (dir. B, expr. 6.41) | c1²/2 + c1 c2 + 4 c2 d + 16 d² + 2 pi d c1 | **6 478 952.53 mm³** |
| k (Table 6.1, colonne carrée) | c1/c2 = 1 | 0.60 |
| **beta** (expr. 6.43, direction B) | 1 + k M_Ed u1 / (V_Ed W1) | **1.027769** |
| Soulagement Delta V_Ed | q_Ed × surface intérieure à u1 | V_Ed,red = **302.249 kN** |
| **v_Ed** | beta V_Ed,red/(u1 d) | **0.076323 MPa** |
| v_Ed,0 (au nu) | beta V_Ed,red/(u0 d) | **0.381437 MPa** |
| k (§6.4.4) | 1 + sqrt(200/509) | 1.626839 |
| rho_l (moyenne géométrique B/L) | sqrt(rho_lx rho_ly) | 0.0015110 |
| vmin = 0.035 k^{3/2} sqrt(fck) | — | 0.397782 MPa (gouverne) |
| **v_Rd,c** | max(0.12 k (100 rho_l fck)^{1/3} ; vmin) | **0.397782 MPa** |
| **v_Rd,max** | 0.4 nu fcd, nu = 0.6(1 − 30/250) = 0.528 | **4.224 MPa** |

Vérifications : **v_Ed = 0.076323 <= v_Rd,c = 0.397782 MPa** → pas d'armature
de poinçonnement (Asw = 0, expr. 6.52 non déclenchée : v_Ed < 0.75 v_Rd,c) ;
**v_Ed,0 = 0.381437 <= v_Rd,max = 4.224 MPa** → nu de colonne vérifié.

## Exemple 2 — cas d'école du test unitaire (C25/30, c1 = c2 = 400 mm, d = 500 mm)

| Grandeur | Valeur |
| --- | --- |
| u1 = 1600 + 2 pi × 1000 | **7883.1853 mm** |
| W1 (expr. 6.41, d = 500) | **6 296 637.06 mm³** |
| k_table (c1/c2 = 1) ; interpolations 0.5→0.45, 2→0.70, 3→0.80 | 0.60 |
| beta (V_Ed = 1500 kN, M_Ed = 200 kN·m, expr. 6.43) | **1.100157** |
| v_Ed = beta V_Ed/(u1 d) | **0.418672 MPa** |
| v_Ed,0 = beta V_Ed/(u0 d) | **2.062795 MPa** |
| v_Rd,max = 0.4 × 0.552 × 16.667 (nu = 0.6(1−25/250)) | **3.6 MPa** |
| k(500) = 1 + sqrt(200/500) (plafond 2.0 ; k(25) = 2.0) | 1.632456 |
| v_Rd,c à rho_l = 0.419 % ; vmin | **0.428621 MPa** ; 0.365006 MPa |
| rho_l plafonné (0.05, 0.02) → cap | 0.02 |

## Exemple 3 — armature 6.52 (test unitaire)

v_Ed = 0.5, v_Rd,c = 0.4, u1 = 7883.1853 mm, sr = 375 mm, d = 500, fywd = 500 :
fywd,ef = min(250 + 0.25×500 ; 500) = 375 MPa ;
**Asw = (v_Ed − 0.75 v_Rd,c) u1 sr / (1.5 fywd,ef) = 788.3185 mm²** (un périmètre).
Sous v_Ed <= 0.75 v_Rd,c : Asw = 0. Plafond fywd,ef : d = 800 → 450 < 500.

---

**Note de validation / Validation note (FR/EN)** : « Valeur de référence pour
le livre de validation / Reference value for the Validation Book. » Chaque
nombre ci-dessus est une assertion exacte d'un test du crate ; les refactorisations
du moteur de poinçonnement doivent reproduire ces valeurs à l'epsilon près.
