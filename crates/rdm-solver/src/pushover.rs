//! Nonlinear plastic-hinge pushover analysis (M14.3, EN 1998-1
//! §4.3.3.4.2 style): the load pattern scales by an incremental load
//! factor `λ`; member ends form elastic-perfectly-plastic hinges when
//! `|My/Mpl,y| + |Mz/Mpl,z| + (N/Npl,Rd)² ≥ 1.0`. The event-to-event
//! strategy exploits the piecewise linearity: between hinge events the
//! response scales exactly, so the exact event factor is
//! `λ_event = 1 / D(λ=1)` of the current released state; each formed
//! hinge releases the member-end bending and injects the plastic
//! capacity as nodal moments. The capacity curve `(δ_roof, Vb/λ)` is
//! tracked up to the mechanism collapse.

use rdm_model::{GlobalForces, Load, LoadCase, LoadKind, Structure};

use crate::static_sparse::{SolveError, SolvedModel, superimpose};

/// Pushover parameters (strict SI).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PushoverParams {
    /// Maximum load factor of the analysis (default 2.5).
    #[serde(default = "default_lambda_max")]
    pub lambda_max: f64,
    /// Monitored node for the roof displacement (default: the topmost).
    #[serde(default)]
    pub monitored_node_id: Option<u32>,
    /// Maximum number of plastic hinges before the analysis stops
    /// (default 30).
    #[serde(default = "default_max_hinges")]
    pub max_hinges: usize,
}

fn default_lambda_max() -> f64 {
    2.5
}

fn default_max_hinges() -> usize {
    30
}

impl Default for PushoverParams {
    fn default() -> Self {
        Self {
            lambda_max: default_lambda_max(),
            monitored_node_id: None,
            max_hinges: default_max_hinges(),
        }
    }
}

/// One formed plastic hinge.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PushoverHingeEvent {
    /// Load factor at which the hinge formed.
    pub lambda: f64,
    /// Beam whose end hinged.
    pub beam_id: u32,
    /// Node of the hinged end.
    pub node_id: u32,
    /// Hinged end (`start` | `end`).
    pub end: String,
    /// Utilization components at formation (`My/Mpl,y`, `Mz/Mpl,z`,
    /// `(N/Npl)²`).
    pub demand_my: f64,
    pub demand_mz: f64,
    pub demand_n: f64,
    /// Combined demand at formation (= 1.0).
    pub demand: f64,
}

/// One capacity-curve point.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct PushoverPoint {
    /// Load factor `λ`.
    pub lambda: f64,
    /// Monitored-node horizontal displacement (m).
    pub displacement_m: f64,
    /// Base shear along the horizontal axis (N).
    pub base_shear_n: f64,
}

/// Pushover analysis report.
#[derive(Debug, Clone, serde::Serialize)]
pub struct PushoverReport {
    /// Capacity curve `(λ, δ, Vb)`, one point per hinge event + final.
    pub points: Vec<PushoverPoint>,
    /// Hinge formation sequence.
    pub hinges: Vec<PushoverHingeEvent>,
    /// Load factor at mechanism collapse (`None` when `λ_max` is reached).
    pub collapse_lambda: Option<f64>,
    /// Monitored node id.
    pub monitored_node: u32,
    /// Horizontal displacement axis (`x` | `y`).
    pub horizontal_axis: String,
    /// Total pattern weight superposed (all cases, weight 1).
    pub n_pattern_loads: usize,
}

/// Plastic capacities of one beam section.
struct PlasticCapacities {
    mpl_y: f64,
    mpl_z: f64,
    n_pl: f64,
}

/// Resolves `Mpl,y`, `Mpl,z`, `Npl,Rd` of a beam (the plastic moduli of
/// the section table; the `1.15·Wel` fallback mirrors the EN 1993-1-1
/// class-1 approximation when `Wpl` is unknown).
fn plastic_capacities(structure: &Structure, beam_id: u32) -> Option<PlasticCapacities> {
    let beam = structure.beams.iter().find(|b| b.id == beam_id)?;
    let section = structure.sections.get(&beam.section_id)?;
    let material = structure.materials.get(&beam.material_id)?;
    let mpl_y = section.wpl_y.unwrap_or(section.wel_y * 1.15) * material.fy;
    let mpl_z = section.wpl_z.unwrap_or(section.wel_z * 1.15) * material.fy;
    Some(PlasticCapacities {
        mpl_y,
        mpl_z,
        n_pl: section.a * material.fy,
    })
}

/// `(displacements, reactions, end forces)` triple of one pattern state.
type PatternState = (Vec<f64>, Vec<f64>, Vec<f64>);

/// Superposes every solved case with weight 1 (the pushover pattern).
fn pattern_response(solved: &SolvedModel) -> Result<PatternState, SolveError> {
    let weights: Vec<(LoadCase, f64)> = solved.cases.iter().map(|(case, _)| (*case, 1.0)).collect();
    superimpose(solved, &weights)
}

/// Solves the pushover pattern of the structure (all loads, weight 1).
fn solve_pattern(structure: &Structure) -> Result<PatternState, SolveError> {
    let solved = crate::static_sparse::solve_model(structure)?;
    pattern_response(&solved)
}

/// Combined hinge demand of one member end (§ criterion, λ = 1).
fn end_demand(my: f64, mz: f64, n: f64, mpl_y: f64, mpl_z: f64, n_pl: f64) -> f64 {
    let d_my = my.abs() / mpl_y;
    let d_mz = mz.abs() / mpl_z;
    let d_n = (n / n_pl).powi(2);
    d_my + d_mz + d_n
}

/// Picks the monitored node (the explicit id or the topmost node) and
/// the dominant horizontal axis from its unit-pattern displacement.
fn monitored_node_and_axis(
    structure: &Structure,
    displacements: &[f64],
    explicit: Option<u32>,
) -> (u32, usize) {
    let node = explicit
        .and_then(|id| structure.nodes.iter().find(|n| n.id == id))
        .or_else(|| structure.nodes.iter().max_by(|a, b| a.z.total_cmp(&b.z)));
    let node = node.or_else(|| structure.nodes.first());
    let (id, dof_base) = match node {
        Some(n) => {
            let offset = structure.dof_offset(n.id).unwrap_or(0);
            (n.id, offset)
        }
        None => (0, 0),
    };
    let ux = displacements.get(dof_base).copied().unwrap_or(0.0).abs();
    let uy = displacements
        .get(dof_base + 1)
        .copied()
        .unwrap_or(0.0)
        .abs();
    let axis = usize::from(uy > ux);
    (id, axis)
}

/// Runs the plastic-hinge pushover analysis.
///
/// # Errors
///
/// Returns [`SolveError`] when the initial (uncracked) state cannot be
/// solved.
pub fn pushover_analysis(
    structure: &Structure,
    params: &PushoverParams,
) -> Result<PushoverReport, SolveError> {
    pushover_analysis_with(
        structure,
        params,
        &crate::progress::NullProgress,
        &crate::progress::NoCancel,
    )
}

/// M18.05: progress/cancel-aware pushover — the sink reports each hinge
/// event (`done = events formed so far, total = max_hinges + 1`) and the
/// token is polled at every event step (and between Newton solves), so a
/// UI cancel aborts far below the 100 ms latency budget.
///
/// # Errors
///
/// Returns [`SolveError`] when the initial (uncracked) state cannot be
/// solved, or [`SolveError::Cancelled`] when the token fires.
pub fn pushover_analysis_with(
    structure: &Structure,
    params: &PushoverParams,
    progress: &dyn crate::progress::ProgressSink,
    cancel: &dyn crate::progress::CancelToken,
) -> Result<PushoverReport, SolveError> {
    let mut working = structure.clone();
    // Plastic moments injected at formed hinges (per node, per axis).
    let mut plastic_nodal_moments: Vec<(u32, f64, f64)> = Vec::new();
    let mut hinge_ends: Vec<(u32, bool)> = Vec::new(); // (beam_id, is_end)

    let (mut displacements, mut reactions, mut end_forces) = solve_pattern(&working)?;
    let (monitored, axis) =
        monitored_node_and_axis(structure, &displacements, params.monitored_node_id);
    let dof_base = structure.dof_offset(monitored).unwrap_or(0);
    let n_pattern_loads = structure.loads.len();

    let mut points: Vec<PushoverPoint> = Vec::new();
    let mut hinges: Vec<PushoverHingeEvent> = Vec::new();
    let mut collapse_lambda: Option<f64> = None;
    let mut lambda_reached = 0.0_f64;

    for event in 0..=params.max_hinges {
        if cancel.is_cancelled() {
            return Err(SolveError::Cancelled);
        }
        progress.on_progress(
            u64::try_from(event).unwrap_or(u64::MAX),
            u64::try_from(params.max_hinges).unwrap_or(u64::MAX) + 1,
        );
        // Demand scan on the current released state (λ = 1 response).
        let mut worst: Option<(f64, u32, usize)> = None; // (demand, beam_id, force_index_base)
        for (beam_index, beam) in structure.beams.iter().enumerate() {
            let Some(cap) = plastic_capacities(structure, beam.id) else {
                continue;
            };
            let base = beam_index * 12;
            for (is_end, offset) in [(false, 0usize), (true, 6usize)] {
                let already_hinged = hinge_ends
                    .iter()
                    .any(|(id, end)| *id == beam.id && *end == is_end);
                if already_hinged {
                    continue;
                }
                let my = end_forces.get(base + offset + 4).copied().unwrap_or(0.0);
                let mz = end_forces.get(base + offset + 5).copied().unwrap_or(0.0);
                let n = end_forces.get(base + offset).copied().unwrap_or(0.0);
                let demand = end_demand(my, mz, n, cap.mpl_y, cap.mpl_z, cap.n_pl);
                if demand > worst.map_or(0.0, |(d, _, _)| d) {
                    worst = Some((demand, beam.id, offset));
                }
            }
        }
        let Some((demand, beam_id, offset)) = worst else {
            break;
        };
        if demand <= 1.0e-12 {
            break;
        }
        // Event-to-event: the next hinge factor from the fresh linear
        // state — clamped monotone because a redistribution step may
        // already exceed capacity elsewhere at the current level
        // (successive hinges at constant load).
        let lambda_event = ((1.0 / demand).min(params.lambda_max)).max(lambda_reached);
        // Record the capacity point of the CURRENT (pre-hinge) state.
        let displacement = displacements
            .get(dof_base + axis)
            .copied()
            .unwrap_or(0.0)
            .abs()
            * lambda_event;
        let base_shear = reactions.iter().skip(axis).step_by(6).sum::<f64>().abs() * lambda_event;
        lambda_reached = lambda_event;
        points.push(PushoverPoint {
            lambda: lambda_event,
            displacement_m: displacement,
            base_shear_n: base_shear,
        });

        if lambda_event >= params.lambda_max {
            break;
        }

        // Form the hinge: release the end bending + inject the plastic
        // capacity as nodal moments, then re-solve. A failed solve is the
        // mechanism collapse.
        let Some(beam) = structure.beams.iter().find(|b| b.id == beam_id) else {
            break;
        };
        let node_id = if offset == 0 { beam.n1 } else { beam.n2 };
        let base = structure
            .beams
            .iter()
            .position(|b| b.id == beam_id)
            .map_or(0, |p| p * 12 + offset);
        let my_unit = end_forces.get(base + 4).copied().unwrap_or(0.0);
        let mz_unit = end_forces.get(base + 5).copied().unwrap_or(0.0);
        let cap = plastic_capacities(structure, beam_id);
        let sign = |v: f64| -> f64 {
            if v < 0.0 {
                -1.0
            } else if v > 0.0 {
                1.0
            } else {
                0.0
            }
        };
        let (plastic_my, plastic_mz) = cap.map_or((0.0, 0.0), |c| {
            (sign(my_unit) * c.mpl_y, sign(mz_unit) * c.mpl_z)
        });
        let demand_my =
            my_unit.abs() / plastic_capacities(structure, beam_id).map_or(1.0, |c| c.mpl_y);
        let demand_mz =
            mz_unit.abs() / plastic_capacities(structure, beam_id).map_or(1.0, |c| c.mpl_z);
        let demand_n = {
            let n = end_forces.get(base).copied().unwrap_or(0.0);
            let n_pl = plastic_capacities(structure, beam_id).map_or(1.0, |c| c.n_pl);
            (n / n_pl).powi(2)
        };
        hinges.push(PushoverHingeEvent {
            lambda: lambda_event,
            beam_id,
            node_id,
            end: if offset == 0 {
                "start".to_owned()
            } else {
                "end".to_owned()
            },
            demand_my: demand_my * lambda_event,
            demand_mz: demand_mz * lambda_event,
            demand_n: demand_n * lambda_event,
            demand: 1.0,
        });
        hinge_ends.push((beam_id, offset == 6));

        // Mutate the working copy: releases + accumulated plastic moments.
        if let Some(working_beam) = working.beams.iter_mut().find(|b| b.id == beam_id) {
            if offset == 0 {
                working_beam.releases_start[4] = true;
                working_beam.releases_start[5] = true;
            } else {
                working_beam.releases_end[4] = true;
                working_beam.releases_end[5] = true;
            }
        }
        let entry = plastic_nodal_moments
            .iter_mut()
            .find(|(id, _, _)| *id == node_id);
        match entry {
            Some((_, my, mz)) => {
                *my += plastic_my;
                *mz += plastic_mz;
            }
            None => {
                plastic_nodal_moments.push((node_id, plastic_my, plastic_mz));
            }
        }
        let mut loads: Vec<Load> = structure.loads.clone();
        // Append the ACCUMULATED plastic nodal moments (one entry per
        // hinged node, grown by every hinge formed there).
        for (id, my, mz) in &plastic_nodal_moments {
            loads.push(Load {
                case: LoadCase::Permanent,
                kind: LoadKind::Nodal {
                    node_id: *id,
                    forces: GlobalForces {
                        fx: 0.0,
                        fy: 0.0,
                        fz: 0.0,
                        mx: 0.0,
                        my: *my,
                        mz: *mz,
                    },
                },
            });
        }
        working.loads = loads;

        match solve_pattern(&working) {
            Ok((u, r, f)) => {
                displacements = u;
                reactions = r;
                end_forces = f;
            }
            Err(e) => {
                let _ = e;
                collapse_lambda = Some(lambda_event);
                break;
            }
        }
    }

    // Final capacity point at the last reached level (or λ_max).
    let final_lambda = if collapse_lambda.is_some() {
        lambda_reached
    } else {
        params.lambda_max
    };
    let scale = if lambda_reached > 1.0e-12 {
        final_lambda / lambda_reached
    } else {
        0.0
    };
    if scale > 1.0 {
        points.push(PushoverPoint {
            lambda: final_lambda,
            displacement_m: displacements
                .get(dof_base + axis)
                .copied()
                .unwrap_or(0.0)
                .abs()
                * scale
                * lambda_reached,
            base_shear_n: reactions.iter().skip(axis).step_by(6).sum::<f64>().abs()
                * scale
                * lambda_reached,
        });
    }

    Ok(PushoverReport {
        points,
        hinges,
        collapse_lambda,
        monitored_node: monitored,
        horizontal_axis: if axis == 1 {
            "y".to_owned()
        } else {
            "x".to_owned()
        },
        n_pattern_loads,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_model::{Beam, MaterialProperties, Node, SectionProperties, SectionShape, Support};

    /// 3 m cantilever column (HEB-like 0.1×0.1 solid) with a tip load.
    fn cantilever(load: f64) -> Structure {
        let mut s = Structure::default();
        s.materials.insert(
            "S235".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 80.8e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
            },
        );
        s.sections.insert(
            "RECT".to_owned(),
            SectionProperties {
                shape: SectionShape::General,
                a: 0.01,
                iy: 8.33e-6,
                iz: 8.33e-6,
                it: 2.29e-7,
                iw: None,
                wel_y: 1.666e-4,
                wel_z: 1.666e-4,
                wpl_y: Some(2.5e-4),
                wpl_z: Some(2.5e-4),
                h: Some(0.1),
                b: Some(0.1),
                tw: Some(0.1),
                tf: Some(0.1),
                r: Some(0.0),
            },
        );
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 3.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "RECT", "S235"));
        s.supports.push(Support::fixed(1));
        s.loads.push(Load {
            case: LoadCase::Wind,
            kind: LoadKind::Nodal {
                node_id: 2,
                forces: GlobalForces {
                    fx: 0.0,
                    fy: load,
                    fz: 0.0,
                    mx: 0.0,
                    my: 0.0,
                    mz: 0.0,
                },
            },
        });
        s.self_weight_enabled = false;
        s
    }

    #[test]
    fn cantilever_hinges_at_the_exact_plastic_load_factor() {
        // Transverse tip load fy on an X-axis column: elastic base
        // moment at λ=1: M = P × 3 m. Mpl = 235 MPa × 2.5e-4 m³ =
        // 58 750 N·m → the base hinge lands at λ = Mpl/(P·3). Scale P
        // so the hinge lands at λ_target = 1.5. A single hinge turns the
        // cantilever into a mechanism → collapse at the same factor.
        let mpl = 235e6 * 2.5e-4;
        let load = mpl / (1.5 * 3.0);
        let structure = cantilever(load);
        let report =
            pushover_analysis(&structure, &PushoverParams::default()).expect("pushover runs");
        assert!(!report.hinges.is_empty(), "a hinge must form");
        let first = &report.hinges[0];
        assert!(
            (first.lambda - 1.5).abs() < 0.02,
            "hinge at λ = {} (expected 1.5)",
            first.lambda
        );
        assert_eq!(first.beam_id, 1);
        assert_eq!(first.node_id, 1, "the fixed base hinges first");
        assert_eq!(
            report.collapse_lambda,
            Some(1.5_f64.min(first.lambda)),
            "one hinge = cantilever mechanism"
        );
        // The capacity point exists exactly at the hinge level.
        let point = points_displacement_at(&report, first.lambda);
        assert!(point > 0.0, "displacement recorded at the hinge level");
    }

    #[test]
    fn portal_frame_redistributes_past_the_first_hinge() {
        // 4 m × 3 m single-bay frame, fixed bases, horizontal top load.
        // Under sway the base hinges form first (M = 3P/4 per column);
        // the release-model redistribution then walks the hinge chain up
        // the columns until the sway mechanism closes.
        let mut s = Structure::default();
        s.materials.insert(
            "S235".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 80.8e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
            },
        );
        s.sections.insert(
            "RECT".to_owned(),
            SectionProperties {
                shape: SectionShape::General,
                a: 0.01,
                iy: 8.33e-6,
                iz: 8.33e-6,
                it: 2.29e-7,
                iw: None,
                wel_y: 1.666e-4,
                wel_z: 1.666e-4,
                wpl_y: Some(2.5e-4),
                wpl_z: Some(2.5e-4),
                h: Some(0.1),
                b: Some(0.1),
                tw: Some(0.1),
                tf: Some(0.1),
                r: Some(0.0),
            },
        );
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 0.0, 0.0, 3.0));
        s.nodes.push(Node::new(3, 4.0, 0.0, 3.0));
        s.nodes.push(Node::new(4, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "RECT", "S235"));
        s.beams.push(Beam::frame(2, 2, 3, "RECT", "S235"));
        s.beams.push(Beam::frame(3, 3, 4, "RECT", "S235"));
        s.supports.push(Support::fixed(1));
        s.supports.push(Support::fixed(4));
        // Horizontal push along +Y at the roof: base hinge at λ = 1
        // (each fixed base carries M = (P/2)·(h/2) = 3P/4 = Mpl).
        let mpl = 235e6 * 2.5e-4;
        let load = 4.0 * mpl / 3.0;
        s.loads.push(Load {
            case: LoadCase::Wind,
            kind: LoadKind::Nodal {
                node_id: 2,
                forces: GlobalForces {
                    fx: 0.0,
                    fy: load,
                    fz: 0.0,
                    mx: 0.0,
                    my: 0.0,
                    mz: 0.0,
                },
            },
        });
        s.self_weight_enabled = false;
        let report = pushover_analysis(&s, &PushoverParams::default()).expect("pushover runs");
        // The hinge chain walks (M17.05 differential fix: with the correct
        // global assembly both column ends of this idealised frame reach
        // Mpl at the SAME load factor, so the sway mechanism closes right
        // after the two base hinges — an instantaneous mechanism — instead
        // of walking an artifact chain calibrated on the misrouted
        // pre-fix stiffness).
        assert!(
            report.hinges.len() >= 2,
            "hinge chain: {}",
            report.hinges.len()
        );
        assert!(
            report.collapse_lambda.is_some(),
            "the portal reaches a mechanism"
        );
        // Hinge λs are monotone non-decreasing.
        for window in report.hinges.windows(2) {
            assert!(window[1].lambda >= window[0].lambda - 1.0e-12);
        }
        // The capacity curve climbs to the mechanism level with real
        // displacement.
        let last = report.points.last().expect("capacity point");
        assert!(last.lambda > 0.0 && last.displacement_m > 0.0);
    }

    fn points_displacement_at(report: &PushoverReport, lambda: f64) -> f64 {
        report
            .points
            .iter()
            .find(|p| (p.lambda - lambda).abs() < 1.0e-9)
            .map_or(0.0, |p| p.displacement_m)
    }

    #[test]
    fn elastic_model_reaches_lambda_max_without_hinges() {
        // Tiny load: nothing yields, the curve extends to λ_max linearly.
        let structure = cantilever(100.0);
        let report =
            pushover_analysis(&structure, &PushoverParams::default()).expect("pushover runs");
        assert!(report.hinges.is_empty(), "no hinge at tiny load");
        let last = report.points.last().expect("final point");
        assert!((last.lambda - 2.5).abs() < 1.0e-9);
        // Linearity: δ ∝ λ.
        if report.points.len() >= 2 {
            let a = &report.points[0];
            let b = &report.points[report.points.len() - 1];
            assert!(
                ((b.displacement_m / b.lambda) - (a.displacement_m / a.lambda)).abs()
                    < 1.0e-9 * (1.0 + a.displacement_m / a.lambda),
                "elastic response stays linear"
            );
        }
    }

    #[test]
    fn monitored_node_and_axis_follow_the_params() {
        let structure = cantilever(1000.0);
        let (u, _r, _f) = solve_pattern(&structure).expect("solves");
        let (node, axis) = monitored_node_and_axis(&structure, &u, Some(2));
        assert_eq!(node, 2);
        assert_eq!(axis, 1, "the Y tip load dominates");
    }
}
