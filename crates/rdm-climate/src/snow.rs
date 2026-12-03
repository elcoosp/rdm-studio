//! EN 1991-1-3 snow actions (M14.1): ground snow load zones (French
//! base values), exposure / thermal coefficients and the roof shape
//! coefficients `μ1(α)` / `μ2(α)` of Table 5.2 with the undrifted and
//! drifted load arrangements of Figures 5.2 / 5.3.

/// Extracted normative/numerical constant (`0.20`).
const R2_0_20: f64 = 0.20;
/// Extracted normative/numerical constant (`0.40`).
const R2_0_40: f64 = 0.40;
/// Extracted normative/numerical constant (`0.60`).
const R2_0_60: f64 = 0.60;
/// Extracted normative/numerical constant (`0.70`).
const R2_0_70: f64 = 0.70;
/// Extracted normative/numerical constant (`0.8`).
const R2_0_8: f64 = 0.8;
/// Extracted normative/numerical constant (`0.80`).
const R2_0_80: f64 = 0.80;
/// Extracted normative/numerical constant (`1000.0`).
const R2_1000_0: f64 = 1000.0;
/// Extracted normative/numerical constant (`100.0`).
const R2_100_0: f64 = 100.0;
/// Extracted normative/numerical constant (`10.0`).
const R2_10_0: f64 = 10.0;
/// Extracted normative/numerical constant (`1400.0`).
const R2_1400_0: f64 = 1400.0;
/// Extracted normative/numerical constant (`1.20`).
const R2_1_20: f64 = 1.20;
/// Extracted normative/numerical constant (`1.40`).
const R2_1_40: f64 = 1.40;
/// Extracted normative/numerical constant (`1.6`).
const R2_1_6: f64 = 1.6;
/// Extracted normative/numerical constant (`2000.0`).
const R2_2000_0: f64 = 2000.0;
/// Extracted normative/numerical constant (`200.0`).
const R2_200_0: f64 = 200.0;
/// Extracted normative/numerical constant (`2.60`).
const R2_2_60: f64 = 2.60;
/// Extracted normative/numerical constant (`30.0`).
const R2_30_0: f64 = 30.0;
/// Extracted normative/numerical constant (`450.0`).
const R2_450_0: f64 = 450.0;
/// Extracted normative/numerical constant (`500.0`).
const R2_500_0: f64 = 500.0;
/// Extracted normative/numerical constant (`550.0`).
const R2_550_0: f64 = 550.0;
/// Extracted normative/numerical constant (`5.20`).
const R2_5_20: f64 = 5.20;
/// Extracted normative/numerical constant (`60.0`).
const R2_60_0: f64 = 60.0;
/// Extracted normative/numerical constant (`650.0`).
const R2_650_0: f64 = 650.0;
/// Extracted normative/numerical constant (`900.0`).
const R2_900_0: f64 = 900.0;

/// Snow load shape coefficient `μ1(α)` of Table 5.2:
/// `0.8` up to 30°, `0.8·(60−α)/30` up to 60°, `0` beyond.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-3:5.2-mu1",
    oracle = "EN 1991-1-3:2003 Table 5.2 mu1 (0.8 up to 30 deg, linear 0.8 -> 0 over 30-60 deg)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn mu1(alpha_deg: f64) -> f64 {
    if alpha_deg <= R2_30_0 {
        R2_0_8
    } else if alpha_deg < R2_60_0 {
        R2_0_8 * (R2_60_0 - alpha_deg) / R2_30_0
    } else {
        0.0
    }
}

/// Snow load shape coefficient `μ2(α)` of Table 5.2 (used by the
/// drifted valley arrangements and reported for the roof summary):
/// `0.8 + 0.8·α/30` up to 30°, `1.6` up to and including 60°, `0` beyond.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-3:5.2-mu2",
    oracle = "EN 1991-1-3:2003 Table 5.2 mu2 (0.8 + 0.8 alpha/30 up to 30 deg, 1.6 up to and including 60 deg)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn mu2(alpha_deg: f64) -> f64 {
    if alpha_deg <= R2_30_0 {
        R2_0_8 + R2_0_8 * alpha_deg / R2_30_0
    } else if alpha_deg <= R2_60_0 {
        R2_1_6
    } else {
        0.0
    }
}

/// Ground snow load zones (France, NF EN 1991-1-3/NA base values at
/// moderate altitude, in N/m²): `A1`/`A2` 450, `B1`/`B2` 550, `C1`/`C2`
/// 650, `D` 900, `E` 1400. Higher altitudes must override `sk` directly
/// (the altitude ramps of the National Annex are not applied here).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-3:NA-zones",
    oracle = "NF EN 1991-1-3/NA ground snow load zones (A1/A2 450, B1/B2 550, C1/C2 650, D 900, E 1400 N/m2)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn zone_ground_snow_load(zone: &str) -> Option<f64> {
    match zone {
        "A1" | "A2" => Some(R2_450_0),
        "B1" | "B2" => Some(R2_550_0),
        "C1" | "C2" => Some(R2_650_0),
        "D" => Some(R2_900_0),
        "E" => Some(R2_1400_0),
        _ => None,
    }
}

/// French NA Table NA.2 altitude increment `Δs1(A)` (zones A1–D) or
/// `Δs2(A)` (zone E), in kN/m², for a site altitude `altitude_m` above
/// 200 m. Returns `0.0` at or below 200 m.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-3:NA.2-alt",
    oracle = "NF EN 1991-1-3/NA Table NA.2 altitude increments over the 200/500/1000/2000 m bands",
    by = "audit",
    on = "2026-12-03"
)]
pub fn altitude_increment(zone: &str, altitude_m: f64) -> f64 {
    let a = altitude_m;
    if a <= R2_200_0 {
        return 0.0;
    }
    // (slope_200_500, base_500, slope_500_1000, base_1000, slope_1000_2000)
    let (s0, b1, s1, b2, s2) = if zone == "E" {
        (R2_0_40, R2_1_20, R2_0_80, R2_5_20, R2_1_40)
    } else {
        (R2_0_20, R2_0_60, R2_0_40, R2_2_60, R2_0_70)
    };
    if a <= R2_500_0 {
        s0 * (a - R2_200_0) / R2_100_0
    } else if a <= R2_1000_0 {
        b1 + s1 * (a - R2_500_0) / R2_100_0
    } else if a <= R2_2000_0 {
        b2 + s2 * (a - R2_1000_0) / R2_100_0
    } else {
        b2 + s2 * R2_10_0
    }
}

/// Ground snow load `sk` (N/m²) with the French NA altitude ramp applied
/// on top of the zone base value.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-3:NA-sk",
    oracle = "NF EN 1991-1-3/NA zone base value plus the Table NA.2 altitude ramp",
    by = "audit",
    on = "2026-12-03"
)]
pub fn ground_snow_load_with_altitude(zone: &str, altitude_m: Option<f64>) -> Option<f64> {
    let base = zone_ground_snow_load(zone)?;
    let ramp = altitude_m.map_or(0.0, |a| altitude_increment(zone, a));
    Some(base + ramp * R2_1000_0)
}

/// Roof snow load `s = μi·Ce·Ct·sk` (§5.2(3)(5), Pa).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-3:5.2-s",
    oracle = "EN 1991-1-3:2003 §5.2(3) s = mu Ce Ct sk",
    by = "audit",
    on = "2026-12-03"
)]
pub fn roof_snow_load(mu: f64, ce: f64, ct: f64, sk: f64) -> f64 {
    mu * ce * ct * sk
}

/// One snow load arrangement over a two-slope (duopitch) roof: the
/// shape coefficient applied on each slope.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct SnowArrangement {
    /// Stable machine id (`undrifted`, `drifted_left`, `drifted_right`).
    pub id: &'static str,
    /// Shape coefficient on the windward (first) slope.
    pub mu_windward: f64,
    /// Shape coefficient on the leeward (second) slope.
    pub mu_leeward: f64,
}

/// The three EN 1991-1-3 Figure 5.3 arrangements of a duopitch roof at
/// pitch angle `alpha_deg`: the undrifted case (i) `μ1|μ1` and the two
/// drifted cases (ii)/(iii) `0.5·μ1|μ1` and `μ1|0.5·μ1`.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-3:5.3-F5.3",
    oracle = "EN 1991-1-3:2003 Figure 5.3 duopitch arrangements (undrifted mu1|mu1 and the two drifted 0.5 mu1 cases)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn duopitch_arrangements(alpha_deg: f64) -> Vec<SnowArrangement> {
    let m = mu1(alpha_deg);
    vec![
        SnowArrangement {
            id: "undrifted",
            mu_windward: m,
            mu_leeward: m,
        },
        SnowArrangement {
            id: "drifted_left",
            mu_windward: 0.5 * m,
            mu_leeward: m,
        },
        SnowArrangement {
            id: "drifted_right",
            mu_windward: m,
            mu_leeward: 0.5 * m,
        },
    ]
}

/// Monopitch arrangement: the undrifted `μ1(α)` over the single slope.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-3:5.3-F5.2",
    oracle = "EN 1991-1-3:2003 Figure 5.2 monopitch undrifted arrangement mu1(alpha)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn monopitch_arrangement(alpha_deg: f64) -> SnowArrangement {
    SnowArrangement {
        id: "undrifted",
        mu_windward: mu1(alpha_deg),
        mu_leeward: mu1(alpha_deg),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    #[test]
    fn mu1_matches_table_5_2() {
        assert_abs_diff_eq!(mu1(0.0), 0.8, epsilon = 1e-12);
        assert_abs_diff_eq!(mu1(30.0), 0.8, epsilon = 1e-12);
        assert_abs_diff_eq!(mu1(45.0), 0.8 * 0.5, epsilon = 1e-12);
        assert_abs_diff_eq!(mu1(60.0), 0.0, epsilon = 1e-12);
        assert_abs_diff_eq!(mu1(75.0), 0.0, epsilon = 1e-12);
    }

    #[test]
    fn mu2_matches_table_5_2() {
        assert_abs_diff_eq!(mu2(0.0), 0.8, epsilon = 1e-12);
        assert_abs_diff_eq!(mu2(15.0), 0.8 + 0.4, epsilon = 1e-12);
        assert_abs_diff_eq!(mu2(30.0), 1.6, epsilon = 1e-12);
        assert_abs_diff_eq!(mu2(45.0), 1.6, epsilon = 1e-12);
        // Boundary fix: 60.0° still carries 1.6, beyond drops to 0.
        assert_abs_diff_eq!(mu2(60.0), 1.6, epsilon = 1e-12);
        assert_abs_diff_eq!(mu2(60.1), 0.0, epsilon = 1e-12);
    }

    #[test]
    fn french_altitude_ramps_match_table_na_2() {
        // ≤ 200 m: no increment.
        assert_abs_diff_eq!(altitude_increment("C1", 200.0), 0.0, epsilon = 1e-12);
        // 200 < A ≤ 500: Δs1 = 0.20·(A−200)/100.
        assert_abs_diff_eq!(altitude_increment("C1", 350.0), 0.30, epsilon = 1e-12);
        // 500 < A ≤ 1000: Δs1 = 0.60 + 0.40·(A−500)/100.
        assert_abs_diff_eq!(altitude_increment("C1", 750.0), 1.60, epsilon = 1e-12);
        // Zone E uses the Δs2 branch.
        assert_abs_diff_eq!(altitude_increment("E", 350.0), 0.60, epsilon = 1e-12);
        // The ramp adds on top of the zone base value.
        assert_abs_diff_eq!(
            ground_snow_load_with_altitude("C1", Some(350.0)).unwrap(),
            650.0 + 300.0,
            epsilon = 1e-9
        );
    }

    #[test]
    fn french_zone_base_values_are_complete() {
        assert_abs_diff_eq!(zone_ground_snow_load("A1").unwrap_or_default(), 450.0);
        assert_abs_diff_eq!(zone_ground_snow_load("C2").unwrap_or_default(), 650.0);
        assert_abs_diff_eq!(zone_ground_snow_load("D").unwrap_or_default(), 900.0);
        assert_abs_diff_eq!(zone_ground_snow_load("E").unwrap_or_default(), 1400.0);
        assert_eq!(zone_ground_snow_load("Z9"), None);
    }

    #[test]
    fn duopitch_arrangements_cover_the_figure_5_3_cases() {
        let arrangements = duopitch_arrangements(15.0);
        assert_eq!(arrangements.len(), 3);
        // Undrifted: μ1 on both slopes.
        assert_abs_diff_eq!(arrangements[0].mu_windward, 0.8, epsilon = 1e-12);
        assert_abs_diff_eq!(arrangements[0].mu_leeward, 0.8, epsilon = 1e-12);
        // Drifted: 0.5·μ1 on one slope.
        assert_abs_diff_eq!(arrangements[1].mu_windward, 0.4, epsilon = 1e-12);
        assert_abs_diff_eq!(arrangements[1].mu_leeward, 0.8, epsilon = 1e-12);
        assert_abs_diff_eq!(arrangements[2].mu_windward, 0.8, epsilon = 1e-12);
        assert_abs_diff_eq!(arrangements[2].mu_leeward, 0.4, epsilon = 1e-12);
    }

    #[test]
    fn roof_snow_load_scales_linearly() {
        // s = μ·Ce·Ct·sk: 0.8·1·1·650 = 520 Pa.
        assert_abs_diff_eq!(roof_snow_load(0.8, 1.0, 1.0, 650.0), 520.0, epsilon = 1e-9);
        // Exposure 0.8 (normal, §5.2(7) table) and thermal 1.0.
        assert_abs_diff_eq!(roof_snow_load(0.8, 0.8, 1.0, 650.0), 416.0, epsilon = 1e-9);
    }
}
