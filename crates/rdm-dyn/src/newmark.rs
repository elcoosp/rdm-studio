//! M16.03–M16.06 — Direct time integration with the Newmark family of
//! schemes.
//!
//! The implementation uses the classical Newmark equations
//!
//! ```text
//! u_{n+1} = u_n + Δt·v_n + Δt²[(½ − β)a_n + β·a_{n+1}]
//! v_{n+1} = v_n + Δt[(1 − γ)a_n + γ·a_{n+1}]
//! ```
//!
//! with the effective operator factored **once** per solve:
//!
//! ```text
//! K̂ = K + γ/(βΔt)·C + 1/(βΔt²)·M ,   C = α·M + β·K (Rayleigh, optional)
//! ```
//!
//! solved with the sparse `LLᵀ` factorization of
//! `faer::sparse::linalg::solvers::Llt` (`K̂` is symmetric positive definite
//! for positive-definite `K`, a non-negative diagonal `M` with positive
//! entries on the free DOFs, and a stable configuration). Support DOFs are
//! condensed out (their relative motion is zero), which is the standard
//! relative formulation for support excitation: `p_eff = −M·ι·a_g` acts on
//! the free DOFs and support reactions are the internal restoring forces
//! `R = (K·u_rel + C·v̇_rel)` evaluated at the support rows (the diagonal
//! mass contributes nothing there because the relative support motion is
//! zero).

use faer::Mat;
use faer::linalg::solvers::Solve;
use faer::sparse::linalg::LltError;
use faer::sparse::linalg::solvers::{Llt as SparseLlt, SymbolicLlt};
use faer::sparse::{SparseColMat, Triplet as FaerTriplet};
use serde::{Deserialize, Serialize};

use crate::damping::RayleighDamping;
use crate::error::{Result, TimeHistoryError};
use crate::mass::StiffnessTriplet;

/// Sentinel in the global→free DOF map for condensed (support) DOFs.
const NOT_FREE: usize = usize::MAX;

/// Newmark integration parameters.
///
/// The default is the unconditionally stable average-acceleration scheme
/// (`β = 1/4`, `γ = 1/2`). Valid configurations satisfy `γ ≥ 1/2` (no
/// numerical damping requires `γ = 1/2`) and `β ≥ γ/2`; that wedge is
/// unconditionally stable for linear systems.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct NewmarkConfig {
    /// β parameter (acceleration shape).
    pub beta: f64,
    /// γ parameter (velocity shape).
    pub gamma: f64,
}

impl Default for NewmarkConfig {
    /// Average acceleration: `β = 1/4`, `γ = 1/2`.
    fn default() -> Self {
        Self {
            beta: 0.25,
            gamma: 0.5,
        }
    }
}

impl NewmarkConfig {
    /// Validates the stability wedge.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::UnstableConfig`] when `gamma < 1/2`,
    /// `beta < gamma/2`, or either parameter is not finite.
    pub fn validate(&self) -> Result<()> {
        for (value, name) in [(self.beta, "beta"), (self.gamma, "gamma")] {
            if !value.is_finite() {
                return Err(TimeHistoryError::UnstableConfig(format!(
                    "Newmark {name} must be finite, got {value}"
                )));
            }
        }
        if self.gamma < 0.5 {
            return Err(TimeHistoryError::UnstableConfig(format!(
                "Newmark gamma must satisfy γ ≥ 1/2, got {}",
                self.gamma
            )));
        }
        if self.beta < self.gamma / 2.0 {
            return Err(TimeHistoryError::UnstableConfig(format!(
                "Newmark beta must satisfy β ≥ γ/2 ({}), got {}",
                self.gamma / 2.0,
                self.beta
            )));
        }
        Ok(())
    }
}

/// Initial conditions over the free DOFs (empty vectors mean "at rest").
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InitialState {
    /// Initial displacement at the free DOFs (m), or empty for rest.
    pub displacement: Vec<f64>,
    /// Initial velocity at the free DOFs (m/s), or empty for rest.
    pub velocity: Vec<f64>,
}

/// Linear time-history problem: sparse stiffness triplets, diagonal mass,
/// optional Rayleigh damping, Newmark configuration, step count, and
/// probe/support DOF lists with the base-excitation direction.
///
/// The struct is fully serializable for the WASM boundary; the sparse
/// matrices and the `LLᵀ` factorization of the effective operator are
/// assembled and factored once inside each `solve_*` call.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeHistoryProblem {
    ndof: usize,
    stiffness: Vec<StiffnessTriplet>,
    mass_diag: Vec<f64>,
    damping: Option<RayleighDamping>,
    newmark: NewmarkConfig,
    n_steps: usize,
    dt: f64,
    probe_dofs: Vec<usize>,
    support_dofs: Vec<usize>,
    incidence: Option<Vec<f64>>,
}

impl TimeHistoryProblem {
    /// Starts a problem builder over `ndof` DOFs.
    #[must_use]
    pub fn builder(ndof: usize) -> TimeHistoryProblemBuilder {
        TimeHistoryProblemBuilder::new(ndof)
    }

    /// Number of DOFs of the full model (free + support).
    #[must_use]
    pub fn ndof(&self) -> usize {
        self.ndof
    }

    /// Number of integration steps; force/ground histories have
    /// `n_steps + 1` rows (one per time node `t_i = i·Δt`).
    #[must_use]
    pub fn n_steps(&self) -> usize {
        self.n_steps
    }

    /// Time step in s.
    #[must_use]
    pub fn dt(&self) -> f64 {
        self.dt
    }

    /// Stiffness triplets (N/m).
    #[must_use]
    pub fn stiffness_triplets(&self) -> &[StiffnessTriplet] {
        &self.stiffness
    }

    /// Diagonal mass vector (kg).
    #[must_use]
    pub fn mass_diagonal(&self) -> &[f64] {
        &self.mass_diag
    }

    /// Rayleigh damping, when configured.
    #[must_use]
    pub fn damping(&self) -> Option<RayleighDamping> {
        self.damping
    }

    /// Newmark configuration.
    #[must_use]
    pub fn newmark_config(&self) -> NewmarkConfig {
        self.newmark
    }

    /// Probe DOFs recorded in the solution (global indices).
    #[must_use]
    pub fn probe_dofs(&self) -> &[usize] {
        &self.probe_dofs
    }

    /// Support DOFs condensed out of the relative formulation (global
    /// indices).
    #[must_use]
    pub fn support_dofs(&self) -> &[usize] {
        &self.support_dofs
    }

    /// Base-excitation direction vector over the free DOFs, when
    /// configured; defaults to all ones.
    #[must_use]
    pub fn incidence(&self) -> Option<&[f64]> {
        self.incidence.as_deref()
    }
}

/// Builder for [`TimeHistoryProblem`]; validation happens in
/// [`TimeHistoryProblemBuilder::build`].
#[derive(Debug, Clone)]
pub struct TimeHistoryProblemBuilder {
    ndof: usize,
    stiffness: Vec<StiffnessTriplet>,
    mass_diag: Option<Vec<f64>>,
    damping: Option<RayleighDamping>,
    newmark: NewmarkConfig,
    n_steps: usize,
    dt: f64,
    probe_dofs: Vec<usize>,
    support_dofs: Vec<usize>,
    incidence: Option<Vec<f64>>,
}

impl TimeHistoryProblemBuilder {
    /// Creates a builder over `ndof` DOFs.
    #[must_use]
    pub fn new(ndof: usize) -> Self {
        Self {
            ndof,
            stiffness: Vec::new(),
            mass_diag: None,
            damping: None,
            newmark: NewmarkConfig::default(),
            n_steps: 0,
            dt: 0.0,
            probe_dofs: Vec::new(),
            support_dofs: Vec::new(),
            incidence: None,
        }
    }

    /// Sets the stiffness triplets (N/m).
    #[must_use]
    pub fn stiffness_triplets(mut self, triplets: &[StiffnessTriplet]) -> Self {
        self.stiffness = triplets.to_vec();
        self
    }

    /// Sets the diagonal mass vector (kg).
    #[must_use]
    pub fn mass_diagonal(mut self, diag: &[f64]) -> Self {
        self.mass_diag = Some(diag.to_vec());
        self
    }

    /// Sets Rayleigh damping `C = αM + βK`.
    #[must_use]
    pub fn rayleigh_damping(mut self, damping: RayleighDamping) -> Self {
        self.damping = Some(damping);
        self
    }

    /// Sets the Newmark parameters.
    #[must_use]
    pub fn newmark_config(mut self, config: NewmarkConfig) -> Self {
        self.newmark = config;
        self
    }

    /// Sets the number of steps and the time step (s).
    #[must_use]
    pub fn steps(mut self, n_steps: usize, dt: f64) -> Self {
        self.n_steps = n_steps;
        self.dt = dt;
        self
    }

    /// Sets the probe DOFs (global indices, recorded in the solution).
    #[must_use]
    pub fn probe_dofs(mut self, dofs: &[usize]) -> Self {
        self.probe_dofs = dofs.to_vec();
        self
    }

    /// Sets the support DOFs (global indices, condensed and reported as
    /// reactions).
    #[must_use]
    pub fn support_dofs(mut self, dofs: &[usize]) -> Self {
        self.support_dofs = dofs.to_vec();
        self
    }

    /// Sets the base-excitation direction over the free DOFs
    /// (`p_eff = −M·ι·a_g`); defaults to all ones.
    #[must_use]
    pub fn incidence(mut self, incidence: &[f64]) -> Self {
        self.incidence = Some(incidence.to_vec());
        self
    }

    /// Validates and builds the problem.
    ///
    /// # Errors
    ///
    /// Returns [`TimeHistoryError::DimensionMismatch`] for index/length
    /// violations, [`TimeHistoryError::InvalidParameter`] for a
    /// non-positive time step, a negative/non-finite mass or a bad
    /// incidence vector, and propagates [`NewmarkConfig::validate`] and
    /// [`RayleighDamping`] errors.
    pub fn build(self) -> Result<TimeHistoryProblem> {
        if self.ndof == 0 {
            return Err(TimeHistoryError::DimensionMismatch(
                "a time-history problem needs at least one DOF".to_string(),
            ));
        }
        for triplet in &self.stiffness {
            if triplet.row >= self.ndof || triplet.col >= self.ndof {
                return Err(TimeHistoryError::DimensionMismatch(format!(
                    "stiffness triplet ({}, {}) outside {} DOFs",
                    triplet.row, triplet.col, self.ndof
                )));
            }
            if !triplet.val.is_finite() {
                return Err(TimeHistoryError::InvalidParameter(
                    "stiffness values must be finite".to_string(),
                ));
            }
        }
        let mass_diag = match self.mass_diag {
            Some(diag) => diag,
            None => vec![0.0; self.ndof],
        };
        if mass_diag.len() != self.ndof {
            return Err(TimeHistoryError::DimensionMismatch(format!(
                "mass vector length {} does not match {} DOFs",
                mass_diag.len(),
                self.ndof
            )));
        }
        for (i, m) in mass_diag.iter().enumerate() {
            if !m.is_finite() || *m < 0.0 {
                return Err(TimeHistoryError::InvalidParameter(format!(
                    "mass at DOF {i} must be finite and non-negative, got {m}"
                )));
            }
        }
        self.newmark.validate()?;
        if let Some(damping) = &self.damping {
            RayleighDamping::new(damping.alpha, damping.beta)?;
        }
        if !(self.dt.is_finite() && self.dt > 0.0) {
            return Err(TimeHistoryError::InvalidParameter(format!(
                "time step must be finite and positive, got {}",
                self.dt
            )));
        }
        for dof in &self.probe_dofs {
            if *dof >= self.ndof {
                return Err(TimeHistoryError::DimensionMismatch(format!(
                    "probe DOF {dof} outside {} DOFs",
                    self.ndof
                )));
            }
        }
        for dof in &self.support_dofs {
            if *dof >= self.ndof {
                return Err(TimeHistoryError::DimensionMismatch(format!(
                    "support DOF {dof} outside {} DOFs",
                    self.ndof
                )));
            }
        }
        let incidence = match self.incidence {
            Some(vec) => {
                if vec.len() != self.ndof {
                    return Err(TimeHistoryError::DimensionMismatch(format!(
                        "incidence vector length {} does not match {} DOFs",
                        vec.len(),
                        self.ndof
                    )));
                }
                if vec.iter().any(|v| !v.is_finite()) {
                    return Err(TimeHistoryError::InvalidParameter(
                        "incidence vector entries must be finite".to_string(),
                    ));
                }
                Some(vec)
            }
            None => None,
        };
        Ok(TimeHistoryProblem {
            ndof: self.ndof,
            stiffness: self.stiffness,
            mass_diag,
            damping: self.damping,
            newmark: self.newmark,
            n_steps: self.n_steps,
            dt: self.dt,
            probe_dofs: self.probe_dofs,
            support_dofs: self.support_dofs,
            incidence,
        })
    }
}

/// Per-DOF min/max envelope pair.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Envelope {
    /// Minimum over all steps.
    pub min: Vec<f64>,
    /// Maximum over all steps.
    pub max: Vec<f64>,
}

/// Solution of a linear time-history analysis.
///
/// Histories are stored flattened, row-major, with one row per time node
/// (`n_steps + 1` rows). Only the probe DOFs are recorded, giving
/// `O(#probes × #steps)` memory.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimeHistorySolution {
    /// Time step (s).
    pub dt: f64,
    /// Number of steps (histories have `n_steps + 1` rows).
    pub n_steps: usize,
    /// Probe DOFs (global indices), one column per probe.
    pub probe_dofs: Vec<usize>,
    /// Support DOFs (global indices), one reaction column per support.
    pub support_dofs: Vec<usize>,
    /// Relative displacement history (m), row-major.
    pub displacement: Vec<f64>,
    /// Relative velocity history (m/s), row-major.
    pub velocity: Vec<f64>,
    /// Relative acceleration history (m/s²), row-major.
    pub acceleration: Vec<f64>,
    /// Absolute acceleration history (m/s²): relative + ground for
    /// base-excitation analyses, identical to `acceleration` for force
    /// analyses.
    pub absolute_acceleration: Vec<f64>,
    /// Absolute velocity history (m/s) for base-excitation analyses; empty
    /// for force analyses.
    pub absolute_velocity: Option<Vec<f64>>,
    /// Absolute displacement history (m) for base-excitation analyses;
    /// empty for force analyses.
    pub absolute_displacement: Option<Vec<f64>>,
    /// Support reactions (N), row-major, one column per support DOF. The
    /// reaction is the internal restoring force `R = (K·u_rel + C·v̇_rel)`
    /// evaluated at the support row, plus any load applied directly at the
    /// support in force analyses. Empty when no supports are declared.
    pub reactions: Vec<f64>,
    /// Displacement envelopes per probe.
    pub displacement_envelope: Envelope,
    /// Velocity envelopes per probe.
    pub velocity_envelope: Envelope,
    /// Relative-acceleration envelopes per probe.
    pub acceleration_envelope: Envelope,
    /// Absolute-acceleration envelopes per probe.
    pub absolute_acceleration_envelope: Envelope,
}

impl TimeHistorySolution {
    /// Number of probe columns.
    #[must_use]
    pub fn n_probes(&self) -> usize {
        self.probe_dofs.len()
    }

    /// Number of support reaction columns.
    #[must_use]
    pub fn n_supports(&self) -> usize {
        self.support_dofs.len()
    }

    /// Time of a step index in s.
    #[must_use]
    pub fn time(&self, step: usize) -> f64 {
        step as f64 * self.dt
    }

    /// Relative displacement at `(step, probe)`.
    #[must_use]
    pub fn displacement_at(&self, step: usize, probe: usize) -> f64 {
        self.displacement[step * self.n_probes() + probe]
    }

    /// Relative velocity at `(step, probe)`.
    #[must_use]
    pub fn velocity_at(&self, step: usize, probe: usize) -> f64 {
        self.velocity[step * self.n_probes() + probe]
    }

    /// Relative acceleration at `(step, probe)`.
    #[must_use]
    pub fn acceleration_at(&self, step: usize, probe: usize) -> f64 {
        self.acceleration[step * self.n_probes() + probe]
    }

    /// Absolute acceleration at `(step, probe)`.
    #[must_use]
    pub fn absolute_acceleration_at(&self, step: usize, probe: usize) -> f64 {
        self.absolute_acceleration[step * self.n_probes() + probe]
    }

    /// Reaction at `(step, support)` in N.
    #[must_use]
    pub fn reaction_at(&self, step: usize, support: usize) -> f64 {
        self.reactions[step * self.n_supports() + support]
    }
}

/// Validates a force history against a problem: one row per time node
/// (`n_steps + 1` rows), each of length `ndof`, all entries finite.
///
/// # Errors
///
/// Returns [`TimeHistoryError::DimensionMismatch`] for row-count/row-width
/// violations and [`TimeHistoryError::InvalidParameter`] for non-finite
/// forces.
pub(crate) fn validate_forces(problem: &TimeHistoryProblem, forces: &[Vec<f64>]) -> Result<()> {
    if forces.len() != problem.n_steps() + 1 {
        return Err(TimeHistoryError::DimensionMismatch(format!(
            "force history must have {} rows (n_steps + 1), got {}",
            problem.n_steps() + 1,
            forces.len()
        )));
    }
    for (i, row) in forces.iter().enumerate() {
        if row.len() != problem.ndof() {
            return Err(TimeHistoryError::DimensionMismatch(format!(
                "force row {i} has length {}, expected {}",
                row.len(),
                problem.ndof()
            )));
        }
        if row.iter().any(|p| !p.is_finite()) {
            return Err(TimeHistoryError::InvalidParameter(format!(
                "force row {i} contains a non-finite value"
            )));
        }
    }
    Ok(())
}

/// Validates a sampled history length (`n_steps + 1` finite samples);
/// shared by the ground-acceleration and modal paths.
///
/// # Errors
///
/// Returns [`TimeHistoryError::DimensionMismatch`] for a length mismatch
/// and [`TimeHistoryError::InvalidParameter`] for non-finite entries.
pub(crate) fn validate_history(problem: &TimeHistoryProblem, samples: &[f64]) -> Result<()> {
    if samples.len() != problem.n_steps() + 1 {
        return Err(TimeHistoryError::DimensionMismatch(format!(
            "history must have {} samples (n_steps + 1), got {}",
            problem.n_steps() + 1,
            samples.len()
        )));
    }
    if samples.iter().any(|a| !a.is_finite()) {
        return Err(TimeHistoryError::InvalidParameter(
            "history contains a non-finite value".to_string(),
        ));
    }
    Ok(())
}

/// DOF layout of the condensed (free/support) formulation.
pub(crate) struct Layout {
    pub(crate) n_free: usize,
    pub(crate) free_map: Vec<usize>,
    pub(crate) unique_supports: Vec<usize>,
    pub(crate) mass_free: Vec<f64>,
    pub(crate) iota_free: Vec<f64>,
}

impl Layout {
    /// Computes the DOF layout without any factorization.
    pub(crate) fn new(problem: &TimeHistoryProblem) -> Result<Self> {
        let ndof = problem.ndof();
        // Unique supports, preserving first-occurrence order for the
        // reaction columns.
        let mut seen = vec![false; ndof];
        let mut unique_supports = Vec::new();
        for dof in problem.support_dofs() {
            if !seen[*dof] {
                seen[*dof] = true;
                unique_supports.push(*dof);
            }
        }
        let mut free_map = vec![NOT_FREE; ndof];
        let mut next = 0;
        for dof in 0..ndof {
            if !seen[dof] {
                free_map[dof] = next;
                next += 1;
            }
        }
        if next == 0 {
            return Err(TimeHistoryError::DimensionMismatch(
                "every DOF is a support; there is nothing to integrate".to_string(),
            ));
        }
        let mass_free: Vec<f64> = (0..ndof)
            .filter(|dof| free_map[*dof] != NOT_FREE)
            .map(|dof| problem.mass_diagonal()[dof])
            .collect();
        for (i, m) in mass_free.iter().enumerate() {
            if *m <= 0.0 {
                return Err(TimeHistoryError::UnstableConfig(format!(
                    "free DOF {i} carries zero mass; direct integration requires a positive \
                     lumped mass on every free DOF"
                )));
            }
        }
        let iota_free: Vec<f64> = match problem.incidence() {
            Some(vec) => (0..ndof)
                .filter(|dof| free_map[*dof] != NOT_FREE)
                .map(|dof| vec[dof])
                .collect(),
            None => vec![1.0; next],
        };
        Ok(Self {
            n_free: next,
            free_map,
            unique_supports,
            mass_free,
            iota_free,
        })
    }

    /// Embeds a free-DOF vector into a full vector (supports stay zero).
    fn embed(&self, free: &[f64]) -> Vec<f64> {
        let mut full = vec![0.0; self.free_map.len()];
        for (dof, slot) in self.free_map.iter().enumerate() {
            if *slot != NOT_FREE {
                full[dof] = free[*slot];
            }
        }
        full
    }
}

/// Assembled condensed system with the `K̂` factorization.
struct Assembled {
    layout: Layout,
    k_full: Vec<(usize, usize, f64)>,
    alpha: f64,
    beta: f64,
    khat: SparseLlt<usize, f64>,
    c_m: f64,
    c_v: f64,
    c_a: f64,
    /// Damping right-hand-side coefficients: the known-history part of the
    /// damping force enters the load as `-C·s_n` with
    /// `s_n = s_coef_u·u_n + s_coef_v·v_n + s_coef_a·a_n` (Chopra Eq. for
    /// the Newmark method with `C = αM + βK`).
    s_coef_u: f64,
    s_coef_v: f64,
    s_coef_a: f64,
}

/// Sums duplicate triplets per matrix position and mirrors off-diagonals.
///
/// Duplicate contributions at the *same* `(i, j)` position are summed
/// (standard FE assembly semantics). Entries at `(i, j)` and `(j, i)` are
/// kept as separate matrix positions; a one-sided off-diagonal entry
/// (lower/upper triangle only) is mirrored to the other orientation so
/// mat-vec products always see the full symmetric matrix.
pub(crate) fn canonical_full(triplets: &[StiffnessTriplet]) -> Vec<(usize, usize, f64)> {
    let mut map: std::collections::HashMap<(usize, usize), f64> = std::collections::HashMap::new();
    for t in triplets {
        *map.entry((t.row, t.col)).or_insert(0.0) += t.val;
    }
    let mut out = Vec::with_capacity(map.len() * 2);
    for (&(i, j), &v) in &map {
        out.push((i, j, v));
        if i != j && !map.contains_key(&(j, i)) {
            out.push((j, i, v));
        }
    }
    out
}

/// Dense column matrix of `values` for `faer` solves.
fn column(values: &[f64]) -> Mat<f64> {
    Mat::from_fn(values.len(), 1, |i, _| values[i])
}

/// Sparse `LLᵀ` factorization of a matrix given as full-pattern
/// `(row, col, val)` pairs.
fn factor_llt(n: usize, entries: &[(usize, usize, f64)]) -> Result<SparseLlt<usize, f64>> {
    let faer_entries: Vec<FaerTriplet<usize, usize, f64>> = entries
        .iter()
        .map(|&(r, c, v)| FaerTriplet::new(r, c, v))
        .collect();
    let mat = SparseColMat::<usize, f64>::try_new_from_triplets(n, n, &faer_entries)
        .map_err(|e| TimeHistoryError::Assembly(format!("{e:?}")))?;
    let symbolic = SymbolicLlt::try_new(mat.symbolic(), faer::Side::Lower)
        .map_err(|e| TimeHistoryError::Assembly(format!("{e:?}")))?;
    SparseLlt::try_new_with_symbolic(symbolic, mat.as_ref(), faer::Side::Lower).map_err(|e| {
        // LLᵀ fails numerically exactly when the operator is not positive
        // definite (singular or indefinite).
        match e {
            LltError::Numeric(_) => TimeHistoryError::SingularEffectiveMatrix,
            LltError::Generic(err) => TimeHistoryError::Factorization(format!("{err:?}")),
        }
    })
}

/// y = A·x for a triplet list expanded to the full symmetric pattern.
pub(crate) fn matvec(entries: &[(usize, usize, f64)], x: &[f64], y: &mut [f64]) {
    y.fill(0.0);
    for &(i, j, v) in entries {
        y[i] += v * x[j];
    }
}

impl Assembled {
    /// Assembles the condensed system and factors `K̂` once.
    fn new(problem: &TimeHistoryProblem, layout: Layout) -> Result<Self> {
        let config = problem.newmark_config();
        config.validate()?;
        let (alpha, beta) = problem.damping().map_or((0.0, 0.0), |d| (d.alpha, d.beta));
        let dt = problem.dt();
        // Newmark operator coefficients.
        let c_m = 1.0 / (config.beta * dt * dt);
        let c_v = 1.0 / (config.beta * dt);
        let c_a = 1.0 / (2.0 * config.beta) - 1.0;
        let c_c = config.gamma / (config.beta * dt);
        // RHS damping coefficients (the `u_n` term of the damping bracket
        // pairs with the `+c_c·C` block added to K̂ on the operator side).
        let s_coef_u = -c_c;
        let s_coef_v = 1.0 - config.gamma / config.beta;
        // Gavin CEE 541 Eq. (25)/(38): in the "-C·s_n" load form the a_n
        // history coefficient is +Δt(1 − γ/(2β)), not Δt(γ/(2β) − 1).
        let s_coef_a = dt * (1.0 - config.gamma / (2.0 * config.beta));
        let khat_coef_k = 1.0 + c_c * beta;
        let khat_coef_m = c_c * alpha + c_m;
        // Effective operator on the free DOFs.
        let k_full = canonical_full(problem.stiffness_triplets());
        let mut khat_map: std::collections::HashMap<(usize, usize), f64> =
            std::collections::HashMap::new();
        let mut khat_positions: std::collections::HashSet<(usize, usize)> =
            std::collections::HashSet::new();
        for &(i, j, v) in &k_full {
            let fi = layout.free_map[i];
            let fj = layout.free_map[j];
            if fi != NOT_FREE && fj != NOT_FREE {
                *khat_map.entry((fi, fj)).or_insert(0.0) += v * khat_coef_k;
                khat_positions.insert((fi, fj));
            }
        }
        // Mirror one-sided off-diagonals of the condensed operator.
        let mirrored: Vec<(usize, usize, f64)> = khat_map
            .iter()
            .filter(|((i, j), _)| i != j && !khat_positions.contains(&(*j, *i)))
            .map(|((i, j), v)| (*j, *i, *v))
            .collect();
        for (i, j, v) in mirrored {
            khat_map.insert((i, j), v);
        }
        for (fi, m) in layout.mass_free.iter().enumerate() {
            *khat_map.entry((fi, fi)).or_insert(0.0) += m * khat_coef_m;
        }
        // Expand to the full symmetric triplet list. Mirror only positions
        // the map does NOT already hold: the canonical K triplets are often
        // fully symmetric, and mirroring an existing `(i, j)` + `(j, i)`
        // pair again would double every coupling term of K̂.
        let present: std::collections::HashSet<(usize, usize)> = khat_map.keys().copied().collect();
        let map_entries: Vec<((usize, usize), f64)> = khat_map.into_iter().collect();
        let mut khat_entries = Vec::with_capacity(map_entries.len() * 2);
        for ((i, j), v) in map_entries {
            if i == j {
                khat_entries.push((i, i, v));
            } else {
                khat_entries.push((i, j, v));
                if !present.contains(&(j, i)) {
                    khat_entries.push((j, i, v));
                }
            }
        }
        let khat = factor_llt(layout.n_free, &khat_entries)?;
        Ok(Self {
            layout,
            k_full,
            alpha,
            beta,
            khat,
            c_m,
            c_v,
            c_a,
            s_coef_u,
            s_coef_v,
            s_coef_a,
        })
    }

    /// `(K·x)_free` for a full vector `x`.
    fn stiffness_free(&self, x_full: &[f64], scratch: &mut [f64]) -> Vec<f64> {
        matvec(&self.k_full, x_full, scratch);
        let mut out = vec![0.0; self.layout.n_free];
        for (dof, slot) in self.layout.free_map.iter().enumerate() {
            if *slot != NOT_FREE {
                out[*slot] = scratch[dof];
            }
        }
        out
    }

    /// `C·x = α·M·x + β·K·x` restricted to the free DOFs for a full `x`
    /// (the diagonal mass contributes only at free DOFs, where the mass is
    /// stored).
    fn damping_free(&self, x_full: &[f64], scratch: &mut [f64]) -> Vec<f64> {
        let kx = self.stiffness_free(x_full, scratch);
        let mut out = vec![0.0; self.layout.n_free];
        for (dof, slot) in self.layout.free_map.iter().enumerate() {
            if *slot != NOT_FREE {
                out[*slot] =
                    self.alpha * self.layout.mass_free[*slot] * x_full[dof] + self.beta * kx[*slot];
            }
        }
        out
    }

    /// Computes the initial accelerations from equilibrium
    /// `a₀ = M⁻¹(p₀ − C·v₀ − K·u₀)` on the free DOFs.
    fn initial_acceleration(&self, p_free: &[f64], u0: &[f64], v0: &[f64]) -> Vec<f64> {
        let u_full = self.layout.embed(u0);
        let v_full = self.layout.embed(v0);
        let mut scratch = vec![0.0; u_full.len()];
        let ku = self.stiffness_free(&u_full, &mut scratch);
        let cv = self.damping_free(&v_full, &mut scratch);
        (0..self.layout.n_free)
            .map(|i| (p_free[i] - ku[i] - cv[i]) / self.layout.mass_free[i])
            .collect()
    }

    /// Support reactions `R = (K·u_rel + C·v̇_rel)` at the support rows.
    ///
    /// The relative motion of support DOFs is zero, so the diagonal-mass
    /// part of `C` contributes nothing: `R_j = (K·u)[j] + β·(K·v)[j]`.
    fn reactions(&self, u_full: &[f64], v_full: &[f64], _scratch: &mut [f64]) -> Vec<f64> {
        let mut ku_full = vec![0.0; u_full.len()];
        matvec(&self.k_full, u_full, &mut ku_full);
        let mut kv_full = vec![0.0; v_full.len()];
        matvec(&self.k_full, v_full, &mut kv_full);
        self.layout
            .unique_supports
            .iter()
            .map(|dof| ku_full[*dof] + self.beta * kv_full[*dof])
            .collect()
    }
}

/// Ground-motion histories derived from the sampled acceleration.
pub(crate) struct GroundData {
    pub(crate) accel: Vec<f64>,
    pub(crate) vel: Vec<f64>,
    pub(crate) disp: Vec<f64>,
}

/// Double-integrates the ground acceleration exactly for the piecewise
/// linear interpolation between samples:
/// `v_{n+1} = v_n + Δt(a_n + a_{n+1})/2`,
/// `u_{n+1} = u_n + Δt·v_n + Δt²(2a_n + a_{n+1})/6`.
pub(crate) fn ground_histories(accel: &[f64], dt: f64) -> GroundData {
    let n = accel.len();
    let mut vel = vec![0.0; n];
    let mut disp = vec![0.0; n];
    for i in 0..n.saturating_sub(1) {
        vel[i + 1] = vel[i] + dt * (accel[i] + accel[i + 1]) / 2.0;
        disp[i + 1] = disp[i] + dt * vel[i] + dt * dt * (2.0 * accel[i] + accel[i + 1]) / 6.0;
    }
    GroundData {
        accel: accel.to_vec(),
        vel,
        disp,
    }
}

/// Collects the initial free-DOF state, defaulting to rest.
fn initial_state(layout: &Layout, initial: &InitialState) -> Result<(Vec<f64>, Vec<f64>)> {
    let n = layout.n_free;
    let check = |values: &[f64], name: &str| -> Result<Vec<f64>> {
        if values.is_empty() {
            Ok(vec![0.0; n])
        } else if values.len() != n {
            Err(TimeHistoryError::DimensionMismatch(format!(
                "{name} initial condition length {} does not match {} free DOFs",
                values.len(),
                n
            )))
        } else if values.iter().any(|v| !v.is_finite()) {
            Err(TimeHistoryError::InvalidParameter(format!(
                "{name} initial condition contains a non-finite value"
            )))
        } else {
            Ok(values.to_vec())
        }
    };
    let u = check(&initial.displacement, "displacement")?;
    let v = check(&initial.velocity, "velocity")?;
    Ok((u, v))
}

/// Writes the probe histories and reactions of one time node.
struct Recorder<'a> {
    assembled: &'a Assembled,
    probes: &'a [usize],
    ground: Option<&'a GroundData>,
    iota_dof: Vec<f64>,
    displacement: &'a mut [f64],
    velocity: &'a mut [f64],
    acceleration: &'a mut [f64],
    abs_acceleration: &'a mut [f64],
    abs_velocity: &'a mut Option<Vec<f64>>,
    abs_displacement: &'a mut Option<Vec<f64>>,
    reactions: &'a mut [f64],
    scratch: Vec<f64>,
}

impl Recorder<'_> {
    /// Records one time node from the state `(u, v, a)` on the free DOFs.
    fn record(&mut self, step: usize, u: &[f64], v: &[f64], a: &[f64]) {
        let u_full = self.assembled.layout.embed(u);
        let v_full = self.assembled.layout.embed(v);
        if !self.assembled.layout.unique_supports.is_empty() {
            let n_sup = self.assembled.layout.unique_supports.len();
            let r = self
                .assembled
                .reactions(&u_full, &v_full, &mut self.scratch);
            for (col, value) in r.into_iter().enumerate() {
                self.reactions[step * n_sup + col] = value;
            }
        }
        let n_probes = self.probes.len();
        let ground_a = self.ground.map_or(0.0, |g| g.accel[step]);
        let ground_v = self.ground.map_or(0.0, |g| g.vel[step]);
        let ground_u = self.ground.map_or(0.0, |g| g.disp[step]);
        for (p, dof) in self.probes.iter().enumerate() {
            let slot = self.assembled.layout.free_map[*dof];
            // Supports move with the ground: relative motion is zero and
            // the excitation direction is 1.
            let (ur, vr, ar, iot) = if slot == NOT_FREE {
                (0.0, 0.0, 0.0, 1.0)
            } else {
                (u[slot], v[slot], a[slot], self.iota_dof[*dof])
            };
            self.displacement[step * n_probes + p] = ur;
            self.velocity[step * n_probes + p] = vr;
            self.acceleration[step * n_probes + p] = ar;
            self.abs_acceleration[step * n_probes + p] = ar + iot * ground_a;
            if let Some(buf) = self.abs_velocity.as_deref_mut() {
                buf[step * n_probes + p] = vr + iot * ground_v;
            }
            if let Some(buf) = self.abs_displacement.as_deref_mut() {
                buf[step * n_probes + p] = ur + iot * ground_u;
            }
        }
    }
}

/// Core Newmark integration shared by the force and base-excitation paths.
///
/// `p_free` holds the effective load per time node; `ground` carries the
/// ground-motion histories when a base-excitation analysis is running.
fn integrate(
    problem: &TimeHistoryProblem,
    layout: Layout,
    p_free: &[Vec<f64>],
    initial: &InitialState,
    ground: Option<&GroundData>,
) -> Result<TimeHistorySolution> {
    let config = problem.newmark_config();
    let assembled = Assembled::new(problem, layout)?;
    let (mut u, mut v) = initial_state(&assembled.layout, initial)?;
    let mut a = assembled.initial_acceleration(&p_free[0], &u, &v);
    let n_free = assembled.layout.n_free;
    let n_steps = problem.n_steps();
    let dt = problem.dt();
    let probes = problem.probe_dofs();
    let n_probes = probes.len();
    let n_sup = assembled.layout.unique_supports.len();
    let n_rows = n_steps + 1;
    let mut displacement = vec![0.0; n_rows * n_probes];
    let mut velocity = vec![0.0; n_rows * n_probes];
    let mut acceleration = vec![0.0; n_rows * n_probes];
    let mut abs_acceleration = vec![0.0; n_rows * n_probes];
    let mut abs_velocity = ground.is_some().then(|| vec![0.0; n_rows * n_probes]);
    let mut abs_displacement = ground.is_some().then(|| vec![0.0; n_rows * n_probes]);
    let mut reactions = vec![0.0; n_rows * n_sup];
    let mut iota_dof = vec![0.0; assembled.layout.free_map.len()];
    for (dof, slot) in assembled.layout.free_map.iter().enumerate() {
        if *slot != NOT_FREE {
            iota_dof[dof] = assembled.layout.iota_free[*slot];
        }
    }
    let mut recorder = Recorder {
        assembled: &assembled,
        probes,
        ground,
        iota_dof,
        displacement: &mut displacement,
        velocity: &mut velocity,
        acceleration: &mut acceleration,
        abs_acceleration: &mut abs_acceleration,
        abs_velocity: &mut abs_velocity,
        abs_displacement: &mut abs_displacement,
        reactions: &mut reactions,
        scratch: vec![0.0; assembled.layout.free_map.len()],
    };
    recorder.record(0, &u, &v, &a);
    let mut scratch = vec![0.0; assembled.layout.free_map.len()];
    for step in 0..n_steps {
        // Effective-load right-hand side:
        // p_{n+1} + M(c_m·u_n + c_v·v_n + c_a·a_n) − C·s_n,
        // s_n = −c_c·u_n + (1 − γ/β)·v_n + Δt(1 − γ/(2β))·a_n.
        let s_free: Vec<f64> = (0..n_free)
            .map(|i| {
                assembled.s_coef_u * u[i] + assembled.s_coef_v * v[i] + assembled.s_coef_a * a[i]
            })
            .collect();
        let s_full = assembled.layout.embed(&s_free);
        let cs = assembled.damping_free(&s_full, &mut scratch);
        let p_next = &p_free[step + 1];
        let rhs_vec: Vec<f64> = (0..n_free)
            .map(|i| {
                let m_term = assembled.layout.mass_free[i]
                    * (assembled.c_m * u[i] + assembled.c_v * v[i] + assembled.c_a * a[i]);
                p_next[i] + m_term - cs[i]
            })
            .collect();
        let rhs = column(&rhs_vec);
        let sol = assembled.khat.solve(&rhs);
        let u_next: Vec<f64> = (0..n_free).map(|i| sol[(i, 0)]).collect();
        // a_{n+1} = c_m(u_{n+1} − u_n) − c_v·v_n − c_a·a_n
        let a_next: Vec<f64> = (0..n_free)
            .map(|i| {
                assembled.c_m * (u_next[i] - u[i]) - assembled.c_v * v[i] - assembled.c_a * a[i]
            })
            .collect();
        // v_{n+1} = v_n + Δt[(1 − γ)a_n + γ·a_{n+1}]
        let v_next: Vec<f64> = (0..n_free)
            .map(|i| v[i] + dt * ((1.0 - config.gamma) * a[i] + config.gamma * a_next[i]))
            .collect();
        u = u_next;
        v = v_next;
        a = a_next;
        recorder.record(step + 1, &u, &v, &a);
    }
    let mut solution = TimeHistorySolution {
        dt,
        n_steps,
        probe_dofs: probes.to_vec(),
        support_dofs: assembled.layout.unique_supports.clone(),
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
    Ok(solution)
}

/// Computes per-column min/max envelopes of a row-major table.
pub(crate) fn envelope_of(data: &[f64], n_cols: usize) -> Envelope {
    if n_cols == 0 || data.is_empty() {
        return Envelope {
            min: Vec::new(),
            max: Vec::new(),
        };
    }
    let mut min = data[..n_cols].to_vec();
    let mut max = data[..n_cols].to_vec();
    for (idx, value) in data.iter().enumerate() {
        let col = idx % n_cols;
        if *value < min[col] {
            min[col] = *value;
        }
        if *value > max[col] {
            max[col] = *value;
        }
    }
    Envelope { min, max }
}

/// Builds the sampled effective load for a force history (loads applied at
/// support DOFs are carried into the reactions).
fn force_load_free(layout: &Layout, forces: &[Vec<f64>]) -> Vec<Vec<f64>> {
    forces
        .iter()
        .map(|row| {
            let mut free = vec![0.0; layout.n_free];
            for (dof, slot) in layout.free_map.iter().enumerate() {
                if *slot != NOT_FREE {
                    free[*slot] = row[dof];
                }
            }
            free
        })
        .collect()
}

/// Builds the sampled effective base-excitation load
/// `p_eff = −M·ι·a_g(t)` on the free DOFs.
fn base_load_free(layout: &Layout, ground: &[f64]) -> Vec<Vec<f64>> {
    ground
        .iter()
        .map(|&a_g| {
            layout
                .mass_free
                .iter()
                .zip(&layout.iota_free)
                .map(|(m, iota)| -m * iota * a_g)
                .collect()
        })
        .collect()
}

/// Runs the Newmark analysis for a sampled force history.
///
/// `forces[i]` is the load vector at time `t_i = i·Δt` over all `ndof`
/// DOFs; supports are held fixed and loads applied directly at support DOFs
/// appear in the reactions.
///
/// # Errors
///
/// Propagates [`validate_forces`], configuration, assembly and
/// factorization errors.
pub fn solve_forces(
    problem: &TimeHistoryProblem,
    forces: &[Vec<f64>],
) -> Result<TimeHistorySolution> {
    solve_forces_with_initial(problem, forces, &InitialState::default())
}

/// [`solve_forces`] with explicit initial conditions over the free DOFs.
///
/// # Errors
///
/// Propagates [`validate_forces`], [`initial_state`], configuration,
/// assembly and factorization errors.
pub fn solve_forces_with_initial(
    problem: &TimeHistoryProblem,
    forces: &[Vec<f64>],
    initial: &InitialState,
) -> Result<TimeHistorySolution> {
    validate_forces(problem, forces)?;
    let layout = Layout::new(problem)?;
    let p_free = force_load_free(&layout, forces);
    integrate(problem, layout, &p_free, initial, None)
}

/// Runs the Newmark analysis for uniform base excitation.
///
/// `ground_accel_history[i]` is the ground acceleration `a_g(t_i)` in
/// m/s². The relative formulation solves
/// `M·ü_rel + C·v̇_rel + K·u_rel = −M·ι·a_g` on the free DOFs; absolute
/// outputs add the (exactly double-integrated, piecewise-linear) ground
/// motion and reactions are `R = (K·u_rel + C·v̇_rel)` at the support rows.
///
/// # Errors
///
/// Propagates [`validate_history`], configuration, assembly and
/// factorization errors.
pub fn solve_base_excitation(
    problem: &TimeHistoryProblem,
    ground_accel_history: &[f64],
) -> Result<TimeHistorySolution> {
    solve_base_excitation_with_initial(problem, ground_accel_history, &InitialState::default())
}

/// [`solve_base_excitation`] with explicit relative initial conditions.
///
/// # Errors
///
/// Propagates [`validate_history`], [`initial_state`], configuration,
/// assembly and factorization errors.
pub fn solve_base_excitation_with_initial(
    problem: &TimeHistoryProblem,
    ground_accel_history: &[f64],
    initial: &InitialState,
) -> Result<TimeHistorySolution> {
    validate_history(problem, ground_accel_history)?;
    let layout = Layout::new(problem)?;
    let p_free = base_load_free(&layout, ground_accel_history);
    let ground = ground_histories(ground_accel_history, problem.dt());
    integrate(problem, layout, &p_free, initial, Some(&ground))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mass::StiffnessTriplet;

    /// FINAL-MATH-03: the a_n damping-history coefficient must be
    /// dt*(1 - gamma/(2*beta)) (Gavin CEE541 Eq. 25/38).
    #[test]
    fn damped_newmark_first_step_matches_published_recurrence() {
        let (m, k, br) = (1.0_f64, 100.0_f64, 0.02_f64);
        let (gamma, beta, dt) = (0.6_f64, 0.4_f64, 0.05_f64);
        let (u0, v0) = (0.01_f64, 0.0_f64);
        let c = br * k;
        let problem = TimeHistoryProblem::builder(1)
            .stiffness_triplets(&[StiffnessTriplet {
                row: 0,
                col: 0,
                val: k,
            }])
            .mass_diagonal(&[m])
            .rayleigh_damping(RayleighDamping::new(0.0, br).expect("damping"))
            .newmark_config(NewmarkConfig { beta, gamma })
            .steps(4, dt)
            .probe_dofs(&[0])
            .build()
            .expect("problem");
        let forces = vec![vec![0.0_f64]; 5];
        let initial = InitialState {
            displacement: vec![u0],
            velocity: vec![v0],
        };
        let sol = solve_forces_with_initial(&problem, &forces, &initial).expect("solve");
        let a0 = (0.0 - c * v0 - k * u0) / m;
        let cm = 1.0 / (beta * dt * dt);
        let cv = 1.0 / (beta * dt);
        let ca = 1.0 / (2.0 * beta) - 1.0;
        let cc = gamma / (beta * dt);
        let khat = k + cc * c + cm * m;
        let rhs = m * (cm * u0 + cv * v0 + ca * a0)
            + c * (cc * u0 + (gamma / beta - 1.0) * v0 + dt * (gamma / (2.0 * beta) - 1.0) * a0);
        let u1 = rhs / khat;
        assert!(
            (sol.displacement_at(1, 0) - u1).abs() < 1.0e-12,
            "u1 = {}, published Newmark u1 = {u1}",
            sol.displacement_at(1, 0)
        );
    }
}
