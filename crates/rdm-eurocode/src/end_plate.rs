//! EN 1993-1-8 extended end plate by the component method (M22.14): T-stub
//! resistances of Table 6.2, effective lengths of Tables 6.4/6.6, stiffness
//! coefficients of Table 6.11 and the rigid / semi-rigid / pinned
//! classification of §5.2.2.5.
//!
//! The fixture `docs/fixtures/ec3/FX-EC3-ENDPLATE.{md,json}` replicates the
//! public JRC workshop worked example (HEB140 / IPE220 / M16 8.8) whose
//! published values `Mj,Rd = 22.91 kN·m` and `Sj,ini = 6234 kN·m/rad` the
//! tests reproduce to better than 1 %.

use serde::Serialize;

use crate::Ec3Error;

const GAMMA_M0: f64 = 1.0;
const GAMMA_M1: f64 = 1.0;
const GAMMA_M2: f64 = 1.25;
const E_MODULUS: f64 = 210_000e6; // Pa

/// Geometry and material input of the end-plate joint (SI units, m).
#[derive(Debug, Clone)]
pub struct EndPlateGeometry {
    /// Column flange thickness `tfc` (m).
    pub tfc: f64,
    /// Column web thickness `twc` (m).
    pub twc: f64,
    /// Column web height between flanges `dc = h - 2 tfc - 2 rc` (m).
    pub dc: f64,
    /// Column web shear area `Avc` (m²).
    pub avc: f64,
    /// Beam flange thickness `tfb` (m).
    pub tfb: f64,
    /// Beam depth `hb` (m).
    pub hb: f64,
    /// End plate thickness (m).
    pub tp: f64,
    /// End plate width (m).
    pub bp_width: f64,
    /// Column-side T-stub lever arm `m` (m).
    pub m: f64,
    /// Column-side edge distance `e` (m).
    pub e_col: f64,
    /// End-plate lever arm of the extended row `mp` (m).
    pub mp: f64,
    /// Extended-part edge distance `ep` (m).
    pub ep_edge: f64,
    /// Column-side bolt-row spacing `w` (m).
    pub w_spacing: f64,
    /// Beam-side bolt-row pitch `p` (m).
    pub p_row: f64,
    /// Extended-row pitch input of the alpha chart `ex` (m).
    pub ex: f64,
    /// Weld leg `ap` of the beam-to-plate weld (m).
    pub ap_weld: f64,
    /// Column root radius `s = rc` (m).
    pub s_radius: f64,
    /// Distance from the beam tension flange to the first row above `u` (m).
    pub u_dist: f64,
}

impl EndPlateGeometry {
    /// Effective width of the column web in compression, expression (6.11)
    /// with the 45° dispersion through the end plate capped at `2 tp`.
    #[must_use]
    pub fn beff_cwc(&self) -> f64 {
        (self.tfb
            + 2.0 * std::f64::consts::SQRT_2 * self.ap_weld
            + 2.0 * self.tp
            + 5.0 * (self.tfc + self.s_radius))
            .min(
                self.tfb
                    + std::f64::consts::SQRT_2 * self.ap_weld
                    + self.tp
                    + self.u_dist
                    + 5.0 * (self.tfc + self.s_radius),
            )
    }

    /// Lever arm between the compression centre and the governing tension
    /// row (JRC example definition: `z = hb + u - tfb/2 - p`).
    #[must_use]
    pub fn lever_arm(&self) -> f64 {
        self.hb + self.u_dist - self.tfb / 2.0 - self.p_row
    }
}

/// Bolt data of the tension row.
#[derive(Debug, Clone)]
pub struct BoltData {
    /// Tensile stress area of one bolt (m²).
    pub as_area: f64,
    /// Ultimate strength `fub` (Pa).
    pub fub: f64,
    /// Bolt elongation length `Lb` (m).
    pub lb: f64,
    /// Number of bolts sharing the tension row.
    pub n_per_row: u32,
}

impl BoltData {
    /// Design tension resistance of one bolt, §3.6.1 (N).
    #[must_use]
    pub fn ft_rd_one(&self) -> f64 {
        0.9 * self.as_area * self.fub / GAMMA_M2
    }

    /// Design tension resistance of the whole row (N).
    #[must_use]
    pub fn ft_rd_row(&self) -> f64 {
        self.ft_rd_one() * f64::from(self.n_per_row)
    }
}

/// §5.2.2.5 classification of a beam-to-column joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum JointClassification {
    /// `Sj,ini >= 25 EIb/Lb` (unbraced frame bound).
    Rigid,
    /// `Sj,ini <= 0.5 EIb/Lb`.
    Pinned,
    /// In between.
    SemiRigid,
}

impl JointClassification {
    /// French label for the calculation note.
    #[must_use]
    pub fn label_fr(self) -> &'static str {
        match self {
            Self::Rigid => "rigide",
            Self::Pinned => "articulée",
            Self::SemiRigid => "semi-rigide",
        }
    }
}

/// Result of the component method.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EndPlateReport {
    /// Design tension resistance of the governing component (N).
    pub ft_rd: f64,
    /// Design moment resistance `Mj,Rd` (N·m).
    pub m_j_rd: f64,
    /// Initial rotational stiffness `Sj,ini` (N·m/rad).
    pub s_j_ini: f64,
    /// Secant stiffness `Sj = Sj,ini / 2` (N·m/rad).
    pub s_j: f64,
    /// Lever arm (m).
    pub z: f64,
    /// Effective length of the column-flange T-stub (m).
    pub leff_flange: f64,
    /// Effective length of the end-plate T-stub (m).
    pub leff_endplate: f64,
    /// Governing component (for the calculation note).
    pub governing: &'static str,
    /// Classification per §5.2.2.5.
    pub classification: JointClassification,
}

/// T-stub tension resistance with prying (Table 6.2): returns the governing
/// resistance, the governing mode name and the three mode values.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive inputs.
pub fn t_stub_tension(
    leff: f64,
    tp: f64,
    fy: f64,
    m: f64,
    n_geo: f64,
    ft_row_rd: f64,
) -> Result<(f64, &'static str, [f64; 3]), Ec3Error> {
    if leff <= 0.0 || tp <= 0.0 || m <= 0.0 || n_geo <= 0.0 || fy <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "T-stub needs positive effective length, thickness and lever arm".to_owned(),
        ));
    }
    let m_pl = leff * tp * tp * fy / (4.0 * GAMMA_M0);
    let modes = [
        ("mode_1", 4.0 * m_pl / m),
        ("mode_2", (2.0 * m_pl + n_geo * ft_row_rd) / (m + n_geo)),
        ("mode_3", ft_row_rd),
    ];
    let governing = modes
        .iter()
        .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        .map_or("mode_3", |(name, _)| *name);
    let ft = modes.iter().map(|(_, v)| *v).fold(f64::INFINITY, f64::min);
    Ok((ft, governing, [modes[0].1, modes[1].1, modes[2].1]))
}

/// Effective lengths of an end-plate bolt row outside the beam tension
/// flange (Table 6.6): `(leff,cp, leff,nc, leff)`. When `alpha` is supplied
/// (Figure 6.11, two-row patterns) the mode-1 length also takes the
/// `alpha·mp` candidate as the JRC example does.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive geometry.
pub fn leff_end_plate_row(
    mp: f64,
    ep_edge: f64,
    ex: f64,
    w_spacing: f64,
    bp_width: f64,
    alpha: Option<f64>,
) -> Result<(f64, f64, f64), Ec3Error> {
    if mp <= 0.0 || bp_width <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "end-plate effective lengths need positive geometry".to_owned(),
        ));
    }
    let leff_cp = (2.0 * std::f64::consts::PI * mp).min(std::f64::consts::PI * mp + w_spacing);
    let leff_nc = (4.0 * mp + 1.25 * ex)
        .min(ep_edge + 2.0 * mp + 0.625 * ex)
        .min(0.5 * bp_width + 2.0 * mp + 0.625 * ex);
    let leff = match alpha {
        Some(a) => (a * mp).min(leff_cp),
        None => leff_nc.min(leff_cp),
    };
    Ok((leff_cp, leff_nc, leff))
}

/// Stiffness coefficients of Table 6.11 (single-sided joint), in metres:
/// `[k1, k2, k3, k4, k5, k10]`.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive geometry.
pub fn stiffness_coefficients(
    geo: &EndPlateGeometry,
    bolts: &BoltData,
    leff_flange: f64,
    leff_endplate: f64,
    lever_arm: f64,
) -> Result<[f64; 6], Ec3Error> {
    if lever_arm <= 0.0 || bolts.lb <= 0.0 || geo.dc <= 0.0 || geo.avc <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "stiffness coefficients need positive geometry".to_owned(),
        ));
    }
    let k1 = 0.38 * geo.avc / lever_arm;
    let beff_cwc = geo.beff_cwc();
    let k2 = 0.7 * beff_cwc * geo.twc / geo.dc;
    let k3 = 0.7 * leff_flange * geo.twc / geo.dc;
    let k4 = 0.9 * leff_flange * geo.tfc.powi(3) / geo.m.powi(3);
    let k5 = 0.9 * leff_endplate * geo.tp.powi(3) / geo.mp.powi(3);
    let k10 = 1.6 * bolts.as_area / bolts.lb;
    Ok([k1, k2, k3, k4, k5, k10])
}

/// Full component-method run. `beam_iy` and `beam_lb` feed the §5.2.2.5
/// classification limits; `alpha` selects the end-plate effective length.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the geometry is incomplete.
pub fn end_plate_check(
    geo: &EndPlateGeometry,
    bolts: &BoltData,
    fy: f64,
    beam_iy: f64,
    beam_lb: f64,
    alpha: Option<f64>,
) -> Result<EndPlateReport, Ec3Error> {
    if fy <= 0.0 || beam_iy <= 0.0 || beam_lb <= 0.0 || bolts.n_per_row == 0 {
        return Err(Ec3Error::CheckUnavailable(
            "end plate check needs positive stiffness inputs and bolts".to_owned(),
        ));
    }
    let z = geo.lever_arm();
    if z <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "the joint lever arm collapsed to zero".to_owned(),
        ));
    }
    // Column flange T-stub (Table 6.4 candidates, row considered alone).
    let leff_cp_fl = (2.0 * std::f64::consts::PI * geo.m).min(4.0 * geo.m + 1.25 * geo.e_col);
    let leff_nc_fl = 4.0 * geo.m + 1.25 * geo.e_col;
    let leff_fl = leff_nc_fl.min(leff_cp_fl);
    let (_, _, leff_ep) = leff_end_plate_row(
        geo.mp,
        geo.ep_edge,
        geo.ex,
        geo.w_spacing,
        geo.bp_width,
        alpha,
    )?;
    let n_p = geo.ep_edge.min(1.25 * geo.mp).min(geo.e_col);
    let (ft_fl, _, _) = t_stub_tension(
        leff_fl,
        geo.tfc,
        fy,
        geo.m,
        geo.e_col.min(1.25 * geo.m),
        bolts.ft_rd_row(),
    )?;
    let (ft_ep, _, _) = t_stub_tension(leff_ep, geo.tp, fy, geo.mp, n_p, bolts.ft_rd_row())?;
    // Component resistances (omega = 1.0 — the conservative simplification
    // documented in the fixture; it does not change the governing component).
    let frd1 = 0.9 * geo.avc * fy / 3.0f64.sqrt() / GAMMA_M1;
    let frd2 = geo.beff_cwc() * geo.twc * fy / GAMMA_M1;
    let frd3 = leff_fl * geo.twc * fy / GAMMA_M0;
    let candidates = [
        ("column_web_shear", frd1),
        ("column_web_compression", frd2),
        ("column_web_tension", frd3),
        ("column_flange", ft_fl),
        ("end_plate", ft_ep),
        ("bolts", bolts.ft_rd_row()),
    ];
    let (governing, ft_governing) = candidates
        .into_iter()
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or(("column_web_shear", frd1));
    // Stiffness: Sj,ini = E z^2 / sum(1/ki) (6.27) with the k of Table 6.11.
    let ks = stiffness_coefficients(geo, bolts, leff_fl, leff_ep, z)?;
    let inv_sum = ks.iter().map(|k| 1.0 / k).sum::<f64>();
    let s_j_ini = E_MODULUS * z * z / inv_sum;
    let limit_rigid = 25.0 * E_MODULUS * beam_iy / beam_lb;
    let limit_pinned = 0.5 * E_MODULUS * beam_iy / beam_lb;
    let classification = if s_j_ini >= limit_rigid {
        JointClassification::Rigid
    } else if s_j_ini <= limit_pinned {
        JointClassification::Pinned
    } else {
        JointClassification::SemiRigid
    };
    Ok(EndPlateReport {
        ft_rd: ft_governing,
        m_j_rd: ft_governing * z,
        s_j_ini,
        s_j: s_j_ini / 2.0,
        z,
        leff_flange: leff_fl,
        leff_endplate: leff_ep,
        governing,
        classification,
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

    fn jrc_geometry() -> (EndPlateGeometry, BoltData) {
        let geo = EndPlateGeometry {
            tfc: 0.012,
            twc: 0.007,
            dc: 0.092,
            avc: 1307.6e-6,
            tfb: 0.0092,
            hb: 0.220,
            tp: 0.015,
            bp_width: 0.200,
            m: 0.0269,
            e_col: 0.030,
            mp: 0.03366,
            ep_edge: 0.030,
            w_spacing: 0.080,
            p_row: 0.060,
            ex: 0.03366,
            ap_weld: 0.005,
            s_radius: 0.012,
            u_dist: 0.010,
        };
        let bolts = BoltData {
            as_area: 157e-6,
            fub: 800e6,
            lb: 0.0474,
            n_per_row: 2,
        };
        (geo, bolts)
    }

    #[test]
    fn reproduces_the_published_jrc_values() {
        let fx = fixture("FX-EC3-ENDPLATE.json");
        let (geo, bolts) = jrc_geometry();
        let report = end_plate_check(&geo, &bolts, 235e6, 1.209e-5, 4.8, Some(5.5)).expect("check");
        let inter = &fx["intermediate"];
        let ks = stiffness_coefficients(
            &geo,
            &bolts,
            report.leff_flange,
            report.leff_endplate,
            report.z,
        )
        .expect("ks");
        for (got, key) in [
            (ks[0], "k1_mm"),
            (ks[1], "k2_mm"),
            (ks[2], "k3_mm"),
            (ks[3], "k4_mm"),
            (ks[4], "k5_mm"),
            (ks[5], "k10_mm"),
        ] {
            let want = inter[key].as_f64().expect(key);
            assert_relative_eq!(got * 1e3, want, max_relative = 1e-4);
        }
        let published = &fx["published_expected"];
        assert_relative_eq!(
            report.m_j_rd,
            published["m_j_rd_kNm"].as_f64().expect("mj") * 1e3,
            epsilon = published["m_j_rd_kNm"].as_f64().expect("mj") * 1e3 * 0.01
        );
        assert_relative_eq!(
            report.s_j_ini,
            published["s_j_ini_kNm_per_rad"].as_f64().expect("sj") * 1e3,
            epsilon = published["s_j_ini_kNm_per_rad"].as_f64().expect("sj") * 1e3 * 0.01
        );
        let expected = &fx["expected"];
        assert_relative_eq!(
            report.m_j_rd,
            expected["m_j_rd_Nm"].as_f64().expect("mj"),
            epsilon = expected["m_j_rd_Nm"].as_f64().expect("mj") * 0.01
        );
        assert_relative_eq!(
            report.s_j_ini,
            expected["s_j_ini_Nm_per_rad"].as_f64().expect("sj"),
            epsilon = expected["s_j_ini_Nm_per_rad"].as_f64().expect("sj") * 0.01
        );
        assert_eq!(report.classification, JointClassification::SemiRigid);
        assert_eq!(
            report.classification.label_fr(),
            expected["classification"].as_str().expect("class")
        );
        assert_abs_diff_eq!(report.s_j_ini / 2.0, report.s_j, epsilon = 1e-9);
    }

    #[test]
    fn t_stub_modes_are_ordered() {
        let (ft, mode, values) =
            t_stub_tension(0.1451, 0.012, 235e6, 0.0269, 0.030, 180.86e3).expect("t-stub");
        assert_eq!(mode, "mode_2");
        assert!(values[0] > values[1] && values[1] < values[2]);
        assert_relative_eq!(ft, values[1], max_relative = 2e-6);
    }
}
