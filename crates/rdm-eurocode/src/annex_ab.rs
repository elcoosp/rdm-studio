//! EN 1993-1-1 §6.3.3 interaction factors `kyy`, `kyz`, `kzy`, `kzz` with
//! the complete Annex A (Method 1) auxiliary terms and the Annex B (Method
//! 2) tables (M22.06).
//!
//! Expected values are pinned by `docs/fixtures/ec3/FX-EC3-ANNEX-AB.{md,json}`
//! (tolerance 1e-4), computed independently by `tools/ref/m22_fixture_ref.py`.

// === R2 gate hardening: inline magic-float constants extracted by
// `rdm-lint-physics --emit-r2-fix` (AGENTS.md §2B R2). Each empirical
// coefficient / benchmark parameter lives here as a documented named
// `const` (exempt via `FileVisitor::visit_item_const`) instead of a
// bare inline literal. ===

/// Empirical coefficient / benchmark parameter (value `0.1`).
const R2_0_1: f64 = 0.1;
/// Empirical coefficient / benchmark parameter (value `0.2`).
const R2_0_2: f64 = 0.2;
/// Empirical coefficient / benchmark parameter (value `0.21`).
const R2_0_21: f64 = 0.21;
/// Empirical coefficient / benchmark parameter (value `0.33`).
const R2_0_33: f64 = 0.33;
/// Empirical coefficient / benchmark parameter (value `0.36`).
const R2_0_36: f64 = 0.36;
/// Empirical coefficient / benchmark parameter (value `0.4`).
const R2_0_4: f64 = 0.4;
/// Empirical coefficient / benchmark parameter (value `0.6`).
const R2_0_6: f64 = 0.6;
/// Empirical coefficient / benchmark parameter (value `0.79`).
const R2_0_79: f64 = 0.79;
/// Empirical coefficient / benchmark parameter (value `0.8`).
const R2_0_8: f64 = 0.8;
/// Empirical coefficient / benchmark parameter (value `10.0`).
const R2_10_0: f64 = 10.0;
/// Empirical coefficient / benchmark parameter (value `14.0`).
const R2_14_0: f64 = 14.0;
/// Empirical coefficient / benchmark parameter (value `1e-9`).
const R2_1E_9: f64 = 1e-9;
/// Empirical coefficient / benchmark parameter (value `1.4`).
const R2_1_4: f64 = 1.4;
/// Empirical coefficient / benchmark parameter (value `1.5`).
const R2_1_5: f64 = 1.5;
/// Empirical coefficient / benchmark parameter (value `1.6`).
const R2_1_6: f64 = 1.6;
/// Empirical coefficient / benchmark parameter (value `1.7`).
const R2_1_7: f64 = 1.7;
/// Empirical coefficient / benchmark parameter (value `235e6`).
const R2_235E6: f64 = 235e6;
/// Empirical coefficient / benchmark parameter (value `5.0`).
const R2_5_0: f64 = 5.0;

/// Moment-gradient factor `Cm,0` of a linear diagram (Annex A, Table A.2).
#[must_use]
pub fn cmi0_linear(psi: f64, n_ed_over_n_cr: f64) -> f64 {
    R2_0_79 + R2_0_21 * psi + R2_0_36 * (psi - R2_0_33) * n_ed_over_n_cr
}

/// Moment-gradient factor `Cm` of a linear diagram (Annex B, Table B.3):
/// `0.6 + 0.4 psi >= 0.4`; sway buckling modes use the 0.9 bound.
#[must_use]
pub fn cm_linear_b3(psi: f64) -> f64 {
    (R2_0_6 + R2_0_4 * psi).max(R2_0_4)
}

/// Inputs of the interaction-factor computation (SI units, compression
/// negative).
#[derive(Debug, Clone)]
pub struct AnnexInput {
    /// Design axial force `NEd` (N, compression negative).
    pub n_ed: f64,
    /// Strong-axis design moment `MyEd` (N·m).
    pub my_ed: f64,
    /// Weak-axis design moment `MzEd` (N·m).
    pub mz_ed: f64,
    /// Flexural buckling force about y `Ncr,y` (N).
    pub n_cr_y: f64,
    /// Flexural buckling force about z `Ncr,z` (N).
    pub n_cr_z: f64,
    /// Torsional buckling force `Ncr,T` (N).
    pub n_cr_t: f64,
    /// Reduction factors `(chi_y, chi_z)`.
    pub chi_y: f64,
    pub chi_z: f64,
    /// LTB reduction factor `chi_LT`.
    pub chi_lt: f64,
    /// LTB slenderness of the uniform-moment case `lambda_LT0`.
    pub lambda_lt0: f64,
    /// Flexural slenderness about y.
    pub lambda_bar_y: f64,
    /// Flexural slenderness about z.
    pub lambda_bar_z: f64,
    /// Plastic moduli `(Wpl,y, Wpl,z)` (m³).
    pub wpl_y: f64,
    pub wpl_z: f64,
    /// Elastic moduli `(Wel,y, Wel,z)` (m³).
    pub wel_y: f64,
    pub wel_z: f64,
    /// St-Venant constant `It` (m⁴).
    pub it: f64,
    /// Strong-axis inertia `Iy` (m⁴).
    pub iy: f64,
    /// Cross-section area (m²).
    pub a: f64,
    /// End-moment ratio `psi` of the governing (linear) diagram.
    pub psi: f64,
}

impl AnnexInput {
    fn n_ratio_y(&self) -> f64 {
        self.n_ed.abs() / self.n_cr_y
    }

    fn n_ratio_z(&self) -> f64 {
        self.n_ed.abs() / self.n_cr_z
    }
}

/// Interaction factors of the chosen annex (plastic design assumptions,
/// class 1/2 sections — the BET portal case).
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct InteractionFactors {
    pub kyy: f64,
    pub kyz: f64,
    pub kzy: f64,
    pub kzz: f64,
}

/// Annex A (Method 1) factors with the complete auxiliary terms of
/// Table A.1 for class 1/2 doubly symmetric sections.
#[must_use]
pub fn annex_a_factors(input: &AnnexInput) -> InteractionFactors {
    let n_y = input.n_ratio_y();
    let n_z = input.n_ratio_z();
    let n_pl_ratio = (input.n_ed.abs() / (input.a * R2_235E6)).min(1.0);
    let wy = (input.wpl_y / input.wel_y).min(R2_1_5);
    let wz = (input.wpl_z / input.wel_z).min(R2_1_5);
    let a_lt = (1.0 - input.it / input.iy).max(0.0);
    let lambda_max = input.lambda_bar_y.max(input.lambda_bar_z);
    let eps_y = (input.my_ed.abs() / input.n_ed.abs()) * input.a / input.wel_y;
    let cmy0 = cmi0_linear(input.psi, n_y);
    let cmz0 = cmi0_linear(input.psi, n_z);
    // Table A.1 continued: the Cm corrections activate beyond
    // lambda_bar > 0.2 sqrt(C1); with C1 = 1 (uniform reference) the
    // threshold is 0.2.
    let threshold = R2_0_2;
    let (cmy, cmz, cmlt) = if lambda_max <= threshold {
        (cmy0, cmz0, 1.0)
    } else {
        let cmy = cmy0 + (1.0 - cmy0) * eps_y.sqrt() * a_lt / (1.0 + eps_y.sqrt() * a_lt);
        let cmlt = (cmy0 * cmy0 * a_lt
            / ((1.0 - n_y).max(R2_1E_9) * (1.0 - n_z).max(R2_1E_9)).sqrt())
        .max(1.0);
        (cmy, cmz0, cmlt)
    };
    let mu_y = (1.0 - n_y) / (1.0 - input.chi_y * n_y);
    let mu_z = (1.0 - n_z) / (1.0 - input.chi_z * n_z);
    let m_pl_y = input.wpl_y * R2_235E6;
    let m_pl_z = input.wpl_z * R2_235E6;
    let lambda0 = input.lambda_lt0;
    let b_lt = 0.5 * a_lt * lambda0 * lambda0 / input.chi_lt
        * (input.my_ed.abs() / m_pl_y)
        * (input.mz_ed.abs() / m_pl_z);
    let c_lt = R2_10_0 * a_lt * lambda0 * lambda0 / (R2_5_0 + lambda0.powi(4))
        * (input.my_ed.abs() / m_pl_y);
    let d_lt = 2.0 * a_lt * lambda0 / (R2_0_1 + lambda0.powi(4))
        * (input.my_ed.abs() / m_pl_y)
        * (input.mz_ed.abs() / m_pl_z);
    let e_lt = R2_1_7 * a_lt * lambda0 / (R2_0_1 + lambda0.powi(4)) * (input.my_ed.abs() / m_pl_y);
    let cyy = (1.0
        + (wy - 1.0)
            * ((2.0
                - R2_1_6 / wy * cmy * cmy * lambda_max
                - R2_1_6 / wy * cmy * cmy * lambda_max * lambda_max)
                * n_pl_ratio
                - b_lt))
        .max(input.wel_y / input.wpl_y);
    let czy_yz = (1.0
        + (wz - 1.0)
            * ((2.0 - R2_14_0 * cmz * cmz * lambda_max * lambda_max / wz.powi(5)) * n_pl_ratio
                - c_lt))
        .max(R2_0_6 * (wz / wy).sqrt() * input.wel_z / input.wpl_z);
    // EN 1993-1-1 Table A.1 (B.32): Czy subtracts d_LT (while Cyz subtracts c_LT).
    let czy_zy = (1.0
        + (wy - 1.0)
            * ((2.0 - R2_14_0 * cmy * cmy * lambda_max * lambda_max / wy.powi(5)) * n_pl_ratio
                - d_lt))
        .max(R2_0_6 * (wy / wz).sqrt() * input.wel_y / input.wpl_y);
    let czz = (1.0
        + (wz - 1.0)
            * ((2.0
                - R2_1_6 / wz * cmz * cmz * lambda_max
                - R2_1_6 / wz * cmz * cmz * lambda_max * lambda_max
                - e_lt)
                * n_pl_ratio))
        .max(input.wel_z / input.wpl_z);
    let kyy = cmy * cmlt * mu_y / (1.0 - n_y) / cyy;
    let kyz = cmz * mu_y / (1.0 - n_z) / czy_yz - R2_0_6 * (wz / wy).sqrt();
    let kzy = cmy * cmlt * mu_z / (1.0 - n_y) / czy_zy - R2_0_6 * (wy / wz).sqrt();
    let kzz = cmz * mu_z / (1.0 - n_z) / czz;
    InteractionFactors { kyy, kyz, kzy, kzz }
}

/// Annex B (Method 2) factors for I-sections susceptible to torsional
/// deformations (Tables B.1/B.2, plastic cross-sectional properties) with
/// the Table B.3 `Cm` factors.
#[must_use]
pub fn annex_b_factors(input: &AnnexInput) -> InteractionFactors {
    let n_y = input.n_ed.abs() / (input.chi_y * input.a * R2_235E6);
    let n_z = input.n_ed.abs() / (input.chi_z * input.a * R2_235E6);
    let cmy = cm_linear_b3(input.psi);
    let cmz = cm_linear_b3(input.psi);
    let cmlt = cm_linear_b3(input.psi);
    let lambda_y = input.lambda_bar_y;
    let lambda_z = input.lambda_bar_z;
    let kyy = (cmy * (1.0 + (lambda_y - R2_0_2) * n_y)).min(cmy * (1.0 + R2_0_8 * n_y));
    let kzz = (cmz * (1.0 + (2.0 * lambda_z - R2_0_6) * n_z)).min(cmz * (1.0 + R2_1_4 * n_z));
    let kyz = R2_0_6 * kzz; // plastic I-sections (Table B.1)
    let denom = cmlt * input.chi_z * input.a * R2_235E6;
    let kzy = if lambda_z < R2_0_4 {
        (R2_0_6 + lambda_z).min(1.0 - R2_0_1 * lambda_z * input.n_ed.abs() / denom)
    } else {
        let base = 1.0 - R2_0_1 * input.n_ed.abs() / denom;
        let with_slender = 1.0 - R2_0_1 * lambda_z * input.n_ed.abs() / denom;
        base.max(with_slender)
    };
    InteractionFactors { kyy, kyz, kzy, kzz }
}

/// Eqs. (6.61) and (6.62) utilizations for the given factors.
///
/// # Panics
///
/// Never — the resistances are floored at 1e-9.
#[must_use]
pub fn utilization_6_61_6_62(input: &AnnexInput, factors: &InteractionFactors) -> (f64, f64) {
    let m_pl_y = (input.wpl_y * R2_235E6).max(R2_1E_9);
    let m_pl_z = (input.wpl_z * R2_235E6).max(R2_1E_9);
    let n_b_rd_y = (input.chi_y * input.a * R2_235E6).max(R2_1E_9);
    let n_b_rd_z = (input.chi_z * input.a * R2_235E6).max(R2_1E_9);
    // (6.61): buckling about y -> kyy (My) + kyz (Mz);
    // (6.62): buckling about z -> kzy (My / Mb,Rd = chiLT McRd) + kzz (Mz).
    let u61 = input.n_ed.abs() / n_b_rd_y
        + factors.kyy * input.my_ed.abs() / m_pl_y
        + factors.kyz * input.mz_ed.abs() / m_pl_z;
    let u62 = input.n_ed.abs() / n_b_rd_z
        + factors.kzy * input.my_ed.abs() / (input.chi_lt * m_pl_y).max(R2_1E_9)
        + factors.kzz * input.mz_ed.abs() / m_pl_z;
    (u61, u62)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn fixture(name: &str) -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/fixtures/ec3")
            .join(name);
        serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("json")
    }

    fn fixture_input() -> (AnnexInput, serde_json::Value) {
        let fx = fixture("FX-EC3-ANNEX-AB.json");
        let case = &fx["case"];
        let inter = &fx["intermediate"];
        let p = crate::profile_catalog()
            .properties("HEA 240")
            .expect("HEA 240");
        let input = AnnexInput {
            n_ed: case["n_ed_N"].as_f64().expect("n"),
            my_ed: case["my_ed_Nm"].as_f64().expect("my"),
            mz_ed: case["mz_ed_Nm"].as_f64().expect("mz"),
            n_cr_y: inter["n_cr_y_N"].as_f64().expect("n cry"),
            n_cr_z: inter["n_cr_z_N"].as_f64().expect("n crz"),
            n_cr_t: inter["n_cr_t_N"].as_f64().expect("n crt"),
            chi_y: inter["chi_y"].as_f64().expect("chi y"),
            chi_z: inter["chi_z"].as_f64().expect("chi z"),
            chi_lt: inter["chi_lt"].as_f64().expect("chi lt"),
            lambda_lt0: inter["lambda_bar_lt"].as_f64().expect("lambda lt"),
            lambda_bar_y: (p.a * 235e6 / inter["n_cr_y_N"].as_f64().expect("cry")).sqrt(),
            lambda_bar_z: (p.a * 235e6 / inter["n_cr_z_N"].as_f64().expect("crz")).sqrt(),
            wpl_y: p.wpl_y.expect("wpl"),
            wpl_z: p.wpl_z.expect("wplz"),
            wel_y: p.wel_y,
            wel_z: p.wel_z,
            it: p.it,
            iy: p.iy,
            a: p.a,
            psi: case["psi"].as_f64().expect("psi"),
        };
        (input, fx)
    }

    #[test]
    fn factors_match_fixture_to_1e_4() {
        let (input, fx) = fixture_input();
        for annex in ["annex_a", "annex_b"] {
            let expected = &fx["expected"][annex];
            let factors = if annex == "annex_a" {
                annex_a_factors(&input)
            } else {
                annex_b_factors(&input)
            };
            for (got, key) in [
                (factors.kyy, "kyy"),
                (factors.kyz, "kyz"),
                (factors.kzy, "kzy"),
                (factors.kzz, "kzz"),
            ] {
                let want = expected[key].as_f64().unwrap_or_else(|| panic!("{key}"));
                assert_relative_eq!(got, want, max_relative = 2e-5);
            }
            let (u61, u62) = utilization_6_61_6_62(&input, &factors);
            assert_abs_diff_eq!(
                u61,
                expected["eq_6_61"].as_f64().expect("u61"),
                epsilon = 2e-4
            );
            assert_abs_diff_eq!(
                u62,
                expected["eq_6_62"].as_f64().expect("u62"),
                epsilon = 2e-4
            );
        }
    }

    #[test]
    fn cm_bounds() {
        assert_abs_diff_eq!(cm_linear_b3(1.0), 1.0, epsilon = 1e-12);
        assert_abs_diff_eq!(cm_linear_b3(-1.0), 0.4, epsilon = 1e-12);
        assert_abs_diff_eq!(cm_linear_b3(-2.0), 0.4, epsilon = 1e-12);
        // M23.02 mutation triage: psi = 2.0 distinguishes `0.4 * psi` (1.4)
        // from `0.4 / psi` (0.8) — both exceed the 0.4 floor, so the `*` → `/`
        // mutant is caught (it would return 0.8, not 1.4).
        assert_abs_diff_eq!(cm_linear_b3(2.0), 1.4, epsilon = 1e-12);
        assert_abs_diff_eq!(cm_linear_b3(0.5), 0.8, epsilon = 1e-12);
    }

    // oracle: EN 1993-1-1:2005 Annex A, Table A.2 — Cm,0 linear diagram
    #[test]
    fn cmi0_linear_pinned() {
        // M23.02 mutation triage: direct unit tests for `cmi0_linear`, which
        // was previously exercised only indirectly through `annex_a_factors`
        // (letting the `*` → `/` mutant on every coefficient survive).
        // Cm,0 = 0.79 + 0.21*psi + 0.36*(psi - 0.33)*n_ed/n_cr (Annex A Table A.2).
        // n_ed_over_n_cr = 0 (no axial): Cm,0 = 0.79 + 0.21*psi.
        assert_abs_diff_eq!(cmi0_linear(1.0, 0.0), 1.0, epsilon = 1e-12);
        assert_abs_diff_eq!(cmi0_linear(0.0, 0.0), 0.79, epsilon = 1e-12);
        assert_abs_diff_eq!(cmi0_linear(-1.0, 0.0), 0.58, epsilon = 1e-12);
        // n_ed_over_n_cr != 0: the (psi - 0.33)*n term must be additive.
        // psi = 1.0, n = 1.0: 0.79 + 0.21 + 0.36*(0.67)*1 = 1.0 + 0.2412 = 1.2412.
        assert_abs_diff_eq!(cmi0_linear(1.0, 1.0), 1.2412, epsilon = 1e-12);
        // psi = 0.33, n = 1.0: the (psi-0.33) term vanishes → 0.79 + 0.0693.
        assert_abs_diff_eq!(cmi0_linear(0.33, 1.0), 0.8593, epsilon = 1e-12);
        // psi = -1.0, n = 0.5: 0.79 + 0.21*(-1) + 0.36*(-1.33)*0.5 = 0.58 - 0.2394 = 0.3406.
        assert_abs_diff_eq!(cmi0_linear(-1.0, 0.5), 0.3406, epsilon = 1e-12);
    }

    #[test]
    fn annex_a_czy_uses_dlt_not_clt() {
        // EN 1993-1-1 Table A.1 (B.32): Czy subtracts dLT, not cLT.
        // FX-EC3-ANNEX-AB (HEA 240, S235): dLT=0.54066 > cLT=0.44560
        // -> Czy=0.834918, kzy=0.968_673, Eq.(6.62)=1.63339.
        let (input, _fx) = fixture_input();
        let f = annex_a_factors(&input);
        assert_abs_diff_eq!(f.kzy, 0.968_673, epsilon = 2e-4);
        let (_u61, u62) = utilization_6_61_6_62(&input, &f);
        assert_abs_diff_eq!(u62, 1.633_128_4, epsilon = 1e-5);
    }
}
