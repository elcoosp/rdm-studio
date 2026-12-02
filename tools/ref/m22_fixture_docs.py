#!/usr/bin/env python3
"""Generates the FX-*.md companion documents for the M22 fixture JSONs."""
import json
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
FX = REPO / "docs" / "fixtures"

INTROS = {
    "FX-EC3-LTB": (
        "Déversement (LTB) — NF EN 1993-1-1:2005 §6.3.2.2 (6.56) et §6.3.2.3 (6.57)-(6.58).",
        "Quatre cas : moment uniforme (vérifié par un calcul propre en valeurs propres), "
        "gradient ψ = 0 (C1 = 1,77), effet de position de charge (C2·zg), méthode spéciale "
        "avec fz. Fixture des sessions M22.01–M22.02.",
    ),
    "FX-EC3-CLASS4": (
        "Sections de classe 4 — NF EN 1993-1-5:2006 §4.4 (4.1)-(4.4), Tableaux 4.1/4.2, §4.3(3).",
        "I soudé 620x300x8x10, S235, flexion y-y pure : itération des largeurs efficaces "
        "(semelles enConsole, âme fléchie) jusqu'à convergence du psi, décentrement eN. "
        "Fixture de la session M22.04 (tolérance 1 %).",
    ),
    "FX-EC3-ANNEX-AB": (
        "Facteurs d'interaction N + M — NF EN 1993-1-1:2005 Annexes A (Tableaux A.1/A.2) et "
        "B (Tableaux B.1-B.3), éqs. (6.61)/(6.62).",
        "Poteau HEA 240 sous NEd = -800 kN, MyEd = 120 kN·m, MzEd = 12 kN·m : kyy, kyz, kzy, "
        "kzz des deux annexes avec Cm issus du diagramme de moments. Fixture de la session "
        "M22.06 (tolérance 1e-4).",
    ),
    "FX-EC3-ANNEX-BB": (
        "Longueurs stables — NF EN 1993-1-1:2005 Annexe BB.3.1.1 (BB.5), BB.3.1.2 (BB.6)-(BB.7), "
        "BB.3.3.1 (BB.13) ; NcrT conforme à SCI P399 Annexe C.4.",
        "Chevron de portique IPE 450 (S275) avec rotule plastique et refent de la semelle tendue "
        "par les pannes : Lm, Lk, Ls. Fixture de la session M22.09 (tolérance 1 %).",
    ),
    "FX-EC3-BASE": (
        "Pieds de poteaux — NF EN 1993-1-8:2005 §6.2.2 (6.2)/(6.3), §6.2.4 Tableau 6.2, "
        "§6.2.5 (6.4)-(6.6), §6.2.6.9-6.2.6.12.",
        "Cas articulé (T-stub en compression, fjd, semelle 320x240x20) et cas encastré "
        "(méthode du bras de levier, 2 ancrages M24). Fixtures des sessions M22.11-M22.12 "
        "(tolérance 1 %).",
    ),
    "FX-EC3-ENDPLATE": (
        "Assemblage par platine d'extrémité — NF EN 1993-1-8:2005 §6.2.4 (Tableau 6.2), "
        "Tableaux 6.4/6.6, §6.2.6.1-6.2.6.7, Tableau 6.11, §6.3.3 (6.29)-(6.31), §5.2.2.5.",
        "Réplique de l'exemple publié du workshop JRC (Weynand et al., Bruxelles 16-17 oct. 2014) : "
        "HEB140 / IPE220 / M16 8.8, platine 15 mm. Valeurs publiées Mj,Rd = 22,91 kN·m et "
        "Sj,ini = 6234 kN·m/rad reproduites à moins de 0,1 %. Fixture de la session M22.14.",
    ),
    "FX-EC3-RHS-JOINTS": (
        "Assemblages de sections creuses — NF EN 1993-1-8:2005 §7.2 (Tableau 7.1), "
        "§7.4 (Tableaux 7.10-7.12).",
        "Assemblages soudés T/X (rupture de la face du membrure, punching) et K à jeu (face du "
        "membrure avec 8,9·gamma^0,5·kn, cisaillement du membrure) ; deux cas hors domaine de "
        "validité refusés avec leur motif. Fixture de la session M22.17.",
    ),
    "FX-EC3-FIRE": (
        "Résistance au feu — NF EN 1993-1-2:2004 §4.2.4 (4.22), §4.2.5.1 (4.25), §4.2.5.2 (4.27), "
        "courbe ISO 834.",
        "IPE 360 non protégé (ksh = 0,706) et protégé (floc 10 mm, phi = 0,145), intégration "
        "pas à pas 3 s ; température critique theta_cr(mu0 = 0,308) = 660 °C. Valeurs de "
        "référence du workshop JRC fire design (Zhao, 2012). Fixture de la session M22.27.",
    ),
    "FX-EC3-IMPERF": (
        "Imperfections — NF EN 1993-1-1:2005 §5.3.2 (5.5)-(5.7), Tableau 5.1.",
        "phi = phi0·alpha_h·alpha_m pour deux halls, forces horizontales équivalentes, "
        "et flèches initiales e0/L du Tableau 5.1. Fixture des sessions M22.21-M22.22.",
    ),
    "FX-MANUF-ANCHOR": (
        "Pack fabricant — ancrages (résistances acier uniquement, dérivées des formules "
        "publiées EN 1993-1-8 §3.6.1 et §6.2.2 ; aucune valeur inventée).",
        "Pack en mode brouillon (reviseur humain requis) : M16/M20/M24/M30 en 4.6 et 8.8. "
        "Fixture de la session M22.13.",
    ),
    "FX-MANUF-PURLIN": (
        "Pack fabricant — pannes Z/ZC froide-formées, table publique Steelway SBS "
        "(2004 NAS Canada, convertie en SI).",
        "w_allow(L) = 8·Mr(Lu = L)/L² avec interpolation linéaire de Mr entre longueurs "
        "non-bridées tabulées ; cas d'interpolation 09Z10 à Lu = 9 ft. Pack en mode brouillon. "
        "Fixture de la session M22.29.",
    ),
    "FX-SCI-WORKED": (
        "Banc de validation A — méthodologie SCI P399 (portiques EN 1993-1-1).",
        "Exemples recalculés par le script N-version (flexion du chevron, §6.3.2.4, longueurs "
        "stables BB en renvoi). Fixture de la session M22.37 (Validation Book).",
    ),
    "FX-JRC-EC3": (
        "Banc de validation B — workshop JRC 2014 (assemblages, feu) + flambement recalculé.",
        "Renvois vers FX-EC3-ENDPLATE et FX-EC3-FIRE (valeurs publiées) et cas HEA 200 recalculé. "
        "Fixture de la session M22.38 (Validation Book).",
    ),
}


def main() -> None:
    for json_path in sorted(FX.glob("*/*.json")):
        doc = json.loads(json_path.read_text())
        name = doc.get("fixture", json_path.stem)
        intro_title, intro_body = INTROS.get(
            name, (name, "Fixture de validation M22."))
        lines = [
            f"# {name} — {intro_title}",
            "",
            intro_body,
            "",
            f"- Données et valeurs attendues : [`{json_path.name}`]({json_path.name}) "
            f"(générées, déterministes, par `tools/ref/m22_fixture_ref.py`).",
            f"- Standard : {doc.get('standard', doc.get('source', 'NF EN 1993'))}.",
        ]
        if doc.get("url"):
            lines.append(f"- Source publique : {doc['url']}")
        if doc.get("published_expected"):
            lines.append(f"- Valeurs publiées à reproduire : `{doc['published_expected']}`")
        if doc.get("draft_mode"):
            reviewer = doc.get("reviewer", "")
            lines.append("- **Mode brouillon** : " + reviewer)
        lines += ["", "## Tolérances de test", "",
                  "Chaque session associe une tolérance explicite (1 % sur les résistances, "
                  "1e-3 à 1e-4 sur les facteurs, 2 % sur le rapport forme fermée / valeur "
                  "propre pour le LTB). Les tests Rust comparent la sortie des crates à ce "
                  "JSON — jamais l'inverse.", ""]
        json_path.with_suffix(".md").write_text("\n".join(lines))
        print(json_path.with_suffix(".md").relative_to(REPO))


if __name__ == "__main__":
    main()
