//! M16.08 tests — generalized eigensolve closed forms, exact
//! Nigam–Jennings integration and modal/Newmark agreement.

use rdm_dyn::error::TimeHistoryError;
use rdm_dyn::mass::StiffnessTriplet;
use rdm_dyn::modal::{
    generalized_eigen, modal_superposition_forces, sdf_piecewise_linear_response,
};
use rdm_dyn::newmark::{TimeHistoryProblem, solve_forces};

const TWO_PI: f64 = 2.0 * std::f64::consts::PI;

/// Fixed-fixed chain of `n` unit masses with unit springs (diagonal 2k,
/// off-diagonal −k): ω_i = 2·√(k/m)·sin(iπ/(2(n+1))).
fn fixed_fixed_chain(n: usize) -> TimeHistoryProblem {
    let mut triplets = Vec::new();
    for i in 0..n {
        triplets.push(StiffnessTriplet::new(i, i, 2.0));
        if i + 1 < n {
            triplets.push(StiffnessTriplet::new(i, i + 1, -1.0));
            triplets.push(StiffnessTriplet::new(i + 1, i, -1.0));
        }
    }
    let diag = vec![1.0; n];
    TimeHistoryProblem::builder(n)
        .stiffness_triplets(&triplets)
        .mass_diagonal(&diag)
        .steps(1, 0.01)
        .probe_dofs(&(0..n).collect::<Vec<_>>())
        .build()
        .expect("valid chain")
}

// oracle: Chopra, Dynamics of Structures (4th ed.), modal analysis orthogonality & eigenvalue invariants
#[test]
fn chain_frequencies_match_closed_form() {
    let n = 5;
    let analysis = generalized_eigen(&fixed_fixed_chain(n)).expect("eigen solve");
    assert_eq!(analysis.n_modes(), n);
    for (i, omega) in analysis.omega.iter().enumerate() {
        let expected = 2.0 * ((i as f64 + 1.0) * TWO_PI / (4.0 * (n + 1) as f64)).sin();
        assert!(
            (omega - expected).abs() < 1e-10,
            "ω_{} = {omega}, expected {expected}",
            i + 1
        );
    }
    // Frequencies are ascending.
    for pair in analysis.omega.windows(2) {
        assert!(pair[0] <= pair[1]);
    }
}

// oracle: Chopra, Dynamics of Structures (4th ed.), modal analysis orthogonality & eigenvalue invariants
#[test]
fn mode_shapes_are_mass_normalized_and_orthogonal() {
    let n = 4;
    let analysis = generalized_eigen(&fixed_fixed_chain(n)).expect("eigen solve");
    for j in 0..n {
        let phi = analysis.mode(j).expect("mode in range");
        // φᵀMφ = 1 with M = I (mass normalization).
        let norm: f64 = phi.iter().map(|x| x * x).sum();
        assert!((norm - 1.0).abs() < 1e-10, "mode {j} norm {norm}");
        // Closed form φ_j(i) = ±√(2/(n+1))·sin(ijπ/(n+1)): compare after
        // sign alignment on the largest component (first index wins the
        // tie — symmetric modes have exactly tied components and the
        // solver's global sign is arbitrary).
        let scale = (2.0_f64 / (n + 1) as f64).sqrt();
        let max_idx =
            phi.iter().enumerate().fold(
                0usize,
                |acc, (i, x)| {
                    if x.abs() > phi[acc].abs() { i } else { acc }
                },
            );
        let sign = if phi[max_idx] >= 0.0 { 1.0 } else { -1.0 };
        for (i, value) in phi.iter().enumerate() {
            let expected = sign
                * scale
                * ((i as f64 + 1.0) * (j as f64 + 1.0) * TWO_PI / (2.0 * (n + 1) as f64)).sin();
            assert!(
                (value - expected).abs() < 1e-10,
                "φ_{}({}) = {value}, expected {expected}",
                j + 1,
                i + 1
            );
        }
    }
    // Orthogonality φ_iᵀ M φ_j = 0 for i ≠ j.
    for i in 0..n {
        for j in (i + 1)..n {
            let a = analysis.mode(i).expect("mode");
            let b = analysis.mode(j).expect("mode");
            let dot: f64 = a.iter().zip(b.iter()).map(|(x, y)| x * y).sum();
            assert!(dot.abs() < 1e-10, "φ{i}·φ{j} = {dot}");
        }
    }
}

// oracle: Chopra, Dynamics of Structures (4th ed.), modal analysis orthogonality & eigenvalue invariants
#[test]
fn generalized_eigen_rejects_mechanisms_and_empty_systems() {
    // A free (unrestrained) mass: K = 0 gives a zero eigenvalue → error.
    let floating = TimeHistoryProblem::builder(1)
        .mass_diagonal(&[1.0])
        .steps(1, 0.01)
        .probe_dofs(&[0])
        .build()
        .expect("valid");
    assert!(matches!(
        generalized_eigen(&floating),
        Err(TimeHistoryError::UnstableConfig(_))
    ));
    // Every DOF a support → no free DOFs.
    let all_supports = TimeHistoryProblem::builder(1)
        .stiffness_triplets(&[StiffnessTriplet::new(0, 0, 1.0)])
        .mass_diagonal(&[1.0])
        .steps(1, 0.01)
        .probe_dofs(&[0])
        .support_dofs(&[0])
        .build()
        .expect("valid");
    assert!(matches!(
        generalized_eigen(&all_supports),
        Err(TimeHistoryError::DimensionMismatch(_))
    ));
    // Out-of-range mode access.
    let analysis = generalized_eigen(&fixed_fixed_chain(2)).expect("eigen solve");
    assert!(matches!(
        analysis.mode(2),
        Err(TimeHistoryError::DimensionMismatch(_))
    ));
}

/// Exact closed forms for the Nigam–Jennings integrator.
// oracle: Chopra, Dynamics of Structures (4th ed.), modal analysis orthogonality & eigenvalue invariants
#[test]
fn sdf_piecewise_linear_matches_linear_ramp_closed_form() {
    // ü + ω²u = t from rest: u(t) = t/ω² − sin(ωt)/ω³.
    let omega = 2.0 * std::f64::consts::PI;
    let dt = 0.01;
    let n = 500;
    let force: Vec<f64> = (0..n).map(|i| f64::from(i) * dt).collect();
    let response = sdf_piecewise_linear_response(&force, dt, omega, 0.0).expect("valid response");
    for i in [1, 50, 100, 499] {
        let t = i as f64 * dt;
        let exact = t / (omega * omega) - omega.powi(3).recip() * (omega * t).sin();
        assert!(
            (response.displacement[i] - exact).abs() < 1e-12,
            "u({t}) = {} vs {exact}",
            response.displacement[i]
        );
        // Velocity: v(t) = 1/ω² − cos(ωt)/ω².
        let v_exact = (1.0 - (omega * t).cos()) / (omega * omega);
        assert!((response.velocity[i] - v_exact).abs() < 1e-12);
        // Acceleration from equilibrium: a = t − ω²·u.
        let a_exact = force[i] - omega * omega * response.displacement[i];
        assert!((response.acceleration[i] - a_exact).abs() < 1e-12);
    }
}

// oracle: Chopra, Dynamics of Structures (4th ed.), modal analysis orthogonality & eigenvalue invariants
#[test]
fn sdf_piecewise_linear_matches_damped_step_closed_form() {
    // ü + 2ξω·u̇ + ω²u = p₀ from rest:
    // u(t) = (p₀/ω²)(1 − e^{−ξωt}(cos ω_d t + ξ/ω_d·sin ω_d t)).
    let omega: f64 = 3.0;
    let xi: f64 = 0.07;
    let omega_d = omega * (1.0 - xi * xi).sqrt();
    let p0 = 2.5;
    let dt = 0.005;
    let n = 800;
    let force = vec![p0; n];
    let response = sdf_piecewise_linear_response(&force, dt, omega, xi).expect("valid response");
    for i in [1, 100, 400, 799] {
        let t = i as f64 * dt;
        let exact = p0 / (omega * omega)
            * (1.0
                - (-xi * omega * t).exp()
                    * ((omega_d * t).cos() + xi / (1.0 - xi * xi).sqrt() * (omega_d * t).sin()));
        assert!(
            (response.displacement[i] - exact).abs() < 1e-12,
            "u({t}) = {} vs {exact}",
            response.displacement[i]
        );
    }
}

// oracle: Chopra, Dynamics of Structures (4th ed.), modal analysis orthogonality & eigenvalue invariants
#[test]
fn sdf_validates_parameters() {
    let force = vec![0.0; 10];
    assert!(matches!(
        sdf_piecewise_linear_response(&force, 0.0, 1.0, 0.0),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
    assert!(matches!(
        sdf_piecewise_linear_response(&force, 0.01, 0.0, 0.0),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
    assert!(matches!(
        sdf_piecewise_linear_response(&force, 0.01, 1.0, 1.0),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
    assert!(matches!(
        sdf_piecewise_linear_response(&[], 0.01, 1.0, 0.0),
        Err(TimeHistoryError::EmptyRecord)
    ));
    let nan_force = vec![f64::NAN; 3];
    assert!(matches!(
        sdf_piecewise_linear_response(&nan_force, 0.01, 1.0, 0.0),
        Err(TimeHistoryError::InvalidParameter(_))
    ));
}

/// Modal superposition must agree with the fine-Δt Newmark solution.
// oracle: Chopra, Dynamics of Structures (4th ed.), modal analysis orthogonality & eigenvalue invariants
#[test]
fn modal_superposition_forces_agrees_with_newmark() {
    // Fixed-base 2-storey shear building (explicit ground DOF 0) under a
    // harmonic force on floor 1.
    let k = 1.0;
    let dt = 5.0e-4;
    let omega_f = 0.7;
    let n_steps = 4000;
    let problem = TimeHistoryProblem::builder(3)
        .stiffness_triplets(&[
            StiffnessTriplet::new(0, 0, k),
            StiffnessTriplet::new(0, 1, -k),
            StiffnessTriplet::new(1, 0, -k),
            StiffnessTriplet::new(1, 1, 2.0 * k),
            StiffnessTriplet::new(1, 2, -k),
            StiffnessTriplet::new(2, 1, -k),
            StiffnessTriplet::new(2, 2, k),
        ])
        .mass_diagonal(&[0.0, 1.0, 1.0])
        .steps(n_steps, dt)
        .probe_dofs(&[1, 2])
        .support_dofs(&[0])
        .build()
        .expect("valid building");
    let forces: Vec<Vec<f64>> = (0..=n_steps)
        .map(|i| {
            let t = i as f64 * dt;
            vec![0.0, (omega_f * t).sin(), 0.0]
        })
        .collect();
    let newmark = solve_forces(&problem, &forces).expect("Newmark run");
    let modal = modal_superposition_forces(&problem, &forces).expect("modal run");
    let mut worst = 0.0_f64;
    let mut scale = 0.0_f64;
    for step in 0..=n_steps {
        for probe in 0..2 {
            worst = worst.max(
                (newmark.displacement_at(step, probe) - modal.displacement_at(step, probe)).abs(),
            );
            scale = scale.max(modal.displacement_at(step, probe).abs());
        }
    }
    let rel = worst / scale.max(1e-30);
    println!("modal vs Newmark (forces): worst = {worst:.3e}, rel = {rel:.3e}");
    for step in [0usize, 100, 1000, 2000, 4000] {
        println!(
            "step {step}: newmark u = ({:.6}, {:.6}), modal u = ({:.6}, {:.6})",
            newmark.displacement_at(step, 0),
            newmark.displacement_at(step, 1),
            modal.displacement_at(step, 0),
            modal.displacement_at(step, 1)
        );
    }
    // The residual is the truncation difference between the exact
    // piecewise-linear modal integration and the Newmark average
    // acceleration operator at Δt = 5e-4 (both converge to the same
    // continuous solution; the discrete operators differ at O((ωΔt)²) —
    // measured 3.5e-8 here, far tighter than the M16.08 roadmap band of
    // 1e-4).
    assert!(rel < 1e-7, "modal vs Newmark relative error {rel}");
    // Reaction columns exist and agree to the same tolerance.
    let mut worst_reaction = 0.0_f64;
    for step in 0..=n_steps {
        worst_reaction =
            worst_reaction.max((newmark.reaction_at(step, 0) - modal.reaction_at(step, 0)).abs());
    }
    println!("modal vs Newmark reactions: worst = {worst_reaction:.3e}");
    assert!(worst_reaction < 1e-7);
}
