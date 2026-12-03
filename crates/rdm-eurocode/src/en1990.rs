//! EN 1990 (Eurocode 0) load combinations.
//!
//! The solver produces one result vector per elementary case; this module
//! superimposes them into the ULS and SLS combinations of EN 1990 §6.4:
//!
//! - ULS (STR, expression 6.10 with a single leading variable action):
//!   `1.35 * G + 1.50 * V_lead + sum(psi0_j * V_j)` — with only `Q`
//!   present this is the plan's canonical `1.35G + 1.50Q`.
//! - SLS (characteristic combination, expression 6.14b):
//!   `1.00 * G + 1.00 * V_lead + sum(psi0_j * V_j)`.
//!
//! `psi0` values are the EN 1990 Annex A1 Table A1.1 recommended defaults
//! (imposed `Q`: 0.7, wind `W`: 0.6, snow `S`: 0.5). The `Acc` case is
//! solved for display but never enters the static ULS/SLS envelope.

use rdm_model::LoadCase;

/// Extracted normative/numerical constant (`0.6`).
const R2_0_6: f64 = 0.6;
/// Extracted normative/numerical constant (`0.7`).
const R2_0_7: f64 = 0.7;
/// Extracted normative/numerical constant (`1.1475`).
const R2_1_1475: f64 = 1.1475;
/// Extracted normative/numerical constant (`1.35`).
const R2_1_35: f64 = 1.35;
/// Extracted normative/numerical constant (`1.5`).
const R2_1_5: f64 = 1.5;

/// Recommended partial and combination factors of the current edition.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Factors {
    /// Permanent-action partial factor `gamma_G` (ULS).
    pub gamma_g: f64,
    /// Variable-action partial factor `gamma_Q` (ULS, leading case).
    pub gamma_q: f64,
    /// Combination factors per variable case (`psi0`, Annex A1 Table A1.1).
    pub psi0: PsiFactors,
}

impl Default for Factors {
    fn default() -> Self {
        Self {
            gamma_g: R2_1_35,
            gamma_q: R2_1_5,
            psi0: PsiFactors::default(),
        }
    }
}

/// `psi0` combination factors (EN 1990 Annex A1, Table A1.1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PsiFactors {
    /// Imposed loads (category-unspecified default: 0.7).
    pub q: f64,
    /// Wind actions.
    pub w: f64,
    /// Snow loads (sites up to 1000 m a.s.l.).
    pub s: f64,
}

impl Default for PsiFactors {
    fn default() -> Self {
        Self {
            q: R2_0_7,
            w: R2_0_6,
            s: 0.5,
        }
    }
}

/// Kind of serviceability/ultimate combination produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombinationKind {
    /// Ultimate limit state (STR).
    Uls,
    /// Serviceability limit state, characteristic combination.
    Sls,
}

impl CombinationKind {
    /// Short label used in reports.
    pub fn code(self) -> &'static str {
        match self {
            Self::Uls => "ULS",
            Self::Sls => "SLS",
        }
    }
}

/// One superposition recipe: a list of `(elementary case, multiplier)` pairs.
#[derive(Debug, Clone, PartialEq)]
pub struct Combination {
    /// ULS or SLS.
    pub kind: CombinationKind,
    /// Leading variable case (None for a purely permanent model).
    pub leading: Option<LoadCase>,
    /// Multipliers applied to each elementary case.
    pub multipliers: Vec<(LoadCase, f64)>,
}

impl Combination {
    /// Human-readable combination string, e.g. `1.35G + 1.50Q`.
    pub fn label(&self) -> String {
        let mut parts: Vec<String> = Vec::new();
        for (case, factor) in &self.multipliers {
            parts.push(format!("{factor:.2}{}", case.code()));
        }
        parts.join(" + ")
    }
}

/// Builds the ULS and SLS combinations for the set of cases present in the
/// model (permanent `G` is always included).
///
/// Every variable case takes one turn as the leading action; the remaining
/// variable cases enter with their `psi0` factor. With a single variable
/// case this yields exactly `1.35G + 1.50Q` (ULS) and `G + Q` (SLS).
#[rdm_norm_macros::verified(
    clause = "EN1990:6.10-v1",
    oracle = "EN 1990:2002 §6.4.3.3 Eq. (6.10) ULS 1.35G + 1.50Q_lead + 1.5 psi0 Q_j and SLS characteristic (6.14b) G + Q_lead + psi0 Q_j with Annex A1 Table A1.1 psi0",
    by = "audit",
    on = "2026-12-03"
)]
pub fn build_combinations(present: &[LoadCase], factors: &Factors) -> Vec<Combination> {
    let variables: Vec<LoadCase> = present
        .iter()
        .copied()
        .filter(|c| matches!(c, LoadCase::Variable | LoadCase::Wind | LoadCase::Snow))
        .collect();

    let mut combos = Vec::new();
    let leaders: Vec<Option<LoadCase>> = if variables.is_empty() {
        vec![None]
    } else {
        variables.iter().copied().map(Some).collect()
    };

    for leader in leaders {
        // ULS 6.10: 1.35G + 1.50 V_lead + sum gamma_Q·psi0 V_j (MATH-14:
        // accompanying variables carry gamma_Q·psi0, not the bare psi0).
        let mut uls = vec![(LoadCase::Permanent, factors.gamma_g)];
        for &v in &variables {
            let factor = if Some(v) == leader {
                factors.gamma_q
            } else {
                factors.gamma_q * factors.psi0.of(v)
            };
            uls.push((v, factor));
        }
        combos.push(Combination {
            kind: CombinationKind::Uls,
            leading: leader,
            multipliers: uls,
        });

        // SLS characteristic 6.14b: 1.00G + 1.00 V_lead + sum psi0 V_j
        let mut sls = vec![(LoadCase::Permanent, 1.0)];
        for &v in &variables {
            let factor = if Some(v) == leader {
                1.0
            } else {
                factors.psi0.of(v)
            };
            sls.push((v, factor));
        }
        combos.push(Combination {
            kind: CombinationKind::Sls,
            leading: leader,
            multipliers: sls,
        });
    }
    combos
}

impl PsiFactors {
    /// `psi0` of one variable case.
    #[rdm_norm_macros::verified(
        clause = "EN1990:A1.1-psi0-of",
        oracle = "EN 1990:2002 Annex A1 Table A1.1 psi0 recommended values (imposed 0.7, wind 0.6, snow 0.5)",
        by = "audit",
        on = "2026-12-03"
    )]
    pub fn of(self, case: LoadCase) -> f64 {
        match case {
            LoadCase::Variable => self.q,
            LoadCase::Wind => self.w,
            LoadCase::Snow => self.s,
            LoadCase::Permanent | LoadCase::Acceleration => 0.0,
        }
    }
}

// ---------------------------------------------------------------------------

/// One superposition recipe of the v1.7.0 combination builder
/// `(kind, label, weights)`.
pub type CombinationRecipe = (String, String, Vec<(String, f64)>);

/// Builds the full v1.7.0 combination set for the custom load-case table
/// of schema v2: ULS `6.10` (or the `6.10a` + `6.10b` pair), SLS
/// characteristic (6.14b), frequent (6.15b) and quasi-permanent (6.16b).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1990:6.10-v2",
    oracle = "EN 1990:2002 §6.4.3.3 Eqs. (6.10)/(6.10a)/(6.10b) with xi = 0.85 and the SLS characteristic (6.14b), frequent (6.15b) and quasi-permanent (6.16b) combinations with Annex A1 Table A1.1 psi values",
    by = "audit",
    on = "2026-12-03"
)]
pub fn build_combinations_v2(
    cases: &[rdm_model::LoadCaseDef],
    method: rdm_model::CombinationMethod,
) -> Vec<CombinationRecipe> {
    use rdm_model::CaseCategory;
    let mut out: Vec<CombinationRecipe> = Vec::new();
    let permanents: Vec<&rdm_model::LoadCaseDef> = cases
        .iter()
        .filter(|c| c.category == CaseCategory::Permanent)
        .collect();
    let variables: Vec<&rdm_model::LoadCaseDef> = cases
        .iter()
        .filter(|c| {
            matches!(
                c.category,
                CaseCategory::Variable | CaseCategory::Wind | CaseCategory::Snow
            )
        })
        .collect();
    let label_of = |weights: &[(String, f64)]| -> String {
        weights
            .iter()
            .map(|(code, f)| format!("{f:.2}{code}"))
            .collect::<Vec<_>>()
            .join(" + ")
    };
    // Expression 6.10: every variable case takes one turn as leading.
    // MATH-14: accompanying variable actions carry `gamma_Q * psi0` (1.5·psi0,
    // EN 1990 Eq. 6.10), not the bare `psi0`.
    if variables.is_empty() {
        let w: Vec<(String, f64)> = permanents
            .iter()
            .map(|c| (c.code.clone(), R2_1_35))
            .collect();
        out.push(("ULS".to_owned(), label_of(&w), w));
        return out;
    }
    for lead in &variables {
        let mut w: Vec<(String, f64)> = permanents
            .iter()
            .map(|c| (c.code.clone(), R2_1_35))
            .collect();
        w.push((lead.code.clone(), R2_1_5));
        for other in &variables {
            if other.id != lead.id {
                w.push((other.code.clone(), R2_1_5 * other.psi0));
            }
        }
        out.push(("ULS".to_owned(), label_of(&w), w));
    }
    if method == rdm_model::CombinationMethod::Eq610ab {
        // 6.10a + 6.10b alternatives.
        // MATH-14: Eq. 6.10a uses `1.5 * psi0,1` for the leading variable (not
        // `1.5 * max(psi0, 1.0)`), `1.5 * psi0` for the accompanying variables,
        // and Eq. 6.10b applies the reduction factor `xi = 0.85` to the
        // unfavourable permanent actions (`0.85 * 1.35 = 1.1475`) with the
        // accompanying variables at `1.5 * psi0`.
        for lead in &variables {
            let mut wa: Vec<(String, f64)> = permanents
                .iter()
                .map(|c| (c.code.clone(), R2_1_35))
                .collect();
            wa.push((lead.code.clone(), R2_1_5 * lead.psi0));
            for other in &variables {
                if other.id != lead.id {
                    wa.push((other.code.clone(), R2_1_5 * other.psi0));
                }
            }
            out.push(("ULS".to_owned(), format!("6.10a: {}", label_of(&wa)), wa));
            let mut wb: Vec<(String, f64)> = permanents
                .iter()
                .map(|c| (c.code.clone(), R2_1_1475))
                .collect();
            wb.push((lead.code.clone(), R2_1_5));
            for other in &variables {
                if other.id != lead.id {
                    wb.push((other.code.clone(), R2_1_5 * other.psi0));
                }
            }
            out.push(("ULS".to_owned(), format!("6.10b: {}", label_of(&wb)), wb));
        }
    }
    // SLS characteristic (6.14b) & frequent (6.15b): every variable leads in turn.
    for lead in &variables {
        let mut wc: Vec<(String, f64)> = permanents.iter().map(|c| (c.code.clone(), 1.0)).collect();
        wc.push((lead.code.clone(), 1.0));
        for other in &variables {
            if other.id != lead.id {
                wc.push((other.code.clone(), other.psi0));
            }
        }
        out.push(("SLS".to_owned(), label_of(&wc), wc));
        let mut wf: Vec<(String, f64)> = permanents.iter().map(|c| (c.code.clone(), 1.0)).collect();
        wf.push((lead.code.clone(), lead.psi1));
        for other in &variables {
            if other.id != lead.id {
                wf.push((other.code.clone(), other.psi2));
            }
        }
        out.push(("SLS".to_owned(), format!("frequent {}", label_of(&wf)), wf));
    }
    if !variables.is_empty() {
        let mut wq: Vec<(String, f64)> = permanents.iter().map(|c| (c.code.clone(), 1.0)).collect();
        for c in &variables {
            wq.push((c.code.clone(), c.psi2));
        }
        out.push((
            "SLS".to_owned(),
            format!("quasi-perm {}", label_of(&wq)),
            wq,
        ));
    }
    out
}

/// Continuous-beam pattern live-load placement (v1.7.0): all-loaded
/// baseline plus the two alternating checkerboards.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1990:AB.2-patterns",
    oracle = "EN 1990:2002 Annex AB.2(1)B pattern load arrangements (all spans, alternating checkerboards, adjacent pairs)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn pattern_live_loads(n_spans: usize) -> Vec<Vec<f64>> {
    let mut patterns = Vec::new();
    if n_spans == 0 {
        return patterns;
    }
    patterns.push(vec![1.0; n_spans]);
    for offset in 0..2 {
        let alternating: Vec<f64> = (0..n_spans)
            .map(|i| if (i + offset) % 2 == 0 { 1.0 } else { 0.0 })
            .collect();
        patterns.push(alternating);
    }
    // Annex AB.2(1)B b): any two adjacent spans loaded for hogging moments.
    for i in 0..n_spans.saturating_sub(1) {
        let mut pair = vec![0.0; n_spans];
        pair[i] = 1.0;
        pair[i + 1] = 1.0;
        patterns.push(pair);
    }
    patterns
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    #[test]
    fn single_variable_case_matches_canonical_formula() {
        let combos = build_combinations(
            &[LoadCase::Permanent, LoadCase::Variable],
            &Factors::default(),
        );
        assert_eq!(combos.len(), 2);
        let uls = &combos[0];
        assert_eq!(uls.kind, CombinationKind::Uls);
        assert_eq!(uls.label(), "1.35G + 1.50Q");
        assert_abs_diff_eq!(
            uls.multipliers
                .iter()
                .find(|(c, _)| *c == LoadCase::Permanent)
                .map_or(0.0, |(_, f)| *f),
            1.35
        );
        let sls = &combos[1];
        assert_eq!(sls.label(), "1.00G + 1.00Q");
    }

    #[test]
    fn each_variable_case_leads_once_with_psi0_for_others() {
        let cases = [
            LoadCase::Permanent,
            LoadCase::Variable,
            LoadCase::Wind,
            LoadCase::Snow,
        ];
        let combos = build_combinations(&cases, &Factors::default());
        assert_eq!(combos.len(), 6, "3 leaders x (ULS+SLS)");
        let wind_leading_uls = combos
            .iter()
            .find(|c| c.kind == CombinationKind::Uls && c.leading == Some(LoadCase::Wind))
            .unwrap();
        let factor_of = |case: LoadCase| {
            wind_leading_uls
                .multipliers
                .iter()
                .find(|(c, _)| *c == case)
                .map_or(0.0, |(_, f)| *f)
        };
        assert_abs_diff_eq!(factor_of(LoadCase::Wind), 1.5);
        // MATH-14: accompanying variable actions carry gamma_Q·psi0 (1.5·0.7
        // = 1.05 for imposed, 1.5·0.5 = 0.75 for snow) — the former code used
        // the bare psi0 (0.7 / 0.5), which was unconservative by 1.5x.
        assert_abs_diff_eq!(factor_of(LoadCase::Variable), 1.05);
        assert_abs_diff_eq!(factor_of(LoadCase::Snow), 0.75);
    }

    #[test]
    fn acceleration_case_never_enters_combinations() {
        let combos = build_combinations(
            &[
                LoadCase::Permanent,
                LoadCase::Variable,
                LoadCase::Acceleration,
            ],
            &Factors::default(),
        );
        for combo in &combos {
            assert!(
                combo
                    .multipliers
                    .iter()
                    .all(|(c, _)| *c != LoadCase::Acceleration)
            );
        }
    }

    #[test]
    fn permanent_only_model_gets_identity_combinations() {
        let combos = build_combinations(&[LoadCase::Permanent], &Factors::default());
        assert_eq!(combos.len(), 2);
        assert_eq!(combos[0].label(), "1.35G");
        assert_eq!(combos[1].label(), "1.00G");
    }

    /// MATH-14: EN 1990 Eq. 6.10 / 6.10a / 6.10b factors for `G + Q1 + Q2`
    /// with `psi0 = 0.7` (both variables). The accompanying variables carry
    /// `gamma_Q·psi0 = 1.05`, the 6.10a lead uses `1.5·psi0,1 = 1.05`, and
    /// 6.10b reduces the unfavourable permanents to `0.85·1.35 = 1.1475`.
    #[test]
    fn v2_610_610a_610b_apply_gamma_q_psi0_and_xi() {
        use rdm_model::{CaseCategory, LoadCaseDef};
        let cases = vec![
            LoadCaseDef::new(1, "G", CaseCategory::Permanent, 0.0, 0.0, 0.0),
            LoadCaseDef::new(2, "Q1", CaseCategory::Variable, 0.7, 0.5, 0.3),
            LoadCaseDef::new(3, "Q2", CaseCategory::Variable, 0.7, 0.5, 0.3),
        ];
        let recipes = build_combinations_v2(&cases, rdm_model::CombinationMethod::Eq610ab);
        let factor_of = |prefix: &str, code: &str| -> f64 {
            recipes
                .iter()
                .find(|(_, label, _)| label.starts_with(prefix))
                .and_then(|(_, _, w)| w.iter().find(|(c, _)| c == code).map(|(_, f)| *f))
                .unwrap_or(f64::NAN)
        };
        // 6.10 (label has no "6.10a"/"6.10b" prefix): G=1.35, lead=1.5, other=1.05.
        let uls = recipes
            .iter()
            .find(|(_, label, _)| !label.starts_with("6.10"))
            .map(|(_, _, w)| w.clone())
            .expect("6.10 recipe");
        let get = |w: &[(String, f64)], code: &str| {
            w.iter()
                .find(|(c, _)| c == code)
                .map_or(f64::NAN, |(_, f)| *f)
        };
        assert_abs_diff_eq!(get(&uls, "G"), 1.35);
        assert_abs_diff_eq!(get(&uls, "Q1"), 1.5);
        assert_abs_diff_eq!(get(&uls, "Q2"), 1.05);
        // 6.10a: G=1.35, lead=1.05, other=1.05.
        assert_abs_diff_eq!(factor_of("6.10a", "G"), 1.35);
        assert_abs_diff_eq!(factor_of("6.10a", "Q1"), 1.05);
        assert_abs_diff_eq!(factor_of("6.10a", "Q2"), 1.05);
        // 6.10b: G=1.1475, lead=1.5, other=1.05.
        assert_abs_diff_eq!(factor_of("6.10b", "G"), 1.1475);
        assert_abs_diff_eq!(factor_of("6.10b", "Q1"), 1.5);
        assert_abs_diff_eq!(factor_of("6.10b", "Q2"), 1.05);
    }
}

// ---------------------------------------------------------------------------
// v1.7.0 - expression 6.10a/b, SLS frequent & quasi-permanent combinations
// and continuous-beam pattern live loads.

// ---------------------------------------------------------------------------
// M16.18 - GEO Design Approach 1 (EN 1990 §6.4.5.2 + EN 1997-1 Annexe A).
//
// Two factored action sets are combined with two material sets:
// - C1 = A1("+" M1("+" R1): gamma_G,sup 1.35 / gamma_G,inf 1.0 / gamma_Q 1.5
//   with material factors 1.0 (strengths unfactored),
// - C2 = A2("+" M2("+" R1): gamma_G,sup 1.0 / gamma_Q 1.3 with material
//   factors gamma_phi' 1.25 / gamma_c' 1.25 / gamma_cu 1.4.
// The values below are the French National Annex defaults
// (NF EN 1997-1 / NF P 94-261); `GeoNationalAnnex` lets callers override them.

/// National-annex partial-factor set for GEO Design Approach 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoNationalAnnex {
    /// Set A1 partial factor on unfavourable permanent actions (combination C1).
    pub a1_gamma_g_sup: f64,
    /// Set A1 partial factor on favourable permanent actions (combination C1).
    pub a1_gamma_g_inf: f64,
    /// Set A1 partial factor on the leading variable action (combination C1).
    pub a1_gamma_q: f64,
    /// Set A2 partial factor on unfavourable permanent actions (combination C2).
    pub a2_gamma_g_sup: f64,
    /// Set A2 partial factor on favourable permanent actions (combination C2).
    pub a2_gamma_g_inf: f64,
    /// Set A2 partial factor on the leading variable action (combination C2).
    pub a2_gamma_q: f64,
    /// Set M1 factor applied to `tan phi'`, `c'` and `cu` (combination C1).
    pub m1: f64,
    /// Set M2 factor applied to `tan phi'` (combination C2).
    pub m2_gamma_phi: f64,
    /// Set M2 factor applied to `c'` (combination C2).
    pub m2_gamma_cprime: f64,
    /// Set M2 factor applied to `cu` (combination C2).
    pub m2_gamma_cu: f64,
}

impl Default for GeoNationalAnnex {
    /// French National Annex (NF EN 1997-1 / NF P 94-261) values:
    /// C1 = A1(1.35 / 1.0 / 1.5) + M1(1.0) + R1(1.0),
    /// C2 = A2(1.0 / 1.0 / 1.3) + M2(1.25 / 1.25 / 1.4) + R1(1.0).
    fn default() -> Self {
        Self {
            a1_gamma_g_sup: 1.35,
            a1_gamma_g_inf: 1.0,
            a1_gamma_q: 1.5,
            a2_gamma_g_sup: 1.0,
            a2_gamma_g_inf: 1.0,
            a2_gamma_q: 1.3,
            m1: 1.0,
            m2_gamma_phi: 1.25,
            m2_gamma_cprime: 1.25,
            m2_gamma_cu: 1.4,
        }
    }
}

/// One factored GEO DA1 combination (action set A + material set M + R1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoDa1Combination {
    /// Set name: `"C1"` (A1+M1+R1) or `"C2"` (A2+M2+R1).
    pub set: &'static str,
    /// Partial factor on unfavourable permanent actions.
    pub gamma_g_sup: f64,
    /// Partial factor on favourable permanent actions.
    pub gamma_g_inf: f64,
    /// Partial factor on the leading variable action.
    pub gamma_q: f64,
    /// Material factor applied to `tan phi'` by the associated M set.
    pub gamma_phi: f64,
    /// Material factor applied to `c'` by the associated M set.
    pub gamma_cprime: f64,
    /// Material factor applied to `cu` by the associated M set.
    pub gamma_cu: f64,
    /// Factored downward permanent action [`kN`].
    pub v_g_sup: f64,
    /// Factored permanent uplift (positive magnitude, subtracted) [`kN`].
    pub v_g_inf: f64,
    /// Factored variable action [`kN`].
    pub v_q: f64,
}

impl GeoDa1Combination {
    /// Total factored vertical action at the foundation base [`kN`].
    #[must_use]
    pub fn vertical(&self) -> f64 {
        self.v_g_sup - self.v_g_inf + self.v_q
    }

    /// Human-readable label, e.g. `C1: 1.35G + 1.50Q`.
    #[must_use]
    pub fn label(&self) -> String {
        let mut parts = vec![format!("{:.2}G", self.gamma_g_sup)];
        if self.v_g_inf > 0.0 {
            parts.push(format!("{:.2}G_inf", self.gamma_g_inf));
        }
        parts.push(format!("{:.2}Q", self.gamma_q));
        format!("{}: {}", self.set, parts.join(" + "))
    }
}

/// Builds the two GEO Design Approach 1 combinations C1 (A1+M1+R1) and
/// C2 (A2+M2+R1) from the characteristic action resultants.
///
/// `g_sup` is the total downward permanent action, `g_inf` the total
/// permanent uplift (positive magnitude) and `q` the total variable action.
///
/// # Panics
///
/// Never.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1990:6.4.5.2-DA1",
    oracle = "EN 1990:2002 §6.4.5.2 + EN 1997-1:2005 Annex A Design Approach 1 (A1+M1+R1 / A2+M2+R1) with the French NA NF EN 1997-1 / NF P 94-261 factor values",
    by = "audit",
    on = "2026-12-03"
)]
pub fn geo_da1_combinations(
    annex: GeoNationalAnnex,
    g_sup: f64,
    g_inf: f64,
    q: f64,
) -> (GeoDa1Combination, GeoDa1Combination) {
    let c1 = GeoDa1Combination {
        set: "C1",
        gamma_g_sup: annex.a1_gamma_g_sup,
        gamma_g_inf: annex.a1_gamma_g_inf,
        gamma_q: annex.a1_gamma_q,
        gamma_phi: annex.m1,
        gamma_cprime: annex.m1,
        gamma_cu: annex.m1,
        v_g_sup: annex.a1_gamma_g_sup * g_sup,
        v_g_inf: annex.a1_gamma_g_inf * g_inf,
        v_q: annex.a1_gamma_q * q,
    };
    let c2 = GeoDa1Combination {
        set: "C2",
        gamma_g_sup: annex.a2_gamma_g_sup,
        gamma_g_inf: annex.a2_gamma_g_inf,
        gamma_q: annex.a2_gamma_q,
        gamma_phi: annex.m2_gamma_phi,
        gamma_cprime: annex.m2_gamma_cprime,
        gamma_cu: annex.m2_gamma_cu,
        v_g_sup: annex.a2_gamma_g_sup * g_sup,
        v_g_inf: annex.a2_gamma_g_inf * g_inf,
        v_q: annex.a2_gamma_q * q,
    };
    (c1, c2)
}

#[cfg(test)]
mod geo_da1_tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    /// DA1 sets expose the French-NA action factors (A1/A2).
    #[test]
    fn da1_action_factors_match_french_na() {
        let annex = GeoNationalAnnex::default();
        let (c1, c2) = geo_da1_combinations(annex, 1000.0, 0.0, 300.0);
        assert_abs_diff_eq!(c1.gamma_g_sup, 1.35);
        assert_abs_diff_eq!(c1.gamma_g_inf, 1.0);
        assert_abs_diff_eq!(c1.gamma_q, 1.5);
        assert_abs_diff_eq!(c2.gamma_g_sup, 1.0);
        assert_abs_diff_eq!(c2.gamma_q, 1.3);
    }

    /// DA1 material factors: C1 carries M1 (all 1.0), C2 carries M2.
    #[test]
    fn da1_material_factors_match_m1_m2() {
        let annex = GeoNationalAnnex::default();
        let (c1, c2) = geo_da1_combinations(annex, 0.0, 0.0, 0.0);
        assert_abs_diff_eq!(c1.gamma_phi, 1.0);
        assert_abs_diff_eq!(c1.gamma_cprime, 1.0);
        assert_abs_diff_eq!(c1.gamma_cu, 1.0);
        assert_abs_diff_eq!(c2.gamma_phi, 1.25);
        assert_abs_diff_eq!(c2.gamma_cprime, 1.25);
        assert_abs_diff_eq!(c2.gamma_cu, 1.4);
    }

    /// Canonical GEO example: 1000 kN permanent + 300 kN variable gives
    /// V1 = 1800 kN (C1) and V2 = 1390 kN (C2).
    #[test]
    fn da1_vertical_resultants_1800_1390() {
        let (c1, c2) = geo_da1_combinations(GeoNationalAnnex::default(), 1000.0, 0.0, 300.0);
        assert_abs_diff_eq!(c1.vertical(), 1800.0, epsilon = 1e-9);
        assert_abs_diff_eq!(c2.vertical(), 1390.0, epsilon = 1e-9);
        assert_eq!(c1.label(), "C1: 1.35G + 1.50Q");
        assert_eq!(c2.label(), "C2: 1.00G + 1.30Q");
    }

    /// Permanent uplift is subtracted with its own favourable factor.
    #[test]
    fn da1_uplift_uses_favourable_factor() {
        let (c1, c2) = geo_da1_combinations(GeoNationalAnnex::default(), 1000.0, 100.0, 300.0);
        assert_abs_diff_eq!(c1.vertical(), 1800.0 - 100.0, epsilon = 1e-9);
        assert_abs_diff_eq!(c2.vertical(), 1390.0 - 100.0, epsilon = 1e-9);
    }
}
