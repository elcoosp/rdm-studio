//! M17.09–M17.10 — Validation Book builder.
//!
//! Joins the live 41-benchmark suite ([`crate::run_validation_suite`]) with
//! the bilingual metadata table below (plain-language inputs + the normative
//! reference source) and produces the serialisable book the static docs
//! page renders. The `tests/validation_book.rs` suite fails when any suite
//! id is missing from the metadata table or any reference/inputs field is
//! empty — the M17.10 "zero entries without source" guarantee.

use crate::BenchResult;

/// One benchmark's documentation row (M17.10 content pass).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BenchMeta {
    /// Stable benchmark id, matching [`BenchResult::id`].
    pub id: &'static str,
    /// French plain-language description of the inputs.
    pub inputs_fr: &'static str,
    /// English plain-language description of the inputs.
    pub inputs_en: &'static str,
    /// Normative / textbook reference of the closed-form value.
    pub reference: &'static str,
}

/// Debard's RDM – Flexion course (IUT du Havre), the source the R-series
/// closed forms follow.
const DEBARD: &str =
    "Debard, « RDM – Flexion », IUT du Havre (https://www.iut.univ-lehavre.fr) — cours en ligne";
const EN1990: &str = "NF EN 1990 (Eurocode – Bases de calcul)";
const EN1993: &str = "NF EN 1993-1-1 (Eurocode 3 – Règles générales)";

/// The full metadata table, one row per suite id.
pub const BENCH_META: &[BenchMeta] = &[
    BenchMeta {
        id: "R01",
        inputs_fr: "Poutre isostatique de portée L, charge ponctuelle P à mi-portée : réaction d'appui.",
        inputs_en: "Simply supported beam, span L, point load P at midspan: support reaction.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R02",
        inputs_fr: "Poutre isostatique, charge uniforme q sur toute la portée : réaction qL/2.",
        inputs_en: "Simply supported beam, uniform load q over the span: reaction qL/2.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R03",
        inputs_fr: "Poutre isostatique UDL : réaction totale R = qL (somme des deux appuis).",
        inputs_en: "Simply supported beam UDL: total reaction R = qL (both supports).",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R04",
        inputs_fr: "Console encastrée, charge P en tête : flèche δ = PL³/3EI.",
        inputs_en: "Cantilever with tip load P: deflection δ = PL³/3EI.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R05",
        inputs_fr: "Console, moment M appliqué en tête : rotation θ = ML/EI.",
        inputs_en: "Cantilever with tip moment M: rotation θ = ML/EI.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R06",
        inputs_fr: "Poutre bi-encastrée sous UDL : moment d'extrémité M = qL²/12.",
        inputs_en: "Fixed-fixed beam under UDL: end moment M = qL²/12.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R07",
        inputs_fr: "Barre tendue axiale : allongement δ = NL/(EA).",
        inputs_en: "Axial bar under tension: elongation δ = NL/(EA).",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R08",
        inputs_fr: "Barre soumise à la torsion : rotation θx = MT·L/(G·It).",
        inputs_en: "Bar under torsion: rotation θx = MT·L/(G·It).",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R09",
        inputs_fr: "Console Timoshenko (cisaillement inclus) : flèche augmentée.",
        inputs_en: "Timoshenko cantilever (shear flexibility included): increased deflection.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R10",
        inputs_fr: "Barre libre chauffée de ΔT : allongement thermal α·L·ΔT sans contrainte.",
        inputs_en: "Free bar heated by ΔT: thermal elongation α·L·ΔT, zero stress.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R11",
        inputs_fr: "Barre bloquée chauffée de ΔT : effort axial N = EA·α·ΔT.",
        inputs_en: "Fully restrained bar heated by ΔT: axial force N = EA·α·ΔT.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R12",
        inputs_fr: "Appui descendu de 10 mm sur poutre continue : réaction au milieu.",
        inputs_en: "10 mm support settlement on a continuous beam: mid support reaction.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R13",
        inputs_fr: "UDL partielle sur une demi-portée : réaction R1.",
        inputs_en: "Partial UDL over half the span: reaction R1.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R14",
        inputs_fr: "Barre tension-only comprimée : effort résiduel nul (rigité désactivée).",
        inputs_en: "Tension-only member in compression: residual force collapses to zero.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R15",
        inputs_fr: "Portique plan 2D sous UDL : réaction verticale qL/2 par pied.",
        inputs_en: "2D plane frame under UDL: vertical reaction qL/2 per footing.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R16",
        inputs_fr: "Console à inertie linéaire variable (haunch) : flèche moyenne I.",
        inputs_en: "Cantilever with linearly tapered depth (haunch): mean-I deflection.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R17",
        inputs_fr: "Console avec moment de bout : δ = ML²/2EI.",
        inputs_en: "Cantilever with end moment: δ = ML²/2EI.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R18",
        inputs_fr: "Charge P au quart de portée (a/L = 0,25) : réaction d'appui A.",
        inputs_en: "Point load P at a/L = 0.25: support reaction A.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R19",
        inputs_fr: "Charge P à mi-portée : chaque appui reprend P/2.",
        inputs_en: "Point load P at midspan: each support carries P/2.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R20",
        inputs_fr: "Poutre 2 travées continues sous UDL : réaction d'appui intermédiaire.",
        inputs_en: "Two-span continuous beam under UDL: intermediate support reaction.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R21",
        inputs_fr: "Linéarité élastique : tripler q triple la flèche.",
        inputs_en: "Elastic linearity: tripling q triples the deflection.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R22",
        inputs_fr: "Charge symétrique : réactions égales R1 = R2.",
        inputs_en: "Symmetric loading: equal reactions R1 = R2.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R23",
        inputs_fr: "Équilibre global : la somme des réactions verticales égale ΣFz.",
        inputs_en: "Global equilibrium: total vertical reactions equal ΣFz.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R24",
        inputs_fr: "Poutre isostatique UDL : moment à mi-portée qL²/8.",
        inputs_en: "Simply supported UDL: midspan moment qL²/8.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R25",
        inputs_fr: "Compactage mémoire : 6 DDL par nœud (3 translations + 3 rotations).",
        inputs_en: "Memory layout: 6 DOFs per node (3 translations + 3 rotations).",
        reference: "Architecture interne — ARCHITECTURE.md §5 (12-DOF frame element)",
    },
    BenchMeta {
        id: "R26",
        inputs_fr: "Gradient thermique sur section bloquée : moment fixé.",
        inputs_en: "Through-depth thermal gradient on a restrained section: fixed-end moment.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R27",
        inputs_fr: "Gradient thermique libre : la somme des réactions reste nulle.",
        inputs_en: "Thermal gradient on a free structure: reaction sums stay zero.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R28",
        inputs_fr: "Barre tension-only tendue : raideur pleine, δ = NL/EA.",
        inputs_en: "Tension-only member in tension: full stiffness, δ = NL/EA.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R29",
        inputs_fr: "Buton compression-only comprimé : raideur pleine ; tendu : désactivée.",
        inputs_en: "Compression-only strut in compression: full stiffness; in tension: none.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "R30",
        inputs_fr: "Combinaison 1,35G + 1,50Q : superposition linéaire des cas élémentaires.",
        inputs_en: "1.35G + 1.50Q combination: linear superposition of elementary cases.",
        reference: EN1990,
    },
    BenchMeta {
        id: "E01",
        inputs_fr: "Résistance axiale plastique Npl,Rd = A·fy/γM0.",
        inputs_en: "Plastic axial resistance Npl,Rd = A·fy/γM0.",
        reference: EN1993,
    },
    BenchMeta {
        id: "E02",
        inputs_fr: "Résistance au cisaillement Vpl,Rd = Av·fy/(√3·γM0).",
        inputs_en: "Plastic shear resistance Vpl,Rd = Av·fy/(√3·γM0).",
        reference: EN1993,
    },
    BenchMeta {
        id: "E03",
        inputs_fr: "Moment résistant élastique Mc,Rd = Wel·fy/γM0.",
        inputs_en: "Elastic bending resistance Mc,Rd = Wel·fy/γM0.",
        reference: EN1993,
    },
    BenchMeta {
        id: "E04",
        inputs_fr: "Coefficient d'élancement ε = √(235/fy).",
        inputs_en: "Yield-dependent slenderness coefficient ε = √(235/fy).",
        reference: EN1993,
    },
    BenchMeta {
        id: "E05",
        inputs_fr: "Pondération 6.10 : γG = 1,35 pour G défavorable.",
        inputs_en: "Expression 6.10 weighting: γG = 1.35 for unfavourable G.",
        reference: EN1990,
    },
    BenchMeta {
        id: "E06",
        inputs_fr: "Méthode 6.10a/b : deux recettes ULS générées.",
        inputs_en: "Expression 6.10a/b method: two ULS recipes generated.",
        reference: EN1990,
    },
    BenchMeta {
        id: "E07",
        inputs_fr: "Facteur de combinaison recommandé ψ0(Q) = 0,7.",
        inputs_en: "Recommended combination factor ψ0(Q) = 0.7.",
        reference: EN1990,
    },
    BenchMeta {
        id: "E08",
        inputs_fr: "Interaction bioxiale C1(ψ=0) selon Table 6.3.",
        inputs_en: "Biaxial interaction exponent C1(ψ=0) per Table 6.3.",
        reference: EN1993,
    },
    BenchMeta {
        id: "E09",
        inputs_fr: "Annexe nationale française : γM0 = 1,0.",
        inputs_en: "French national annex: γM0 = 1.0.",
        reference: "NF EN 1993-1-1/NA (Annexe nationale française)",
    },
    BenchMeta {
        id: "E10",
        inputs_fr: "Flambement torsionnel Ncr,T (Saint-Venant + Wagner).",
        inputs_en: "Torsional buckling Ncr,T (St-Venant + Wagner terms).",
        reference: EN1993,
    },
    BenchMeta {
        id: "E11",
        inputs_fr: "Élément de classe 4 : bornage du coefficient ρ effectif.",
        inputs_en: "Class 4 section: effective-section ρ coefficient clamping.",
        reference: EN1993,
    },
    BenchMeta {
        id: "RDM6-01",
        inputs_fr: "Poutre continue à 4 travées encastrée aux deux extrémités sous UDL et charge ponctuelle : flèche v5.",
        inputs_en: "Four-span continuous beam clamped at both ends under UDL and point load: deflection v5.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "RDM6-02",
        inputs_fr: "Poutre continue sous charge uniforme, triangulaire et ponctuelle : flèche v4.",
        inputs_en: "Continuous beam under uniform, triangular and point loads: deflection v4.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "RDM6-03",
        inputs_fr: "Poutre bi-encastrée avec rotule intérieure et double charge triangulaire : flèche v2.",
        inputs_en: "Doubly clamped beam with internal hinge and double triangular load: deflection v2.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "RDM6-04",
        inputs_fr: "Poutre bi-encastrée sur appui simple élastique k sous charge trapézoïdale : flèche v2.",
        inputs_en: "Doubly clamped beam on elastic spring support k under trapezoidal load: deflection v2.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "RDM6-05",
        inputs_fr: "Poutre hyperstatique avec tassement d'appui imposé d = −1 mm : réaction F3y.",
        inputs_en: "Statically indeterminate beam with imposed support settlement d = −1 mm: reaction F3y.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "RDM6-06",
        inputs_fr: "Poutre sur appui élastique en rotation k = 50 kN·m/° sous UDL : moment M1z.",
        inputs_en: "Beam with elastic rotational spring support k = 50 kN·m/° under UDL: moment M1z.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "RDM6-07",
        inputs_fr: "Console à section en T asymétrique sous UDL : flèche en bout v2.",
        inputs_en: "Asymmetric T-section cantilever under UDL: tip deflection v2.",
        reference: DEBARD,
    },
    BenchMeta {
        id: "RDM6-08",
        inputs_fr: "Poutre encastrée-appuyée sous poids propre : abscisse x* du maximum de flèche.",
        inputs_en: "Propped cantilever under self-weight: position x* of maximum deflection.",
        reference: DEBARD,
    },
];

/// Serialisable Validation Book entry (M17.09 JSON contract).
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct BookEntry {
    /// Stable benchmark id.
    pub id: &'static str,
    /// Human title (from the live suite).
    pub title: &'static str,
    /// French plain-language inputs.
    pub inputs_fr: &'static str,
    /// English plain-language inputs.
    pub inputs_en: &'static str,
    /// Normative / textbook reference of the closed form.
    pub reference: &'static str,
    /// Expected closed-form value.
    pub expected: f64,
    /// Live computed value at generation time.
    pub computed: f64,
    /// Relative error.
    pub error: f64,
    /// Tolerance applied (relative).
    pub tolerance: f64,
    /// Unit annotation.
    pub unit: &'static str,
    /// Pass verdict at generation time.
    pub passed: bool,
    /// Commit the book was generated at (`dirty` in a working tree).
    pub commit: String,
}

/// The serialisable Validation Book.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ValidationBook {
    /// Milestone coverage note.
    pub milestone: &'static str,
    /// Generation commit.
    pub commit: String,
    /// All entries, suite order.
    pub entries: Vec<BookEntry>,
}

/// Builds the book from the live suite + metadata table.
///
/// # Panics
///
/// Never: a suite id missing from [`BENCH_META`] is *skipped* here and
/// reported by the exhaustiveness test instead (the generator must always
/// produce a complete page for the ids it knows).
#[must_use]
pub fn build_book(commit: &str) -> ValidationBook {
    let results: Vec<BenchResult> = crate::run_validation_suite();
    let entries = results
        .iter()
        .filter_map(|result| {
            let meta = BENCH_META.iter().find(|m| m.id == result.id)?;
            Some(BookEntry {
                id: result.id,
                title: result.title,
                inputs_fr: meta.inputs_fr,
                inputs_en: meta.inputs_en,
                reference: meta.reference,
                expected: result.expected,
                computed: result.computed,
                error: result.rel_error,
                tolerance: 0.03,
                unit: result.unit,
                passed: result.passed,
                commit: commit.to_owned(),
            })
        })
        .collect();
    ValidationBook {
        milestone: "M0–M16 closed-form suite (49 live entries) — see docs/fixtures and tools/diff for the M15/M16 benchmark families",
        commit: commit.to_owned(),
        entries,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// M17.10 Done criterion: zero entries without a source — every live
    /// suite id must have a metadata row with a non-empty reference and
    /// bilingual inputs.
    #[test]
    fn every_suite_id_has_a_documented_source() {
        let results = crate::run_validation_suite();
        assert!(!results.is_empty(), "suite ran");
        for result in &results {
            let meta = BENCH_META
                .iter()
                .find(|m| m.id == result.id)
                // R5-ratified: build-time benchmark-table invariant — every
                // result must have a metadata row; panic is the intended
                // developer assertion, not runtime physics.
                .unwrap_or_else(|| panic!("benchmark {} has no metadata row", result.id));
            assert!(
                !meta.reference.trim().is_empty(),
                "{} has an empty reference",
                result.id
            );
            assert!(
                !meta.inputs_fr.trim().is_empty() && !meta.inputs_en.trim().is_empty(),
                "{} has empty bilingual inputs",
                result.id
            );
        }
        assert_eq!(
            BENCH_META.len(),
            results.len(),
            "metadata table and live suite drift (dead or missing rows)"
        );
    }

    /// The built book contains every entry with a pass verdict and commit.
    #[test]
    fn book_is_complete_and_passing() {
        let book = build_book("test");
        assert_eq!(book.entries.len(), crate::run_validation_suite().len());
        for entry in &book.entries {
            assert!(entry.passed, "{} failed the live suite", entry.id);
            assert_eq!(entry.commit, "test");
            assert!(entry.tolerance > 0.0);
        }
    }
}
