# FX-EC7-BEARING — Portance Annexe D (drainé / non drainé) / Bearing resistance, Annex D

Fixture de validation pour `rdm-foundation::bearing` (M16.22–M16.24).
Valeurs vérifiées par les tests `bearing_factors_reproduce_hand_values_for_25_and_30`,
`drained_example_matches_fixture_value`, `undrained_example_matches_fixture_value`,
`rectangular_shape_factors_follow_annex_d_table`, `inclined_drained_example_matches_reference_trace`
(`cargo test -p rdm-foundation --all-features`).

Référence normative : **EN 1997-1:2004, Annexe D** (méthode analytique —
expressions D.1/D.2, tableau des facteurs de forme). L'Annexe D ne définit
**aucun facteur de profondeur** : `dq = dgamma = 1.0`. `Ngamma = 2 (Nq − 1) tan phi'`.

---

## Exemple 1 — résistance drainée (socle carré, charge centrée)

### Entrées / Inputs

| Grandeur | Symbole | Valeur |
| --- | --- | --- |
| Semelle carrée | B' = L' | 2.5 m × 2.5 m (A' = 6.25 m²) |
| Angle de frottement effectif | phi'_d | 25° |
| Cohésion effective | c'_d | 1.0 kPa |
| Contrainte effective au niveau de fondation | q' | 36 kPa (2.0 m × 18 kN/m³, profil sec) |
| Poids volumique sous la base | gamma' | 18 kN/m³ |
| Effort vertical / horizontal | V / H | 1000 kN / 0 kN |
| Inclinaison de la base | alpha | 0 rad (base horizontale) |

### Trace des facteurs (sortie vérifiée du code)

| Facteur | Expression Annexe D | Valeur |
| --- | --- | --- |
| Nq | exp(pi tan phi') · tan²(45 + phi'/2) | 10.662142388 |
| Nc | (Nq − 1) / tan phi' | 20.720531219 |
| Ngamma | 2 (Nq − 1) tan phi' | 9.011061980 |
| sq | 1 + sin phi' (branche carrée) | 1.422618262 |
| sc | (sq Nq − 1)/(Nq − 1) | 1.466357864 |
| sgamma | 0.7 (carré/circulaire) | 0.7 |
| dq, dgamma | Annexe D (non définis) | 1.0 |
| bq, bc, iq, igamma, ic | H = 0, base horizontale | 1.0 |

### Termes et résultat

| Terme | Calcul | Valeur |
| --- | --- | --- |
| Cohésion | c' Nc bc sc ic = 1.0 × 20.720531219 × 1.466357864 | 30.383714 kPa |
| Surcharge | q' Nq sq dq bq iq = 36 × 10.662142388 × 1.422618262 | 546.053705 kPa |
| Poids de sol | 0.5 gamma' B' Ngamma sgamma dgamma bgamma igamma = 0.5 × 18 × 2.5 × 9.011061980 × 0.7 | 141.924226 kPa |
| **q_Rd = R/A'** | somme des trois termes | **718.3616 kPa** |

Valeur de référence pour le livre de validation / Reference value for the
Validation Book : `q_Rd = 718.3616 kPa` (référence du tour précédent
718.84 kPa, écart < 0.1 %). Le test source garde `epsilon = 1e-3`.

## Exemple 2 — résistance non drainée (court terme, D.3)

| Grandeur | Valeur |
| --- | --- |
| B' = L' (base carrée) | 2.5 m × 2.5 m |
| cu_d | 80 kPa |
| q (surcharge TOTALE, D.3) | 18 kPa |
| sc (carré) | 1.2 |
| bc = ic (H = 0, base horizontale) | 1.0 |
| Terme cohésion | (pi + 2) cu bc sc ic = 5.1416 × 80 × 1.2 = **493.592895 kPa** |
| Terme surcharge | q = 18 kPa |
| **q_Rd** | **511.5929 kPa** |

## Exemple 3 — variante inclinée (même sol, H = 100 kN selon B')

m = 1.5 (exposant de Vesic, B' = L' = 2.5) ; iq = 0.855698 ; igamma = 0.771260 ;
ic = 0.840763 ; **q_Rd = 602.2629 kPa**. Dépassement du bracket
`V + A' c' cot phi' <= H` → erreur typée `NoBearingCapacity` (test
`inclination_beyond_bracket_errors`).

## Facteurs rectangulaires (branche B' < L')

B' = 2.0, L' = 4.0, phi' = 25° : sq = 1 + (B'/L') sin phi' = 1.211299…,
sgamma = 0.3 B'/L' = 0.15, sc = (sq Nq − 1)/(Nq − 1) ; non drainé
sc = 1 + 0.2 B'/L' = 1.1. Facteurs phi' = 30° : Nq = 18.401121951,
Nc = 30.139627599, Ngamma = 20.093084838. Limite phi' = 0 : Nq = 1,
Nc = pi + 2, Ngamma = 0.

---

**Note de validation / Validation note (FR/EN)** : « Valeur de référence pour
le livre de validation / Reference value for the Validation Book. » Toutes les
valeurs ci-dessus sont les assertions exactes des tests du crate
(`crates/rdm-foundation/src/bearing.rs`) ; elles servent de référence
non-régression pour les futures refactorisations du moteur EC7.
