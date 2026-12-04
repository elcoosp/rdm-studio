//! Bolted splices (M22.16) and gusset / bracing connections (M22.18):
//! web and flange splice design, the Whitmore effective width and the
//! block tearing check of EN 1993-1-8 §3.10.2.
//!
//! Hand-calculation values are asserted in the unit tests (session DoD:
//! "hand calc" for these two items).

use serde::Serialize;

use crate::Ec3Error;

const GAMMA_M0: f64 = 1.0;
const GAMMA_M2: f64 = 1.25;

/// Bolt design resistances of one bolt (EN 1993-1-8 Table 3.4).
#[derive(Debug, Clone, Copy)]
pub struct BoltResistance {
    /// Design shear resistance per shear plane (N).
    pub fv_rd: f64,
    /// Design bearing resistance (N).
    pub fb_rd: f64,
    /// Design tension resistance (N).
    pub ft_rd: f64,
}

impl BoltResistance {
    /// Governing design resistance of one bolt in shear/bearing.
    #[must_use]
    pub fn governing_shear(&self) -> f64 {
        self.fv_rd.min(self.fb_rd)
    }
}

/// Splice verification output.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SpliceReport {
    /// Force transmitted by the flange (or web) splice (N).
    pub force: f64,
    /// Number of bolts per flange per side.
    pub n_bolts: f64,
    /// Governing bolt resistance used (N).
    pub bolt_resistance: f64,
    /// Bolt group utilization.
    pub utilization_bolts: f64,
    /// Splice plate net tension resistance (N).
    pub net_tension_rd: f64,
    /// Plate utilization.
    pub utilization_plate: f64,
}

/// Bolted flange splice: the tension flange force `N = MyEd / z` is shared
/// by the bolt group on one side and the splice plate net section. The plate
/// is the minimum of gross yield (`Npl,Rd = A fy/gM0`) and net fracture
/// (`Nu,Rd = 0.9 Anet fu/gM2`, EN 1993-1-1 §6.2.3, MATH-105).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive inputs.
pub fn flange_splice(
    my_ed: f64,
    lever_arm: f64,
    bolts: &[BoltResistance],
    plate_net_area: f64,
    plate_gross_area: f64,
    plate_fy: f64,
    plate_fu: f64,
) -> Result<SpliceReport, Ec3Error> {
    if my_ed <= 0.0
        || lever_arm <= 0.0
        || plate_net_area <= 0.0
        || plate_gross_area <= 0.0
        || plate_fy <= 0.0
        || plate_fu <= 0.0
        || bolts.is_empty()
    {
        return Err(Ec3Error::CheckUnavailable(
            "flange splice needs a positive moment, lever arm and plate".to_owned(),
        ));
    }
    let force = my_ed / lever_arm;
    let governing = bolts
        .iter()
        .map(BoltResistance::governing_shear)
        .fold(f64::INFINITY, f64::min)
        * bolts.len() as f64;
    // EN 1993-1-1 6.2.3: min of gross yield and net fracture.
    let net_rd =
        (plate_gross_area * plate_fy / GAMMA_M0).min(0.9 * plate_net_area * plate_fu / GAMMA_M2);
    Ok(SpliceReport {
        force,
        n_bolts: bolts.len() as f64,
        bolt_resistance: governing / bolts.len() as f64,
        utilization_bolts: force / governing,
        net_tension_rd: net_rd,
        utilization_plate: force / net_rd,
    })
}

/// Web splice: the shear force plus the moment split `Mz` shared by the
/// web bolt groups; the web plate is checked in shear on the gross section.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive inputs.
pub fn web_splice(
    vz_ed: f64,
    mz_web: f64,
    lever_arm_web: f64,
    bolts: &[BoltResistance],
    web_gross_shear_area: f64,
    fy: f64,
) -> Result<SpliceReport, Ec3Error> {
    if vz_ed < 0.0 || lever_arm_web <= 0.0 || web_gross_shear_area <= 0.0 || bolts.is_empty() {
        return Err(Ec3Error::CheckUnavailable(
            "web splice needs a positive lever arm, shear area and bolts".to_owned(),
        ));
    }
    let force = (vz_ed * vz_ed + (mz_web / lever_arm_web) * (mz_web / lever_arm_web)).sqrt();
    let governing = bolts
        .iter()
        .map(BoltResistance::governing_shear)
        .fold(f64::INFINITY, f64::min)
        * bolts.len() as f64;
    let net_rd = web_gross_shear_area * fy / (3.0f64.sqrt() * GAMMA_M0);
    Ok(SpliceReport {
        force,
        n_bolts: bolts.len() as f64,
        bolt_resistance: governing / bolts.len() as f64,
        utilization_bolts: force / governing,
        net_tension_rd: net_rd,
        utilization_plate: force / net_rd,
    })
}

/// Gusset plate verification (M22.18): Whitmore width, net tension and
/// block tearing.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GussetReport {
    /// Whitmore effective width `bw = (n - 1) p + 2 w tan(30°)` (m).
    pub whitmore_width: f64,
    /// Whitmore effective tension resistance (N).
    pub whitmore_rd: f64,
    /// Net area in tension across the last bolt row (m²).
    pub a_nt: f64,
    /// Net area in shear along the block planes (m²).
    pub a_nv: f64,
    /// Block tearing resistance `Veff,1,Rd = fu Ant/gM2 + (fy/sqrt3) Anv/gM0`
    /// (N, concentric loading, EN 1993-1-8 expression (3.9)).
    pub v_eff_rd: f64,
    /// Utilization of the bracing force against the block tearing.
    pub utilization_block_tear: f64,
    /// Utilization against the Whitmore width.
    pub utilization_whitmore: f64,
}

/// Gusset / bracing connection check.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive geometry.
pub fn gusset_check(
    n_ed: f64,
    n_bolt_rows: usize,
    pitch: f64,
    edge_distance_w: f64,
    plate_thickness: f64,
    bolt_diameter: f64,
    fy: f64,
    fu: f64,
    whitmore_plate_length: f64,
) -> Result<GussetReport, Ec3Error> {
    if n_bolt_rows == 0
        || pitch <= 0.0
        || plate_thickness <= 0.0
        || fy <= 0.0
        || fu <= 0.0
        || whitmore_plate_length <= 0.0
    {
        return Err(Ec3Error::CheckUnavailable(
            "gusset check needs positive geometry".to_owned(),
        ));
    }
    // Whitmore: the 30° dispersion from the first to the last bolt row.
    let spread = (n_bolt_rows - 1) as f64 * pitch;
    let whitmore =
        (spread + 2.0 * edge_distance_w * (30.0_f64.to_radians().tan())).min(whitmore_plate_length);
    let whitmore_rd = whitmore * plate_thickness * fy / GAMMA_M0;
    // Net areas: one hole per bolt row across the tension face, two shear
    // planes of length (n-1) p per block.
    let hole = bolt_diameter + 0.002; // 2 mm clearance, EN 1993-1-8 §3.6
    let a_nt = (whitmore - hole).max(0.0) * plate_thickness;
    let a_nv = 2.0 * (spread - 0.5 * hole).max(0.0) * plate_thickness;
    // EN 1993-1-8 Eq. (3.9): tension RUPTURE on Ant uses gamma_M2;
    // shear YIELDING on Anv uses gamma_M0.
    let v_eff = fu * a_nt / GAMMA_M2 + fy / 3.0f64.sqrt() * a_nv / GAMMA_M0;
    Ok(GussetReport {
        whitmore_width: whitmore,
        whitmore_rd,
        a_nt,
        a_nv,
        v_eff_rd: v_eff,
        utilization_block_tear: n_ed / v_eff,
        utilization_whitmore: n_ed / whitmore_rd,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    /// Hand calculation of session M22.16: IPE 300 flange splice,
    /// MyEd = 120 kNm, z = 270 mm, 4 bolts M20 8.8 (Fv,Rd = 62.8 kN),
    /// splice plate net area 900 mm2, S235.
    #[test]
    fn flange_splice_hand_calculation() {
        let bolt = BoltResistance {
            fv_rd: 62.8e3,
            fb_rd: 102e3,
            ft_rd: 125.3e3,
        };
        let report =
            flange_splice(120e3, 0.270, &[bolt; 4], 900e-6, 1000e-6, 235e6, 360e6).expect("splice");
        let force = 120e3 / 0.270;
        assert_relative_eq!(report.force, force, epsilon = 1e-12);
        // 444.4 kN on 4 bolts of 62.8 kN -> utilization above 1 (refusal
        // case by design; the hand calc checks the arithmetic).
        assert_relative_eq!(
            report.utilization_bolts,
            force / (4.0 * 62.8e3),
            epsilon = 1e-12
        );
        // EN 1993-1-1 6.2.3: min of gross yield (A*fy/gM0) and net fracture (0.9*Anet*fu/gM2).
        // Gross yield: 1000e-6 * 235e6 / 1.0 = 235000 N.
        // Net fracture: 0.9 * 900e-6 * 360e6 / 1.25 = 233280 N.
        // The net fracture governs.
        assert_relative_eq!(report.net_tension_rd, 233_280.0, epsilon = 1e-12);
        // With 8 bolts the bolts pass and the plate governs.
        let ok =
            flange_splice(120e3, 0.270, &[bolt; 8], 900e-6, 1000e-6, 235e6, 360e6).expect("splice");
        assert!(ok.utilization_bolts < 1.0);
        assert!(ok.utilization_plate > 1.0);
    }

    /// Hand calculation of session M22.18: bracing force 180 kN on a
    /// 3-row gusset, pitch 70 mm, w = 40 mm, 10 mm plate, M16 bolts.
    #[test]
    fn gusset_hand_calculation() {
        let report = gusset_check(180e3, 3, 0.070, 0.040, 0.010, 0.016, 235e6, 360e6, 0.200)
            .expect("gusset");
        // bw = 2*70 + 2*40*tan30 = 140 + 46.19 = 186.19 mm (< plate 200).
        let expected_w = 2.0 * 0.070 + 2.0 * 0.040 * (30f64).to_radians().tan();
        assert_relative_eq!(report.whitmore_width, expected_w, epsilon = 1e-12);
        // Block tearing: Ant = (186.19-18)*10 mm2; Anv = 2*(140-9)*10 mm2.
        let ant = (expected_w - 0.018) * 0.010;
        let anv = 2.0 * (0.140 - 0.009) * 0.010;
        assert_relative_eq!(report.a_nt, ant, epsilon = 1e-12);
        assert_relative_eq!(report.a_nv, anv, epsilon = 1e-12);
        // Eq. (3.9): the shear-yielding term carries gamma_M0 = 1.0.
        let v_eff = 360e6 * ant / 1.25 + 235e6 / 3f64.sqrt() * anv / 1.0;
        assert_relative_eq!(report.v_eff_rd, v_eff, max_relative = 2e-6);
        assert!(report.utilization_block_tear < 1.0);
        assert!(report.utilization_whitmore < 1.0);
    }

    #[test]
    fn web_splice_combines_shear_and_moment() {
        let bolt = BoltResistance {
            fv_rd: 62.8e3,
            fb_rd: 102e3,
            ft_rd: 125.3e3,
        };
        let report = web_splice(100e3, 10e3, 0.250, &[bolt; 6], 2.4e-3, 235e6).expect("web splice");
        let force = (100e3_f64 * 100e3 + 40e3 * 40e3).sqrt();
        assert_relative_eq!(report.force, force, epsilon = 1e-12);
        assert_abs_diff_eq!(report.n_bolts, 6.0, epsilon = 1e-12);
    }

    /// FINAL-MATH-07: EN 1993-1-8 Eq. (3.9) — the shear-yielding term
    /// (fy/sqrt3)*Anv carries gamma_M0 = 1.0, NOT gamma_M2 = 1.25.
    /// 3-row gusset, p=70, w=40, t=10 mm, M16 (d0=18 mm), S235:
    /// Veff,1,Rd = 360e6*Ant/1.25 + (235e6/sqrt3)*Anv/1.0 = 839.856 kN.
    #[test]
    fn block_tearing_shear_term_uses_gamma_m0() {
        let r = gusset_check(180e3, 3, 0.070, 0.040, 0.010, 0.016, 235e6, 360e6, 0.200)
            .expect("gusset");
        let expected = 360e6 * r.a_nt / 1.25 + 235e6 / 3f64.sqrt() * r.a_nv / 1.0;
        assert_relative_eq!(r.v_eff_rd, expected, max_relative = 1e-12);
        assert_abs_diff_eq!(r.v_eff_rd, 839_856.0, epsilon = 2.0);
        let shear_term = r.v_eff_rd - 360e6 * r.a_nt / 1.25;
        assert_abs_diff_eq!(shear_term, 235e6 / 3f64.sqrt() * r.a_nv, epsilon = 1e-6);
    }
}
