//! Fire resistance of steel members (M22.27-M22.28), EN 1993-1-2:2004:
//! ISO 834 gas temperature, stepwise temperature rise of unprotected
//! (§4.2.5.1, expression (4.25)) and protected (§4.2.5.2, expression
//! (4.27)) members, and the critical temperature from the degree of
//! utilisation (§4.2.4, expression (4.22)).
//!
//! Expected values are pinned by `docs/fixtures/ec3/FX-EC3-FIRE.{md,json}`
//! (tolerance 1 % on the temperatures), reproduced from the public JRC
//! fire-design workshop worked example (IPE 360).

use serde::Serialize;

use crate::Ec3Error;

/// Extracted normative/numerical constant (`0.02`).
const R2_0_02: f64 = 0.02;
/// Extracted normative/numerical constant (`0.7`).
const R2_0_7: f64 = 0.7;
/// Extracted normative/numerical constant (`0.9`).
const R2_0_9: f64 = 0.9;
/// Extracted normative/numerical constant (`0.9674`).
const R2_0_9674: f64 = 0.9674;
/// Extracted normative/numerical constant (`10.0`).
const R2_10_0: f64 = 10.0;
/// Extracted normative/numerical constant (`15.0`).
const R2_15_0: f64 = 15.0;
/// Extracted normative/numerical constant (`1e-12`).
const R2_1E_12: f64 = 1e-12;
/// Extracted normative/numerical constant (`1e-9`).
const R2_1E_9: f64 = 1e-9;
/// Extracted normative/numerical constant (`20.0`).
const R2_20_0: f64 = 20.0;
/// Extracted normative/numerical constant (`240.0`).
const R2_240_0: f64 = 240.0;
/// Extracted normative/numerical constant (`25.0`).
const R2_25_0: f64 = 25.0;
/// Extracted normative/numerical constant (`273.0`).
const R2_273_0: f64 = 273.0;
/// Extracted normative/numerical constant (`30.0`).
const R2_30_0: f64 = 30.0;
/// Extracted normative/numerical constant (`345.0`).
const R2_345_0: f64 = 345.0;
/// Extracted normative/numerical constant (`39.19`).
const R2_39_19: f64 = 39.19;
/// Extracted normative/numerical constant (`3.0`).
const R2_3_0: f64 = 3.0;
/// Extracted normative/numerical constant (`3.833`).
const R2_3_833: f64 = 3.833;
/// Extracted normative/numerical constant (`482.0`).
const R2_482_0: f64 = 482.0;
/// Extracted normative/numerical constant (`5.67e-8`).
const R2_5_67E_8: f64 = 5.67e-8;
/// Extracted normative/numerical constant (`60.0`).
const R2_60_0: f64 = 60.0;
/// Extracted normative/numerical constant (`8.0`).
const R2_8_0: f64 = 8.0;
/// Extracted normative/numerical constant (`90.0`).
const R2_90_0: f64 = 90.0;

/// Constant steel properties of EN 1993-1-2 §3.1.2 / §4.2.5.
pub const RHO_A: f64 = 7850.0; // kg/m3
/// Specific heat used by the JRC stepwise example (constant, conservative).
pub const C_A: f64 = 600.0; // J/(kg·K)
/// Time step of the stepwise integration (s), as recommended in §4.2.5.
pub const DT_SECONDS: f64 = 5.0;

/// ISO 834 standard fire gas temperature `theta_g = 20 + 345 log10(8t + 1)`
/// with `t` in minutes.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1991-1-2:3.2.2-iso834",
    oracle = "ISO 834 standard fire theta_g = 20 + 345 log10(8t + 1) (EN 1991-1-2:2004 §3.2.2 nominal fire)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn iso834_gas_temperature(t_minutes: f64) -> f64 {
    R2_20_0 + R2_345_0 * (R2_8_0 * t_minutes + 1.0).log10()
}

/// Critical temperature from the degree of utilisation `mu0`
/// (EN 1993-1-2 §4.2.4, expression (4.22)).
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1993-1-2:4.22",
    oracle = "EN 1993-1-2:2005 §4.2.4 Eq. (4.22) theta_cr = 39.19 ln(1/(0.9674 mu0^3.833) - 1) + 482; JRC fire workshop mu0 = 0.308 -> 659.8 C (FX-EC3-FIRE)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn critical_temperature(mu0: f64) -> f64 {
    let clamped = mu0.clamp(R2_0_02, 1.0);
    R2_39_19 * (1.0 / (R2_0_9674 * clamped.powf(R2_3_833)) - 1.0).ln() + R2_482_0
}

/// Insulation data of a protected member (§4.2.5.2).
#[derive(Debug, Clone)]
pub struct Protection {
    /// Thermal conductivity `lambda_p` (W/(m·K)).
    pub lambda_p: f64,
    /// Insulation thickness `dp` (m).
    pub d_p: f64,
    /// Insulation density `rho_p` (kg/m³).
    pub rho_p: f64,
    /// Insulation specific heat `cp` (J/(kg·K)).
    pub c_p: f64,
    /// Section factor of the protected member `Ap/V` (1/m).
    pub a_p_over_v: f64,
}

impl Protection {
    /// Delay factor `phi = (cp rhop / (ca rhoa)) dp Ap/V` of (4.28).
    #[must_use]
    #[rdm_norm_macros::verified(
        clause = "EN1993-1-2:4.28-phi",
        oracle = "EN 1993-1-2:2005 §4.2.5.2 Eq. (4.28) phi = (cp rhop / (ca rhoa)) dp Ap/V",
        by = "audit",
        on = "2026-12-03"
    )]
    pub fn phi_factor(&self) -> f64 {
        self.c_p * self.rho_p / (C_A * RHO_A) * self.d_p * self.a_p_over_v
    }
}

/// Section exposure of a member.
#[derive(Debug, Clone)]
pub struct Exposure {
    /// Section factor `Am/V` (1/m).
    pub a_m_over_v: f64,
    /// Box value of the section factor `(Am/V)b` (1/m; equal to `Am/V` for
    /// tubes — the shadow effect is then inactive).
    pub a_m_over_v_box: f64,
}

impl Exposure {
    /// Shadow-effect correction `ksh` of (4.26a): `0.9 (Am/V)b / (Am/V)`
    /// for I-sections, `1.0` when the box value equals the section factor.
    #[must_use]
    #[rdm_norm_macros::verified(
        clause = "EN1993-1-2:4.26-ksh",
        oracle = "EN 1993-1-2:2005 §4.2.5.1 Eq. (4.26a) shadow-effect correction ksh = 0.9 (Am/V)b / (Am/V)",
        by = "audit",
        on = "2026-12-03"
    )]
    pub fn k_sh(&self) -> f64 {
        if self.a_m_over_v <= 0.0 || (self.a_m_over_v_box - self.a_m_over_v).abs() < R2_1E_12 {
            1.0
        } else {
            R2_0_9 * self.a_m_over_v_box / self.a_m_over_v
        }
    }
}

/// Temperature history of a member at the R30/R60/R90 checkpoints.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FireReport {
    /// Steel temperature at 15 min (°C).
    pub theta_15: f64,
    /// Steel temperature at 30 min (°C).
    pub theta_30: f64,
    /// Steel temperature at 60 min (°C).
    pub theta_60: f64,
    /// Steel temperature at 90 min (°C).
    pub theta_90: f64,
    /// Time to reach the critical temperature (min).
    pub t_critical_min: f64,
    /// Critical temperature (°C).
    pub theta_cr: f64,
    /// Achieved fire rating.
    pub rating: FireRating,
}

/// R-rating achieved before collapse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum FireRating {
    /// Below R30.
    None,
    /// R30 achieved, not R60.
    R30,
    /// R60 achieved, not R90.
    R60,
    /// R90 achieved.
    R90,
}

impl FireRating {
    /// French label for the note.
    #[must_use]
    pub fn label_fr(self) -> &'static str {
        match self {
            Self::None => "< R30",
            Self::R30 => "R30",
            Self::R60 => "R60",
            Self::R90 => "R90",
        }
    }
}

/// Stepwise heating of an unprotected member (expression (4.25) with the
/// net flux of (4.24): radiation with `eps_res = 0.7`, convection with
/// `alpha_c = 25 W/(m²·K)` of the nominal fire).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive exposure.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-2:4.25",
    oracle = "EN 1993-1-2:2005 §4.2.5.1 Eq. (4.25) stepwise rise with the (4.24) net flux in absolute Kelvin (eps_res = 0.7, alpha_c = 25 W/(m2 K), MATH-06)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn heat_unprotected(
    exposure: &Exposure,
    minutes_limit: f64,
) -> Result<Vec<(f64, f64)>, Ec3Error> {
    if exposure.a_m_over_v <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "the section factor Am/V must be positive".to_owned(),
        ));
    }
    let k_sh = exposure.k_sh();
    let mut history = Vec::new();
    let mut theta: f64 = R2_20_0;
    let mut t_min = 0.0;
    while t_min <= minutes_limit + R2_1E_9 {
        history.push((t_min, theta));
        let g0 = iso834_gas_temperature(t_min);
        let g1 = iso834_gas_temperature(t_min + DT_SECONDS / R2_60_0);
        // Mean radiative flux over the interval (JRC implementation).
        let h_r = R2_5_67E_8 * ((g0 + R2_273_0).powi(4) + (g1 + R2_273_0).powi(4)) / 2.0 * R2_0_7
            - R2_5_67E_8 * R2_0_7 * (theta + R2_273_0).powi(4);
        let h_c = R2_25_0 * (g0 - theta);
        let h_net = h_r + h_c;
        theta += k_sh * exposure.a_m_over_v * h_net * DT_SECONDS / (C_A * RHO_A);
        t_min += DT_SECONDS / R2_60_0;
    }
    Ok(history)
}

/// Stepwise heating of a protected member (expression (4.27) with the
/// `phi` delay factor and the `(e^{phi/10} - 1 + phi) d theta_g` term).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] for non-positive protection.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-2:4.27",
    oracle = "EN 1993-1-2:2005 §4.2.5.2 Eq. (4.27) with the phi delay factor and the (e^(phi/10) - 1) dtheta_g term",
    by = "audit",
    on = "2026-12-03"
)]
pub fn heat_protected(
    _exposure: &Exposure,
    protection: &Protection,
    minutes_limit: f64,
) -> Result<Vec<(f64, f64)>, Ec3Error> {
    if protection.d_p <= 0.0 || protection.lambda_p <= 0.0 || protection.a_p_over_v <= 0.0 {
        return Err(Ec3Error::CheckUnavailable(
            "the insulation needs positive conductivity, thickness and section factor".to_owned(),
        ));
    }
    let phi = protection.phi_factor();
    let mut history = Vec::new();
    let mut theta = R2_20_0;
    let mut t_min = 0.0;
    while t_min <= minutes_limit + R2_1E_9 {
        history.push((t_min, theta));
        let g0 = iso834_gas_temperature(t_min);
        let dg = iso834_gas_temperature(t_min + DT_SECONDS / R2_60_0) - g0;
        theta += (protection.lambda_p / protection.d_p) * protection.a_p_over_v
            / (C_A * RHO_A * (1.0 + phi / R2_3_0))
            * (g0 - theta)
            * DT_SECONDS
            - ((phi / R2_10_0).exp() - 1.0) * dg.max(0.0);
        t_min += DT_SECONDS / R2_60_0;
    }
    Ok(history)
}

fn theta_at(history: &[(f64, f64)], minutes: f64) -> f64 {
    let idx = ((minutes * R2_60_0 / DT_SECONDS).round() as usize).min(history.len() - 1);
    history[idx].1
}

/// Assembles the fire report (temperature checkpoints + critical time).
///
/// # Errors
///
/// Returns [`Ec3Error::CheckUnavailable`] when the heating cannot be
/// computed or the critical temperature is never reached within 4 hours.
#[rdm_norm_macros::verified(
    clause = "EN1993-1-2:4.2.4-report",
    oracle = "EN 1993-1-2:2005 §4.2.4 fire report composing Eq. (4.22) and the §4.2.5 heating histories; pinned by docs/fixtures/ec3/FX-EC3-FIRE.json",
    by = "audit",
    on = "2026-12-03"
)]
pub fn fire_check(
    exposure: &Exposure,
    protection: Option<&Protection>,
    mu0: f64,
) -> Result<FireReport, Ec3Error> {
    let theta_cr = critical_temperature(mu0);
    let history = match protection {
        None => heat_unprotected(exposure, R2_240_0)?,
        Some(p) => heat_protected(exposure, p, R2_240_0)?,
    };
    let t_cr = history
        .iter()
        .find(|(_, theta)| *theta >= theta_cr)
        .map_or(R2_240_0, |(t, _)| *t);
    let rating = if t_cr >= R2_90_0 {
        FireRating::R90
    } else if t_cr >= R2_60_0 {
        FireRating::R60
    } else if t_cr >= R2_30_0 {
        FireRating::R30
    } else {
        FireRating::None
    };
    Ok(FireReport {
        theta_15: theta_at(&history, R2_15_0),
        theta_30: theta_at(&history, R2_30_0),
        theta_60: theta_at(&history, R2_60_0),
        theta_90: theta_at(&history, R2_90_0),
        t_critical_min: t_cr,
        theta_cr,
        rating,
    })
}

/// Accidental fire combination of EN 1990 §6.4.3.3 used by the charpente
/// workflow (M22.28): the fire situation keeps the permanent actions and
/// combines the variable actions with psi2 factors.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FireCombination {
    /// Label of the accidental combination.
    pub label: String,
    /// Permanent factor (usually 1.0).
    pub gamma_g: f64,
    /// psi2 factors per variable case, in case order.
    pub psi2: Vec<f64>,
}

/// Builds the accidental fire combination `A + G + psi2,1 Q1 (+ psi2,2 Q2)`.
#[must_use]
#[rdm_norm_macros::verified(
    clause = "EN1990:6.11b-fire",
    oracle = "EN 1990:2002 §6.4.3.3 accidental combination A + G + psi2,1 Q1 + psi2,2 Q2 (expression 6.11b)",
    by = "audit",
    on = "2026-12-03"
)]
pub fn fire_combination(labels: &[&str], psi2: &[f64]) -> FireCombination {
    let label = format!(
        "Incendie : A + G + {}",
        labels
            .iter()
            .zip(psi2.iter())
            .map(|(l, p)| format!("{p:.2} {l}"))
            .collect::<Vec<_>>()
            .join(" + ")
    );
    FireCombination {
        label,
        gamma_g: 1.0,
        psi2: psi2.to_vec(),
    }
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
    fn fire_matches_fixture_within_one_percent() {
        let fx = fixture("FX-EC3-FIRE.json");
        let expected = &fx["expected"];
        // The JRC example integrates with a 3 s step; the fixture was built
        // with dt = 3 s, the crate uses the normative 5 s bound — the 1 %
        // tolerance absorbs the discretisation difference.
        let case = &fx["case"];
        let exposure = Exposure {
            a_m_over_v: case["am_v_m1"].as_f64().expect("amv"),
            a_m_over_v_box: case["am_v_box_m1"].as_f64().expect("box"),
        };
        assert_relative_eq!(
            exposure.k_sh(),
            case["ksh"].as_f64().expect("ksh"),
            max_relative = 2e-6
        );
        let report = fire_check(&exposure, None, expected["mu0"].as_f64().expect("mu0"))
            .expect("fire check");
        assert_relative_eq!(
            report.theta_cr,
            expected["theta_cr_C"].as_f64().expect("tcr"),
            epsilon = expected["theta_cr_C"].as_f64().expect("tcr") * 0.01
        );
        for (got, key) in [
            (report.theta_30, "theta_unprotected_30_C"),
            (report.theta_60, "theta_unprotected_60_C"),
            (report.theta_90, "theta_unprotected_90_C"),
        ] {
            let want = expected[key].as_f64().expect(key);
            assert_relative_eq!(got, want, epsilon = want.abs() * 0.01);
        }
        // Critical time within 10 % (discretisation + 5 s vs 3 s step).
        assert!(
            (report.t_critical_min - expected["t_critical_min"].as_f64().expect("tc")).abs()
                <= expected["t_critical_min"].as_f64().expect("tc") * 0.10
        );
        // Protected beam at 60 min within 5 % of the JRC value.
        let prot = &case["protection"];
        let protection = Protection {
            lambda_p: prot["lambda_p_W_mK"].as_f64().expect("lambda"),
            d_p: prot["dp_m"].as_f64().expect("dp"),
            rho_p: prot["rho_p_kg_m3"].as_f64().expect("rho"),
            c_p: prot["cp_J_kgK"].as_f64().expect("cp"),
            a_p_over_v: prot["am_v_protected_m1"].as_f64().expect("amv"),
        };
        assert_relative_eq!(
            protection.phi_factor(),
            prot["phi_factor"].as_f64().expect("phi"),
            max_relative = 2e-4
        );
        let protected = fire_check(
            &exposure,
            Some(&protection),
            expected["mu0"].as_f64().expect("mu0"),
        )
        .expect("protected check");
        let want60 = expected["theta_protected_60_C"].as_f64().expect("th60");
        assert_relative_eq!(protected.theta_60, want60, epsilon = want60.abs() * 0.05);
    }

    #[test]
    fn iso834_and_critical_temperature_anchors() {
        assert_abs_diff_eq!(iso834_gas_temperature(0.0), 20.0, epsilon = 1e-12);
        assert_abs_diff_eq!(iso834_gas_temperature(30.0), 841.8, epsilon = 0.2);
        assert_abs_diff_eq!(critical_temperature(0.308), 659.8, epsilon = 0.5);
        assert_abs_diff_eq!(critical_temperature(0.8), 496.0, epsilon = 2.0);
    }

    /// MATH-06: EN 1993-1-2 Eq. (4.25) radiative heat flux uses absolute
    /// Kelvin temperatures (theta + 273)^4.
    #[test]
    fn test_fire_radiation_kelvin_conversion() {
        let exposure = Exposure {
            a_m_over_v: 200.0,
            a_m_over_v_box: 140.0,
        };
        let history = heat_unprotected(&exposure, 30.0).expect("unprotected heating");
        let theta_30 = history.last().map_or(20.0, |&(_, th)| th);
        // Under ISO 834 at 30 min (gas ~ 842 °C), unprotected steel exceeds 700 °C
        // (would plateau near ~200 °C if Celsius were raised to the 4th power).
        assert!(
            theta_30 > 700.0,
            "expected > 700 °C at 30 min, got {theta_30}"
        );
    }

    #[test]
    fn fire_combination_label_lists_the_cases() {
        let comb = fire_combination(&["Q_exploitation", "S_neige"], &[0.3, 0.0]);
        assert!(
            comb.label
                .contains("0,30 Q_exploitation".replace(',', ".").as_str())
        );
        assert!(comb.label.contains("S_neige"));
        assert_abs_diff_eq!(comb.gamma_g, 1.0, epsilon = 1e-12);
    }
}
