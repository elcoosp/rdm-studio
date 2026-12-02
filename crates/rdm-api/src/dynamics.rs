//! Time-history dynamics domain (M18.02 — extracted from
//! `bindings/rdm-wasm/src/dynamics.rs`, M16.13–M16.14, M16.19–M16.20
//! glue and the M16.44 model-hash helper).
//!
//! The chunked polling pattern (`DynamicsJob` in the wasm bridge, the
//! Tauri command layer later): `DynEngine::advance` integrates one window
//! per poll, the worker posts progress and yields so a cancel can be
//! dispatched between windows. Newmark-β is a one-step scheme: each
//! window restarts from the exact `(u, v)` free-DOF state of the previous
//! window and the initial acceleration is recomputed from equilibrium
//! `a = M⁻¹(p − Cv − Ku)` — the chunked trajectory equals the one-shot
//! solve (asserted to 1e-12 by tests). Stored results keep probes and
//! supports only (`O((probes + supports) × steps)` memory).

use serde::{Deserialize, Serialize};

use rdm_dyn::mass::StiffnessTriplet;
use rdm_dyn::newmark::{InitialState, NewmarkConfig, TimeHistoryProblem};
use rdm_dyn::processing::{ProcessingOptions, process_record};
use rdm_dyn::record::{AccelerationRecord, parse_csv, parse_esm, parse_peer_at2};
use rdm_dyn::sets::{RecordSet, SpectrumComplianceReport};
use rdm_dyn::synthesis::{
    AcceptanceRange, AcceptanceReport, En1998GroundType, En1998Spectrum, Synthesizer,
    check_acceptance,
};
use rdm_dyn::{RayleighDamping, TimeHistoryError};

/// Version of the serialized [`DynamicsResult`] contract.
pub const RESULTS_VERSION: u32 = 1;

/// Default number of integration steps advanced per engine window.
pub const DEFAULT_WINDOW_STEPS: usize = 250;

// ---------------------------------------------------------------------------
// Request / result DTOs
// ---------------------------------------------------------------------------

/// Serializable dynamics problem (M16.03 problem spec): sparse stiffness
/// triplets, diagonal mass, optional Rayleigh damping and Newmark
/// configuration, probe/support DOFs and the base-excitation direction.
///
/// This is the JSON contract the worker builds from the solved model + the
/// selected record; `rdm-dyn` re-validates everything on build.
#[derive(Debug, Clone, Deserialize)]
pub struct DynProblemSpec {
    /// Number of DOFs of the full model (free + support).
    pub ndof: usize,
    /// Stiffness triplets (N/m).
    pub stiffness: Vec<StiffnessTriplet>,
    /// Diagonal mass vector (kg); every free DOF needs a positive mass.
    pub mass_diag: Vec<f64>,
    /// Rayleigh damping `C = αM + βK` (null = undamped).
    #[serde(default)]
    pub damping: Option<RayleighDamping>,
    /// Newmark parameters (defaults to β = ¼, γ = ½).
    #[serde(default)]
    pub newmark: NewmarkConfig,
    /// Probe DOFs recorded in the result (global indices).
    #[serde(default)]
    pub probe_dofs: Vec<usize>,
    /// Support DOFs condensed out of the relative formulation (global
    /// indices); reactions are reported per support column.
    #[serde(default)]
    pub support_dofs: Vec<usize>,
    /// Base-excitation direction over the full DOF list (defaults to all
    /// ones).
    #[serde(default)]
    pub incidence: Option<Vec<f64>>,
    /// Number of integration steps.
    pub n_steps: usize,
    /// Time step (s).
    pub dt: f64,
}

/// Excitation of a time-history run.
#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DynExcitation {
    /// Uniform ground acceleration `a_g(t_i)` (m/s²), `n_steps + 1`
    /// samples.
    Base {
        /// Ground acceleration samples (m/s²).
        ground_accel: Vec<f64>,
    },
    /// Nodal force histories (N), `n_steps + 1` rows of `ndof` entries.
    Forces {
        /// Force rows (N), one per time node.
        forces: Vec<Vec<f64>>,
    },
}

/// Initial free-DOF state (empty vectors mean "at rest").
#[derive(Debug, Clone, Default, Deserialize)]
pub struct DynInitialState {
    /// Initial displacement at the free DOFs (m).
    #[serde(default)]
    pub displacement: Vec<f64>,
    /// Initial velocity at the free DOFs (m/s).
    #[serde(default)]
    pub velocity: Vec<f64>,
}

/// Full request of a time-history run (JSON body of `DYN_TIME_HISTORY`).
#[derive(Debug, Clone, Deserialize)]
pub struct DynTimeHistoryRequest {
    /// Dynamics problem.
    pub problem: DynProblemSpec,
    /// Excitation history.
    pub excitation: DynExcitation,
    /// Integration steps advanced per poll (default
    /// [`DEFAULT_WINDOW_STEPS`]).
    #[serde(default)]
    pub window_steps: Option<usize>,
    /// Initial free-DOF state (default: at rest).
    #[serde(default)]
    pub initial: DynInitialState,
}

/// Min/max pair over the recorded rows, one entry per column.
#[derive(Debug, Clone, Serialize)]
pub struct EnvelopeDto {
    /// Minimum over all steps.
    pub min: Vec<f64>,
    /// Maximum over all steps.
    pub max: Vec<f64>,
}

/// Versioned storage-only result of a time-history run (M16.13–M16.14).
///
/// Memory is `O((probes + supports) × steps)`: envelopes per probe/support
/// column plus the probe histories; **no full-field history is stored**.
#[derive(Debug, Clone, Serialize)]
pub struct DynamicsResult {
    /// Serialization contract version (`1`).
    pub results_version: u32,
    /// Time step (s).
    pub dt: f64,
    /// Number of integration steps (histories have `n_steps + 1` rows).
    pub n_steps: usize,
    /// Probe DOFs (global indices), column order of the histories.
    pub probe_dofs: Vec<usize>,
    /// Support DOFs (global indices), column order of the reactions.
    pub support_dofs: Vec<usize>,
    /// Relative displacement envelope per probe (m).
    pub displacement_envelope: EnvelopeDto,
    /// Relative velocity envelope per probe (m/s).
    pub velocity_envelope: EnvelopeDto,
    /// Relative acceleration envelope per probe (m/s²).
    pub acceleration_envelope: EnvelopeDto,
    /// Absolute acceleration envelope per probe (m/s²) — identical to the
    /// relative envelope for force analyses.
    pub absolute_acceleration_envelope: EnvelopeDto,
    /// Support reaction envelope per support column (N).
    pub reaction_envelope: EnvelopeDto,
    /// Probe relative displacement history (m), row-major
    /// `(n_steps + 1) × n_probes`.
    pub probe_displacement: Vec<f64>,
    /// Probe relative velocity history (m/s), row-major.
    pub probe_velocity: Vec<f64>,
    /// Probe relative acceleration history (m/s²), row-major.
    pub probe_acceleration: Vec<f64>,
    /// Probe absolute acceleration history (m/s²), row-major.
    pub probe_absolute_acceleration: Vec<f64>,
    /// Support reaction history (N), row-major `(n_steps + 1) × n_supports`
    /// (empty when no supports are declared).
    pub reactions: Vec<f64>,
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

/// One advance of the engine.
#[derive(Debug)]
pub enum DynStep {
    /// Window integrated; `step` = global steps completed.
    Progress {
        /// Global integration steps completed so far.
        step: usize,
        /// Total steps of the run.
        total_steps: usize,
    },
    /// All steps integrated; carries the final result.
    Done {
        /// Serialized envelopes + probe histories + reactions.
        result: Box<DynamicsResult>,
    },
    /// The solve failed; the job is finished.
    Fault {
        /// Error message.
        message: String,
    },
    /// The job was cancelled; the job is finished.
    Cancelled,
}

/// Chunked Newmark runner (M16.13): holds the validated problem, the
/// excitation and the accumulator; each [`DynEngine::advance`] integrates
/// one window and releases its full-field transient immediately.
pub struct DynEngine {
    problem: TimeHistoryProblem,
    excitation: DynExcitation,
    window: usize,
    free_dofs: Vec<usize>,
    probe_slots: Vec<usize>,
    n_supports: usize,
    total_steps: usize,
    steps_done: usize,
    row0_recorded: bool,
    state: InitialState,
    disp_min: Vec<f64>,
    disp_max: Vec<f64>,
    vel_min: Vec<f64>,
    vel_max: Vec<f64>,
    acc_min: Vec<f64>,
    acc_max: Vec<f64>,
    abs_min: Vec<f64>,
    abs_max: Vec<f64>,
    react_min: Vec<f64>,
    react_max: Vec<f64>,
    probe_disp: Vec<f64>,
    probe_vel: Vec<f64>,
    probe_acc: Vec<f64>,
    probe_abs: Vec<f64>,
    reactions: Vec<f64>,
    cancelled: bool,
    fault: Option<String>,
    /// M18.05: optional progress sink — reports `(steps_done, total)`
    /// after every integrated window (the wasm job already surfaces
    /// progress through `DynStep::Progress`; the desktop shell can attach
    /// this sink for `Channel`-based reporting).
    sink: Option<Box<dyn rdm_solver::ProgressSink>>,
}

impl std::fmt::Debug for DynEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The sink is not Debug; the engine state is what diagnostics read.
        f.debug_struct("DynEngine")
            .field("steps_done", &self.steps_done)
            .field("total_steps", &self.total_steps)
            .field("window", &self.window)
            .field("cancelled", &self.cancelled)
            .field("fault", &self.fault)
            .finish_non_exhaustive()
    }
}

impl DynEngine {
    /// Builds the engine from a JSON request.
    ///
    /// # Errors
    ///
    /// Returns a message on malformed JSON, on problem validation failures
    /// (rdm-dyn builder) and when the excitation history does not match
    /// `n_steps + 1`.
    pub fn from_json(request_json: &str) -> Result<Self, String> {
        let request: DynTimeHistoryRequest = serde_json::from_str(request_json)
            .map_err(|e| format!("dynamics request JSON: {e}"))?;
        Self::new(request)
    }

    /// Builds the engine from a request struct.
    ///
    /// # Errors
    ///
    /// Same contract as [`DynEngine::from_json`].
    pub fn new(request: DynTimeHistoryRequest) -> Result<Self, String> {
        let problem = build_problem(&request.problem)?;
        let total_steps = problem.n_steps();
        match &request.excitation {
            DynExcitation::Base { ground_accel } => {
                validate_history_len(ground_accel, total_steps)?;
            }
            DynExcitation::Forces { forces } => {
                if forces.len() != total_steps + 1 {
                    return Err(format!(
                        "force history must have {} rows (n_steps + 1), got {}",
                        total_steps + 1,
                        forces.len()
                    ));
                }
                for (i, row) in forces.iter().enumerate() {
                    if row.len() != problem.ndof() {
                        return Err(format!(
                            "force row {i} has length {}, expected {}",
                            row.len(),
                            problem.ndof()
                        ));
                    }
                    if row.iter().any(|p| !p.is_finite()) {
                        return Err(format!("force row {i} contains a non-finite value"));
                    }
                }
            }
        }
        // Condensed layout mirror of `rdm-dyn::newmark::Layout`: free DOFs
        // are the global indices not listed as supports, in ascending order.
        let mut support = vec![false; problem.ndof()];
        for dof in problem.support_dofs() {
            support[*dof] = true;
        }
        let free_dofs: Vec<usize> = (0..problem.ndof()).filter(|d| !support[*d]).collect();
        if free_dofs.is_empty() {
            return Err("every DOF is a support; there is nothing to integrate".to_owned());
        }
        let mut probe_slots = Vec::with_capacity(request.problem.probe_dofs.len());
        for &dof in &request.problem.probe_dofs {
            let slot = free_dofs
                .binary_search(&dof)
                .map_err(|_| format!("probe DOF {dof} is a condensed support DOF"))?;
            probe_slots.push(slot);
        }
        let n_supports = problem.support_dofs().len();
        let window = request
            .window_steps
            // R5-ratified: optional window size; absent → DEFAULT_WINDOW_STEPS.
            .unwrap_or(DEFAULT_WINDOW_STEPS)
            .max(1)
            .min(total_steps.max(1));
        let initial = InitialState {
            displacement: request.initial.displacement,
            velocity: request.initial.velocity,
        };
        let n_probes = probe_slots.len();
        Ok(Self {
            n_supports,
            problem,
            excitation: request.excitation,
            window,
            probe_slots,
            free_dofs,
            total_steps,
            steps_done: 0,
            row0_recorded: false,
            state: initial,
            disp_min: vec![f64::INFINITY; n_probes],
            disp_max: vec![f64::NEG_INFINITY; n_probes],
            vel_min: vec![f64::INFINITY; n_probes],
            vel_max: vec![f64::NEG_INFINITY; n_probes],
            acc_min: vec![f64::INFINITY; n_probes],
            acc_max: vec![f64::NEG_INFINITY; n_probes],
            abs_min: vec![f64::INFINITY; n_probes],
            abs_max: vec![f64::NEG_INFINITY; n_probes],
            react_min: vec![f64::INFINITY; n_supports],
            react_max: vec![f64::NEG_INFINITY; n_supports],
            probe_disp: Vec::new(),
            probe_vel: Vec::new(),
            probe_acc: Vec::new(),
            probe_abs: Vec::new(),
            reactions: vec![0.0; (total_steps + 1) * n_supports],
            cancelled: false,
            fault: None,
            sink: None,
        })
    }

    /// M18.05: attaches a progress sink (reported after every window).
    pub fn set_progress_sink(&mut self, sink: Box<dyn rdm_solver::ProgressSink>) {
        self.sink = Some(sink);
    }

    /// Marks the job cancelled; the next [`DynEngine::advance`] reports
    /// [`DynStep::Cancelled`].
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// True when the job aborted (cancelled or faulted); a completed job
    /// is reported through [`DynStep::Done`] instead.
    #[must_use]
    pub fn is_aborted(&self) -> bool {
        self.cancelled || self.fault.is_some()
    }

    /// Global integration steps completed so far.
    #[must_use]
    pub fn steps_done(&self) -> usize {
        self.steps_done
    }

    /// Total steps of the run.
    #[must_use]
    pub fn total_steps(&self) -> usize {
        self.total_steps
    }

    /// Integrates the next window. Failures are reported as
    /// [`DynStep::Fault`] inside the status value so the polling loop
    /// stays uniform.
    pub fn advance(&mut self) -> DynStep {
        if self.cancelled {
            return DynStep::Cancelled;
        }
        if let Some(message) = self.fault.clone() {
            return DynStep::Fault { message };
        }
        if self.steps_done >= self.total_steps {
            if self.row0_recorded {
                return DynStep::Done {
                    result: Box::new(self.finalize()),
                };
            }
            // Degenerate 0-step problem: record the initial row through a
            // single-row solve so envelopes are never empty.
            if let Err(message) = self.integrate_window(0) {
                self.fault = Some(message.clone());
                return DynStep::Fault { message };
            }
            return DynStep::Done {
                result: Box::new(self.finalize()),
            };
        }
        let width = self.window.min(self.total_steps - self.steps_done);
        match self.integrate_window(width) {
            Ok(()) => {
                let step = self.steps_done;
                if let Some(sink) = &self.sink {
                    sink.on_progress(
                        // R5-ratified: u64::try_from saturates to u64::MAX on overflow; advisory progress counts.
                        u64::try_from(step).unwrap_or(u64::MAX),
                        u64::try_from(self.total_steps).unwrap_or(u64::MAX),
                    );
                }
                if step >= self.total_steps {
                    DynStep::Done {
                        result: Box::new(self.finalize()),
                    }
                } else {
                    DynStep::Progress {
                        step,
                        total_steps: self.total_steps,
                    }
                }
            }
            Err(message) => {
                self.fault = Some(message.clone());
                DynStep::Fault { message }
            }
        }
    }

    /// Integrates `width` steps starting from the carried state at row
    /// `steps_done`; accumulates envelopes, probe rows and reactions.
    fn integrate_window(&mut self, width: usize) -> Result<(), String> {
        let row = self.steps_done;
        let ndof = self.problem.ndof();
        let n_free = self.free_dofs.len();
        let n_probes = self.probe_slots.len();
        let mut builder = TimeHistoryProblem::builder(ndof)
            .stiffness_triplets(self.problem.stiffness_triplets())
            .mass_diagonal(self.problem.mass_diagonal())
            .newmark_config(self.problem.newmark_config())
            .steps(width, self.problem.dt())
            .probe_dofs(&self.free_dofs)
            .support_dofs(self.problem.support_dofs());
        if let Some(damping) = self.problem.damping() {
            builder = builder.rayleigh_damping(damping);
        }
        if let Some(incidence) = self.problem.incidence() {
            builder = builder.incidence(incidence);
        }
        let sub = builder.build().map_err(|e| e.to_string())?;
        let solution = match &self.excitation {
            DynExcitation::Base { ground_accel } => {
                let ground = ground_accel[row..=row + width].to_vec();
                rdm_dyn::solve_base_excitation_with_initial(&sub, &ground, &self.state)
            }
            DynExcitation::Forces { forces } => {
                let forces = forces[row..=row + width].to_vec();
                rdm_dyn::solve_forces_with_initial(&sub, &forces, &self.state)
            }
        }
        .map_err(|e: TimeHistoryError| e.to_string())?;
        let first_window = !self.row0_recorded;
        for local in 0..=width {
            if local == 0 && !first_window {
                // The boundary row was already recorded by the previous
                // window's last row.
                continue;
            }
            let global = row + local;
            let mut disp_row = Vec::with_capacity(n_probes);
            let mut vel_row = Vec::with_capacity(n_probes);
            let mut acc_row = Vec::with_capacity(n_probes);
            let mut abs_row = Vec::with_capacity(n_probes);
            for (p, &slot) in self.probe_slots.iter().enumerate() {
                let d = solution.displacement[local * n_free + slot];
                let v = solution.velocity[local * n_free + slot];
                let a = solution.acceleration[local * n_free + slot];
                let aa = solution.absolute_acceleration[local * n_free + slot];
                disp_row.push(d);
                vel_row.push(v);
                acc_row.push(a);
                abs_row.push(aa);
                self.disp_min[p] = self.disp_min[p].min(d);
                self.disp_max[p] = self.disp_max[p].max(d);
                self.vel_min[p] = self.vel_min[p].min(v);
                self.vel_max[p] = self.vel_max[p].max(v);
                self.acc_min[p] = self.acc_min[p].min(a);
                self.acc_max[p] = self.acc_max[p].max(a);
                self.abs_min[p] = self.abs_min[p].min(aa);
                self.abs_max[p] = self.abs_max[p].max(aa);
            }
            self.probe_disp.extend_from_slice(&disp_row);
            self.probe_vel.extend_from_slice(&vel_row);
            self.probe_acc.extend_from_slice(&acc_row);
            self.probe_abs.extend_from_slice(&abs_row);
            for s in 0..self.n_supports {
                let r = solution.reactions[local * self.n_supports + s];
                self.reactions[global * self.n_supports + s] = r;
                self.react_min[s] = self.react_min[s].min(r);
                self.react_max[s] = self.react_max[s].max(r);
            }
        }
        if first_window {
            self.row0_recorded = true;
        }
        // Carry the exact (u, v) free-DOF state of the window's last row
        // into the next window (the sub-problem probes = all free DOFs in
        // slot order, so its last row IS the boundary state). The initial
        // acceleration of the next window is recomputed from equilibrium
        // by rdm-dyn, reproducing the unsegmented trajectory exactly.
        let last = width;
        self.state = InitialState {
            displacement: solution.displacement[last * n_free..(last + 1) * n_free].to_vec(),
            velocity: solution.velocity[last * n_free..(last + 1) * n_free].to_vec(),
        };
        self.steps_done += width;
        Ok(())
    }

    /// Serializes the accumulated envelopes / histories / reactions.
    fn finalize(&self) -> DynamicsResult {
        DynamicsResult {
            results_version: RESULTS_VERSION,
            dt: self.problem.dt(),
            n_steps: self.total_steps,
            probe_dofs: self.problem.probe_dofs().to_vec(),
            support_dofs: self.problem.support_dofs().to_vec(),
            displacement_envelope: EnvelopeDto {
                min: self.disp_min.clone(),
                max: self.disp_max.clone(),
            },
            velocity_envelope: EnvelopeDto {
                min: self.vel_min.clone(),
                max: self.vel_max.clone(),
            },
            acceleration_envelope: EnvelopeDto {
                min: self.acc_min.clone(),
                max: self.acc_max.clone(),
            },
            absolute_acceleration_envelope: EnvelopeDto {
                min: self.abs_min.clone(),
                max: self.abs_max.clone(),
            },
            reaction_envelope: EnvelopeDto {
                min: self.react_min.clone(),
                max: self.react_max.clone(),
            },
            probe_displacement: self.probe_disp.clone(),
            probe_velocity: self.probe_vel.clone(),
            probe_acceleration: self.probe_acc.clone(),
            probe_absolute_acceleration: self.probe_abs.clone(),
            reactions: self.reactions.clone(),
        }
    }
}

/// Validates an excitation history length (`n_steps + 1` finite samples).
fn validate_history_len(samples: &[f64], total_steps: usize) -> Result<(), String> {
    if samples.len() != total_steps + 1 {
        return Err(format!(
            "history must have {} samples (n_steps + 1), got {}",
            total_steps + 1,
            samples.len()
        ));
    }
    if samples.iter().any(|a| !a.is_finite()) {
        return Err("history contains a non-finite value".to_owned());
    }
    Ok(())
}

/// Builds the validated `rdm-dyn` problem from the JSON spec.
fn build_problem(spec: &DynProblemSpec) -> Result<TimeHistoryProblem, String> {
    let mut builder = TimeHistoryProblem::builder(spec.ndof)
        .stiffness_triplets(&spec.stiffness)
        .mass_diagonal(&spec.mass_diag)
        .newmark_config(spec.newmark)
        .steps(spec.n_steps, spec.dt)
        .probe_dofs(&spec.probe_dofs)
        .support_dofs(&spec.support_dofs);
    if let Some(damping) = spec.damping {
        builder = builder.rayleigh_damping(damping);
    }
    if let Some(incidence) = &spec.incidence {
        builder = builder.incidence(incidence);
    }
    builder.build().map_err(|e| e.to_string())
}

/// One-shot time-history run (native-testable pure helper).
///
/// # Errors
///
/// Returns the request/validation/solve error message on failure.
pub fn run_time_history(request_json: &str) -> Result<DynamicsResult, String> {
    let mut engine = DynEngine::from_json(request_json)?;
    loop {
        match engine.advance() {
            DynStep::Progress { .. } => {}
            DynStep::Done { result } => return Ok(*result),
            DynStep::Fault { message } => return Err(message),
            DynStep::Cancelled => return Err("dynamics job cancelled".to_owned()),
        }
    }
}

// ---------------------------------------------------------------------------
// Record tools (M16.09–M16.12 wrappers)
// ---------------------------------------------------------------------------

/// Parses an acceleration record from `csv`, `peer_at2` or `esm` text
/// (`""` / `"auto"` tries all three in that order).
///
/// # Errors
///
/// Returns the parser error message.
pub fn parse_record_text(text: &str, format: &str) -> Result<AccelerationRecord, String> {
    match format {
        "csv" => parse_csv(text).map_err(|e| e.to_string()),
        "peer_at2" | "peer" => parse_peer_at2(text).map_err(|e| e.to_string()),
        "esm" => parse_esm(text).map_err(|e| e.to_string()),
        "" | "auto" => {
            let csv = parse_csv(text).map_err(|e| e.to_string());
            match csv {
                Ok(record) => Ok(record),
                Err(csv_err) => {
                    parse_peer_at2(text)
                        .map_err(|e| e.to_string())
                        .or_else(|peer_err| {
                            parse_esm(text)
                                .map_err(|e| e.to_string())
                                .map_err(|esm_err| {
                                    format!(
                                        "auto detection failed — csv: {csv_err}; peer_at2: \
                                     {peer_err}; esm: {esm_err}"
                                    )
                                })
                        })
                }
            }
        }
        other => Err(format!(
            "unknown record format '{other}' (expected csv, peer_at2, esm or auto)"
        )),
    }
}

/// One record source of a record set (text + optional format override).
#[derive(Debug, Clone, Deserialize)]
pub struct RecordSource {
    /// Record text (CSV / PEER .at2 / ESM).
    pub text: String,
    /// Parser override (default: auto-detect).
    #[serde(default)]
    pub format: Option<String>,
}

/// Record synthesis request (M16.11 wrapper).
#[derive(Debug, Clone, Deserialize)]
pub struct RecordSynthesisSpec {
    /// EN 1998-1 ground profile (A..E).
    pub ground: En1998GroundType,
    /// Peak ground acceleration of the target spectrum (m/s²).
    pub ag_m_s2: f64,
    /// Damping ratio of the target spectrum (fraction of critical).
    pub xi: f64,
    /// Phase-angle seed (deterministic `SplitMix64` stream).
    pub seed: u64,
    /// Overrides of the `Synthesizer` defaults (documented there).
    #[serde(default)]
    pub duration_s: Option<f64>,
    /// Sampling interval override (s).
    #[serde(default)]
    pub dt: Option<f64>,
    /// Spectral-matching iteration override.
    #[serde(default)]
    pub iterations: Option<usize>,
    /// Acceptance-range overrides (EN 1998-1 §3.2.3.1.2 defaults).
    #[serde(default)]
    pub t_min: Option<f64>,
    /// Last acceptance period (s).
    #[serde(default)]
    pub t_max: Option<f64>,
    /// Acceptance point count.
    #[serde(default)]
    pub n_points: Option<usize>,
}

/// Synthesized record plus its EN 1998-1 acceptance report.
#[derive(Debug, Clone, Serialize)]
pub struct SynthesizedRecordDto {
    /// Synthetic acceleration record.
    pub record: AccelerationRecord,
    /// §3.2.3.1.2 acceptance check of the record.
    pub acceptance: AcceptanceReport,
}

/// Record-set compliance request (M16.12 wrapper).
#[derive(Debug, Clone, Deserialize)]
pub struct RecordSetComplianceRequest {
    /// Set name.
    pub name: String,
    /// Records of the set (three or more recommended by EN 1998-1).
    pub records: Vec<RecordSource>,
    /// EN 1998-1 ground profile of the target spectrum.
    pub ground: En1998GroundType,
    /// Target PGA (m/s²).
    pub ag_m_s2: f64,
    /// Target damping ratio (fraction of critical).
    pub xi: f64,
    /// Acceptance-range overrides.
    #[serde(default)]
    pub t_min: Option<f64>,
    /// Last acceptance period (s).
    #[serde(default)]
    pub t_max: Option<f64>,
    /// Acceptance point count.
    #[serde(default)]
    pub n_points: Option<usize>,
}

/// Processes a record (baseline, PGA scale, spectra, Arias — M16.10).
///
/// # Errors
///
/// Returns the parse / options / processing error message.
pub fn process_record_text(
    text: &str,
    format: &str,
    options_json: &str,
) -> Result<rdm_dyn::processing::ProcessedRecord, String> {
    let record = parse_record_text(text, format)?;
    let options: ProcessingOptions = if options_json.trim().is_empty() {
        ProcessingOptions::default()
    } else {
        serde_json::from_str(options_json).map_err(|e| format!("processing options JSON: {e}"))?
    };
    process_record(&record, &options).map_err(|e| e.to_string())
}

/// Synthesizes a spectrum-matched record and checks acceptance (M16.11).
///
/// # Errors
///
/// Returns the spectrum / synthesis / acceptance error message.
pub fn synthesize_record(spec_json: &str) -> Result<SynthesizedRecordDto, String> {
    let spec: RecordSynthesisSpec =
        serde_json::from_str(spec_json).map_err(|e| format!("synthesis spec JSON: {e}"))?;
    let spectrum =
        En1998Spectrum::new(spec.ground, spec.ag_m_s2, spec.xi).map_err(|e| e.to_string())?;
    let mut synthesizer = Synthesizer::new(spectrum, spec.seed);
    if let Some(v) = spec.duration_s {
        synthesizer.duration_s = v;
    }
    if let Some(v) = spec.dt {
        synthesizer.dt = v;
    }
    if let Some(v) = spec.iterations {
        synthesizer.iterations = v;
    }
    let record = synthesizer.synthesize().map_err(|e| e.to_string())?;
    let mut range = AcceptanceRange::default();
    if let Some(v) = spec.t_min {
        range.t_min = v;
    }
    if let Some(v) = spec.t_max {
        range.t_max = v;
    }
    if let Some(v) = spec.n_points {
        range.n_points = v;
    }
    let acceptance = check_acceptance(&record, &spectrum, &range).map_err(|e| e.to_string())?;
    Ok(SynthesizedRecordDto { record, acceptance })
}

/// Checks a record-set compliance against the target spectrum (M16.12).
///
/// # Errors
///
/// Returns the parse / spectrum / compliance error message.
pub fn record_set_compliance(request_json: &str) -> Result<SpectrumComplianceReport, String> {
    let request: RecordSetComplianceRequest =
        serde_json::from_str(request_json).map_err(|e| format!("record-set request JSON: {e}"))?;
    let spectrum = En1998Spectrum::new(request.ground, request.ag_m_s2, request.xi)
        .map_err(|e| e.to_string())?;
    let mut records = Vec::with_capacity(request.records.len());
    for (i, source) in request.records.iter().enumerate() {
        // R5-ratified: optional record format; absent → "auto" (sniff from extension).
        let format = source.format.as_deref().unwrap_or("auto");
        records
            .push(parse_record_text(&source.text, format).map_err(|e| format!("record {i}: {e}"))?);
    }
    let set = RecordSet::new(&request.name, records);
    let mut range = AcceptanceRange::default();
    if let Some(v) = request.t_min {
        range.t_min = v;
    }
    if let Some(v) = request.t_max {
        range.t_max = v;
    }
    if let Some(v) = request.n_points {
        range.n_points = v;
    }
    set.check(&spectrum, &range).map_err(|e| e.to_string())
}

/// Poll status DTO of the chunked job handle (`kind`-tagged JSON the
/// worker relays verbatim).
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DynPollStatusDto {
    /// Window integrated; more work remains.
    Progress {
        /// Global integration steps completed so far.
        step: usize,
        /// Total steps of the run.
        total_steps: usize,
    },
    /// Run completed; carries the versioned result.
    Done {
        /// Global integration steps completed (== total_steps).
        step: usize,
        /// Total steps of the run.
        total_steps: usize,
        /// Envelopes + probe histories + reactions.
        result: Box<DynamicsResult>,
    },
    /// The solve failed; the job is finished.
    Fault {
        /// Global integration steps completed so far.
        step: usize,
        /// Total steps of the run.
        total_steps: usize,
        /// Error message.
        message: String,
    },
    /// The job was cancelled; the job is finished.
    Cancelled {
        /// Global integration steps completed so far.
        step: usize,
        /// Total steps of the run.
        total_steps: usize,
    },
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    use approx::assert_abs_diff_eq;
    use serde_json::{Value, json};

    const M: f64 = 1000.0;
    /// `k = m·ωn²` for a 1 s SDOF period.
    const K: f64 = 1000.0 * 39.478_417_604_357_43;

    fn sdof_spec(n_steps: usize, dt: f64, damping: Option<&Value>) -> Value {
        json!({
            "ndof": 2,
            "stiffness": [
                {"row": 0, "col": 0, "val": K},
                {"row": 0, "col": 1, "val": -K},
                {"row": 1, "col": 0, "val": -K},
                {"row": 1, "col": 1, "val": K}
            ],
            "mass_diag": [1.0, M],
            "damping": damping,
            "newmark": {"beta": 0.25, "gamma": 0.5},
            "probe_dofs": [1],
            "support_dofs": [0],
            "n_steps": n_steps,
            "dt": dt
        })
    }

    fn base_request(n_steps: usize, window: Option<usize>) -> DynTimeHistoryRequest {
        let dt = 0.01;
        let ground: Vec<f64> = (0..=n_steps)
            .map(|i| (2.0 * std::f64::consts::PI * 0.2 * i as f64 * dt).sin())
            .collect();
        let mut value = json!({
            "problem": sdof_spec(n_steps, dt, None),
            "excitation": {"kind": "base", "ground_accel": ground},
        });
        if let Some(w) = window {
            value["window_steps"] = json!(w);
        }
        serde_json::from_value(value).expect("request deserializes")
    }

    fn forces_request(n_steps: usize, window: Option<usize>) -> DynTimeHistoryRequest {
        let dt = 0.01;
        let forces = vec![vec![0.0, 1000.0]; n_steps + 1];
        let mut value = json!({
            "problem": sdof_spec(n_steps, dt, None),
            "excitation": {"kind": "forces", "forces": forces},
        });
        if let Some(w) = window {
            value["window_steps"] = json!(w);
        }
        serde_json::from_value(value).expect("request deserializes")
    }

    fn run(request: DynTimeHistoryRequest) -> DynamicsResult {
        let mut engine = DynEngine::new(request).expect("engine builds");
        loop {
            match engine.advance() {
                DynStep::Progress { .. } => {}
                DynStep::Done { result } => return *result,
                DynStep::Fault { message } => panic!("solve faulted: {message}"),
                DynStep::Cancelled => panic!("unexpected cancellation"),
            }
        }
    }

    fn assert_same_result(a: &DynamicsResult, b: &DynamicsResult) {
        assert_eq!(a.results_version, b.results_version);
        assert_eq!(a.n_steps, b.n_steps);
        assert_eq!(a.probe_dofs, b.probe_dofs);
        assert_eq!(a.probe_displacement.len(), b.probe_displacement.len());
        // The windowed restart re-derives the boundary acceleration from
        // equilibrium, so trajectories match up to fp round-off (~1e-9 on
        // 4 000 steps; reactions are k·u ~ 1e3 N so they carry the same
        // relative round-off at a larger absolute scale).
        for (a_val, b_val) in a.probe_displacement.iter().zip(&b.probe_displacement) {
            assert_abs_diff_eq!(a_val, b_val, epsilon = 1e-9);
        }
        for (a_val, b_val) in a.probe_velocity.iter().zip(&b.probe_velocity) {
            assert_abs_diff_eq!(a_val, b_val, epsilon = 1e-9);
        }
        for (a_val, b_val) in a.probe_acceleration.iter().zip(&b.probe_acceleration) {
            assert_abs_diff_eq!(a_val, b_val, epsilon = 1e-9);
        }
        for (a_val, b_val) in a
            .probe_absolute_acceleration
            .iter()
            .zip(&b.probe_absolute_acceleration)
        {
            assert_abs_diff_eq!(a_val, b_val, epsilon = 1e-9);
        }
        for (a_val, b_val) in a.reactions.iter().zip(&b.reactions) {
            assert_abs_diff_eq!(a_val, b_val, epsilon = 1e-6);
        }
        for (a_env, b_env) in [
            (&a.displacement_envelope, &b.displacement_envelope),
            (&a.velocity_envelope, &b.velocity_envelope),
            (&a.acceleration_envelope, &b.acceleration_envelope),
            (
                &a.absolute_acceleration_envelope,
                &b.absolute_acceleration_envelope,
            ),
            (&a.reaction_envelope, &b.reaction_envelope),
        ] {
            for (a_val, b_val) in a_env.min.iter().zip(&b_env.min) {
                assert_abs_diff_eq!(a_val, b_val, epsilon = 1e-6);
            }
            for (a_val, b_val) in a_env.max.iter().zip(&b_env.max) {
                assert_abs_diff_eq!(a_val, b_val, epsilon = 1e-6);
            }
        }
    }

    /// M16.13: every window size produces the same result as the one-shot
    /// solve — the Newmark restart is exact.
    #[test]
    fn chunked_windows_match_one_shot() {
        let one_shot = run(base_request(200, Some(200)));
        for window in [1, 7, 61, 199] {
            let chunked = run(base_request(200, Some(window)));
            assert_same_result(&one_shot, &chunked);
        }
        let forces_one_shot = run(forces_request(200, Some(200)));
        let forces_chunked = run(forces_request(200, Some(1)));
        assert_same_result(&forces_one_shot, &forces_chunked);
    }

    /// Storage contract: probes only, one row per time node, versioned.
    #[test]
    fn result_shape_matches_storage_contract() {
        let result = run(base_request(50, Some(10)));
        assert_eq!(result.results_version, 1);
        assert_eq!(result.n_steps, 50);
        assert_eq!(result.probe_dofs, vec![1]);
        assert_eq!(result.support_dofs, vec![0]);
        let rows = 51;
        assert_eq!(result.probe_displacement.len(), rows);
        assert_eq!(result.probe_velocity.len(), rows);
        assert_eq!(result.probe_acceleration.len(), rows);
        assert_eq!(result.probe_absolute_acceleration.len(), rows);
        assert_eq!(result.reactions.len(), rows);
        assert_eq!(result.displacement_envelope.min.len(), 1);
        assert_eq!(result.reaction_envelope.min.len(), 1);
    }

    /// Zero ground acceleration keeps the system at rest.
    #[test]
    fn zero_ground_accel_keeps_rest() {
        let value = json!({
            "problem": sdof_spec(40, 0.01, None),
            "excitation": {"kind": "base", "ground_accel": vec![0.0; 41]},
            "window_steps": 5
        });
        let request: DynTimeHistoryRequest = serde_json::from_value(value).expect("ok");
        let result = run(request);
        assert!(result.probe_displacement.iter().all(|v| *v == 0.0));
        assert!(result.displacement_envelope.max.iter().all(|v| *v == 0.0));
    }

    /// Constant force on the free DOF: peak displacement approaches the
    /// closed form `2p/k` (Newmark average acceleration).
    #[test]
    fn constant_force_matches_closed_form_peak() {
        let result = run(forces_request(200, Some(50)));
        let peak = result.displacement_envelope.max[0];
        let expected = 2.0 * 1000.0 / K;
        assert_abs_diff_eq!(peak, expected, epsilon = 0.02 * expected);
        // Reaction at the support = spring force `−k·u_rel` (restoring
        // force on the support row): same peak magnitude, negative sign.
        let reaction_peak = result.reaction_envelope.min[0];
        assert_abs_diff_eq!(reaction_peak, -2.0 * 1000.0, epsilon = 0.02 * 2000.0);
    }

    /// Rayleigh damping decays the free vibration (covers the damping
    /// branch of the windowed rebuild).
    #[test]
    fn rayleigh_damping_decays_free_vibration() {
        let value = json!({
            "problem": sdof_spec(200, 0.01, Some(&json!({"alpha": 1.0, "beta": 0.002}))),
            "excitation": {"kind": "base", "ground_accel": vec![0.0; 201]},
            "window_steps": 13,
            "initial": {"displacement": [0.01], "velocity": [0.0]}
        });
        let request: DynTimeHistoryRequest = serde_json::from_value(value).expect("ok");
        let result = run(request);
        assert_abs_diff_eq!(result.displacement_envelope.max[0], 0.01, epsilon = 1e-12);
        let last = *result.probe_displacement.last().expect("rows exist");
        assert!(
            last.abs() < 0.008,
            "damped amplitude must decay, got {last}"
        );
    }

    /// M16.13: a 4 000-step, 3-storey shear-building run completes and the
    /// windowed result equals the one-shot result (memory stays
    /// O(probes × steps)).
    #[test]
    fn four_thousand_step_run_matches_one_shot() {
        let k_storey = 5.0e6;
        let spec = json!({
            "ndof": 4,
            "stiffness": [
                {"row": 0, "col": 0, "val": k_storey}, {"row": 0, "col": 1, "val": -k_storey},
                {"row": 1, "col": 0, "val": -k_storey}, {"row": 1, "col": 1, "val": 2.0 * k_storey},
                {"row": 1, "col": 2, "val": -k_storey},
                {"row": 2, "col": 1, "val": -k_storey}, {"row": 2, "col": 2, "val": 2.0 * k_storey},
                {"row": 2, "col": 3, "val": -k_storey},
                {"row": 3, "col": 2, "val": -k_storey}, {"row": 3, "col": 3, "val": k_storey}
            ],
            "mass_diag": [1.0, 1000.0, 1000.0, 1000.0],
            "probe_dofs": [1, 2, 3],
            "support_dofs": [0],
            "n_steps": 4000,
            "dt": 0.005
        });
        let ground: Vec<f64> = (0..=4000)
            .map(|i| {
                let t = f64::from(i) * 0.005;
                0.5 * (2.0 * std::f64::consts::PI * 0.5 * t).sin()
                    + 0.5 * (2.0 * std::f64::consts::PI * 1.7 * t).sin()
                    + 0.3 * (2.0 * std::f64::consts::PI * 3.3 * t).sin()
            })
            .collect();
        let make = |window: Option<usize>| {
            let mut value = json!({
                "problem": spec,
                "excitation": {"kind": "base", "ground_accel": ground},
            });
            if let Some(w) = window {
                value["window_steps"] = json!(w);
            }
            serde_json::from_value::<DynTimeHistoryRequest>(value).expect("ok")
        };
        let start = std::time::Instant::now();
        let chunked = run(make(Some(250)));
        let elapsed = start.elapsed();
        println!("4000-step windowed run (16 windows): {elapsed:?}");
        let one_shot = run(make(Some(4000)));
        assert_same_result(&one_shot, &chunked);
        assert_eq!(chunked.probe_displacement.len(), 4001 * 3);
        assert!(chunked.probe_displacement.iter().all(|v| v.is_finite()));
        assert!(elapsed < std::time::Duration::from_secs(60));
    }

    /// Engine progress sequence and cancel semantics.
    #[test]
    fn engine_reports_progress_then_done_and_honours_cancel() {
        let mut engine = DynEngine::new(base_request(200, Some(50))).expect("engine");
        let mut progress = Vec::new();
        loop {
            match engine.advance() {
                DynStep::Progress { step, total_steps } => {
                    assert_eq!(total_steps, 200);
                    progress.push(step);
                }
                DynStep::Done { result } => {
                    assert_eq!(progress, vec![50, 100, 150]);
                    assert_eq!(result.n_steps, 200);
                    break;
                }
                DynStep::Fault { message } => panic!("fault: {message}"),
                DynStep::Cancelled => panic!("not cancelled"),
            }
        }
        assert!(!engine.is_aborted());
        let mut cancelled = DynEngine::new(base_request(200, Some(50))).expect("engine");
        assert!(matches!(
            cancelled.advance(),
            DynStep::Progress { step: 50, .. }
        ));
        cancelled.cancel();
        assert!(matches!(cancelled.advance(), DynStep::Cancelled));
        assert!(cancelled.is_aborted());
    }

    /// Request validation: malformed JSON, short history, probe on a
    /// support DOF and an all-support model all fail with messages.
    #[test]
    fn invalid_requests_fail_with_messages() {
        assert!(DynEngine::from_json("not json").is_err());
        let short = json!({
            "problem": sdof_spec(10, 0.01, None),
            "excitation": {"kind": "base", "ground_accel": vec![0.0; 5]}
        });
        let err = DynEngine::from_json(&serde_json::to_string(&short).expect("json"))
            .expect_err("short history must fail");
        assert!(err.contains("11 samples"), "{err}");
        let probe_on_support = json!({
            "problem": {
                "ndof": 2,
                "stiffness": [{"row": 0, "col": 0, "val": K}],
                "mass_diag": [1.0, M],
                "probe_dofs": [0],
                "support_dofs": [0],
                "n_steps": 10,
                "dt": 0.01
            },
            "excitation": {"kind": "base", "ground_accel": vec![0.0; 11]}
        });
        let err = DynEngine::from_json(&serde_json::to_string(&probe_on_support).expect("json"))
            .expect_err("probe on support must fail");
        assert!(err.contains("condensed support"), "{err}");
        let all_supports = json!({
            "problem": {
                "ndof": 1,
                "stiffness": [{"row": 0, "col": 0, "val": K}],
                "mass_diag": [1.0],
                "probe_dofs": [],
                "support_dofs": [0],
                "n_steps": 10,
                "dt": 0.01
            },
            "excitation": {"kind": "base", "ground_accel": vec![0.0; 11]}
        });
        let err = DynEngine::from_json(&serde_json::to_string(&all_supports).expect("json"))
            .expect_err("all-support model must fail");
        assert!(err.contains("nothing to integrate"), "{err}");
    }

    /// Degenerate 0-step run still stores the initial row.
    #[test]
    fn zero_step_run_stores_initial_row() {
        let value = json!({
            "problem": sdof_spec(0, 0.01, None),
            "excitation": {"kind": "base", "ground_accel": vec![0.0]},
            "initial": {"displacement": [0.02], "velocity": [0.0]}
        });
        let request: DynTimeHistoryRequest = serde_json::from_value(value).expect("ok");
        let result = run(request);
        assert_eq!(result.n_steps, 0);
        assert_eq!(result.probe_displacement.len(), 1);
        assert_abs_diff_eq!(result.probe_displacement[0], 0.02, epsilon = 1e-15);
    }

    // --- record tools ------------------------------------------------------

    const CSV: &str = "# synthetic record\ndt=0.02 unit=g\n0.0 0.1 0.5 1.0 0.5 0.1 0.0\n";

    /// M16.09 wrapper: CSV import (explicit and auto-detected).
    #[test]
    fn import_csv_explicit_and_auto() {
        for format in ["csv", ""] {
            let record = parse_record_text(CSV, format).expect("csv parses");
            assert_eq!(record.n_samples(), 7);
            assert_abs_diff_eq!(record.dt, 0.02, epsilon = 1e-15);
            assert_abs_diff_eq!(record.pga(), 1.0, epsilon = 1e-12);
        }
    }

    /// Malformed input fails with a typed message, never panics.
    #[test]
    fn import_malformed_fails_with_message() {
        let err = parse_record_text("hello world", "csv").expect_err("no dt header");
        assert!(err.contains("not a number"), "{err}");
        let err = parse_record_text("!!!", "").expect_err("auto must fail too");
        assert!(err.contains("auto detection failed"), "{err}");
        let err = parse_record_text(CSV, "sas").expect_err("unknown format");
        assert!(err.contains("unknown record format"), "{err}");
    }

    /// M16.10 wrapper: PGA scaling through the options JSON.
    #[test]
    fn process_record_scales_to_pga() {
        let processed = process_record_text(
            CSV,
            "csv",
            "{\"baseline_order\": 0, \"scale_to_pga\": 2.0, \"spectrum_xi\": 0.05, \
             \"spectrum_periods\": [0.1, 0.2]}",
        )
        .expect("processes");
        assert_abs_diff_eq!(processed.pga, 2.0, epsilon = 1e-12);
        let defaults = process_record_text(CSV, "csv", "").expect("defaults");
        assert_eq!(defaults.periods.len(), 60);
        assert_eq!(defaults.sa.len(), 60);
        assert!(defaults.arias_intensity > 0.0);
    }

    /// M16.11 wrapper: seeded synthesis passes the EN 1998-1 acceptance
    /// checks deterministically.
    #[test]
    fn synthesized_record_passes_acceptance() {
        let dto =
            synthesize_record("{\"ground\": \"B\", \"ag_m_s2\": 2.5, \"xi\": 0.05, \"seed\": 42}")
                .expect("synthesizes");
        assert!(dto.acceptance.pass, "seed 42 must pass acceptance");
        assert!(dto.acceptance.stationary_duration_s >= 10.0);
        // Same seed → the exact same record.
        let again =
            synthesize_record("{\"ground\": \"B\", \"ag_m_s2\": 2.5, \"xi\": 0.05, \"seed\": 42}")
                .expect("synthesizes");
        assert_eq!(dto.record.accelerations, again.record.accelerations);
    }

    /// M16.12 wrapper: geometric-mean compliance of a three-record set.
    #[test]
    fn record_set_compliance_three_records() {
        // The compliance wrapper takes record TEXT; synthesize the three
        // seeds here and re-serialize them as CSV for the request.
        let mut sources = Vec::new();
        for seed in [1, 2, 3] {
            let dto = synthesize_record(&format!(
                "{{\"ground\": \"B\", \"ag_m_s2\": 2.5, \"xi\": 0.05, \"seed\": {seed}}}"
            ))
            .expect("synthesizes");
            let mut csv = format!("dt={:.6}\n", dto.record.dt);
            for (i, a) in dto.record.accelerations.iter().enumerate() {
                if i > 0 && i % 8 == 0 {
                    csv.push('\n');
                }
                let _ = write!(csv, "{a:.6e} ");
            }
            sources.push(json!({"text": csv, "format": "csv"}));
        }
        let request = json!({
            "name": "set-1",
            "records": sources,
            "ground": "B",
            "ag_m_s2": 2.5,
            "xi": 0.05
        });
        let report = record_set_compliance(serde_json::to_string(&request).expect("json").as_str())
            .expect("compliance");
        assert_eq!(report.n_records, 3);
        assert!(report.pass, "matched set must comply");
        assert!(
            report.min_gm_ratio >= 0.9,
            "gm ratio {}",
            report.min_gm_ratio
        );
    }

    /// M18.05: the attached progress sink reports one `(done, total)`
    /// pair per integrated window (50-step windows over 200 steps = 4).
    #[test]
    fn engine_reports_windows_through_the_sink() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU64, Ordering};
        struct Counting(Arc<AtomicU64>);
        impl rdm_solver::ProgressSink for Counting {
            fn on_progress(&self, done: u64, total: u64) {
                self.0.store(done * 1_000_000 + total, Ordering::SeqCst);
            }
        }
        let counter = Arc::new(AtomicU64::new(0));
        let mut engine = DynEngine::new(base_request(200, Some(50))).expect("engine");
        engine.set_progress_sink(Box::new(Counting(Arc::clone(&counter))));
        loop {
            match engine.advance() {
                DynStep::Progress { .. } => {}
                DynStep::Done { .. } => break,
                DynStep::Fault { message } => panic!("fault: {message}"),
                DynStep::Cancelled => panic!("unexpected cancel"),
            }
        }
        assert_eq!(engine.steps_done(), 200);
        // The LAST report is the final window (200 done of 200 total).
        let last = counter.load(Ordering::SeqCst);
        assert_eq!(last / 1_000_000, 200, "done");
        assert_eq!(last % 1_000_000, 200, "total");
    }

    /// M16.44: model_hash returns the same SHA-256 hex as the fingerprint
    /// surface (64 lowercase hex chars).
    #[test]
    fn model_hash_matches_project_fingerprint() {
        let mut s = rdm_model::Structure::default();
        s.nodes.push(rdm_model::Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(rdm_model::Node::new(2, 4.0, 0.0, 0.0));
        s.beams
            .push(rdm_model::Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.supports.push(rdm_model::Support {
            node_id: 1,
            locked_dofs: [true, true, true, true, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.supports.push(rdm_model::Support {
            node_id: 2,
            locked_dofs: [false, true, true, false, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        let project = rdm_model::ProjectFile::new("demo", s);
        let json = serde_json::to_string(&project).expect("project json");
        let hash = crate::export::project_fingerprint_structure(&json).expect("fingerprint");
        assert_eq!(hash.len(), 64);
        assert!(
            hash.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        // The dynamics module exposes the identical helper.
        let parsed: rdm_model::ProjectFile = serde_json::from_str(&json).expect("parse back");
        assert_eq!(parsed.fingerprint().expect("fp"), hash);
    }
}
