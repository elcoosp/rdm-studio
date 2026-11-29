# FX-EC2-FLEX — Flexion des semelles (bloc rectangulaire, deux passes) / Footing flexure

Fixture de validation pour `rdm-foundation::ec2` + `rdm-foundation::design` (M16.25–M16.31).
Valeurs vérifiées par les tests `pad_flexure_and_shear_match_reference`,
`strip_flexible_uses_stress_block`, `strip_rigid_switches_to_stm_tie`,
`pad_flexure_example_matches_hand_solution`, `flexure_resistance_second_pass_matches_hand_values`,
`anchorage_chain_matches_hand_values`, `one_way_shear_matches_hand_value`
(`cargo test -p rdm-foundation --all-features`).

Références : **EN 1992-1-1 §6.1** (bloc rectangulaire 0.8x, eta = 1.0 pour
fck <= 50, z = d − 0.4x), **§9.2.1.1** (As,min = max(0.26 fctm/fyk ; 0.0013) b d,
expr. 9.1N ; As,max = 0.04 Ac), **§6.2.2** (effort tranchant), **§8.4.2/8.4.3**
(ancrage), **§4.4.1** (enrobage). Conventions : alpha_cc = 1.0 → fcd = fck/1.5 ;
fyd = fyk/1.15 ; Delta_cdev = 10 mm ; classe structurale S4.

---

## Exemple 1 — semelle isolée P1 (pad 2.5 × 2.5 × 0.55 m, C30/37, fyk 500, XC2)

Combinaison gouvernante C1 (q_Ed = 296.9072165 kPa, A' = 6.0625 m²).
Encastrement c_nom = 35 mm (c_min,b = 12, c_min,dur = 25 XC2, +10) ;
**d = 550 − 35 − 6 = 509 mm**.

### Trace des deux directions (sortie vérifiée du code)

| Grandeur | Direction B | Direction L |
| --- | --- | --- |
| M_Ed uniforme (sigma a²/2, a = 1.05 m) | 163.6701 kN·m/m | 163.6701 kN·m/m |
| M_Ed triangulaire | 153.0643 kN·m/m (e_B = 0.0375) | 163.6701 kN·m/m (e_L = 0) |
| **M_Ed retenu** | **163.6701 kN·m/m** | **163.6701 kN·m/m** |
| x (bloc rectangulaire) | 52.2473 mm | 52.2473 mm |
| z = d − 0.4x | 488.1011 mm | 488.1011 mm |
| As,req = M_Ed/(fyd z) | **751.635 mm²/m** | **751.635 mm²/m** |
| As,min (§9.2.1.1) | **766.637 mm²/m** (gouverne) | 766.637 mm²/m |
| Barres retenues | **17 × HA12, s = 151.125 mm** | 17 × HA12, s = 151.125 mm |
| As,prov | 1922.7 mm²/m | 1922.7 mm²/m |
| **M_Rd = As fyd z** | **408.0313 kN·m/m** | 408.0313 kN·m/m |

Effort tranchant (section critique à d du nu de colonne) : a_crit = 0.541 m ;
V_Ed = 160.6268 kN/m ; k = 1.626839 ; rho_l = 0.0015110 ; vRd,c = **0.397782 MPa**
(plateau vmin) → V_Rd,c = 202.4713 kN/m ; utilisation 0.793331.

Ancrage (§8.4.2/8.4.3) : fbd = 2.25 · eta1 · eta2 · fctd = **3.041292 MPa** ;
lb,rqd = (phi/4)(fyd/fbd) = **428.880 mm** ; longueur disponible 1015 mm ;
utilisation 0.4225. Masse d'acier (barres pleine longueur, 7850 kg/m³) :
**73.3529 kg** ; volume béton 3.4375 m³.

## Exemple 2 — semelle filante souple (largeur 2.0 m, h = 0.4 m, C25/30)

C1 : V = 1.35×250 + 1.5×120 = 517.5 kN/m ; sigma = 258.75 kPa ;
a = 0.8 m > 2d = 0.72 m → **modèle flexion** :
M_Ed = sigma a²/2 = **82.8 kN·m/m** ; d = 360 mm ;
**7 × HA10, s = 153.333 mm** (As,prov = 549.5 mm²/m) ;
**M_Rd = 84.296 kN·m/m**. Armature de répartition longitudinale :
As,min = 470.158 mm²/m → 6 × HA10 (s_max = 400 mm sur b).
Tranchant : a − d = 0.44 m ; V_Ed = 113.85 kN/m ;
vRd,c = 0.403519 MPa (vmin, k = 1.745356) → **145.2669 kN/m**.
Acier : 7 × 1.93 m + 6 × 0.93 m de HA10.

## Exemple 3 — semelle filante rigide (largeur 1.6 m, a = 0.6 m <= 2d = 0.72 m)

**Modèle rigide (bielle-attache / strut-and-tie)** : C1 V = 447 kN/m ;
sigma = 279.375 kPa ; M_face = 50.2875 kN·m/m ;
T = M_face/d = 50.2875/0.36 = **139.6875 kN/m** (bras de levier plein d) ;
As = T/fyd = 321.28 mm²/m < As,min = 480.16 mm²/m → 7 × HA10 (s = 153.333 mm).
Équilibre documenté : T × d = M_face.

## Exemple 4 — solution à la main du bloc rectangulaire (test unitaire C25/30)

M = 158.76 kN·m/m, b = 1000 mm, d = 455 mm : x = **26.8007 mm**,
z = **444.2797 mm**, As = **821.888 mm²/m** ; As,min = 606.870 mm²/m.
Seconde passe (847.8 mm²/m à d = 455) : x = 27.6457 mm, z = 443.9417 mm,
**M_Rd = 163.6408 kN·m/m**. Ancrage C25/30 phi 16 : fbd = 2.693212 MPa,
lb,rqd = 645.746 mm. Tranchant d = 455, rho = 0.186 % : k = 1.662994,
vRd,c = 0.375296 MPa.

---

**Note de validation / Validation note (FR/EN)** : « Valeur de référence pour
le livre de validation / Reference value for the Validation Book. » Chaque
nombre ci-dessus est une assertion exacte d'un test du crate ; toute
modification du moteur EC2 doit les reproduire (epsilons des tests : 1e-3 à 1e-2).
