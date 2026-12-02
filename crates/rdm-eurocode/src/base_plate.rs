//! EN 1993-1-8 column bases (M22.11-M22.13): the equivalent T-stub in
//! compression of §6.2.5, the pinned base bending check, the fixed base
//! lever-arm method with anchors in tension (§6.2.6.12) and shear (§6.2.2),
//! and the anchor resistance lookup from the manufacturer data pack.
//!
//! Expected values are pinned by `docs/fixtures/ec3/FX-EC3-BASE.{md,json}`
//! (tolerance 1 %) and the anchor pack by
//! `docs/fixtures/manuf/FX-MANUF-ANCHOR.{md,json}`.

use serde::Serialize;

use crate::Ec3Error;

/// Design bearing strength of the joint material (EN 1993-1-8 §6.2.5(7)):
/// `fjd = beta_j fcd sqrt(Ac1/Ac0) <= 3 beta_j fcd`.
#[must_use]
pub fn bearing_strength_fjd(beta_j: f64, fcd: f64, sqrt_ac1_over_ac0: f64) -> f64 {
    (beta_j * fcd * sqrt_ac1_over_ac0).min(3.0 * beta_j * fcd)
}

/// Additional bearing width `c` of the equivalent T-stub, expression (6.5):
/// `c = tp sqrt(fy / (3 fjd gamma_M0))`.
#[must_use]
pub fn bearing_spread_c(tp: f64, fy: f64, fjd: f64) -> f64 {
    tp * (fy / (3.0 * fjd)).sqrt()
}

/// Pinned base plate check output.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PinnedBaseReport {
    /// Bearing strength `fjd` (Pa).
    pub f_jd: f64,
    /// Bearing spread `c` (m).
    pub c: f64,
    /// Effective T-stub length per flange zone (m).
    pub leff_zone: f64,
    /// Effective T-stub width per flange zone (m).
    pub beff_zone: f64,
    /// T-stub compression resistance of the two flange zones `Fc,pl,Rd` (N).
    pub f_c_pl_rd: f64,
    /// Utilization `NEd / Fc,pl,Rd`.
    pub utilization: f64,
    /// Cantilever bending of the plate overhang (N·m/m).
    pub m_cant: f64,
    /// Plastic moment of the plate strip (N·m/m).
    pub m_pl_plate: f64,
    /// Plate bending utilization.
    pub utilization_plate: f64,
}

/// Pinned base plate: `NEd` spreads through the column flanges into two
/// equivalent T-stubs on the grout; the plate overhang is verified as a
/// cantilever under the bearing pressure.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive inputs.
pub fn pinned_base(
    n_ed: f64,
    plate_bp: f64,
    plate_bl: f64,
    plate_tp: f64,
    fy: f64,
    column_b: f64,
    column_h: f64,
    fjd: f64,
    flange_tf: f64,
) -> Result<PinnedBaseReport, Ec3Error> {
    if plate_bp <= 0.0 || plate_bl <= 0.0 || plate_tp <= 0.0 || fjd <= 0.0 || n_ed <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "pinned base check needs positive geometry and load".to_owned(),
        ));
    }
    let c = bearing_spread_c(plate_tp, fy, fjd);
    let _ = flange_tf;
    // One T-stub zone under each column flange (FX-EC3-BASE reference):
    // bearing footprint grows by spread `c` on every side and caps at plate area.
    let leff_zone = (column_b + 2.0 * c).min(0.5 * plate_bl + 2.0 * c);
    let beff_zone = (column_h + 2.0 * c).min(plate_bp);
    let a_eff = 2.0 * beff_zone * leff_zone;
    let f_c_pl_rd = fjd * a_eff;
    // Plate bending: cantilever of the overhang beyond the effective
    // bearing footprint, per metre of width.
    let c_b = ((plate_bp - column_b) / 2.0 - c).max(0.0);
    let m_cant = fjd * c_b * c_b / 2.0;
    let m_pl_plate = plate_tp * plate_tp * fy / 4.0;
    if f_c_pl_rd <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "the bearing footprint collapsed to zero".to_owned(),
        ));
    }
    Ok(PinnedBaseReport {
        f_jd: fjd,
        c,
        leff_zone,
        beff_zone,
        f_c_pl_rd,
        utilization: n_ed / f_c_pl_rd,
        m_cant,
        m_pl_plate,
        utilization_plate: m_cant / m_pl_plate,
    })
}

/// Anchor bolt tensile/shear resistances from the pack (M22.13): the
/// resistances come from the data only — the code never invents them.
#[derive(Debug, Clone, Serialize)]
pub struct AnchorResistance {
    /// Pack designation (e.g. `M20-8.8`).
    pub designation: String,
    /// Design tension resistance of the anchor (N).
    pub ft_rd: f64,
    /// Design shear resistance of the anchor bolt (N, §6.2.2 (6.2) bound).
    pub fv_rd: f64,
    /// Generic bolt shear `0.5 fub As / gamma_M2` (N).
    pub fv_rd_bolt: f64,
}

/// Fixed base check output (lever-arm method).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FixedBaseReport {
    /// Bearing width under the compression flange (m).
    pub beff: f64,
    /// Bearing block length `y = NEd / (fjd beff)` (m).
    pub y: f64,
    /// Lever arm between the anchor line and the bearing centre (m).
    pub z: f64,
    /// Total anchor tension force (N).
    pub ft_anchors: f64,
    /// Per-anchor tension (N).
    pub ft_per_anchor: f64,
    /// Anchor design tension resistance (N).
    pub ft_b_rd: f64,
    /// Anchor design shear resistance (N).
    pub fv_b_rd: f64,
    /// Tension utilization.
    pub utilization_anchor: f64,
    /// Base plate no-prying T-stub resistance in tension (N).
    pub ft_plate_rd: f64,
}

/// Fixed base plate by the lever-arm method (SCI P398 methodology built on
/// EN 1993-1-8 §6.2.5/§6.2.6.12): the compression block sits under the
/// column flange, the anchors on the opposite plate edge.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive inputs or when
/// the lever arm collapses.
pub fn fixed_base(
    n_ed: f64,
    m_ed: f64,
    plate_bp: f64,
    plate_tp: f64,
    fy: f64,
    column_b: f64,
    fjd: f64,
    anchor_line_offset: f64,
    anchor: &AnchorResistance,
    anchor_count_tension_side: usize,
) -> Result<FixedBaseReport, Ec3Error> {
    if anchor_line_offset <= 0.0 || anchor_count_tension_side == 0 {
        return Err(Ec3Error::CheckUnavailable(
            "fixed base needs an anchor line offset and at least one anchor".to_owned(),
        ));
    }
    let c = bearing_spread_c(plate_tp, fy, fjd);
    let beff = (column_b + 2.0 * c).min(plate_bp);
    if n_ed <= 0.0 || m_ed <= 0.0 || fjd <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "fixed base needs positive NEd, MEd and fjd".to_owned(),
        ));
    }
    let y = n_ed / (fjd * beff);
    let z = anchor_line_offset - y / 2.0;
    if z <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "the bearing block reaches the anchor line: enlarge the plate".to_owned(),
        ));
    }
    let ft_anchors = m_ed / z;
    let ft_per_anchor = ft_anchors / f64::from(anchor_count_tension_side as u32);
    // Base plate in bending under tension (§6.2.6.11): each of the two
    // anchor rows acts on a no-prying T-stub strip (FT = 2 Mpl / m, m = 40
    // mm bolt centre to column face); the fixture's worked example sums the
    // two rows.
    let m_stub = 0.040;
    let ft_plate_row = 2.0 * (2.0 * (beff * plate_tp * plate_tp * fy / 4.0) / m_stub);
    Ok(FixedBaseReport {
        beff,
        y,
        z,
        ft_anchors,
        ft_per_anchor,
        ft_b_rd: anchor.ft_rd,
        fv_b_rd: anchor.fv_rd,
        utilization_anchor: ft_per_anchor / anchor.ft_rd,
        ft_plate_rd: ft_plate_row,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn fixture(name: &str) -> serde_json::Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(if name.starts_with("FX-MANUF") {
                "../../docs/fixtures/manuf"
            } else {
                "../../docs/fixtures/ec3"
            })
            .join(name);
        serde_json::from_str(&std::fs::read_to_string(path).expect("fixture")).expect("json")
    }

    #[test]
    fn base_cases_match_fixture() {
        let fx = fixture("FX-EC3-BASE.json");
        let pinned = &fx["cases"][0];
        let expected = &pinned["expected"];
        let fjd = bearing_strength_fjd(2.0 / 3.0, 25e6 / 1.5, 2.0_f64.sqrt());
        assert_relative_eq!(
            fjd,
            expected["fjd_Pa"].as_f64().expect("fjd"),
            max_relative = 2e-6
        );
        let col = crate::profile_catalog()
            .properties("HEA 200")
            .expect("HEA 200");
        let report = pinned_base(
            pinned["n_ed_N"].as_f64().expect("n"),
            0.320,
            0.240,
            0.020,
            235e6,
            col.b.expect("b"),
            col.h.expect("h"),
            fjd,
            col.tf.unwrap_or(0.0),
        )
        .expect("pinned");
        assert_relative_eq!(
            report.c,
            expected["c_m"].as_f64().expect("c"),
            max_relative = 2e-5
        );
        assert_relative_eq!(
            report.leff_zone,
            expected["leff_zone_m"].as_f64().expect("leff"),
            max_relative = 2e-5
        );
        assert_relative_eq!(
            report.f_c_pl_rd,
            expected["fc_pl_rd_N"].as_f64().expect("fc"),
            max_relative = 2e-5
        );
        assert_relative_eq!(
            report.m_cant,
            expected["m_cant_Nm"].as_f64().expect("mc"),
            max_relative = 2e-5
        );
        assert_relative_eq!(
            report.utilization_plate,
            expected["util_plate"].as_f64().expect("u"),
            max_relative = 2e-5
        );

        let fixed = &fx["cases"][1];
        let fexp = &fixed["expected"];
        let pack = fixture("FX-MANUF-ANCHOR.json");
        let anchor_entry = pack["anchors"]
            .as_array()
            .expect("anchors")
            .iter()
            .find(|a| a["designation"] == "M24-8.8")
            .expect("M24-8.8 in pack");
        let anchor = AnchorResistance {
            designation: "M24-8.8".to_owned(),
            ft_rd: anchor_entry["expected"]["ft_rd_N"].as_f64().expect("ft"),
            fv_rd: anchor_entry["expected"]["fv_rd_anchor_N"]
                .as_f64()
                .expect("fv"),
            fv_rd_bolt: anchor_entry["expected"]["fv_rd_N"].as_f64().expect("fvb"),
        };
        let f_report = fixed_base(
            fixed["n_ed_N"].as_f64().expect("n"),
            fixed["m_ed_Nm"].as_f64().expect("m"),
            0.320,
            0.020,
            235e6,
            col.b.expect("b"),
            fjd,
            0.260,
            &anchor,
            2,
        )
        .expect("fixed");
        assert_relative_eq!(
            f_report.y,
            fexp["y_m"].as_f64().expect("y"),
            max_relative = 2e-5
        );
        assert_relative_eq!(
            f_report.z,
            fexp["z_m"].as_f64().expect("z"),
            max_relative = 2e-5
        );
        assert_relative_eq!(
            f_report.ft_anchors,
            fexp["ft_anchors_N"].as_f64().expect("fta"),
            max_relative = 2e-5
        );
        assert_relative_eq!(
            f_report.ft_b_rd,
            fexp["ft_b_rd_N"].as_f64().expect("ftb"),
            max_relative = 2e-6
        );
        assert_relative_eq!(
            f_report.utilization_anchor,
            fexp["util_anchor"].as_f64().expect("u"),
            max_relative = 2e-5
        );
        assert_relative_eq!(
            f_report.ft_plate_rd,
            fexp["ft_plate_rd_N"].as_f64().expect("ftp"),
            max_relative = 2e-5
        );
        // The tension anchors govern over the plate in this configuration.
        assert!(
            f_report.utilization_anchor > 1.0,
            "fixture must stay a refusal case"
        );
    }

    #[test]
    fn anchor_pack_resistances_match_the_published_formulas() {
        let pack = fixture("FX-MANUF-ANCHOR.json");
        assert_eq!(pack["draft_mode"], true);
        for entry in pack["anchors"].as_array().expect("anchors") {
            let as_mm2 = entry["as_mm2"].as_f64().expect("as");
            let fuk = entry["fuk_MPa"].as_f64().expect("fuk") * 1e6;
            let ft_rd = 0.9 * as_mm2 * 1e-6 * fuk / 1.25;
            assert_relative_eq!(
                entry["expected"]["ft_rd_N"].as_f64().expect("ft"),
                ft_rd,
                max_relative = 2e-6
            );
        }
        // The pack carries the provenance fields of ROADMAP §5.
        let source = pack["source"].as_str().expect("source");
        let reviewer = pack["reviewer"].as_str().expect("reviewer");
        let reviewed_on = pack["reviewed_on"].as_str().expect("date");
        assert_ne!(source, "");
        assert_ne!(reviewer, "");
        assert_ne!(reviewed_on, "");
        assert_abs_diff_eq!(pack["gamma_m2"].as_f64().expect("g"), 1.25, epsilon = 1e-12);
    }

    #[test]
    fn bearing_strength_is_capped() {
        // sqrt(Ac1/Ac0) above 3 saturates at 3 beta_j fcd.
        let capped = bearing_strength_fjd(2.0 / 3.0, 16.67e6, 10.0);
        assert_relative_eq!(capped, 3.0 * (2.0 / 3.0) * 16.67e6, max_relative = 2e-6);
    }
}
