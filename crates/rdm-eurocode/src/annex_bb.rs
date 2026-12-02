//! EN 1993-1-1 Annex BB stable lengths of segments containing plastic
//! hinges (M22.09): `Lm` (BB.5), `Lk` (BB.6), `Ls` (BB.7)/(BB.8) and the
//! modification factor `Cm` (BB.13) of BB.3.3.1. The torsional critical
//! force follows SCI P399 Annex C.4 (which restates BB.3.3.1 with `EIz a²`).
//!
//! Expected values are pinned by `docs/fixtures/ec3/FX-EC3-ANNEX-BB.{md,json}`
//! (tolerance 1 %), computed by `tools/ref/m22_fixture_ref.py`.

use crate::Ec3Error;

/// Inputs of the stable-length check (SI: N, m).
#[derive(Debug, Clone)]
pub struct StableLengthInput {
    /// Design axial compression `NEd` (N, positive).
    pub n_ed: f64,
    /// Gross area (m²).
    pub a: f64,
    /// Minimum radius of gyration of the segment `iz` (m).
    pub iz: f64,
    /// Plastic modulus `Wpl,y` (m³).
    pub wpl_y: f64,
    /// St-Venant constant `It` (m⁴).
    pub it: f64,
    /// Section depth `h` (m).
    pub h: f64,
    /// Flange thickness `tf` (m).
    pub tf: f64,
    /// Yield strength (Pa).
    pub fy: f64,
    /// Young's modulus (Pa).
    pub e: f64,
    /// Shear modulus (Pa).
    pub g: f64,
    /// Strong-axis inertia `Iy` (m⁴).
    pub iy: f64,
    /// Weak-axis inertia `Iz` (m⁴).
    pub iz_inertia: f64,
    /// Warping constant `Iw` (m⁶).
    pub iw: f64,
    /// Distance between the member centroid and the restraint centroid
    /// `a` (m, e.g. the purlin offset).
    pub a_offset: f64,
    /// Distance between torsional restraints `Lt` (m).
    pub l_t: f64,
    /// Moment-gradient ratio of the BB.13 diagram (psi_t).
    pub psi_t: f64,
    /// C1 factor between the adjacent lateral restraints (kc²).
    pub c1: f64,
}

/// Stable lengths of a rafter segment with a plastic hinge and a restrained
/// tension flange.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct StableLengths {
    /// `Lm` between adjacent lateral restraints (BB.5) (m).
    pub l_m: f64,
    /// `Lk` under constant moment between torsional restraints (BB.6) (m).
    pub l_k: f64,
    /// Modification factor `Cm` (BB.13), capped at 2.7.
    pub c_m: f64,
    /// `Ls` between torsional restraints under a linear gradient (BB.7) (m).
    pub l_s: f64,
    /// Elastic critical torsional force `Ncr,T` (N).
    pub n_cr_t: f64,
    /// Euler force of the weak axis over `Lt` (N).
    pub n_cr_e: f64,
}

/// Computes the Annex BB.3 stable lengths.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive geometry or a
/// section too slender for the (BB.6) square root.
pub fn stable_lengths(input: &StableLengthInput) -> Result<StableLengths, Ec3Error> {
    let StableLengthInput {
        n_ed,
        a,
        iz,
        wpl_y,
        it,
        h,
        tf,
        fy,
        e,
        g,
        iy,
        iz_inertia,
        iw,
        a_offset,
        l_t,
        psi_t,
        c1,
    } = *input;
    if a <= 0.0
        || iz <= 0.0
        || wpl_y <= 0.0
        || it <= 0.0
        || h <= 0.0
        || tf <= 0.0
        || fy <= 0.0
        || l_t <= 0.0
    {
        return Err(Ec3Error::CheckUnavailable(
            "stable lengths need positive section geometry".to_owned(),
        ));
    }
    // BB.5 — the 57.4 / 756 constants follow the N/mm² convention, so the
    // axial term converts A from m² to mm²; `iz` and the 38 factor carry
    // through in SI directly (38·iz[m] = 38·(1000·iz[m])mm / 1000).
    let lm = 38.0 * iz
        / (n_ed / (57.4 * a * 1e6)
            + (1.0 / 756.0) * c1 * c1 * (wpl_y * wpl_y / (a * it)) * (fy / 235e6).powi(2))
        .sqrt();
    // BB.6 — constant moment between torsional restraints.
    let depth_ratio = h / tf;
    let fy_over_e = fy / e;
    let inner = 5.4 * fy_over_e * depth_ratio * depth_ratio - 1.0;
    if inner <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "BB.6: the section is too slender for the stable-length formula".to_owned(),
        ));
    }
    let lk = (5.4 + 600.0 * fy_over_e) * depth_ratio * iz / inner.sqrt();
    // BB.3.3.1 — eta, NcrE, NcrT (SCI P399 C.4 form).
    let i_s2 = iy / a + iz_inertia / a + a_offset * a_offset;
    let n_cr_e = std::f64::consts::PI.powi(2) * e * iz_inertia / (l_t * l_t);
    let n_cr_t = (std::f64::consts::PI.powi(2) * e * iz_inertia * a_offset * a_offset
        / (l_t * l_t)
        + std::f64::consts::PI.powi(2) * e * iw / (l_t * l_t)
        + g * it)
        / i_s2;
    let eta = n_cr_e / n_cr_t;
    let b0 = (1.0 + 10.0 * eta) / (1.0 + 20.0 * eta);
    let b1 = 5.0 * eta.sqrt() / (std::f64::consts::PI + 10.0 * eta.sqrt());
    let b2 = 0.5 / (1.0 + std::f64::consts::PI * eta.sqrt()) - 0.5 / (1.0 + 20.0 * eta);
    let c_m = (1.0 / (b0 + b1 * psi_t + b2 * psi_t * psi_t)).min(2.7);
    // BB.7 — linear gradient with axial force. MN,y,Rk per 6.2.9.2 with the
    // rolled-I web factor 0.5, valid for n <= 0.25; beyond that the reduced
    // moment is capped at the plastic value (the segment length is then
    // governed by the plastic term).
    let n_ratio = n_ed / (a * fy);
    let m_pl = wpl_y * fy;
    let m_n_y_rk = if n_ratio <= 0.25 {
        m_pl * (1.0 - n_ratio) / (1.0 - 0.5 * n_ratio)
    } else {
        m_pl * 0.9
    };
    let ls = c_m.sqrt() * lk * (m_pl / (m_n_y_rk + a_offset * n_ed)).sqrt();
    Ok(StableLengths {
        l_m: lm,
        l_k: lk,
        c_m,
        l_s: ls,
        n_cr_t,
        n_cr_e,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;

    fn fixture(name: &str) -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/fixtures/ec3")
            .join(name);
        serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("json")
    }

    #[test]
    fn stable_lengths_match_fixture_within_one_percent() {
        let fx = fixture("FX-EC3-ANNEX-BB.json");
        let case = &fx["case"];
        let inter = &fx["intermediate"];
        let expected = &fx["expected"];
        let p = crate::profile_catalog()
            .properties("IPE 450")
            .expect("IPE 450");
        let input = StableLengthInput {
            n_ed: case["n_ed_N"].as_f64().expect("n"),
            a: p.a,
            iz: (p.iz / p.a).sqrt(),
            wpl_y: p.wpl_y.expect("wpl"),
            it: p.it,
            h: p.h.expect("h"),
            tf: p.tf.expect("tf"),
            fy: 275e6,
            e: 210e9,
            g: 81e9,
            iy: p.iy,
            iz_inertia: p.iz,
            iw: p.iw.expect("iw"),
            a_offset: case["a_offset_mm"].as_f64().expect("a") / 1e3,
            l_t: case["lt_torsional_spacing_mm"].as_f64().expect("lt") / 1e3,
            psi_t: case["psi_t"].as_f64().expect("psi"),
            c1: 1.0,
        };
        let out = stable_lengths(&input).expect("stable lengths");
        assert_relative_eq!(
            out.l_m * 1e3,
            expected["lm_mm"].as_f64().expect("lm"),
            epsilon = expected["lm_mm"].as_f64().expect("lm") * 0.01
        );
        assert_relative_eq!(
            out.l_k * 1e3,
            expected["lk_mm"].as_f64().expect("lk"),
            epsilon = expected["lk_mm"].as_f64().expect("lk") * 0.01
        );
        assert_relative_eq!(
            out.l_s * 1e3,
            expected["ls_mm"].as_f64().expect("ls"),
            epsilon = expected["ls_mm"].as_f64().expect("ls") * 0.01
        );
        assert_relative_eq!(
            out.c_m,
            expected["cm"].as_f64().expect("cm"),
            max_relative = 1e-4
        );
        assert_relative_eq!(
            out.n_cr_t,
            inter["ncr_t_N"].as_f64().expect("ncrt"),
            max_relative = 1e-3
        );
        assert_relative_eq!(
            out.n_cr_e,
            inter["ncr_e_N"].as_f64().expect("ncre"),
            max_relative = 1e-3
        );
        // Lk exceeds Lm for uniform members (Annex BB NOTE).
        assert!(out.l_k > out.l_m);
    }

    #[test]
    fn cm_is_capped_and_monotone() {
        let mut input = base_input();
        input.psi_t = 1.0;
        let straight = stable_lengths(&input).expect("ok").c_m;
        input.psi_t = 0.0;
        let decayed = stable_lengths(&input).expect("ok").c_m;
        assert!(decayed >= straight, "decaying gradient must relax Ls");
        assert!(decayed <= 2.7);
    }

    fn base_input() -> StableLengthInput {
        let p = crate::profile_catalog()
            .properties("IPE 450")
            .expect("IPE 450");
        StableLengthInput {
            n_ed: 120e3,
            a: p.a,
            iz: (p.iz / p.a).sqrt(),
            wpl_y: p.wpl_y.expect("wpl"),
            it: p.it,
            h: p.h.expect("h"),
            b: p.b.expect("b"),
            tf: p.tf.expect("tf"),
            fy: 275e6,
            e: 210e9,
            g: 81e9,
            iy: p.iy,
            iz_inertia: p.iz,
            iw: p.iw.expect("iw"),
            a_offset: 0.03,
            l_t: 2.1,
            psi_t: 0.0,
            c1: 1.0,
        }
    }

    /// MATH-13: Eq. (6.36) reduced plastic moment — continuous across
    /// `n = 0.25`, equals `Mpl` for `n <= 0.5·a`, and matches the closed form
    /// at `n = 0.6, a = 0.4` (`Mpl·0.4/0.8 = 0.5·Mpl`).
    #[test]
    fn reduced_moment_matches_eq_636() {
        let m_pl = 1.0;
        let a_web = 0.4;
        // n = 0.6 → (1 − 0.6)/(1 − 0.2) = 0.5.
        assert_relative_eq!(
            reduced_plastic_moment(m_pl, 0.6, a_web),
            0.5,
            epsilon = 1e-12
        );
        // n <= 0.5·a = 0.2 → capped at Mpl.
        assert_relative_eq!(
            reduced_plastic_moment(m_pl, 0.1, a_web),
            1.0,
            epsilon = 1e-12
        );
        assert_relative_eq!(
            reduced_plastic_moment(m_pl, 0.2, a_web),
            1.0,
            epsilon = 1e-12
        );
        // Continuity across the former n = 0.25 branch: no jump.
        let below = reduced_plastic_moment(m_pl, 0.25 - 1e-9, a_web);
        let above = reduced_plastic_moment(m_pl, 0.25 + 1e-9, a_web);
        assert_relative_eq!(below, above, epsilon = 1e-6);
    }
}
