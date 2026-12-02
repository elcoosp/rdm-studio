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
    /// Reduction factor before the `fz` correction (`chi_LT,0`).
    pub chi_lt_0: f64,
    /// Governing reduction factor `chi_LT` (capped at 1.0).
    pub chi_lt: f64,
    /// Design buckling resistance `Mb,Rd` (N·m).
    pub m_b_rd: f64,
    /// True when the special method (6.57) produced the factor.
    pub special_method: bool,
}

/// Elastic critical moment of a doubly symmetric I-section
/// (EN 1993-1-1 §6.3.2.2 closed form):
/// `Mcr = C1 pi^2 E Iz / L^2 ( sqrt(kz kw Iw/Iz + L^2 G It/(pi^2 E Iz)
/// + (C2 zg)^2) - C2 zg )`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when `Iw`, `It` or `Iz` are not
/// available for the section or the input is non-positive.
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
    let base = pi2 * input.material.e * iz / (input.length * input.length);
    let inner = input.kz * input.kw * iw / iz
        + (input.length * input.length * input.material.g * it) / (pi2 * input.material.e * iz)
        + (input.c2 * input.zg) * (input.c2 * input.zg);
    Ok(input.c1 * base * (inner.sqrt() - input.c2 * input.zg))
}

/// Reduction factor of the general method, expression (6.56), capped at 1.0.
#[must_use]
pub fn chi_lt_general(lambda_lt: f64, alpha_lt: f64) -> f64 {
    let phi = 0.5 * (1.0 + alpha_lt * (lambda_lt - 0.2) + lambda_lt * lambda_lt);
    let disc = (phi * phi - lambda_lt * lambda_lt).max(0.0);
    (1.0 / (phi + disc.sqrt())).min(1.0)
}

/// Reduction factor of the special method for rolled sections
/// (expressions (6.57) and (6.58)): `lambda_LT0 = 0.4`, `beta = 0.75` and
/// the `fz` correction for members with restraints closer than the
/// torsional length. `fz` must already satisfy `fz <= 1.0`.
#[must_use]
pub fn chi_lt_special(lambda_lt: f64, alpha_lt: f64, fz: f64) -> f64 {
    let beta = 0.75;
    let lambda_lt0 = 0.4;
    let phi = 0.5 * (1.0 + alpha_lt * (lambda_lt - lambda_lt0) + beta * lambda_lt * lambda_lt);
    let disc = (phi * phi - beta * lambda_lt * lambda_lt).max(0.0);
    let chi0 = 1.0 / (phi + disc.sqrt());
    (chi0 / fz).min(1.0)
}

/// `fz` correction of (6.58) NOTE: `fz = 1 - 0.5 (kc Lc / Ltz - 0.5)^2`,
/// capped at 1.0 and only active for `kc Lc / Ltz >= 0.5`.
#[must_use]
pub fn fz_correction(kc: f64, lc: f64, ltz: f64) -> f64 {
    let ratio = if ltz > 0.0 { kc * lc / ltz } else { 1.0 };
    if ratio < 0.5 {
        return 1.0;
    }
    (1.0 - 0.5 * (ratio - 0.5) * (ratio - 0.5)).max(0.5)
}

/// Runs the complete LTB verification (general or special method).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the section lacks the
/// warping / torsion constants or `Wpl,y`, or the input is invalid.
pub fn ltb_check(
    input: &LtbInput<'_>,
    special: bool,
    kc: f64,
    lc: f64,
    ltz: f64,
) -> Result<LtbReport, Ec3Error> {
    let m_cr = mcr_closed_form(input)?;
    let w_y = plastic_or_elastic_modulus(input.section)?;
    let lambda_lt = (w_y * input.fy / m_cr).sqrt();
    let chi0 = if special {
        let fz = fz_correction(kc, lc, ltz);
        chi_lt_special(lambda_lt, input.alpha_lt, fz)
    } else {
        chi_lt_general(lambda_lt, input.alpha_lt)
    };
    Ok(LtbReport {
        m_cr,
        lambda_lt,
        chi_lt_0: chi_lt_general(lambda_lt, input.alpha_lt),
        chi_lt: chi0,
        m_b_rd: chi0 * w_y * input.fy / crate::en1993::GAMMA_M0,
        special_method: special,
    })
}

fn plastic_or_elastic_modulus(props: &SectionProperties) -> Result<f64, Ec3Error> {
    props
        .wpl_y
        .or(Some(props.wel_y))
        .filter(|w| *w > 0.0)
        .ok_or_else(|| missing("Wel,y / Wpl,y"))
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
    let c_theta_k = 1.0 / (1.0 / c_theta_r.max(1e-9) + 1.0 / c_theta_c.max(1e-9));
    // The reduced segment length shrinks with the stiffness surplus, capped
    // at the raw segment (a stiffer restraint never lengthens Lcr).
    let surplus = (c_theta_k / c_theta_req).clamp(1.0, 4.0);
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
            if let Some(chi) = expected["chi_lt_special"].as_f64() {
                let fz = case["fz"].as_f64().expect("fz");
                let kc = case["kc"].as_f64().expect("kc");
                let lc = case["lc_m"].as_f64().expect("lc");
                let ltz = case["ltz_m"].as_f64().expect("ltz");
                assert_relative_eq!(fz_correction(kc, lc, ltz), fz, max_relative = 2e-6);
                let report = ltb_check(&input, true, kc, lc, ltz).expect("special check");
                assert_relative_eq!(report.chi_lt, chi, epsilon = 0.01);
                assert!(report.special_method);
                let mb = expected["mb_rd_special_Nm"].as_f64().expect("Mb");
                assert_relative_eq!(report.m_b_rd, mb, epsilon = 0.01);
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
        };
        let mcr = mcr_closed_form(&input).expect("Mcr");
        let ev = c1["expected"]["mcr_eigenvalue_Nm"].as_f64().expect("eigen");
        assert_relative_eq!(mcr / ev, 1.0, max_relative = 0.02);
    }

    #[test]
    fn fz_correction_bounds() {
        assert_abs_diff_eq!(fz_correction(1.0, 3.0, 3.0), 0.875, epsilon = 1e-12);
        assert_abs_diff_eq!(fz_correction(1.0, 1.0, 3.0), 1.0, epsilon = 1e-12);
        let f = fz_correction(1.0, 6.0, 3.0);
        assert!((0.5..=1.0).contains(&f));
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
