# FX-EC7-DA — Approche de calcul 1 (GEO) : ensembles C1 / C2 / Design Approach 1 combination sets

Fixture de validation pour `rdm-foundation::combinations` + `rdm-eurocode::en1990::geo_da1_combinations`
et le pipeline `design::design_footing` (M16.18, M16.22).
Valeurs vérifiées par les tests `pad_design_matches_reference_trace`
(`cargo test -p rdm-foundation --all-features`).

Références : **EN 1990 Annexe A1 (A1/A2), EN 1997-1 Annexe A (M1/M2, R1)** ;
facteurs M2 français 1.25 / 1.25 / 1.4 ; `gamma_R;h = 1.1` (AN française, §6.5.3).

---

## 1. Ensembles de combinaisons / Combination sets

| Set | Actions (A) | Sol (M) | Résistances (R) |
| --- | --- | --- | --- |
| **C1** = A1 + M1 + R1 | gamma_G = 1.35, gamma_Q = 1.5 | gamma_phi' = 1.0 (sur tan phi'), gamma_c' = 1.0, gamma_cu = 1.0 | R1 |
| **C2** = A2 + M2 + R1 | gamma_G = 1.0, gamma_Q = 1.3 | gamma_phi' = 1.25, gamma_c' = 1.25, gamma_cu = 1.4 | R1 |

SLS : caractéristique (6.14b) et quasi-permanente (6.16b, psi2 = 0.3).
Les facteurs M s'appliquent sur `tan phi'` (jamais sur phi') :
`tan phi'_d = tan phi'_k / gamma_phi'`.

## 2. Table de charges (semelle P1, pad 2.5 × 2.5 × 0.55 m, colonne 0.4 × 0.4)

| Action | Type | V [kN] | Hx [kN] | My [kN·m] |
| --- | --- | --- | --- | --- |
| G | permanente | 1000 | 0 | 50 |
| Q | variable | 300 | 25 | 0 |

## 3. Vérification pondérée / Worked check

| Combinaison | V_Ed | H_Ed | M_Ed,y |
| --- | --- | --- | --- |
| C1 | 1.35×1000 + 1.5×300 = **1800 kN** | 1.5×25 = 37.5 kN | 1.35×50 = 67.5 kN·m |
| C2 | 1.0×1000 + 1.3×300 = **1390 kN** | 1.0×25 = 25 kN | 1.0×50 = 50 kN·m |
| SLS char. | 1300 kN | — | — |
| SLS q.p. | 1090 kN | — | — |

## 4. Portance C1 (jeu M1) — trace vérifiée

e_B = 67.5/1800 = 0.0375 m ; B' = 2.425 m ; L' = 2.5 m ; **A' = 6.0625 m²** ;
q_Ed = 1800/6.0625 = **296.9072165 kPa**.
M1 (phi'_d = 25°) : Nq = 10.662142388 ; sq = 1.409939714 (rectangulaire,
0.3 B'/L' = 0.291) ; sc = 1.452367128 ; sgamma = 0.291 ; iq = 0.969289330 ;
ic = 0.966110877 ; igamma = 0.949240611 ; dq = dgamma = 1.
**q_Rd(C1) = 607.9659254 kPa** ; utilisation **0.488361607**.

## 5. Portance C2 (jeu M2) — trace vérifiée

e_B = 50/1390 = 0.035971223 m ; B' = 2.428057554 m ; A' = 6.070143885 m² ;
q_Ed = **228.9896296 kPa**.
M2 : tan phi'_d = tan 25°/1.25 → phi'_d ≈ 20.46° (atan, jamais 25/1.25) ;
Nq = 6.697592059 ; sq = 1.339459908 ; sc = 1.399039447 ;
sgamma = 0.291366906 ; iq = 0.965620642 ; ic = 0.959586627 ; igamma = 0.943252659.
**q_Rd(C2) = 353.7919351 kPa** ; utilisation **0.647243781**.

Comparaison : C2 gouverne la portance (0.647 > 0.488) bien que V soit
plus faible — c'est le résultat attendu de l'approche DA1 (A2+M2).

## 6. Autres vérifications (pills) de la même semelle

| Vérification | C1 | C2 |
| --- | --- | --- |
| Glissement (gamma_R;h Hd / (Vd tan phi'_d + c'_d A')) | ratio 0.048793 | ratio 0.068305 |
| Glissement court terme (delta = 0, ca = cu,d) | — | — (sol purement drainé ici) |
| EQU excentricité : 4 max(e/D) = 4×0.0375/2.5 | **0.06** (<= 1) | — |
| Portance SLS (indicatif, M1) | q_char = 214.6032 kPa vs q_Rd(M1) | — |
| Tassement (Das Table 9.2, I = 0.9690476) | 15.4013 mm (indicatif) | — |

---

**Note de validation / Validation note (FR/EN)** : « Valeur de référence pour
le livre de validation / Reference value for the Validation Book. » Les
valeurs C1/C2 ci-dessus sont les assertions exactes de
`pad_design_matches_reference_trace` ; toute refactorisation du moteur DA1
doit reproduire ces nombres à l'epsilon près.
