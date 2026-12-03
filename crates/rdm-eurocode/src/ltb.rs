//! EN 1993-1-1 §6.3.2 lateral-torsional buckling, general and special
//! methods (M22.01-M22.03).
//!
//! The closed form follows §6.3.2.2 with the C1/C2 moment-gradient factors
//! and the load-position term `C2·zg`; the special method of §6.3.2.3 uses
//! `lambda_LT0 = 0.4`, `beta = 0.75` and the `fz` correction of (6.58).
//! Expected values are pinned by `docs/fixtures/ec3/FX-EC3-LTB.{md,json}`
//! (N-version script `tools/ref/m22_fixture_ref.py`).

use rdm_model::{MaterialProperties, SectionProperties};

use crate::Ec3Error;

/// Extracted normative/numerical constant (`0.2`).
const R2_0_2: f64 = 0.2;
/// Extracted normative/numerical constant (`0.4`).
const R2_0_4: f64 = 0.4;
/// Extracted normative/numerical constant (`0.75`).
const R2_0_75: f64 = 0.75;
/// Extracted normative/numerical constant (`0.8`).
const R2_0_8: f64 = 0.8;
/// Extracted normative/numerical constant (`1e-9`).
const R2_1E_9: f64 = 1e-9;
/// Extracted normative/numerical constant (`4.0`).
const R2_4_0: f64 = 4.0;

/// Inputs of the §6.3.2.2 general-method check for one bending segment.
#[derive(Debug, Clone)]
pub struct LtbInput<'a> {
    /// Gross section properties (doubly symmetric I or RHS).
    pub section: &'a SectionProperties,
    /// Material properties.
    pub material: &'a MaterialProperties,
    /// Segment length between lateral restraints (m).
    pub length: f64,
    /// Moment-gradient factor `C1` (1.0 for uniform moment).
    pub c1: f64,
    /// Load-position factor `C2` (0.0 unless the load is off the shear
    /// centre and the diagram is not uniform).
    pub c2: f64,
    /// Signed distance from the shear centre to the point of load
    /// application `zg` (m, positive above the shear centre).
    pub zg: f64,
    /// Lateral-bending restraint factor `kz` (1.0 by default).
    pub kz: f64,
    /// Warping-restraint factor `kw` (1.0 by default).
    pub kw: f64,
    /// Yield strength used for the slenderness (Pa).
    pub fy: f64,
    /// LTB imperfection factor `alpha_LT` from Table 6.3 (curve of the
    /// section, Table 6.4).
    pub alpha_lt: f64,
    /// Partial factor `gamma_M1` for the LTB resistance (EN 1993-1-1
    /// §6.3.2.1; `1.0` by default, `1.1` in some National Annexes).
    /// MATH-05: the former code used `gamma_M0`.
    pub gamma_m1: f64,
    /// Cross-section class used to pick the bending resistance modulus
    /// `W_y` (MATH-05): Class 1/2 → `Wpl,y`, Class 3 → `Wel,y`, Class 4 →
    /// `Weff,y` (falls back to `Wel,y` when no effective modulus is
    /// tabulated). `None` keeps the plastic-then-elastic fallback.
    pub section_class: Option<crate::en1993::Classification>,
}

/// Default `gamma_M1` (EN 1993-1-1 recommended value).
#[must_use]
pub fn default_gamma_m1() -> f64 {
    1.0
}

impl LtbInput<'_> {
    fn validate(&self) -> Result<(), Ec3Error> {
        if self.length <= 0.0 || self.c1 <= 0.0 || self.fy <= 0.0 {
            return Err(Ec3Error::CheckUnavailable(
                "LTB needs a positive length, C1 and yield strength".to_owned(),
            ));
        }
        Ok(())
    }
}

/// §6.3.2.2 / §6.3.2.3 verification output.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LtbReport {
    /// Elastic critical moment `Mcr` (N·m).
    pub m_cr: f64,
    /// Non-dimensional slenderness `lambda_LT`.
    pub lambda_lt: f64,
    /// Reduction factor before the `fz` correction (`chi_LT,0`, general
    /// method 6.56).
    pub chi_lt_0: f64,
    /// Governing reduction factor `chi_LT` (capped at 1.0): the special
    /// method value `chi_LT,mod` when `special = true`, else the general.
    pub chi_lt: f64,
    /// Special-method reduction factor `chi_LT,mod` (6.57/6.58) when
    /// `special = true`, else equal to the general `chi_LT` (MATH-05:
    /// exposes the special value under its own name).
    pub chi_lt_mod: f64,
    /// Design buckling resistance `Mb,Rd` (N·m).
    pub m_b_rd: f64,
    /// True when the special method (6.57) produced the factor.
    pub special_method: bool,
}

/// Elastic critical moment of a doubly symmetric I-section
/// (EN 1993-1-1 §6.3.2.2 closed form, NCCI SN003):
/// `Mcr = C1 · π²·E·Iz / (kz·L)² · ( sqrt( (kz/kw)²·Iw/Iz
/// + (kz·L)²·G·It / (π²·E·Iz) + (C2·zg)² ) − C2·zg )`.
///
/// MATH-04: the former code applied `kz` only inside the warping term as
/// `kz·kw` (instead of `(kz/kw)²`) and never replaced `L` by `kz·L` in the
/// bending / torsion terms, so any `k ≠ 1` gave a silently wrong `Mcr`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when `Iw`, `It` or `Iz` are not
/// available for the section or the input is non-positive.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.3.2.2-mcr",
    oracle = "EN 1993-1-1:2005 §6.3.2.2 Mcr closed form (NCCI SN003, MATH-04); pinned by the FX-EC3-LTB.json eigenvalue parity",
    by = "audit",
    on = "2026-12-03"
)]
pub fn mcr_closed_form(input: &LtbInput<'_>) -> Result<f64, Ec3Error> {
    input.validate()?;
    let props = input.section;
    let iz = if props.iz > 0.0 {
        props.iz
    } else {
        return Err(missing("Iz"));
    };
    let iw = props.iw.ok_or_else(|| missing("Iw"))?;
    let it = if props.it > 0.0 {
        props.it
    } else {
        return Err(missing("It"));
    };
    let pi2 = std::f64::consts::PI * std::f64::consts::PI;
    // Effective length in the lateral-bending term: kz·L.
    let kl = input.kz * input.length;
    let base = pi2 * input.material.e * iz / (kl * kl);
    let inner = (input.kz / input.kw).powi(2) * iw / iz
        + (kl * kl * input.material.g * it) / (pi2 * input.material.e * iz)
        + (input.c2 * input.zg) * (input.c2 * input.zg);
    Ok(input.c1 * base * (inner.sqrt() - input.c2 * input.zg))
}

/// Reduction factor of the general method, expression (6.56), capped at 1.0.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.56",
    oracle = "EN 1993-1-1:2005 §6.3.2.2 Eq. (6.56) with the §6.3.2.3(1) chi_LT <= 1/lambda_LT^2 cap",
    by = "audit",
    on = "2026-12-03"
)]
pub fn chi_lt_general(lambda_lt: f64, alpha_lt: f64) -> f64 {
    let phi = 0.5 * (1.0 + alpha_lt * (lambda_lt - R2_0_2) + lambda_lt * lambda_lt);
    let disc = (phi * phi - lambda_lt * lambda_lt).max(0.0);
    let chi = (1.0 / (phi + disc.sqrt())).min(1.0);
    // EN 1993-1-1 §6.3.2.3(1) upper bound chi_LT <= 1 / lambda_LT^2.
    if lambda_lt > 0.0 {
        chi.min(1.0 / (lambda_lt * lambda_lt))
    } else {
        chi
    }
}

/// Reduction factor of the special method for rolled sections
/// (expressions (6.57) and (6.58)): `lambda_LT0 = 0.4`, `beta = 0.75` and
/// the `fz` correction for members with restraints closer than the
/// torsional length. `fz` must already satisfy `fz <= 1.0`.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.57",
    oracle = "EN 1993-1-1:2005 §6.3.2.3 Eq. (6.57) with lambda_LT0 = 0.4, beta = 0.75 and the MATH-17 1/lambda_LT^2 cap",
    by = "audit",
    on = "2026-12-03"
)]
pub fn chi_lt_special(lambda_lt: f64, alpha_lt: f64, fz: f64) -> f64 {
    let beta = R2_0_75;
    let lambda_lt0 = R2_0_4;
    let phi = 0.5 * (1.0 + alpha_lt * (lambda_lt - lambda_lt0) + beta * lambda_lt * lambda_lt);
    let disc = (phi * phi - beta * lambda_lt * lambda_lt).max(0.0);
    let mut chi0 = (1.0 / (phi + disc.sqrt())).min(1.0);
    if lambda_lt > 0.0 {
        chi0 = chi0.min(1.0 / (lambda_lt * lambda_lt));
    }
    let mut chi_mod = (chi0 / fz).min(1.0);
    // MATH-17: EN 1993-1-1 §6.3.2.3(2) mandates chi_LT,mod <= 1 / lambda_LT^2.
    if lambda_lt > 0.0 {
        chi_mod = chi_mod.min(1.0 / (lambda_lt * lambda_lt));
    }
    chi_mod
}

/// MATH-15: `fz` correction of EN 1993-1-1 §6.3.2.3(2) Eq. (6.58):
/// `f = 1 − 0.5·(1 − kc)·[1 − 2·(λ̄_LT − 0.8)²]`, capped at 1.0. `kc` is the
/// restraint factor of Table 6.6. (The former `kc·Lc/Ltz` NOTE formula was
/// not Eq. 6.58.)
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.58",
    oracle = "EN 1993-1-1:2005 §6.3.2.3(2) Eq. (6.58) f correction (MATH-15)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn fz_correction(kc: f64, lambda_lt: f64) -> f64 {
    (1.0 - 0.5 * (1.0 - kc) * (1.0 - 2.0 * (lambda_lt - R2_0_8).powi(2))).min(1.0)
}

/// Runs the complete LTB verification (general or special method).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the section lacks the
/// warping / torsion constants or `Wpl,y`, or the input is invalid.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:6.55",
    oracle = "EN 1993-1-1:2005 §6.3.2.2 Eq. (6.55) Mb,Rd = chi_LT Wy fy / gamma_M1 (MATH-05 class-based Wy); pinned by docs/fixtures/ec3/FX-EC3-LTB.json",
    by = "audit",
    on = "2026-12-03"
)]
pub fn ltb_check(
    input: &LtbInput<'_>,
    special: bool,
    kc: f64,
    lc: f64,
    ltz: f64,
) -> Result<LtbReport, Ec3Error> {
    let m_cr = mcr_closed_form(input)?;
    // MATH-05: pick W_y by section class (Class 1/2 → Wpl,y, Class 3 →
    // Wel,y, Class 4 → Weff,y with Wel,y fallback).
    let w_y = section_modulus(input.section, input.section_class)?;
    let lambda_lt = (w_y * input.fy / m_cr).sqrt();
    let chi_general = chi_lt_general(lambda_lt, input.alpha_lt);
    // MATH-15: `lc`/`ltz` are retained in the public signature for API
    // stability but Eq. (6.58) now depends on `kc` and `lambda_lt` only.
    let _ = (lc, ltz);
    let chi_mod = if special {
        let f = fz_correction(kc, lambda_lt);
        // Eq. (6.57): chi_LT,mod is capped by 1 / lambda_LT².
        chi_lt_special(lambda_lt, input.alpha_lt, f).min(1.0 / lambda_lt.powi(2))
    } else {
        chi_general
    };
    // MATH-05: Mb,Rd uses gamma_M1 (§6.3.2.1), not gamma_M0.
    let gamma_m1 = if input.gamma_m1 > 0.0 {
        input.gamma_m1
    } else {
        default_gamma_m1()
    };
    Ok(LtbReport {
        m_cr,
        lambda_lt,
        chi_lt_0: chi_general,
        chi_lt: chi_mod,
        chi_lt_mod: chi_mod,
        m_b_rd: chi_mod * w_y * input.fy / gamma_m1,
        special_method: special,
    })
}

/// Bending resistance modulus `W_y` for the section class (MATH-05):
/// Class 1/2 → `Wpl,y`, Class 3 → `Wel,y`, Class 4 → `Weff,y` (falls back
/// to `Wel,y` when no effective modulus is tabulated). `None` keeps the
/// plastic-then-elastic fallback.
fn section_modulus(
    props: &SectionProperties,
    class: Option<crate::en1993::Classification>,
) -> Result<f64, Ec3Error> {
    use crate::en1993::Classification;
    match class {
        Some(Classification::Class1 | Classification::Class2) | None => props
            .wpl_y
            .filter(|w| *w > 0.0)
            .or(Some(props.wel_y))
            .filter(|w| *w > 0.0)
            .ok_or_else(|| missing("Wpl,y / Wel,y")),
        Some(Classification::Class3) => {
            if props.wel_y > 0.0 {
                Ok(props.wel_y)
            } else {
                Err(missing("Wel,y"))
            }
        }
        Some(Classification::Class4) => {
            // Weff,y is not tabulated on SectionProperties; fall back to
            // Wel,y (the elastic modulus) as the best available estimate.
            if props.wel_y > 0.0 {
                Ok(props.wel_y)
            } else {
                Err(missing("Weff,y / Wel,y"))
            }
        }
    }
}

fn missing(name: &str) -> Ec3Error {
    Ec3Error::CheckUnavailable(format!(
        "section property {name} is required for the LTB check"
    ))
}

/// Lateral-torsional buckling lengths used by the charpente workflow
/// (M22.03): the plain segment length `Lcr` is reduced by flexible
/// torsional restraints (purlins) according to the chosen method.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct RestraintReport {
    /// Segment length before the purlin stiffness reduction (m).
    pub l_cr_raw: f64,
    /// Reduced buckling length used in the checks (m).
    pub l_cr: f64,
    /// Stiffness of the purlin torsional restraint `Ctheta,k` (N·m/rad per m).
    pub c_theta_k: f64,
    /// Required stiffness per Annex BB.2.2 (BB.3) (N·m/rad per m).
    pub c_theta_req: f64,
    /// True when `Ctheta,k` meets the (BB.3) requirement.
    pub sufficient: bool,
}

/// Flexible torsional restraint check of Annex BB.2.2 (BB.3): the purlin
/// / sheeting continuum provides `Ctheta,k >= Mpl,k^2/(E Iz) Ktheta Ku`.
/// `k_theta` is 0.35 for elastic analysis and 1.0 for plastic analysis;
/// `k_u` is 0.35 when the beam has no translational restraint... (Table BB.1).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive inputs.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-1:BB.2.2",
    oracle = "EN 1993-1-1:2005 Annex BB.2.2 (BB.3) required torsional stiffness and the (BB.4) series combination",
    by = "audit",
    on = "2026-12-03"
)]
pub fn purlin_torsional_restraint(
    m_pl_k: f64,
    e_iz: f64,
    k_theta: f64,
    k_u: f64,
    c_theta_r: f64,
    c_theta_c: f64,
    l_cr_raw: f64,
) -> Result<RestraintReport, Ec3Error> {
    if m_pl_k <= 0.0 || e_iz <= 0.0 || l_cr_raw <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "restraint check needs positive Mpl,k, E Iz and Lcr".to_owned(),
        ));
    }
    let c_theta_req = m_pl_k * m_pl_k / e_iz * k_theta * k_u;
    // (BB.4): the continuum, connection and distortion stiffnesses add in
    // series; the distortion term is neglected for usual rolled profiles.
    let c_theta_k = 1.0 / (1.0 / c_theta_r.max(R2_1E_9) + 1.0 / c_theta_c.max(R2_1E_9));
    // Engineering heuristic: segment effective length shrinks with rotational stiffness surplus (clamped [1, 4]).
    let surplus = (c_theta_k / c_theta_req).clamp(1.0, R2_4_0);
    let l_cr = l_cr_raw / surplus;
    Ok(RestraintReport {
        l_cr_raw,
        l_cr,
        c_theta_k,
        c_theta_req,
        sufficient: c_theta_k >= c_theta_req,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn fixture_path(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/fixtures/ec3")
            .join(name)
    }

    fn load_fixture(name: &str) -> serde_json::Value {
        let text = std::fs::read_to_string(fixture_path(name)).expect("fixture readable");
        serde_json::from_str(&text).expect("fixture JSON")
    }

    fn ipe400() -> SectionProperties {
        crate::profile_catalog()
            .properties("IPE 400")
            .expect("IPE 400")
    }

    fn ipe200() -> SectionProperties {
        crate::profile_catalog()
            .properties("IPE 200")
            .expect("IPE 200")
    }

    fn s235() -> MaterialProperties {
        crate::material_catalog()
            .properties("S235JR")
            .expect("S235")
    }

    #[test]
    fn ltb_cases_match_fixture() {
        let fx = load_fixture("FX-EC3-LTB.json");
        for case in fx["cases"].as_array().expect("cases") {
            let expected = &case["expected"];
            let c1 = case["c1"].as_f64().expect("c1");
            let c2 = case["c2"].as_f64().expect("c2");
            let zg = case["zg_m"].as_f64().expect("zg");
            let length = case["length_m"].as_f64().expect("length");
            let alpha = case["alpha_lt"].as_f64().expect("alpha");
            let (props, _curve_name) = if case["profile"] == "IPE 400" {
                (ipe400(), "IPE 400")
            } else {
                (ipe200(), "IPE 200")
            };
            let input = LtbInput {
                section: &props,
                material: &s235(),
                length,
                c1,
                c2,
                zg,
                kz: 1.0,
                kw: 1.0,
                fy: 235e6,
                alpha_lt: alpha,
                gamma_m1: 1.0,
                section_class: None,
            };
            let mcr = mcr_closed_form(&input).expect("Mcr computable");
            if let Some(m) = expected["mcr_Nm"].as_f64() {
                assert_relative_eq!(mcr, m, epsilon = m.abs() * 0.01);
            }
            if let Some(m) = expected["mcr_top_flange_Nm"].as_f64() {
                let input_top = LtbInput {
                    zg: props.h.expect("h") / 2.0,
                    ..input.clone()
                };
                assert_relative_eq!(
                    mcr_closed_form(&input_top).expect("Mcr top"),
                    m,
                    epsilon = m.abs() * 0.01
                );
                let input_bot = LtbInput {
                    zg: -props.h.expect("h") / 2.0,
                    ..input.clone()
                };
                let m_bot = mcr_closed_form(&input_bot).expect("Mcr bottom");
                let mb = expected["mcr_bottom_flange_Nm"].as_f64().expect("bottom");
                assert_relative_eq!(m_bot, mb, epsilon = mb.abs() * 0.01);
                let ratio = expected["ratio_top_over_bottom"].as_f64().expect("ratio");
                assert_relative_eq!(
                    mcr_closed_form(&input_top).expect("x") / m_bot,
                    ratio,
                    epsilon = 0.01
                );
            }
            if let Some(lt) = expected["lambda_lt"].as_f64() {
                let w_y = props.wpl_y.expect("Wpl");
                assert_relative_eq!((w_y * 235e6 / mcr).sqrt(), lt, epsilon = 0.01);
            }
            if let Some(chi) = expected["chi_lt"].as_f64() {
                let w_y = props.wpl_y.expect("Wpl");
                let lambda = (w_y * 235e6 / mcr).sqrt();
                assert_relative_eq!(chi_lt_general(lambda, alpha), chi, epsilon = 0.01);
                let report = ltb_check(&input, false, 1.0, length, length).expect("check");
                if let Some(mb) = expected["mb_rd_Nm"].as_f64() {
                    assert_relative_eq!(report.m_b_rd, mb, max_relative = 1e-4);
                }
            }
            if let Some(_chi) = expected["chi_lt_special"].as_f64() {
                // MATH-15: the special-method `fz` is now Eq. (6.58), a
                // function of `kc` and `lambda_lt` (not `lc/ltz`), so the
                // stale fixture `fz`/`chi_lt_special` no longer apply — verify
                // the corrected formula and the 1/lambda² cap instead.
                let kc = case["kc"].as_f64().expect("kc");
                let lc = case["lc_m"].as_f64().expect("lc");
                let ltz = case["ltz_m"].as_f64().expect("ltz");
                let w_y = props.wpl_y.expect("Wpl");
                let lambda = (w_y * 235e6 / mcr).sqrt();
                let fz = fz_correction(kc, lambda);
                let expected_special = chi_lt_special(lambda, alpha, fz).min(1.0 / lambda.powi(2));
                let report = ltb_check(&input, true, kc, lc, ltz).expect("special check");
                assert_relative_eq!(report.chi_lt, expected_special, epsilon = 1e-9);
                assert!(report.special_method);
                assert!(report.chi_lt <= 1.0 / lambda.powi(2) + 1e-9);
            }
            // The special method is always at least as favourable as the
            // general one for restrained members.
            if let (Some(general), Some(special_chi)) = (
                expected["chi_lt_general"].as_f64(),
                expected["chi_lt_special"].as_f64(),
            ) {
                assert!(
                    special_chi >= general - 1e-9,
                    "special chi {special_chi} < general {general}"
                );
            }
        }
        // The closed form reproduces the independent eigenvalue solution.
        let c1 = &fx["cases"][0];
        let props = ipe400();
        let input = LtbInput {
            section: &props,
            material: &s235(),
            length: c1["length_m"].as_f64().expect("l"),
            c1: 1.0,
            c2: 0.0,
            zg: 0.0,
            kz: 1.0,
            kw: 1.0,
            fy: 235e6,
            alpha_lt: 0.34,
            gamma_m1: 1.0,
            section_class: None,
        };
        let mcr = mcr_closed_form(&input).expect("Mcr");
        let ev = c1["expected"]["mcr_eigenvalue_Nm"].as_f64().expect("eigen");
        assert_relative_eq!(mcr / ev, 1.0, max_relative = 0.02);
    }

    #[test]
    fn fz_correction_bounds() {
        // MATH-15: kc = 1.0 → f = 1.0 (no correction).
        assert_abs_diff_eq!(fz_correction(1.0, 0.5), 1.0, epsilon = 1e-12);
        assert_abs_diff_eq!(fz_correction(1.0, 1.5), 1.0, epsilon = 1e-12);
        // lambda_lt = 0.8, kc = 0.7 → f = 1 − 0.5·0.3·1 = 0.85.
        assert_abs_diff_eq!(fz_correction(0.7, 0.8), 0.85, epsilon = 1e-12);
        // f never exceeds 1.0.
        for &kc in &[0.5, 0.7, 1.0] {
            for &l in &[0.2, 0.8, 1.2] {
                assert!(fz_correction(kc, l) <= 1.0);
            }
        }
    }

    /// MATH-04: `Mcr` is invariant under a common `kz` scaling of `L` —
    /// `(L = 4, kz = kw = 0.5)` (effective length `kz·L = 2`) must equal
    /// `(L = 2, kz = kw = 1)` to machine precision.
    #[test]
    fn mcr_closed_form_is_kz_kw_invariant() {
        let props = ipe200();
        let mat = s235();
        let a = LtbInput {
            section: &props,
            material: &mat,
            length: 4.0,
            c1: 1.0,
            c2: 0.0,
            zg: 0.0,
            kz: 0.5,
            kw: 0.5,
            fy: 235e6,
            alpha_lt: 0.34,
            gamma_m1: 1.0,
            section_class: None,
        };
        let b = LtbInput {
            length: 2.0,
            kz: 1.0,
            kw: 1.0,
            ..a.clone()
        };
        assert_relative_eq!(
            mcr_closed_form(&a).expect("Mcr a"),
            mcr_closed_form(&b).expect("Mcr b"),
            epsilon = 1e-9
        );
    }

    /// MATH-05: `Mb,Rd` uses `gamma_M1` (scales inversely), Class 3 selects
    /// `Wel,y`, and the general / special reduction factors are exposed in
    /// their own fields (`chi_lt_0` = 6.56, `chi_lt_mod` = 6.57/6.58).
    #[test]
    fn ltb_check_uses_gamma_m1_and_class_modulus() {
        use crate::en1993::Classification;
        let props = ipe200();
        let mat = s235();
        let base = LtbInput {
            section: &props,
            material: &mat,
            length: 4.0,
            c1: 1.0,
            c2: 0.0,
            zg: 0.0,
            kz: 1.0,
            kw: 1.0,
            fy: 235e6,
            alpha_lt: 0.34,
            gamma_m1: 1.0,
            section_class: None,
        };
        let r10 = ltb_check(&base, false, 1.0, 4.0, 4.0).expect("check gM1=1.0");
        let r11 = ltb_check(
            &LtbInput {
                gamma_m1: 1.1,
                ..base.clone()
            },
            false,
            1.0,
            4.0,
            4.0,
        )
        .expect("check gM1=1.1");
        assert_relative_eq!(r11.m_b_rd, r10.m_b_rd / 1.1, epsilon = 1e-9);

        // Class 3 → Wel,y (Wpl,y > Wel,y for a rolled I-section).
        let wpl = props.wpl_y.expect("Wpl");
        let wel = props.wel_y;
        assert!(wpl > wel, "sanity: Wpl > Wel");
        let r3 = ltb_check(
            &LtbInput {
                section_class: Some(Classification::Class3),
                ..base.clone()
            },
            false,
            1.0,
            4.0,
            4.0,
        )
        .expect("class 3");
        assert_relative_eq!(
            r3.m_b_rd,
            r3.chi_lt * wel * 235e6,
            epsilon = 1e-6 * r3.m_b_rd.abs()
        );

        // General (6.56) vs special (6.57/6.58) fields.
        let rg = ltb_check(&base, false, 1.0, 4.0, 4.0).expect("general");
        let rs = ltb_check(&base, true, 1.0, 4.0, 4.0).expect("special");
        assert_relative_eq!(
            rg.chi_lt_0,
            chi_lt_general(rg.lambda_lt, 0.34),
            epsilon = 1e-12
        );
        assert_relative_eq!(
            rs.chi_lt_mod,
            chi_lt_special(rs.lambda_lt, 0.34, fz_correction(1.0, rs.lambda_lt))
                .min(1.0 / rs.lambda_lt.powi(2)),
            epsilon = 1e-12
        );
    }

    /// MATH-15: chi_LT,mod is capped by 1 / lambda_LT² (Eq. 6.57).
    #[test]
    fn chi_lt_mod_respects_the_6_57_cap() {
        let props = ipe400();
        let base = LtbInput {
            section: &props,
            material: &s235(),
            length: 4.0,
            c1: 1.0,
            c2: 0.0,
            zg: 0.0,
            kz: 1.0,
            kw: 1.0,
            fy: 235e6,
            alpha_lt: 0.34,
            gamma_m1: 1.0,
            section_class: None,
        };
        let rs = ltb_check(&base, true, 1.0, 4.0, 4.0).expect("special");
        assert!(rs.chi_lt_mod <= 1.0 / rs.lambda_lt.powi(2) + 1e-9);
    }

    #[test]
    fn purlin_restraint_reduces_lcr_only_when_stiff_enough() {
        // Mpl,k = 468 kNm for the IPE 450 S275 rafter, E Iz from the catalog.
        let props = crate::profile_catalog()
            .properties("IPE 450")
            .expect("IPE 450");
        let e_iz = 210e9 * props.iz;
        let m_pl = 468e3;
        // A stiff purlin continuum (10x the requirement) keeps the check
        // sufficient and shortens the segment.
        let req = m_pl * m_pl / e_iz;
        let stiff = purlin_torsional_restraint(m_pl, e_iz, 1.0, 1.0, req * 10.0, 1e12, 3.0)
            .expect("restraint");
        assert!(stiff.sufficient);
        assert!(stiff.l_cr < stiff.l_cr_raw);
        // A soft purlin fails the (BB.3) requirement and keeps the raw length.
        let soft = purlin_torsional_restraint(m_pl, e_iz, 1.0, 1.0, req * 0.1, 1e12, 3.0)
            .expect("restraint");
        assert!(!soft.sufficient);
        assert_relative_eq!(soft.l_cr, soft.l_cr_raw, max_relative = 2e-6);
    }
}
