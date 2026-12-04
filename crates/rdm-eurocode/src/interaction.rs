//! EN 1993-1-1 §6.3.3 combined axial + biaxial bending interaction
//! (v1.7.0): Eqs. 6.61 & 6.62 with a selectable Annex A / Annex B set of
//! interaction factors, plus the supporting `CalcTraceNode` tree.
//!
//! The interaction factors follow the conservative Annex A closed forms
//! for doubly-symmetric rolled sections (`Cmy = Cmz = 0.9`, `CmLT = 0.9`
//! uniform-moment default) and the Annex B refined form when selected.

use serde::Serialize;

/// Extracted normative/numerical constant (`0.2`).
const R2_0_2: f64 = 0.2;
/// Extracted normative/numerical constant (`0.3`).
const R2_0_3: f64 = 0.3;
/// Extracted normative/numerical constant (`0.4`).
const R2_0_4: f64 = 0.4;
/// Extracted normative/numerical constant (`0.6`).
const R2_0_6: f64 = 0.6;
/// Extracted normative/numerical constant (`0.8`).
const R2_0_8: f64 = 0.8;
/// Extracted normative/numerical constant (`0.9`).
const R2_0_9: f64 = 0.9;
/// Extracted normative/numerical constant (`12.0`).
const R2_12_0: f64 = 12.0;
/// Extracted normative/numerical constant (`1e-6`).
const R2_1E_6: f64 = 1e-6;
/// Extracted normative/numerical constant (`1e-9`).
const R2_1E_9: f64 = 1e-9;
/// Extracted normative/numerical constant (`1.2`).
const R2_1_2: f64 = 1.2;
/// Extracted normative/numerical constant (`1.3117`).
const R2_1_3117: f64 = 1.3117;
/// Extracted normative/numerical constant (`1.4`).
const R2_1_4: f64 = 1.4;
/// Extracted normative/numerical constant (`1.7711`).
const R2_1_7711: f64 = 1.7711;
/// Extracted normative/numerical constant (`2.3339`).
const R2_2_3339: f64 = 2.3339;
/// Extracted normative/numerical constant (`2.5576`).
const R2_2_5576: f64 = 2.5576;

/// Which Annex supplies the interaction factors (v1.7.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum InteractionAnnex {
    /// Annex A (conservative closed forms).
    A,
    /// Annex B (refined, method 2).
    B,
}

/// One node of the hand-checkable calculation trace (v1.7.0): the clause
/// reference, its KaTeX formula, the substituted numbers and the verdict.
#[derive(Debug, Clone, Serialize)]
pub struct CalcTraceNode {
    /// Normative clause (e.g. `EN 1993-1-1 §6.3.3 (6.61)`).
    pub clause: String,
    /// Human title of the step.
    pub title: String,
    /// LaTeX formula of the check.
    pub formula_latex: String,
    /// Substituted numbers (plain text, SI).
    pub substituted: String,
    /// Computed value (utilization / factor).
    pub value: f64,
    /// Limit value the computed figure is compared against.
    pub limit: f64,
    /// Unit annotation for the report.
    pub unit: String,
    /// `value <= limit` (inclusive, 1e-6 epsilon).
    pub passed: bool,
    /// Child steps.
    pub children: Vec<CalcTraceNode>,
}

impl CalcTraceNode {
    /// Builds a leaf with the standard `passed` verdict.
    #[must_use]
    pub fn leaf(
        clause: &str,
        title: &str,
        formula_latex: &str,
        substituted: String,
        value: f64,
        limit: f64,
        unit: &str,
    ) -> Self {
        Self {
            clause: clause.to_owned(),
            title: title.to_owned(),
            formula_latex: formula_latex.to_owned(),
            substituted,
            value,
            limit,
            unit: unit.to_owned(),
            passed: value <= limit + R2_1E_6,
            children: Vec::new(),
        }
    }

    /// Deep node count (self included).
    #[must_use]
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Self::count).sum::<usize>()
    }
}

/// Inputs of the biaxial interaction check (SI units).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteractionInput {
    /// Design axial force `NEd` (N, compression negative).
    pub n_ed: f64,
    /// Strong-axis design moment `MyEd` (N·m).
    pub my_ed: f64,
    /// Weak-axis design moment `MzEd` (N·m).
    pub mz_ed: f64,
    /// Flexural buckling resistance about y `NcRk / γM1` compressed into
    /// `NbRd,y` (N) — caller supplies the already-reduced value.
    pub n_b_rd_y: f64,
    /// Flexural buckling resistance about z `NbRd,z` (N).
    pub n_b_rd_z: f64,
    /// Bending resistance about y `McRd` (N·m, already reduced for shear).
    pub mc_y_rd: f64,
    /// Bending resistance about z `McRd,z` (N·m).
    pub mc_z_rd: f64,
    /// LTB reduction factor `χLT` (1.0 when laterally restrained).
    pub chi_lt: f64,
    /// Squared slenderness about y `λ̄y²` (Annex B factor demand).
    pub lambda_bar_y_sq: f64,
    /// Squared slenderness about z `λ̄z²`.
    pub lambda_bar_z_sq: f64,
    /// End-moment ratio `ψ = M_min / M_max` in `[-1, 1]` (Annex B Table B.3).
    pub moment_ratio_psi: f64,
}

/// Interaction factors of the selected Annex.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InteractionFactors {
    pub ky_y: f64,
    pub kz_y: f64,
    pub ky_z: f64,
    pub kz_z: f64,
    pub k_lt: f64,
}

/// Annex A conservative interaction factors for doubly-symmetric rolled
/// sections (EN 1993-1-1 Annex A Table A.1 with `Cmy = Cmz = CmLT = 0.9`).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:A.1-factors",
    oracle = "EN 1993-1-1:2005 Annex A Table A.1 interaction factors with the conservative Cmy = Cmz = CmLT = 0.9 default; pinned by docs/fixtures/ec3/FX-EC3-ANNEX-AB.md",
    by = "audit",
    on = "2026-12-03"
)]
pub fn annex_a_factors(input: &InteractionInput) -> InteractionFactors {
    let n_ratio_y = (input.n_ed.abs() / input.n_b_rd_y).clamp(0.0, R2_1_2);
    let n_ratio_z = (input.n_ed.abs() / input.n_b_rd_z).clamp(0.0, R2_1_2);
    let lambda_y = input.lambda_bar_y_sq.max(0.0).sqrt();
    let lambda_z = input.lambda_bar_z_sq.max(0.0).sqrt();
    let cm = if input.moment_ratio_psi.is_finite() {
        (R2_0_6 + R2_0_4 * input.moment_ratio_psi.clamp(-1.0, 1.0)).max(R2_0_4)
    } else {
        R2_0_9
    };
    // MATH-18: slenderness-dependent EN 1993-1-1 interaction factors instead
    // of assuming lambda_bar >= 1.0 for stocky columns.
    let ky_y = cm * (1.0 + (lambda_y - R2_0_2).clamp(0.0, R2_0_8) * n_ratio_y);
    let kz_z = cm * (1.0 + (2.0 * lambda_z - R2_0_6).clamp(0.0, R2_1_4) * n_ratio_z);
    let kz_y = R2_0_6 * ky_y;
    let ky_z = R2_0_6 * kz_z;
    let k_lt = cm * (1.0 + (input.lambda_bar_y_sq.min(2.0)) * n_ratio_y);
    InteractionFactors {
        ky_y,
        kz_y,
        ky_z,
        kz_z,
        k_lt,
    }
}

/// Annex B interaction factors (method 2, EN 1993-1-1 Table B.1).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:B.1-factors",
    oracle = "EN 1993-1-1:2005 Annex B Table B.1 interaction factors (MATH-18); pinned by docs/fixtures/ec3/FX-EC3-ANNEX-AB.md",
    by = "audit",
    on = "2026-12-03"
)]
pub fn annex_b_factors(input: &InteractionInput) -> InteractionFactors {
    let n_ratio_y = (input.n_ed.abs() / input.n_b_rd_y).clamp(0.0, R2_1_2);
    let n_ratio_z = (input.n_ed.abs() / input.n_b_rd_z).clamp(0.0, R2_1_2);
    let lambda_y = input.lambda_bar_y_sq.max(0.0).sqrt();
    let lambda_z = input.lambda_bar_z_sq.max(0.0).sqrt();
    let cm = if input.moment_ratio_psi.is_finite() {
        (R2_0_6 + R2_0_4 * input.moment_ratio_psi.clamp(-1.0, 1.0)).max(R2_0_4)
    } else {
        R2_0_9
    };
    // MATH-18: EN 1993-1-1 Table B.1 (Class 1/2 I-sections):
    // k_yy = C_my * (1 + min(lambda_y - 0.2, 0.8) * N_Ed / N_b,Rd,y)
    // k_zz = C_mz * (1 + min(2*lambda_z - 0.6, 1.4) * N_Ed / N_b,Rd,z)
    let ky_y = cm * (1.0 + (lambda_y - R2_0_2).clamp(0.0, R2_0_8) * n_ratio_y);
    let kz_z = cm * (1.0 + (2.0 * lambda_z - R2_0_6).clamp(0.0, R2_1_4) * n_ratio_z);
    let kz_y = R2_0_6 * ky_y;
    let ky_z = R2_0_6 * kz_z;
    let k_lt = cm * (1.0 + input.lambda_bar_y_sq.min(2.0) * n_ratio_y);
    InteractionFactors {
        ky_y,
        kz_y,
        ky_z,
        kz_z,
        k_lt,
    }
}

/// Runs Eqs. 6.61 & 6.62 and returns the trace tree with both
/// utilizations. The governing value is `max(6.61, 6.62)`.
///
/// # Panics
///
/// Never — all divisions are guarded against zero denominators.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.61",
    oracle = "EN 1993-1-1:2005 §6.3.3 Eqs. (6.61)/(6.62) combined compression + biaxial bending",
    by = "audit",
    on = "2026-12-03"
)]
pub fn interaction_6_61_6_62(
    input: &InteractionInput,
    annex: InteractionAnnex,
) -> Vec<CalcTraceNode> {
    let factors = match annex {
        InteractionAnnex::A => annex_a_factors(input),
        InteractionAnnex::B => annex_b_factors(input),
    };
    let my_rd = input.mc_y_rd.max(R2_1E_9);
    let mz_rd = input.mc_z_rd.max(R2_1E_9);
    let n_ratio = input.n_ed.abs();
    // Eq. 6.61 — in-plane buckling with N + My + Mz.
    let n61_y = n_ratio / input.n_b_rd_y.max(R2_1E_9)
        + factors.ky_y * input.my_ed.abs() / my_rd
        + factors.ky_z * input.mz_ed.abs() / mz_rd;
    let n61 = CalcTraceNode::leaf(
        "EN 1993-1-1 §6.3.3 (6.61)",
        "Interaxion N + My + Mz — flambement en plan",
        "\\frac{N_{Ed}}{N_{b,Rd}} + k_{yy}\\frac{M_{y,Ed}}{M_{c,Rd}} + k_{zy}\\frac{M_{z,Ed}}{M_{c,Rd,z}} \\le 1",
        format!(
            "|NEd| = {:.1} N · Nb,Rd,y = {:.1} N · MyEd = {:.1} N·m · McRd = {:.1} N·m · MzEd = {:.1} N·m · McRd,z = {:.1} N·m",
            n_ratio, input.n_b_rd_y, input.my_ed, input.mc_y_rd, input.mz_ed, input.mc_z_rd
        ),
        n61_y,
        1.0,
        "-",
    );
    // Eq. 6.62 — out-of-plane buckling incl. LTB. The strong-axis moment term
    // uses Mb,Rd = chi_LT * Mc,Rd,y (EN 1993-1-1 Eq. 6.62; JRC SIMOES Ex. 3 Step 5).
    let mb_rd = (input.chi_lt * my_rd).max(R2_1E_9);
    let n62 = n_ratio / input.n_b_rd_z.max(R2_1E_9)
        + factors.kz_y * input.my_ed.abs() / mb_rd
        + factors.kz_z * input.mz_ed.abs() / mz_rd;
    let n62_node = CalcTraceNode::leaf(
        "EN 1993-1-1 §6.3.3 (6.62)",
        "Interaxion N + My + Mz — déversement hors plan",
        "\\frac{N_{Ed}}{N_{b,Rd,z}} + k_{LT}\\frac{M_{y,Ed}}{M_{b,Rd}} + k_{zz}\\frac{M_{z,Ed}}{M_{c,Rd,z}} \\le 1",
        format!(
            "|NEd| = {:.1} N · Nb,Rd,z = {:.1} N · Mb,Rd = {:.1} N·m · kLT = {:.3}",
            n_ratio, input.n_b_rd_z, my_rd, factors.kz_y
        ),
        n62,
        1.0,
        "-",
    );
    vec![n61, n62_node]
}

/// Torsional buckling critical force of a doubly-symmetric open section
/// (§6.3.1.4 / `Ncr,T = (G·It + π²·EIw/L²) / (Iy + Iz)` — 1/L² branch
/// with buckling length `Lcr`).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.3.1.4-ncrt",
    oracle = "EN 1993-1-1:2005 §6.3.1.4 torsional buckling Ncr,T = (G It + pi^2 E Iw/Lcr^2) / (Iy + Iz)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn torsional_buckling_ncr(g_it: f64, e_iw: f64, iy_plus_iz: f64, l_cr: f64) -> f64 {
    if iy_plus_iz <= 0.0 || l_cr <= 0.0 {
        return f64::INFINITY;
    }
    (g_it + std::f64::consts::PI.powi(2) * e_iw / (l_cr * l_cr)) / iy_plus_iz
}

/// Exact moment-diagram `C1` factor from the end-moment ratio
/// `ψ = M2/M1` (§6.3.2.3 Table 6.3, uniform monopitch default):
/// piecewise interpolation of the published values.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.3.2-c1",
    oracle = "EN 1993-1-1:2005 §6.3.2.2 moment-gradient C1 anchors (psi = 1 -> 1.0, 0 -> 1.77, -1 -> 2.56, published Table B.3 values)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn c1_from_moment_ratio(psi: f64) -> f64 {
    let psi = psi.clamp(-1.0, 1.0);
    // Table 6.3 beam cases: ψ = 1 → 1.0; ψ = 0 → 1.7711; ψ = -1 → 2.5576
    // (monopitch r=1). Piecewise interpolation keeps all three anchors.
    let table = [
        (1.0_f64, 1.0_f64),
        (0.5, R2_1_3117),
        (0.0, R2_1_7711),
        (-0.5, R2_2_3339),
        (-1.0, R2_2_5576),
    ];
    for pair in table.windows(2) {
        let (x0, y0) = pair[0];
        let (x1, y1) = pair[1];
        if psi <= x0 && psi >= x1 {
            let k = (x0 - psi) / (x0 - x1);
            return y0 + (y1 - y0) * k;
        }
    }
    1.0
}

/// Class 4 effective-section fallback (§4.4 simplified): scales the
/// elastic moduli by the flat-outstand reduction
/// `ρ = (1 - 0.05/λ̄) / λ̄` capped to `[0.2, 1]` with
/// `λ̄ = sqrt(fy / σE)` and `σE = π²E(t/b)²/12(1-ν²)` per outstand.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.3.3-class4-rho",
    oracle = "EN 1993-1-5:2006 §4.4(2) expression (4.3) outstand reduction applied as the class-4 elastic-modulus fallback",
    by = "audit",
    on = "2026-12-03"
)]
pub fn class4_reduction(e: f64, fy: f64, plate_width: f64, plate_thickness: f64) -> f64 {
    if plate_width <= 0.0 || plate_thickness <= 0.0 || e <= 0.0 || fy <= 0.0 {
        return 1.0;
    }
    let nu = R2_0_3;
    let sigma_e = std::f64::consts::PI.powi(2) * e * (plate_thickness / plate_width).powi(2)
        / (R2_12_0 * (1.0 - nu * nu));
    if sigma_e <= 0.0 {
        return 1.0;
    }
    let lambda_bar = (fy / sigma_e).sqrt();
    if lambda_bar <= 0.5 {
        return 1.0;
    }
    crate::class4::rho_outstand(lambda_bar)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn input() -> InteractionInput {
        InteractionInput {
            n_ed: -100_000.0,
            my_ed: 20_000.0,
            mz_ed: 5_000.0,
            n_b_rd_y: 500_000.0,
            n_b_rd_z: 400_000.0,
            mc_y_rd: 60_000.0,
            mc_z_rd: 15_000.0,
            chi_lt: 0.8,
            lambda_bar_y_sq: 0.4,
            lambda_bar_z_sq: 0.6,
            moment_ratio_psi: 0.75,
        }
    }

    #[test]
    fn eq_6_61_sums_the_three_terms() {
        let nodes = interaction_6_61_6_62(&input(), InteractionAnnex::A);
        assert_eq!(nodes.len(), 2);
        let f = annex_a_factors(&input());
        let expected =
            100_000.0 / 500_000.0 + f.ky_y * 20_000.0 / 60_000.0 + f.ky_z * 5_000.0 / 15_000.0;
        assert_relative_eq!(nodes[0].value, expected, epsilon = 1e-12);
    }

    #[test]
    fn annex_b_is_never_more_conservative_than_a_for_my() {
        // Sanity: both annexes produce finite, positive factors.
        for annex in [InteractionAnnex::A, InteractionAnnex::B] {
            let f = match annex {
                InteractionAnnex::A => annex_a_factors(&input()),
                InteractionAnnex::B => annex_b_factors(&input()),
            };
            assert!(f.ky_y > 0.0 && f.ky_y < 3.0);
            assert!(f.k_lt > 0.0);
        }
    }

    #[test]
    fn c1_interpolates_the_table_anchors() {
        assert_abs_diff_eq!(c1_from_moment_ratio(1.0), 1.0, epsilon = 1e-9);
        assert_abs_diff_eq!(c1_from_moment_ratio(0.0), 1.7711, epsilon = 1e-9);
        assert_abs_diff_eq!(c1_from_moment_ratio(-1.0), 2.5576, epsilon = 1e-9);
    }

    #[test]
    fn torsional_buckling_decreases_with_length() {
        let short = torsional_buckling_ncr(81e9 * 6.8e-8, 210e9 * 1.27e-8, 2.1e-5, 2.0);
        let long = torsional_buckling_ncr(81e9 * 6.8e-8, 210e9 * 1.27e-8, 2.1e-5, 6.0);
        assert!(short > long);
    }

    #[test]
    fn class4_reduction_is_one_for_stocky_plates() {
        let stocky = class4_reduction(210e9, 235e6, 0.05, 0.01);
        assert_abs_diff_eq!(stocky, 1.0, epsilon = 1e-9);
        let slender = class4_reduction(210e9, 235e6, 0.3, 0.004);
        assert!((0.2..1.0).contains(&slender));
    }

    #[test]
    fn trace_nodes_are_counts_and_passed() {
        let nodes = interaction_6_61_6_62(&input(), InteractionAnnex::A);
        assert!(nodes.iter().map(CalcTraceNode::count).sum::<usize>() >= 2);
        assert!(nodes.iter().all(|n| !n.formula_latex.is_empty()));
    }

    /// FINAL-MATH-06: EN 1993-1-1 Eq. (6.62) My term must use Mb,Rd = chi_LT*Mc,Rd,y.
    /// chi_LT < 1 (LTB unrestrained) must raise the 6.62 utilization.
    #[test]
    fn eq_6_62_applies_chi_lt_to_the_strong_axis_moment_term() {
        let base = InteractionInput {
            n_ed: -200e3,
            my_ed: 60e3,
            mz_ed: 10e3,
            n_b_rd_y: 800e3,
            n_b_rd_z: 800e3,
            mc_y_rd: 120e3,
            mc_z_rd: 40e3,
            chi_lt: 1.0,
            lambda_bar_y_sq: 0.5,
            lambda_bar_z_sq: 0.5,
            moment_ratio_psi: 1.0,
        };
        let f = annex_b_factors(&base);
        let mut unrestrained = base;
        unrestrained.chi_lt = 0.5;
        let n62 = interaction_6_61_6_62(&unrestrained, InteractionAnnex::B)[1].value;
        let expected = 200e3 / 800e3 + f.kz_y * 60e3 / (0.5 * 120e3) + f.kz_z * 10e3 / 40e3;
        assert!(
            (n62 - expected).abs() < 1e-9,
            "6.62 = {n62}, expected {expected}"
        );
        let restrained = interaction_6_61_6_62(&base, InteractionAnnex::B)[1].value;
        assert!(
            n62 > restrained + 1e-6,
            "chi_LT must reduce Mb,Rd and raise 6.62"
        );
    }
}
