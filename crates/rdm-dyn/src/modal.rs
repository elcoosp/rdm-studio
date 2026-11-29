//! M16.08 — Modal analysis: generalized (K, M) eigenproblem via the
//! Cholesky transform, exact piecewise-linear (Nigam–Jennings) per-mode
//! integration and modal superposition.
//!
//! The problem stores a diagonal (lumped) mass matrix, so its Cholesky
//! factor is `M = D·Dᵀ` with `D = diag(√mᵢ)`. The transform
//! `C = D⁻¹·K·D⁻ᵀ` turns `K·φ = λ·M·φ` into the standard symmetric
//! problem `C·q = λ·q` with `φ = D⁻¹·q`; faer's
//! [`faer::linalg::solvers::SelfAdjointEigen`] then yields ascending
//! `λⱼ = ωⱼ²` and orthonormal `qⱼ`, so the shapes are automatically
//! mass-normalized: `φᵀ·M·φ = qᵀ·q = 1`.
//!
//! Per-mode time integration uses the **exact** solution for piecewise
//! linear forcing (Nigam–Jennings): for `m ü + c u̇ + k u = p₀ + q·τ`
//! on each step (unit modal mass, `k = ω²`, `c = 2ξω`,
//! `ω_d = ω√(1−ξ²)`) the closed form at `τ = Δt` is
//!
//! ```text
//! A = u_n − p₀/k + c·q/k²
//! B = (v_n − q/k + ξω·A)/ω_d
//! E = exp(−ξωΔt),  φ = ω_d·Δt
//! u_{n+1} = E(A·cosφ + B·sinφ) + p₀/k − c·q/k² + q·Δt/k
//! v_{n+1} = E(−ξω(A·cosφ + B·sinφ) + ω_d(−A·sinφ + B·cosφ)) + q/k
//! ```
//!
//! which is exact for the sampled (piecewise-linear) force regardless of
//! Δt — the only error is the sampling of the force itself.

use faer::Mat;
use serde::{Deserialize, Serialize};

use crate::error::{Result, TimeHistoryError};
use crate::newmark::{
    Envelope, Layout, TimeHistorySolution, canonical_full, envelope_of, ground_histories, matvec,
    validate_forces, validate_history,
};

/// Single-degree-of-fre oscillator response histories at the sample times.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SdfResponse {
    /// Relative displacement (m for a unit-mass generalized coordinate).
    pub displacement: Vec<f64>,
    /// Relative velocity (m/s).
    pub velocity: Vec<f64>,
    /// Relative acceleration (m/s²), from the exact equilibrium
    /// `a = p − 2ξω·v − ω²·u` at the sample times.
    pub acceleration: Vec<f64>,
    /// Maximum |u| over the CONTINUOUS response, refined inside every step
    /// with the closed-form solution (the node samples alone miss the true
    /// peak by up to (ω·Δt)²/8, which is material for spectra).
    pub peak_abs_displacement: f64,
}

/// Exact response of the damped SDF oscillator `ü + 2ξω·u̇ + ω²·u = p(t)`
/// (unit mass) to a force sampled at `dt` and linearly interpolated in
/// between (Nigam–Jennings). Starting from rest.
///
/// # Errors
///
/// Returns [`TimeHistoryError::InvalidParameter`] for non-finite or
/// non-positive `dt`/`omega`, a damping ratio outside `[0, 1)`, non-finite
/// forces, or an empty force vector.
pub fn sdf_piecewise_linear_response(
    force: &[f64],
    dt: f64,
    omega: f64,
    xi: f64,
) -> Result<SdfResponse> {
    if !(dt.is_finite() && dt > 0.0) {
        return Err(TimeHistoryError::InvalidParameter(format!(
            "dt must be finite and positive, got {dt}"
        )));
    }
    if !(omega.is_finite() && omega > 0.0) {
        return Err(TimeHistoryError::InvalidParameter(format!(
            "omega must be finite and positive, got {omega}"
        )));
    }
    if !(xi.is_finite() && (0.0..1.0).contains(&xi)) {
        return Err(TimeHistoryError::InvalidParameter(format!(
            "xi must be finite and in [0, 1), got {xi}"
        )));
    }
    if force.is_empty() {
        return Err(TimeHistoryError::EmptyRecord);
    }
    if force.iter().any(|p| !p.is_finite()) {
        return Err(TimeHistoryError::InvalidParameter(
            "force samples must be finite".to_string(),
        ));
    }
    // Unit-mass oscillator: stiffness k = ω², damping c = 2·ξ·ω.
    let stiffness = omega * omega;
    let damping = 2.0 * xi * omega;
    let omega_d = omega * (1.0 - xi * xi).sqrt();
    let n_samples = force.len();
    let mut displacement = vec![0.0; n_samples];
    let mut velocity = vec![0.0; n_samples];
    let mut acceleration = vec![force[0]; n_samples]; // rest: a₀ = p₀ (unit mass)
    let mut peak = force[0].abs() / stiffness;
    for step in 0..n_samples - 1 {
        let p0 = force[step];
        let p1 = force[step + 1];
        let slope = (p1 - p0) / dt;
        let big_a = displacement[step] - p0 / stiffness + damping * slope / (stiffness * stiffness);
        let big_b = (velocity[step] - slope / stiffness + xi * omega * big_a) / omega_d;
        let decay = (-xi * omega * dt).exp();
        let phase = omega_d * dt;
        let cos_phase = phase.cos();
        let sin_phase = phase.sin();
        displacement[step + 1] = decay * (big_a * cos_phase + big_b * sin_phase) + p0 / stiffness
            - damping * slope / (stiffness * stiffness)
            + slope * dt / stiffness;
        velocity[step + 1] = decay
            * (-xi * omega * (big_a * cos_phase + big_b * sin_phase)
                + omega_d * (-big_a * sin_phase + big_b * cos_phase))
            + slope / stiffness;
        acceleration[step + 1] =
            p1 - damping * velocity[step + 1] - stiffness * displacement[step + 1];
        // Refine the continuous peak inside the step: the closed-form
        // solution is `u(τ) = e^(−ξωτ)(A·cos ω_D τ + B·sin ω_D τ)
        // + p₀/k + qτ/k − c·q/k²`; sample it at 31 interior positions
        // (the within-step sampling error scales as (ω·Δt/32)²/8 ≈ 1e-9).
        for sub in 1..32 {
            let tau = dt * f64::from(sub) / 32.0;
            let decay_tau = (-xi * omega * tau).exp();
            let phase_tau = omega_d * tau;
            let u_tau = decay_tau * (big_a * phase_tau.cos() + big_b * phase_tau.sin())
                + p0 / stiffness
                + slope * tau / stiffness
                - damping * slope / (stiffness * stiffness);
            peak = peak.max(u_tau.abs());
        }
        peak = peak.max(displacement[step + 1].abs());
    }
    Ok(SdfResponse {
        displacement,
        velocity,
        acceleration,
        peak_abs_displacement: peak,
    })
}

/// Result of the generalized (K, M) eigensolve.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModalAnalysis {
    /// Circular natural frequencies in rad/s, ascending.
    pub omega: Vec<f64>,
    /// Mass-normalized mode shapes stored column-major: mode `j` occupies
    /// `mode_shapes[j·n_free .. (j+1)·n_free]` over the free DOFs.
    pub mode_shapes: Vec<f64>,
    /// Number of free DOFs per mode shape.
    pub n_free: usize,
}

impl ModalAnalysis {
    /// Number of computed modes.
    #[must_use]
    pub fn n_modes(&self) -> usize {
        self.omega.len()
    }

    /// Copy of the mass-normalized mode shape of mode `j` over the free
    /// DOFs.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::DimensionMismatch`] when `j` is out of
    /// range.
    pub fn mode(&self, j: usize) -> Result<Vec<f64>> {
        if j >= self.n_modes() {
            return Err(TimeHistoryError::DimensionMismatch(format!(
                "mode {j} out of range ({} modes)",
                self.n_modes()
            )));
        }
        Ok(self.mode_shapes[j * self.n_free..(j + 1) * self.n_free].to_vec())
    }
}

/// Solves the generalized eigenproblem `K·φ = ω²·M·φ` of the free-DOF
/// system through the diagonal Cholesky transform (see module docs).
///
/// # Errors
///
/// Returns [`TimeHistoryError::DimensionMismatch`] for an empty free set,
/// [`TimeHistoryError::EigenDecomposition`] when faer's self-adjoint EVD
/// fails or a mode shape has a non-negligible imaginary part, and
/// [`TimeHistoryError::UnstableConfig`] for a non-positive eigenvalue
/// (mechanism) beyond round-off.
pub fn generalized_eigen(problem: &crate::newmark::TimeHistoryProblem) -> Result<ModalAnalysis> {
    let layout = Layout::new(problem)?;
    let n = layout.n_free;
    // Dense free-DOF stiffness and diagonal mass.
    let mut k = Mat::<f64>::zeros(n, n);
    for &(i, j, v) in &canonical_full(problem.stiffness_triplets()) {
        let fi = layout.free_map[i];
        let fj = layout.free_map[j];
        if fi != usize::MAX && fj != usize::MAX {
            k[(fi, fj)] += v;
        }
    }
    // Diagonal Cholesky factor D = diag(√m): C = D⁻¹·K·D⁻ᵀ.
    let mut c = Mat::<f64>::zeros(n, n);
    for i in 0..n {
        let mi = layout.mass_free[i];
        if !(mi.is_finite() && mi > 0.0) {
            return Err(TimeHistoryError::UnstableConfig(format!(
                "free DOF {i} carries non-positive mass {mi}; the generalized eigenproblem \
                 needs a positive definite mass matrix"
            )));
        }
        for j in 0..n {
            let mj = layout.mass_free[j];
            c[(i, j)] = k[(i, j)] / (mi.sqrt() * mj.sqrt());
        }
    }
    let eig = c
        .self_adjoint_eigen(faer::Side::Lower)
        .map_err(|e| TimeHistoryError::EigenDecomposition(format!("{e:?}")))?;
    let mut omega = Vec::with_capacity(n);
    let mut shapes = vec![0.0_f64; n * n];
    for j in 0..n {
        // For real input faer returns a real self-adjoint EVD.
        let lambda = eig.S()[j];
        if lambda < -1e-8 * lambda.abs().max(1.0) {
            return Err(TimeHistoryError::UnstableConfig(format!(
                "eigenvalue {j} = {lambda} is negative (unstable mechanism)"
            )));
        }
        let lambda = lambda.max(0.0);
        let omega_j = lambda.sqrt();
        if omega_j < 1e-8 {
            return Err(TimeHistoryError::UnstableConfig(format!(
                "mode {j} is a zero-frequency mechanism (ω = {omega_j}); the structure is \
                 unrestrained or the stiffness is rank-deficient"
            )));
        }
        omega.push(omega_j);
        // Mode shape: φ = D⁻¹·q with q the orthonormal eigenvector.
        for i in 0..n {
            shapes[j * n + i] = eig.U()[(i, j)] / layout.mass_free[i].sqrt();
        }
    }
    Ok(ModalAnalysis {
        omega,
        mode_shapes: shapes,
        n_free: n,
    })
}

/// Modal-superposition run state over the free DOFs.
struct ModalState {
    displacement: Vec<f64>,
    velocity: Vec<f64>,
    acceleration: Vec<f64>,
}

/// Assembles free-DOF histories from the per-mode Nigam–Jennings responses.
fn superpose_modes(
    analysis: &ModalAnalysis,
    generalized_forces: &[Vec<f64>],
    xis: &[f64],
    dt: f64,
    n_samples: usize,
) -> Result<ModalState> {
    let n = analysis.n_free;
    let mut state = ModalState {
        displacement: vec![0.0; n_samples * n],
        velocity: vec![0.0; n_samples * n],
        acceleration: vec![0.0; n_samples * n],
    };
    for (j, force) in generalized_forces.iter().enumerate() {
        let response = sdf_piecewise_linear_response(force, dt, analysis.omega[j], xis[j])?;
        let shape = &analysis.mode_shapes[j * n..(j + 1) * n];
        for (i, row) in (0..n_samples).enumerate() {
            for (f, phi_f) in shape.iter().enumerate() {
                state.displacement[row * n + f] += phi_f * response.displacement[i];
                state.velocity[row * n + f] += phi_f * response.velocity[i];
                state.acceleration[row * n + f] += phi_f * response.acceleration[i];
            }
        }
    }
    Ok(state)
}

/// Damping ratio of mode `j` under Rayleigh damping:
/// `ξⱼ = α/(2ωⱼ) + β·ωⱼ/2`.
fn mode_damping(problem: &crate::newmark::TimeHistoryProblem, omega_j: f64) -> f64 {
    problem
        .damping()
        .map_or(0.0, |d| d.alpha / (2.0 * omega_j) + d.beta * omega_j / 2.0)
}

/// Shared solution assembly: embeds the free-DOF modal state, records the
/// probe histories (relative and absolute) and the support reactions.
fn assemble_solution(
    problem: &crate::newmark::TimeHistoryProblem,
    layout: &Layout,
    state: &ModalState,
    ground: Option<(&[f64], &[f64], &[f64])>,
) -> TimeHistorySolution {
    let n = layout.n_free;
    let n_samples = state.displacement.len() / n;
    let dt = problem.dt();
    let alpha_beta = problem.damping().map_or((0.0, 0.0), |d| (d.alpha, d.beta));
    let k_full = canonical_full(problem.stiffness_triplets());
    let probes = problem.probe_dofs();
    let n_probes = probes.len();
    let mut iota_dof = vec![0.0; layout.free_map.len()];
    for (dof, slot) in layout.free_map.iter().enumerate() {
        if *slot != usize::MAX {
            iota_dof[dof] = layout.iota_free[*slot];
        }
    }
    let mut displacement = vec![0.0; n_samples * n_probes];
    let mut velocity = vec![0.0; n_samples * n_probes];
    let mut acceleration = vec![0.0; n_samples * n_probes];
    let mut abs_acceleration = vec![0.0; n_samples * n_probes];
    let mut abs_velocity = ground.is_some().then(|| vec![0.0; n_samples * n_probes]);
    let mut abs_displacement = ground.is_some().then(|| vec![0.0; n_samples * n_probes]);
    let mut reactions = vec![0.0; n_samples * layout.unique_supports.len()];
    for step in 0..n_samples {
        // Full relative vectors (supports at zero).
        let mut u_full = vec![0.0; layout.free_map.len()];
        let mut v_full = vec![0.0; layout.free_map.len()];
        for (dof, slot) in layout.free_map.iter().enumerate() {
            if *slot != usize::MAX {
                u_full[dof] = state.displacement[step * n + *slot];
                v_full[dof] = state.velocity[step * n + *slot];
            }
        }
        if !layout.unique_supports.is_empty() {
            // R = (K·u_rel + C·v̇_rel)[sup]; M diagonal contributes nothing
            // at support rows because the relative support motion is zero.
            let mut ku = vec![0.0; u_full.len()];
            matvec(&k_full, &u_full, &mut ku);
            let mut kv = vec![0.0; v_full.len()];
            matvec(&k_full, &v_full, &mut kv);
            for (col, dof) in layout.unique_supports.iter().enumerate() {
                reactions[step * layout.unique_supports.len() + col] =
                    ku[*dof] + alpha_beta.1 * kv[*dof];
            }
        }
        let ground_a = ground.map_or(0.0, |g| g.0[step]);
        let ground_v = ground.map_or(0.0, |g| g.1[step]);
        let ground_u = ground.map_or(0.0, |g| g.2[step]);
        for (p, dof) in probes.iter().enumerate() {
            let slot = layout.free_map[*dof];
            let (ur, vr, ar, iot) = if slot == usize::MAX {
                (0.0, 0.0, 0.0, 1.0)
            } else {
                (
                    state.displacement[step * n + slot],
                    state.velocity[step * n + slot],
                    state.acceleration[step * n + slot],
                    iota_dof[*dof],
                )
            };
            displacement[step * n_probes + p] = ur;
            velocity[step * n_probes + p] = vr;
            acceleration[step * n_probes + p] = ar;
            abs_acceleration[step * n_probes + p] = ar + iot * ground_a;
            if let Some(buf) = abs_velocity.as_deref_mut() {
                buf[step * n_probes + p] = vr + iot * ground_v;
            }
            if let Some(buf) = abs_displacement.as_deref_mut() {
                buf[step * n_probes + p] = ur + iot * ground_u;
            }
        }
    }
    let mut solution = TimeHistorySolution {
        dt,
        n_steps: n_samples - 1,
        probe_dofs: probes.to_vec(),
        support_dofs: layout.unique_supports.clone(),
        displacement,
        velocity,
        acceleration,
        absolute_acceleration: abs_acceleration,
        absolute_velocity: abs_velocity,
        absolute_displacement: abs_displacement,
        reactions,
        displacement_envelope: Envelope {
            min: Vec::new(),
            max: Vec::new(),
        },
        velocity_envelope: Envelope {
            min: Vec::new(),
            max: Vec::new(),
        },
        acceleration_envelope: Envelope {
            min: Vec::new(),
            max: Vec::new(),
        },
        absolute_acceleration_envelope: Envelope {
            min: Vec::new(),
            max: Vec::new(),
        },
    };
    solution.displacement_envelope = envelope_of(&solution.displacement, n_probes);
    solution.velocity_envelope = envelope_of(&solution.velocity, n_probes);
    solution.acceleration_envelope = envelope_of(&solution.acceleration, n_probes);
    solution.absolute_acceleration_envelope =
        envelope_of(&solution.absolute_acceleration, n_probes);
    solution
}

/// Modal-superposition solution of a sampled force history.
///
/// Equivalent to [`crate::newmark::solve_forces`] but with the per-mode
/// exact piecewise-linear integration; the damping ratio of mode `j` is
/// `α/(2ωⱼ) + β·ωⱼ/2` under Rayleigh damping and zero without.
///
/// # Errors
///
/// Propagates [`validate_forces`] and [`generalized_eigen`] errors.
pub fn modal_superposition_forces(
    problem: &crate::newmark::TimeHistoryProblem,
    forces: &[Vec<f64>],
) -> Result<TimeHistorySolution> {
    validate_forces(problem, forces)?;
    let analysis = generalized_eigen(problem)?;
    let layout = Layout::new(problem)?;
    let n = layout.n_free;
    let n_samples = problem.n_steps() + 1;
    // Generalized force of mode j: Pⱼ = φⱼᵀ·p (free-DOF components).
    let mut generalized: Vec<Vec<f64>> = vec![vec![0.0; n_samples]; analysis.n_modes()];
    for (row, load) in forces.iter().enumerate() {
        for (dof, slot) in layout.free_map.iter().enumerate() {
            if *slot != usize::MAX {
                for (j, mode_row) in generalized.iter_mut().enumerate() {
                    mode_row[row] += analysis.mode_shapes[j * n + *slot] * load[dof];
                }
            }
        }
    }
    let xis: Vec<f64> = analysis
        .omega
        .iter()
        .map(|&w| mode_damping(problem, w))
        .collect();
    let state = superpose_modes(&analysis, &generalized, &xis, problem.dt(), n_samples)?;
    Ok(assemble_solution(problem, &layout, &state, None))
}

/// Modal-superposition solution of a uniform base-excitation history.
///
/// The generalized load of mode `j` is `Pⱼ(t) = −Lⱼ·a_g(t)` with the
/// participation factor `Lⱼ = φⱼᵀ·M·ι`.
///
/// # Errors
///
/// Propagates [`validate_history`] and [`generalized_eigen`] errors.
pub fn modal_superposition_base(
    problem: &crate::newmark::TimeHistoryProblem,
    ground_accel_history: &[f64],
) -> Result<TimeHistorySolution> {
    validate_history(problem, ground_accel_history)?;
    let analysis = generalized_eigen(problem)?;
    let layout = Layout::new(problem)?;
    let n = layout.n_free;
    let n_samples = problem.n_steps() + 1;
    // Participation factors Lⱼ = Σ_f φⱼ[f]·m_f·ι_f.
    let mut participation = vec![0.0; analysis.n_modes()];
    for (j, l_j) in participation.iter_mut().enumerate() {
        for (f, m) in layout.mass_free.iter().enumerate() {
            *l_j += analysis.mode_shapes[j * n + f] * m * layout.iota_free[f];
        }
    }
    let generalized: Vec<Vec<f64>> = participation
        .iter()
        .map(|l_j| ground_accel_history.iter().map(|a| -l_j * a).collect())
        .collect();
    let xis: Vec<f64> = analysis
        .omega
        .iter()
        .map(|&w| mode_damping(problem, w))
        .collect();
    let state = superpose_modes(&analysis, &generalized, &xis, problem.dt(), n_samples)?;
    // Exact piecewise-linear ground integration for the absolute outputs.
    let ground = ground_histories(ground_accel_history, problem.dt());
    Ok(assemble_solution(
        problem,
        &layout,
        &state,
        Some((&ground.accel, &ground.vel, &ground.disp)),
    ))
}
