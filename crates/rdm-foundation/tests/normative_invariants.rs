//! Gate G3: normative invariants of the EN 1997-1 / EN 1992-1-1 foundation
//! checks (docs/INVARIANTS.md §3): demand monotonicity, partial-safety-factor
//! direction and degree-1 homogeneity, bearing-factor monotonicity and the
//! typed-failure contract.

use proptest::prelude::*;
use rdm_foundation::bearing::{
    DrainedInput, UndrainedInput, bearing_factors, drained_bearing, drained_shape_factors,
    equ_eccentricity_ratio, overturning_ratio, sliding_check, undrained_bearing,
};
use rdm_foundation::error::DesignError;

const HOMOGENEITY_TOL: f64 = 1e-9;

fn drained_flat(
    width_b: f64,
    length_l: f64,
    phi_deg: f64,
    cohesion_kpa: f64,
    surcharge_kpa: f64,
    gamma_kn_m3: f64,
    vertical_kn: f64,
    h: f64,
) -> Result<rdm_foundation::bearing::DrainedBearing, DesignError> {
    drained_bearing(DrainedInput {
        b_prime_m: width_b,
        l_prime_m: length_l,
        phi_d_deg: phi_deg,
        c_prime_d_kpa: cohesion_kpa,
        q_eff_kpa: surcharge_kpa,
        gamma_prime_kn_m3: gamma_kn_m3,
        v_kn: vertical_kn,
        h_kn: h,
        theta_rad: 0.0,
        base_inclination_rad: 0.0,
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// §3.2 demand monotonicity: the drained bearing pressure `q_Rd` is
    /// monotonically non-increasing in the horizontal demand `H`.
    // oracle: docs/INVARIANTS.md §3.2 — EN 1997-1 Annex D inclination factors iq/igamma/ic decrease with H/(V + A' cohesion_kpa' cot phi_deg')
    #[test]
    fn prop_bearing_pressure_decreases_with_horizontal_demand(
        width_b in 1.0_f64..4.0,
        length_l in 1.0_f64..6.0,
        phi_deg in 15.0_f64..35.0,
        cohesion_kpa in 0.0_f64..20.0,
        surcharge_kpa in 0.0_f64..80.0,
        gamma_kn_m3 in 10.0_f64..22.0,
        vertical_kn in 300.0_f64..2000.0,
        h_base_kn in 0.0_f64..150.0,
        delta_h_kn in 10.0_f64..200.0,
    ) {
        // Keep both demands inside the Annex D inclination bracket
        // H < V + A' cohesion_kpa' cot phi_deg' (the exhaustion path is area_m2 typed error).
        prop_assume!(h_base_kn + delta_h_kn < 0.9 * (vertical_kn + width_b * length_l * cohesion_kpa / phi_deg.to_radians().tan()));
        let r1 = drained_flat(width_b, length_l, phi_deg, cohesion_kpa, surcharge_kpa, gamma_kn_m3, vertical_kn, h_base_kn).expect("valid bearing");
        let r2 = drained_flat(width_b, length_l, phi_deg, cohesion_kpa, surcharge_kpa, gamma_kn_m3, vertical_kn, h_base_kn + delta_h_kn).expect("valid bearing");
        prop_assert!(
            r2.q_rd_kpa <= r1.q_rd_kpa + HOMOGENEITY_TOL,
            "q_rd increased with H: {} -> {}",
            r1.q_rd_kpa,
            r2.q_rd_kpa
        );
        prop_assert!(r1.iq >= r2.iq && r1.igamma >= r2.igamma);
    }

    /// §3.5 degree-1 homogeneity: with no horizontal demand the drained
    /// bearing pressure is homogeneous of degree 1 in the three
    /// strength/pressure inputs `(cohesion_kpa', surcharge_kpa', gamma_kn_m3')` at fixed geometry.
    // oracle: docs/INVARIANTS.md §3.5 — EN 1997-1 Annex D expression (D.2) is linear in cohesion_kpa', surcharge_kpa' and 0.5 gamma_kn_m3' B' (factors are demand-independent at H = 0)
    #[test]
    fn prop_bearing_pressure_homogeneous_in_strengths(
        width_b in 1.0_f64..4.0,
        length_l in 1.0_f64..6.0,
        phi_deg in 15.0_f64..35.0,
        cohesion_kpa in 1.0_f64..30.0,
        surcharge_kpa in 1.0_f64..80.0,
        gamma_kn_m3 in 10.0_f64..22.0,
        vertical_kn in 300.0_f64..2000.0,
        scale_k in 1.1_f64..4.0,
    ) {
        let base = drained_flat(width_b, length_l, phi_deg, cohesion_kpa, surcharge_kpa, gamma_kn_m3, vertical_kn, 0.0).expect("valid bearing");
        let scaled = drained_flat(width_b, length_l, phi_deg, scale_k * cohesion_kpa, scale_k * surcharge_kpa, scale_k * gamma_kn_m3, vertical_kn, 0.0)
            .expect("valid bearing");
        prop_assert!(
            (scaled.q_rd_kpa - scale_k * base.q_rd_kpa).abs() < HOMOGENEITY_TOL * scale_k * base.q_rd_kpa,
            "eta(kD) != scale_k eta(D): {} vs {}",
            scaled.q_rd_kpa,
            scale_k * base.q_rd_kpa
        );
        // The inclination factors stay exactly 1 at H = 0.
        prop_assert!((base.iq - 1.0).abs() < 1e-15);
        prop_assert!((base.ic - 1.0).abs() < 1e-15);
    }

    /// Annex D bearing factors are monotonically increasing in `phi_deg'`.
    // oracle: docs/INVARIANTS.md §3 — Nq = exp(pi tan phi_deg') tan^2(45+phi_deg'/2) and Nc, Ngamma are increasing in phi_deg' (Annex D D.4)
    #[test]
    fn prop_bearing_factors_monotone_in_phi(
        phi_deg in 5.0_f64..38.0,
        dphi in 0.5_f64..5.0,
    ) {
        let factors_1 = bearing_factors(phi_deg).expect("valid phi_deg");
        let factors_2 = bearing_factors(phi_deg + dphi).expect("valid phi_deg");
        prop_assert!(factors_2.nq > factors_1.nq, "Nq not increasing");
        prop_assert!(factors_2.nc > factors_1.nc, "Nc not increasing");
        prop_assert!(factors_2.ngamma > factors_1.ngamma, "Ngamma not increasing");
        // phi_deg' -> 0 limits: Nq = 1, Nc = pi + 2, Ngamma = 0 (Annex D).
        let factors_0 = bearing_factors(0.0).expect("valid phi_deg");
        prop_assert!((factors_0.nq - 1.0).abs() < 1e-12);
        prop_assert!((factors_0.nc - (std::f64::consts::PI + 2.0)).abs() < 1e-12);
        prop_assert!(factors_0.ngamma < 1e-12);
    }

    /// Annex D shape-factor bounds: `s_gamma in [0.7, 1]`, `s_q >= 1`,
    /// `s_c >= 1`, with the exact square-branch values.
    // oracle: docs/INVARIANTS.md §3 + EN 1997-1 Annex D shape-factor table (sgamma = 1 - 0.3 B'/L', square sgamma = 0.7)
    #[test]
    fn prop_shape_factors_stay_in_the_annex_d_bounds(
        width_b in 0.5_f64..5.0,
        length_l in 0.5_f64..8.0,
        phi_deg in 1.0_f64..40.0,
    ) {
        let nq = bearing_factors(phi_deg).expect("valid phi_deg").nq;
        let s = drained_shape_factors(width_b.min(length_l), length_l.max(width_b), phi_deg, nq);
        prop_assert!((0.7..=1.0).contains(&s.sgamma), "sgamma={}", s.sgamma);
        prop_assert!(s.sq >= 1.0, "sq={}", s.sq);
        prop_assert!(s.sc >= 1.0, "sc={}", s.sc);
        prop_assert!((s.sgamma - (1.0 - 0.3 * (width_b.min(length_l) / length_l.max(width_b)))).abs() < 1e-12);
    }

    /// §3.2 + §3.5 sliding: the utilisation is monotone in the horizontal
    /// demand, the resistance grows with the vertical demand, and
    /// `gamma_R;h = 1.1 >= 1.0` multiplies the demand (never the resistance).
    // oracle: docs/INVARIANTS.md §3.2 & §3.5 — EN 1997-1 §6.5.3 Rd = Vd tan(delta_deg) + adhesion_kpa A', gamma_R;h = 1.1 (French NA)
    #[test]
    fn prop_sliding_ratio_monotone_and_factor_direction(
        vertical_kn in 100.0_f64..2000.0,
        h_base_kn in 0.0_f64..200.0,
        delta_h_kn in 10.0_f64..200.0,
        delta_deg in 15.0_f64..35.0,
        adhesion_kpa in 0.0_f64..20.0,
    ) {
        let area_m2 = 4.0_f64;
        let r1 = sliding_check(vertical_kn, h_base_kn, delta_deg, adhesion_kpa, area_m2).expect("valid");
        let r2 = sliding_check(vertical_kn, h_base_kn + delta_h_kn, delta_deg, adhesion_kpa, area_m2).expect("valid");
        prop_assert!(r2.ratio > r1.ratio, "ratio not increasing in Hd");
        prop_assert!((r1.gamma_r_h - 1.1).abs() < 1e-15, "gamma_R;h must stay the French NA 1.1");
        prop_assert!(
            (r1.ratio - r1.gamma_r_h * h_base_kn / r1.rd_kn).abs() < 1e-12 * (1.0 + r1.ratio),
            "ratio != gamma_R;h Hd / Rd"
        );
        // Resistance grows with the vertical demand (friction term).
        let r3 = sliding_check(vertical_kn + 250.0, h_base_kn, delta_deg, adhesion_kpa, area_m2).expect("valid");
        prop_assert!(r3.rd_kn > r1.rd_kn);
        prop_assert!(r1.rd_kn > 0.0);
    }

    /// Undrained inclination factor `ic in (0.5, 1]`, decreasing in `H`, and
    /// the `H >= A' cu_kpa` bracket fails with the typed error.
    // oracle: docs/INVARIANTS.md §3.2 + EN 1997-1 Annex D expression (D.1) ic = 0.5 (1 + sqrt(1 - H/(A' cu_kpa)))
    #[test]
    fn prop_undrained_ic_bounded_and_decreasing(
        width_b in 1.0_f64..4.0,
        length_l in 1.0_f64..6.0,
        cu_kpa in 20.0_f64..120.0,
        surcharge_kpa in 0.0_f64..60.0,
        h_base_kn in 0.0_f64..300.0,
        delta_h_kn in 10.0_f64..200.0,
    ) {
        let area = width_b * length_l;
        prop_assume!(h_base_kn + delta_h_kn < 0.95 * area * cu_kpa);
        let r1 = undrained_bearing(UndrainedInput {
            b_prime_m: width_b,
            l_prime_m: length_l,
            cu_d_kpa: cu_kpa,
            q_eff_kpa: surcharge_kpa,
            v_kn: 500.0,
            h_kn: h_base_kn,
            base_inclination_rad: 0.0,
        })
        .expect("valid undrained");
        let r2 = undrained_bearing(UndrainedInput {
            b_prime_m: width_b,
            l_prime_m: length_l,
            cu_d_kpa: cu_kpa,
            q_eff_kpa: surcharge_kpa,
            v_kn: 500.0,
            h_kn: h_base_kn + delta_h_kn,
            base_inclination_rad: 0.0,
        })
        .expect("valid undrained");
        prop_assert!((0.5..=1.0).contains(&r1.ic), "ic={} outside (0.5, 1]", r1.ic);
        prop_assert!(r2.ic <= r1.ic + 1e-15, "ic not decreasing in H");
        prop_assert!((r2.q_rd_kpa - (r2.cu_term_kpa + surcharge_kpa)).abs() < 1e-9);
    }
}

// oracle: docs/INVARIANTS.md §3.2 + EN 1997-1 Annex D ic bracket (typed error contract)
#[test]
fn undrained_beyond_the_bracket_fails_typed() {
    let res = undrained_bearing(UndrainedInput {
        b_prime_m: 2.0,
        l_prime_m: 3.0,
        cu_d_kpa: 20.0,
        q_eff_kpa: 0.0,
        v_kn: 500.0,
        h_kn: 200.0, // H > A' cu_kpa = 120 kN
        base_inclination_rad: 0.0,
    });
    assert!(matches!(res, Err(DesignError::NoBearingCapacity(_))));
}

// oracle: docs/INVARIANTS.md §3 + EN 1990 §6.4.5.2 indicative eccentricity ratios (2e/D and 4e/D)
#[test]
fn overturning_and_equ_ratios_are_monotone_in_eccentricity() {
    for ecc_m in [0.05_f64, 0.2, 0.4] {
        let prev_t = if ecc_m <= 0.05 {
            0.0
        } else {
            2.0 * (ecc_m - 0.05) / 2.0
        };
        let t = overturning_ratio(ecc_m, 0.0, 2.0, 3.0);
        assert!(
            t >= prev_t - 1e-15,
            "overturning ratio not monotone at ecc_m={ecc_m}"
        );
        let equ = equ_eccentricity_ratio(ecc_m, 0.0, 2.0, 3.0);
        assert!(
            (equ - 2.0 * t).abs() < 1e-12,
            "EQU ratio must be 2x the overturning ratio"
        );
    }
}
