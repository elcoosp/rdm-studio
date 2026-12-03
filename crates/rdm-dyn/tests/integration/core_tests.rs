//! M16.01/M16.02/M16.07 tests — mass accounting, Rayleigh damping and
//! force pulses.

use rdm_dyn::damping::RayleighDamping;
use rdm_dyn::error::TimeHistoryError;
use rdm_dyn::mass::{
    DynamicsModel, G_STANDARD, LoadCategory, MassOptions, StiffnessTriplet, psi2,
    psi2_mass_from_loads, psi2_mass_from_loads_with_g,
};
use rdm_dyn::pulses::ForcePulse;

fn close(a: f64, b: f64, tol: f64) {
    assert!(
        (a - b).abs() <= tol,
        "expected {a} ≈ {b} within {tol}, got |Δ| = {}",
        (a - b).abs()
    );
}

// oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF free-vibration & damping invariants
#[test]
fn psi2_matches_en_1990_table_a1() {
    close(psi2(LoadCategory::A), 0.3, 0.0);
    close(psi2(LoadCategory::B), 0.3, 0.0);
    close(psi2(LoadCategory::C), 0.6, 0.0);
    close(psi2(LoadCategory::D), 0.6, 0.0);
    close(psi2(LoadCategory::E), 0.8, 0.0);
    close(psi2(LoadCategory::F), 0.6, 0.0);
    close(psi2(LoadCategory::G), 0.3, 0.0);
    close(psi2(LoadCategory::H), 0.0, 0.0);
}

// oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF free-vibration & damping invariants
#[test]
fn psi2_mass_conversion_is_exact() {
    // m = ψ₂·F/g with F in kN → kg.
    let mass = psi2_mass_from_loads(120.0, 0.6).expect("valid conversion");
    let expected = 120.0 * 1000.0 * 0.6 / 9.81;
    close(mass, expected, 1e-12);
}

// oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF free-vibration & damping invariants
#[test]
fn psi2_mass_with_explicit_g() {
    let mass = psi2_mass_from_loads_with_g(50.0, 1.0, 9.806_65).expect("valid conversion");
    close(mass, 50.0 * 1000.0 / 9.806_65, 1e-12);
    // Negative ψ₂ and non-positive g are rejected.
    assert!(psi2_mass_from_loads_with_g(10.0, -0.1, 9.81).is_err());
    assert!(psi2_mass_from_loads_with_g(10.0, 0.5, 0.0).is_err());
    assert!(psi2_mass_from_loads_with_g(10.0, 0.5, -1.0).is_err());
}

// oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF free-vibration & damping invariants
#[test]
fn dynamics_model_total_mass_sums_all_buckets() {
    // Two prismatic elements: ΣρAL = 2·7850·0.01·4.0.
    let rho_al: f64 = 2.0 * 7850.0 * 0.01 * 4.0;
    // Live loads: 80 kN category C (ψ₂ = 0.6) + 30 kN with explicit ψ₂ 0.3.
    let w1 = 80.0 * 1000.0 * 0.6 / G_STANDARD;
    let w2 = 30.0 * 1000.0 * 0.3 / G_STANDARD;
    let model = DynamicsModel::new(3)
        .expect("valid ndof")
        .with_mass_options(MassOptions::Lumped)
        .set_stiffness_triplets(&[
            StiffnessTriplet::new(0, 0, 1200.0),
            StiffnessTriplet::new(0, 1, -500.0),
            StiffnessTriplet::new(1, 0, -500.0),
            StiffnessTriplet::new(1, 1, 1500.0),
        ])
        .expect("valid triplets")
        .add_element_mass(7850.0, 0.01, 4.0)
        .expect("valid element")
        .add_element_mass(7850.0, 0.01, 4.0)
        .expect("valid element")
        .add_live_load_mass(80.0, LoadCategory::C)
        .expect("valid load")
        .add_live_load_mass_with_psi2(30.0, 0.3)
        .expect("valid load")
        .set_mass(200.0)
        .expect("valid mass")
        .add_nodal_mass(1, 50.0)
        .expect("valid nodal mass");
    let expected = rho_al + w1 + w2 + 200.0 + 50.0;
    close(model.total_mass(), expected, 1e-12);
    // The diagonal mass vector carries exactly the total.
    let diag = model.mass_vector();
    close(diag.iter().sum(), expected, 1e-9);
    assert_eq!(diag.len(), 3);
    // Nodal mass lands on its DOF.
    close(diag[1] - diag[0], 50.0, 1e-9);
    assert_eq!(model.stiffness_triplets().len(), 4);
    assert_eq!(model.mass_options(), MassOptions::Lumped);
}

// oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF free-vibration & damping invariants
#[test]
fn dynamics_model_rejects_bad_input() {
    assert!(DynamicsModel::new(0).is_err());
    let model = DynamicsModel::new(2).expect("valid ndof");
    // Out-of-range triplet and nodal mass DOFs.
    let triplets = [StiffnessTriplet::new(0, 5, 1.0)];
    assert!(matches!(
        model.clone().set_stiffness_triplets(&triplets),
        Err(TimeHistoryError::DimensionMismatch(_))
    ));
    assert!(matches!(
        model.clone().add_nodal_mass(7, 1.0),
        Err(TimeHistoryError::DimensionMismatch(_))
    ));
    assert!(matches!(
        model.clone().add_nodal_mass(0, -1.0),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
    assert!(matches!(
        model.clone().add_element_mass(-1.0, 1.0, 1.0),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
    assert!(matches!(
        model.set_mass(f64::NAN),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
}

// oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF free-vibration & damping invariants
#[test]
fn rayleigh_targets_are_reproduced_exactly() {
    // Calibrate 5 % at 0.5 Hz and 2 Hz.
    let w1 = 2.0 * std::f64::consts::PI * 0.5;
    let w2 = 2.0 * std::f64::consts::PI * 2.0;
    let xi = 0.05;
    let rayleigh = RayleighDamping::from_targets(w1, xi, w2, xi).expect("valid targets");
    close(rayleigh.xi_at(w1), xi, 1e-12);
    close(rayleigh.xi_at(w2), xi, 1e-12);
    // Closed-form coefficients.
    let alpha = 2.0 * w1 * w2 * (xi * w2 - xi * w1) / (w2 * w2 - w1 * w1);
    let beta = 2.0 * (xi * w2 - xi * w1) / (w2 * w2 - w1 * w1);
    close(rayleigh.alpha, alpha, 1e-12);
    close(rayleigh.beta, beta, 1e-12);
    // Damping ratio between the targets stays of the same order.
    let xi_mid = rayleigh.xi_at(f64::midpoint(w1, w2));
    assert!(xi_mid > 0.5 * xi && xi_mid < 2.0 * xi);
}

// oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF free-vibration & damping invariants
#[test]
fn rayleigh_damping_matrix_hand_example() {
    // C = αM + βK for M = diag(1, 2), K = [[2, −1], [−1, 2]],
    // α = 0.5, β = 0.01:
    //   C = [[0.5 + 0.02, −0.01], [−0.01, 1.0 + 0.02]].
    let alpha = 0.5;
    let beta = 0.01;
    let rayleigh = RayleighDamping::new(alpha, beta).expect("valid coefficients");
    let mass = vec![1.0, 2.0];
    let stiffness = faer::mat![[2.0, -1.0], [-1.0, 2.0]];
    let c = rayleigh
        .damping_matrix(&mass, &stiffness)
        .expect("compatible dimensions");
    close(c[(0, 0)], 0.5 + 0.01 * 2.0, 1e-14);
    close(c[(0, 1)], -0.01, 1e-14);
    close(c[(1, 0)], -0.01, 1e-14);
    close(c[(1, 1)], 1.0 + 0.01 * 2.0, 1e-14);
}

// oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF free-vibration & damping invariants
#[test]
fn rayleigh_damping_validates_inputs() {
    assert!(matches!(
        RayleighDamping::new(-0.1, 0.0),
        Err(TimeHistoryError::UnstableConfig(_))
    ));
    assert!(RayleighDamping::from_targets(1.0, 0.05, 1.0, 0.05).is_err());
    assert!(RayleighDamping::from_targets(2.0, 0.05, 1.0, 0.05).is_err());
    // Targets that would require negative coefficients are rejected.
    assert!(RayleighDamping::from_targets(1.0, 0.10, 10.0, 0.0).is_err());
    // ξ at ω = 0 and non-finite ω degrades to the documented convention.
    let rayleigh = RayleighDamping::new(0.4, 0.0).expect("valid");
    close(rayleigh.xi_at(0.0), 0.0, 0.0);
    close(rayleigh.xi_at(f64::NAN), 0.0, 0.0);
}

// oracle: Chopra, Dynamics of Structures (4th ed.) — SDOF/MDOF free-vibration & damping invariants
#[test]
fn pulse_shapes_are_correct() {
    let rectangular = ForcePulse::Rectangular {
        amplitude: 10.0,
        t_start: 1.0,
        t_end: 2.0,
    };
    close(rectangular.value(0.5), 0.0, 0.0);
    close(rectangular.value(1.5), 10.0, 0.0);
    close(rectangular.value(2.0), 0.0, 0.0);
    let half_sine = ForcePulse::HalfSine {
        amplitude: 5.0,
        t_start: 0.0,
        duration: 0.2,
    };
    close(half_sine.value(0.0), 0.0, 1e-15);
    close(half_sine.value(0.1), 5.0, 1e-12);
    close(half_sine.value(0.2), 0.0, 1e-12);
    let triangular = ForcePulse::TriangularBlast {
        peak: 100.0,
        t_rise: 0.05,
        t_total: 0.2,
        t_start: 0.0,
    };
    close(triangular.value(0.0), 0.0, 1e-15);
    close(triangular.value(0.025), 50.0, 1e-12);
    close(triangular.value(0.05), 100.0, 1e-12);
    close(triangular.value(0.125), 50.0, 1e-12);
    close(triangular.value(0.2), 0.0, 1e-12);
    close(triangular.value(0.3), 0.0, 0.0);
    let harmonic = ForcePulse::Harmonic {
        amplitude: 3.0,
        omega: 2.0 * std::f64::consts::PI,
        t_start: 0.5,
    };
    close(harmonic.value(0.4), 0.0, 0.0);
    close(harmonic.value(0.5), 0.0, 1e-15);
    close(harmonic.value(0.75), 3.0, 1e-12);
    let constant = ForcePulse::Constant {
        value: 7.0,
        t_start: 0.2,
    };
    close(constant.value(0.1), 0.0, 0.0);
    close(constant.value(10.0), 7.0, 0.0);
}
