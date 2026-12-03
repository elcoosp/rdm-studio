//! EN 1993-1-5 §4.4 Class 4 effective sections (M22.04) and §5 simple
//! post-critical shear buckling (M22.05).
//!
//! The iteration follows §4.4(3)-(4): the stress ratio `psi` of the web is
//! recomputed from the stresses of the effective section of the previous
//! step until the shift stops moving. Expected values are pinned by
//! `docs/fixtures/ec3/FX-EC3-CLASS4.{md,json}` (N-version script
//! `tools/ref/m22_fixture_ref.py`).

use crate::Ec3Error;

/// Extracted normative/numerical constant (`0.055`).
const R2_0_055: f64 = 0.055;
/// Extracted normative/numerical constant (`0.085`).
const R2_0_085: f64 = 0.085;
/// Extracted normative/numerical constant (`0.188`).
const R2_0_188: f64 = 0.188;
/// Extracted normative/numerical constant (`0.4`).
const R2_0_4: f64 = 0.4;
/// Extracted normative/numerical constant (`0.43`).
const R2_0_43: f64 = 0.43;
/// Extracted normative/numerical constant (`0.6`).
const R2_0_6: f64 = 0.6;
/// Extracted normative/numerical constant (`0.7`).
const R2_0_7: f64 = 0.7;
/// Extracted normative/numerical constant (`0.748`).
const R2_0_748: f64 = 0.748;
/// Extracted normative/numerical constant (`0.83`).
const R2_0_83: f64 = 0.83;
/// Extracted normative/numerical constant (`12.0`).
const R2_12_0: f64 = 12.0;
/// Extracted normative/numerical constant (`1e12`).
const R2_1E12: f64 = 1e12;
/// Extracted normative/numerical constant (`1e-12`).
const R2_1E_12: f64 = 1e-12;
/// Extracted normative/numerical constant (`1e-14`).
const R2_1E_14: f64 = 1e-14;
/// Extracted normative/numerical constant (`1e-9`).
const R2_1E_9: f64 = 1e-9;
/// Extracted normative/numerical constant (`1.05`).
const R2_1_05: f64 = 1.05;
/// Extracted normative/numerical constant (`1.08`).
const R2_1_08: f64 = 1.08;
/// Extracted normative/numerical constant (`1.37`).
const R2_1_37: f64 = 1.37;
/// Extracted normative/numerical constant (`235e6`).
const R2_235E6: f64 = 235e6;
/// Extracted normative/numerical constant (`28.4`).
const R2_28_4: f64 = 28.4;
/// Extracted normative/numerical constant (`3.0`).
const R2_3_0: f64 = 3.0;
/// Extracted normative/numerical constant (`4.0`).
const R2_4_0: f64 = 4.0;
/// Extracted normative/numerical constant (`5.0`).
const R2_5_0: f64 = 5.0;
/// Extracted normative/numerical constant (`5.98`).
const R2_5_98: f64 = 5.98;
/// Extracted normative/numerical constant (`6.29`).
const R2_6_29: f64 = 6.29;
/// Extracted normative/numerical constant (`7.81`).
const R2_7_81: f64 = 7.81;
/// Extracted normative/numerical constant (`86.4`).
const R2_86_4: f64 = 86.4;
/// Extracted normative/numerical constant (`8.2`).
const R2_8_2: f64 = 8.2;
/// Extracted normative/numerical constant (`9.78`).
const R2_9_78: f64 = 9.78;

/// Buckling factor `k_sigma` of an internal compression element
/// (EN 1993-1-5 Table 4.1).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:4.4-T4.1",
    oracle = "EN 1993-1-5:2006 §4.4 Table 4.1 internal-element buckling factor (psi = 1: 4.0; 1 > psi >= 0: 8.2/(1.05+psi); 0 > psi >= -1: 7.81 - 6.29 psi + 9.78 psi^2; psi < -1: 5.98 (1-psi)^2, MATH-15)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn k_sigma_internal(psi: f64) -> f64 {
    if psi >= 1.0 {
        R2_4_0
    } else if psi >= 0.0 {
        R2_8_2 / (R2_1_05 + psi)
    } else if psi >= -1.0 {
        R2_7_81 - R2_6_29 * psi + R2_9_78 * psi * psi
    } else {
        // MATH-15: EN 1993-1-5 Table 4.1 requires (1 - psi)^2 for psi < -1.
        R2_5_98 * (1.0 - psi).powi(2)
    }
}

/// Buckling factor `k_sigma` of an internal compression element computed
/// directly from solver edge stresses where compression is negative
/// (EN 1993-1-5 §4.4 Table 4.1, `psi = sigma_2 / sigma_1` with `sigma_1`
/// taken as the maximum compressive stress in positive EC convention).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:4.4-T4.1-conv",
    oracle = "EN 1993-1-5:2006 §4.4 Table 4.1 reached through the solver-stress (compression-negative) to EC (compression-positive) psi map (MATH-03) — delegates to k_sigma_internal",
    by = "audit",
    on = "2026-12-03"
)]
pub fn k_sigma_from_solver_stresses(sigma_min: f64, sigma_max: f64) -> f64 {
    let s1_ec = -sigma_min.min(sigma_max);
    let s2_ec = -sigma_min.max(sigma_max);
    let psi = if s1_ec.abs() < R2_1E_9 {
        1.0
    } else {
        s2_ec / s1_ec
    };
    k_sigma_internal(psi)
}

/// Buckling factor `k_sigma` of an outstand element under uniform
/// compression (EN 1993-1-5 Table 4.2).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:4.4-T4.2",
    oracle = "EN 1993-1-5:2006 §4.4 Table 4.2 outstand element under uniform compression k_sigma = 0.43",
    by = "audit",
    on = "2026-12-03"
)]
pub fn k_sigma_outstand_uniform() -> f64 {
    R2_0_43
}

/// Reduction factor `rho` of an internal element, expression (4.2).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:4.4-rho-int",
    oracle = "EN 1993-1-5:2006 §4.4(2) expression (4.2) rho = (lambda_p - 0.055 (3 + psi)) / lambda_p^2",
    by = "audit",
    on = "2026-12-03"
)]
pub fn rho_internal(psi: f64, lambda_p: f64) -> f64 {
    let limit = 0.5 + (R2_0_085 - R2_0_055 * psi).max(0.0).sqrt();
    if lambda_p <= limit {
        1.0
    } else {
        ((lambda_p - R2_0_055 * (R2_3_0 + psi)) / (lambda_p * lambda_p)).clamp(0.0, 1.0)
    }
}

/// Reduction factor `rho` of an outstand element, expression (4.3).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:4.4-rho-out",
    oracle = "EN 1993-1-5:2006 §4.4(2) expression (4.3) rho = (lambda_p - 0.188) / lambda_p^2",
    by = "audit",
    on = "2026-12-03"
)]
pub fn rho_outstand(lambda_p: f64) -> f64 {
    if lambda_p <= R2_0_748 {
        1.0
    } else {
        ((lambda_p - R2_0_188) / (lambda_p * lambda_p)).clamp(0.0, 1.0)
    }
}

/// Plate slenderness `lambda_p = (b/t)/(28.4 eps sqrt(k_sigma))` of §4.4(2).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:4.4-lambdap",
    oracle = "EN 1993-1-5:2006 §4.4(2) lambda_p = (b/t) / (28.4 eps sqrt(k_sigma))",
    by = "audit",
    on = "2026-12-03"
)]
pub fn lambda_p(width_over_thickness: f64, eps: f64, k_sigma: f64) -> f64 {
    width_over_thickness / (R2_28_4 * eps * k_sigma.sqrt())
}

/// Geometry of the welded I-section the Class 4 check runs on.
#[derive(Debug, Clone)]
pub struct WeldedISection {
    /// Web panel height between flanges `hw` (m).
    pub hw: f64,
    /// Web thickness (m).
    pub tw: f64,
    /// Flange width (m).
    pub bf: f64,
    /// Flange thickness (m).
    pub tf: f64,
    /// Yield strength (Pa).
    pub fy: f64,
}

/// Result of the iterative effective-section computation.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct EffectiveSection {
    /// Flange outstand `c = (b - tw)/2` (m).
    pub c_flange: f64,
    /// Flange plate slenderness.
    pub lambda_p_flange: f64,
    /// Flange reduction factor `rho`.
    pub rho_flange: f64,
    /// Effective outstand per side (m).
    pub beff_flange: f64,
    /// Web plate slenderness (full panel width).
    pub lambda_p_web: f64,
    /// Converged stress ratio `psi` of the web compression edge.
    pub psi_web: f64,
    /// Web reduction factor `rho`.
    pub rho_web: f64,
    /// Effective web strips `be1` / `be2` (m).
    pub be1: f64,
    pub be2: f64,
    /// Effective area (m²).
    pub a_eff: f64,
    /// Gross area (m²).
    pub a_gross: f64,
    /// Effective second moment of area (m⁴).
    pub i_eff: f64,
    /// Gross second moment of area (m⁴).
    pub i_gross: f64,
    /// Effective modulus at the compressed fibre (m³).
    pub w_eff_compression: f64,
    /// Effective modulus at the tension fibre (m³).
    pub w_eff_tension: f64,
    /// Shift of the neutral axis `eN` (m, positive towards the compression side).
    pub e_n: f64,
}

/// Iterative Class 4 effective section of a welded I girder under pure
/// major-axis bending (compression flange on top).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive dimensions.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:4.4-eff",
    oracle = "EN 1993-1-5:2006 §4.4(3)-(4) iterative effective section (be1 = 0.4 beff, be2 = 0.6 beff for psi < 0); pinned by docs/fixtures/ec3/FX-EC3-CLASS4.json",
    by = "audit",
    on = "2026-12-03"
)]
pub fn effective_section_bending(section: &WeldedISection) -> Result<EffectiveSection, Ec3Error> {
    let WeldedISection { hw, tw, bf, tf, fy } = *section;
    if hw <= 0.0 || tw <= 0.0 || bf <= 0.0 || tf <= 0.0 || fy <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "Class 4 check needs positive section dimensions".to_owned(),
        ));
    }
    let eps = (R2_235E6 / fy).sqrt();
    let c_flange = (bf - tw) / 2.0;
    let af = bf * tf;
    let lam_f = lambda_p(c_flange / tf, eps, k_sigma_outstand_uniform());
    let rho_f = rho_outstand(lam_f);
    let beff_f = rho_f * c_flange;
    let height = hw + 2.0 * tf;

    // Iterate the web stress ratio from the gross-section value (pure
    // bending of a symmetric section starts at psi = -1).
    let mut psi = -1.0;
    for _ in 0..200 {
        let bc = if psi >= 0.0 { hw } else { hw / (1.0 - psi) };
        let lam_w = lambda_p(hw / tw, eps, k_sigma_internal(psi));
        let rho_w = rho_internal(psi, lam_w);
        let beff = rho_w * bc;
        let (be1, be2) = if psi < 0.0 {
            (R2_0_4 * beff, R2_0_6 * beff)
        } else if psi < 1.0 {
            let b1 = 2.0 / (R2_5_0 - psi) * beff;
            (b1, beff - b1)
        } else {
            (0.5 * beff, 0.5 * beff)
        };
        let hc = bc;
        let z2 = tf + be1 + (hc - be1 - be2) + be2 / 2.0;
        let z_web_tens = tf + hc + (hw - hc) / 2.0;
        let a_fl_eff = (2.0 * beff_f + tw) * tf;
        let areas = [
            (a_fl_eff, tf / 2.0),
            (be1 * tw, tf + be1 / 2.0),
            (be2 * tw, if psi < 0.0 { z2 } else { tf + (hc - be2 / 2.0) }),
            ((hw - hc) * tw, z_web_tens),
            (af, height - tf / 2.0),
        ];
        let a_eff: f64 = areas.iter().map(|(a, _)| a).sum();
        let s_top: f64 = areas.iter().map(|(a, z)| a * z).sum();
        let z_na = s_top / a_eff;
        let psi_new = (z_na - tf - hw).max(-R2_1E12) / (z_na - tf).max(R2_1E_12);
        if (psi_new - psi).abs() < R2_1E_14 {
            psi = psi_new;
            break;
        }
        psi = psi_new;
    }

    // Final properties with the converged psi.
    let bc = if psi >= 0.0 { hw } else { hw / (1.0 - psi) };
    let lam_w = lambda_p(hw / tw, eps, k_sigma_internal(psi));
    let rho_w = rho_internal(psi, lam_w);
    let beff = rho_w * bc;
    let (be1, be2) = if psi < 0.0 {
        (R2_0_4 * beff, R2_0_6 * beff)
    } else if psi < 1.0 {
        let b1 = 2.0 / (R2_5_0 - psi) * beff;
        (b1, beff - b1)
    } else {
        (0.5 * beff, 0.5 * beff)
    };
    let hc = bc;
    let z2 = tf + be1 + (hc - be1 - be2) + be2 / 2.0;
    let z_web_tens = tf + hc + (hw - hc) / 2.0;
    let a_fl_eff = (2.0 * beff_f + tw) * tf;
    let own_i = (2.0 * beff_f + tw) * tf.powi(3) / R2_12_0
        + tw * be1.powi(3) / R2_12_0
        + tw * be2.powi(3) / R2_12_0
        + tw * (hw - hc).powi(3) / R2_12_0
        + bf * tf.powi(3) / R2_12_0;
    let areas = [
        (a_fl_eff, tf / 2.0),
        (be1 * tw, tf + be1 / 2.0),
        (be2 * tw, if psi < 0.0 { z2 } else { tf + (hc - be2 / 2.0) }),
        ((hw - hc) * tw, z_web_tens),
        (af, height - tf / 2.0),
    ];
    let a_eff: f64 = areas.iter().map(|(a, _)| a).sum();
    let s_top: f64 = areas.iter().map(|(a, z)| a * z).sum();
    let z_na = s_top / a_eff;
    let i_eff: f64 = own_i
        + areas
            .iter()
            .map(|(a, z)| a * (z - z_na) * (z - z_na))
            .sum::<f64>();
    let a_gross = 2.0 * af + hw * tw;
    let i_gross = 2.0 * (bf * tf.powi(3) / R2_12_0 + af * (height / 2.0 - tf / 2.0).powi(2))
        + tw * hw.powi(3) / R2_12_0;

    Ok(EffectiveSection {
        c_flange,
        lambda_p_flange: lam_f,
        rho_flange: rho_f,
        beff_flange: beff_f,
        lambda_p_web: lam_w,
        psi_web: psi,
        rho_web: rho_w,
        be1,
        be2,
        a_eff,
        a_gross,
        i_eff,
        i_gross,
        w_eff_compression: i_eff / z_na,
        w_eff_tension: i_eff / (height - z_na),
        e_n: z_na - height / 2.0,
    })
}

/// Simple post-critical shear buckling of a web panel (EN 1993-1-5 §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndPost {
    /// Rigid end post (or panel at an intermediate support).
    Rigid,
    /// No end post / non-rigid end post.
    NonRigid,
}

/// Web contribution factor `chi_w` (EN 1993-1-5 Table 5.1) with the
/// recommended `eta = 1.2` for steel grades up to S460.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:5.1-T5.1",
    oracle = "EN 1993-1-5:2006 §5 Table 5.1 chi_w branches (eta; 0.83/lambda_w; 1.37/(0.7+lambda_w) rigid, 0.83/lambda_w non-rigid)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn chi_w(lambda_w: f64, end_post: EndPost, eta: f64) -> f64 {
    let small = R2_0_83 / eta;
    if lambda_w < small {
        eta
    } else if lambda_w < R2_1_08 {
        R2_0_83 / lambda_w
    } else if matches!(end_post, EndPost::Rigid) {
        R2_1_37 / (R2_0_7 + lambda_w)
    } else {
        R2_0_83 / lambda_w
    }
}

/// Modified slenderness `lambda_w` of an unstiffened web (§5.3, `kw = 1`).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:5.3-lambdaw",
    oracle = "EN 1993-1-5:2006 §5.3 lambda_w = (hw/tw)/(86.4 eps) with kw = 1",
    by = "audit",
    on = "2026-12-03"
)]
pub fn lambda_w_unstiffened(hw: f64, tw: f64, eps: f64) -> f64 {
    (hw / tw) / (R2_86_4 * eps)
}

/// Shear buckling verification output.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct ShearBucklingReport {
    /// Modified slenderness.
    pub lambda_w: f64,
    /// Web contribution factor.
    pub chi_w: f64,
    /// Web contribution `Vb,Rd,c` (N).
    pub v_b_rd_c: f64,
    /// Upper limit `eta fyw hw t / sqrt(3)` (N).
    pub v_limit: f64,
}

/// Runs the simple post-critical web check (no flange contribution —
/// `Vbf,Rd` is added by the caller when the flanges are stiff enough).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive inputs.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-5:5.1-vbrdc",
    oracle = "EN 1993-1-5:2006 §5(3) Vb,Rd,c = chi_w fyw hw t / sqrt(3) with the eta fyw hw t / sqrt(3) cap",
    by = "audit",
    on = "2026-12-03"
)]
pub fn shear_buckling_check(
    hw: f64,
    tw: f64,
    fyw: f64,
    end_post: EndPost,
    eta: f64,
) -> Result<ShearBucklingReport, Ec3Error> {
    if hw <= 0.0 || tw <= 0.0 || fyw <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "shear buckling needs positive web dimensions".to_owned(),
        ));
    }
    let eps = (R2_235E6 / fyw).sqrt();
    let lambda = lambda_w_unstiffened(hw, tw, eps);
    let chi = chi_w(lambda, end_post, eta);
    let v_b_rd_c = chi * fyw * hw * tw / (R2_3_0.sqrt());
    let v_limit = eta * fyw * hw * tw / R2_3_0.sqrt();
    Ok(ShearBucklingReport {
        lambda_w: lambda,
        chi_w: chi,
        v_b_rd_c,
        v_limit,
    })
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

    #[test]
    fn class4_effective_section_matches_fixture() {
        let fx = fixture("FX-EC3-CLASS4.json");
        let expected = &fx["expected"];
        let section = WeldedISection {
            hw: 0.6,
            tw: 0.008,
            bf: 0.3,
            tf: 0.010,
            fy: 235e6,
        };
        let eff = effective_section_bending(&section).expect("effective section");
        let check = |got: f64, key: &str| {
            let want = expected[key].as_f64().unwrap_or_else(|| panic!("{key}"));
            assert_relative_eq!(got, want, max_relative = 1e-4);
        };
        check(eff.lambda_p_flange, "lam_bar_p_flange");
        check(eff.rho_flange, "rho_flange");
        check(eff.beff_flange, "beff_flange_m");
        check(eff.lambda_p_web, "lam_bar_p_web");
        check(eff.psi_web, "psi_web");
        check(eff.rho_web, "rho_web");
        check(eff.be1, "be1_m");
        check(eff.be2, "be2_m");
        check(eff.a_eff, "a_eff_m2");
        check(eff.i_eff, "i_eff_m4");
        check(eff.w_eff_compression, "w_eff_compression_m3");
        check(eff.w_eff_tension, "w_eff_tension_m3");
        check(eff.e_n, "e_n_m");
        // The effective area is smaller than the gross one and the shift
        // points towards the tension side (compressed top flange reduced).
        assert!(eff.a_eff < eff.a_gross);
        assert!(eff.e_n > 0.0);
        assert!(eff.w_eff_compression < eff.w_eff_tension);
    }

    #[test]
    fn shear_buckling_matches_fixture() {
        let fx = fixture("FX-EC3-CLASS4.json");
        let sb = &fx["shear_buckling_1993_1_5_s5"];
        let expected = &sb["expected"];
        let report =
            shear_buckling_check(0.6, 0.008, 235e6, EndPost::Rigid, 1.2).expect("shear buckling");
        assert_relative_eq!(
            report.lambda_w,
            expected["lam_bar_w"].as_f64().expect("lam"),
            max_relative = 2e-6
        );
        assert_relative_eq!(
            report.chi_w,
            expected["chi_w"].as_f64().expect("chi"),
            max_relative = 2e-6
        );
        assert_relative_eq!(
            report.v_b_rd_c,
            expected["vb_rd_c_N"].as_f64().expect("vb"),
            max_relative = 2e-4
        );
        assert_relative_eq!(
            report.v_limit,
            expected["v_limit_N"].as_f64().expect("v"),
            max_relative = 2e-4
        );
        // Non-rigid end post: chi_w stays 0.83/lambda beyond 1.08.
        let nr =
            shear_buckling_check(1.2, 0.008, 235e6, EndPost::NonRigid, 1.2).expect("non rigid");
        let rr = shear_buckling_check(1.2, 0.008, 235e6, EndPost::Rigid, 1.2).expect("rigid");
        assert!(nr.chi_w < rr.chi_w);
    }

    #[test]
    fn rho_functions_respect_the_limits() {
        assert_abs_diff_eq!(rho_internal(-1.0, 0.1), 1.0, epsilon = 1e-12);
        let slim = rho_internal(-1.0, 0.5);
        let slender = rho_internal(-1.0, 1.5);
        assert!(slender < slim);
        assert!(rho_outstand(2.0) >= 0.0);
        assert_abs_diff_eq!(rho_outstand(0.5), 1.0, epsilon = 1e-12);
    }

    /// MATH-03: solver stresses (compression negative) map cleanly to
    /// Eurocode Table 4.1 (compression positive) for pure bending.
    #[test]
    fn test_class4_k_sigma_pure_bending() {
        let k_sigma = k_sigma_from_solver_stresses(-355.0, 355.0);
        assert_relative_eq!(k_sigma, 23.88, epsilon = 0.02);
    }

    #[test]
    fn k_sigma_internal_matches_en1993_1_5_table_4_1() {
        assert!((k_sigma_internal(-2.0) - 53.82).abs() < 1e-9);
        assert!((k_sigma_internal(-1.5) - 37.375).abs() < 1e-9);
    }
}
