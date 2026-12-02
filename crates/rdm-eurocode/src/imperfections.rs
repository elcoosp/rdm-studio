//! EN 1993-1-1 §5.3 imperfections (M22.21-M22.22): global sway
//! imperfections `phi = phi0 alpha_h alpha_m` with the equivalent
//! horizontal forces of §5.3.2(7) and the local bow imperfections `e0/L`
//! of Table 5.1.
//!
//! Expected values are pinned by
//! `docs/fixtures/ec3/FX-EC3-IMPERF.{md,json}`.

use serde::Serialize;

use crate::Ec3Error;

/// Basic sway imperfection `phi0 = 1/200` (§5.3.2(2)).
pub const PHI0: f64 = 1.0 / 200.0;

/// Height reduction factor `alpha_h = sqrt(2/(h/h0))` with `h0 = 10 m`,
/// bounded to `[2/3, 1]` (§5.3.2(2) a).
#[must_use]
pub fn alpha_h(h: f64) -> f64 {
    if h <= 0.0 {
        return 1.0;
    }
    (2.0 / (h / 10.0)).sqrt().clamp(2.0 / 3.0, 1.0)
}

/// Column-count reduction factor `alpha_m = sqrt(0.5 (1 + 1/m))` for a row
/// of `m` load-carrying columns (§5.3.2(2) a).
#[must_use]
pub fn alpha_m(m: usize) -> f64 {
    let m = m.max(1) as f64;
    (0.5 * (1.0 + 1.0 / m)).sqrt()
}

/// Global sway imperfection `phi = phi0 alpha_h alpha_m`.
#[must_use]
pub fn sway_imperfection(h: f64, m: usize) -> f64 {
    PHI0 * alpha_h(h) * alpha_m(m)
}

/// Local bow imperfection `e0/L` of Table 5.1 for one buckling curve and
/// analysis type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BowAnalysis {
    /// Elastic analysis column of Table 5.1.
    Elastic,
    /// Plastic analysis column of Table 5.1.
    Plastic,
}

/// Buckling curve of Table 6.2 driving the Table 5.1 row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BowCurve {
    /// Curve a0.
    A0,
    /// Curve a.
    A,
    /// Curve b.
    B,
    /// Curve c.
    C,
    /// Curve d.
    D,
}

/// Table 5.1 design values `e0/L` (EN 1993-1-1:2005 Table 5.1).
#[must_use]
pub fn bow_imperfection(curve: BowCurve, analysis: BowAnalysis) -> f64 {
    let value = match (curve, analysis) {
        (BowCurve::A0, BowAnalysis::Elastic) => 1.0 / 350.0,
        (BowCurve::A0, BowAnalysis::Plastic) => 1.0 / 300.0,
        (BowCurve::A, BowAnalysis::Elastic) => 1.0 / 300.0,
        (BowCurve::A, BowAnalysis::Plastic) => 1.0 / 250.0,
        (BowCurve::B, BowAnalysis::Elastic) => 1.0 / 250.0,
        (BowCurve::B, BowAnalysis::Plastic) => 1.0 / 200.0,
        (BowCurve::C, BowAnalysis::Elastic) => 1.0 / 200.0,
        (BowCurve::C, BowAnalysis::Plastic) => 1.0 / 150.0,
        (BowCurve::D, BowAnalysis::Elastic) => 1.0 / 150.0,
        (BowCurve::D, BowAnalysis::Plastic) => 1.0 / 100.0,
    };
    value
}

/// Equivalent horizontal force system of §5.3.2(7) for one storey / one
/// bracing plane.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SwayImperfectionLoads {
    /// Sway imperfection `phi`.
    pub phi: f64,
    /// `alpha_h` and `alpha_m` for the trace.
    pub alpha_h: f64,
    pub alpha_m: f64,
    /// Total vertical load of the storey `NEd` (N).
    pub n_ed_total: f64,
    /// Equivalent horizontal force `HEd = phi NEd` (N).
    pub h_ed: f64,
    /// True when §5.3.2(6) allows neglecting sway imperfections: the
    /// actual horizontal load reaches `0.15 VEd` (expression (5.7)).
    pub may_be_neglected: bool,
}

/// Builds the automatic imperfection load case inputs for one plane.
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for a non-positive storey height.
pub fn sway_loads(h: f64, m: usize, n_ed_total: f64, h_other_ed: f64) -> Result<SwayImperfectionLoads, Ec3Error> {
    if h <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "the storey height must be positive".to_owned(),
        ));
    }
    let phi = sway_imperfection(h, m);
    Ok(SwayImperfectionLoads {
        phi,
        alpha_h: alpha_h(h),
        alpha_m: alpha_m(m),
        n_ed_total,
        h_ed: phi * n_ed_total,
        may_be_neglected: h_other_ed >= 0.15 * n_ed_total,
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
    fn imperfection_cases_match_fixture() {
        let fx = fixture("FX-EC3-IMPERF.json");
        for case in fx["cases"].as_array().expect("cases") {
            let h = case["h_m"].as_f64().expect("h");
            let m = case["m_columns"].as_f64().expect("m") as usize;
            let n = case["n_ed_total_N"].as_f64().expect("n");
            let loads = sway_loads(h, m, n, 0.0).expect("sway");
            let expected = &case["expected"];
            assert_relative_eq!(
                loads.alpha_h,
                expected["alpha_h"].as_f64().expect("ah"),
                max_relative = 2e-6);
            assert_relative_eq!(
                loads.alpha_m,
                expected["alpha_m"].as_f64().expect("am"),
                max_relative = 2e-6);
            assert_relative_eq!(
                loads.phi,
                expected["phi"].as_f64().expect("phi"),
                max_relative = 2e-6);
            if let Some(h_ed) = expected["h_ed_N"].as_f64() {
                assert_relative_eq!(loads.h_ed, h_ed, max_relative = 2e-6);
            }
        }
        // Table 5.1 values.
        let table = &fx["bow_imperfections_table_51"];
        for (curve, key) in [
            (BowCurve::A0, "a0"),
            (BowCurve::A, "a"),
            (BowCurve::B, "b"),
            (BowCurve::C, "c"),
            (BowCurve::D, "d"),
        ] {
            assert_abs_diff_eq!(
                bow_imperfection(curve, BowAnalysis::Elastic),
                table[key]["elastic"].as_f64().expect(key),
                epsilon = 1e-9
            );
            assert_abs_diff_eq!(
                bow_imperfection(curve, BowAnalysis::Plastic),
                table[key]["plastic"].as_f64().expect(key),
                epsilon = 1e-9
            );
        }
    }

    #[test]
    fn alpha_h_bounds_and_neglect_rule() {
        assert_abs_diff_eq!(alpha_h(4.0), 1.0, epsilon = 1e-12);
        assert_abs_diff_eq!(alpha_h(45.0), 2.0 / 3.0, epsilon = 1e-12);
        // HEd >= 0.15 VEd allows neglecting the sway imperfections.
        let loads = sway_loads(8.0, 7, 1e6, 0.16e6).expect("sway");
        assert!(loads.may_be_neglected);
        let tight = sway_loads(8.0, 7, 1e6, 0.14e6).expect("sway");
        assert!(!tight.may_be_neglected);
    }
}
