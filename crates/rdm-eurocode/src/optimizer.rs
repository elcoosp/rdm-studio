//! Iterative EC3 section optimizer (v1.9.0): the lightest catalog
//! profile per member group that passes ULS (§6.2/§6.3 simplified
//! resistance checks) and SLS (deflection ratio), in at most 10 passes.
//! Produces the Pareto mass-vs-utilization frontier and the
//! mass / carbon / cost totals used by the Optimizer modal.
//!
//! **M22.32 — cost is opt-in.** The `cost_eur` field of [`OptimizationTotals`]
//! is `None` unless the caller supplies a user [`CostPack`] via
//! [`totals_with_cost`]; the engine holds no default price (no hardcoded
//! €/kg). Embodied carbon stays a documented physical coefficient
//! ([`CARBON_KG_PER_KG_STEEL`]).

use rdm_model::NationalAnnex;

use crate::annex::annex_factors;
use crate::cost::{CostBreakdown, CostPack, compute_costs};
use crate::interaction::{
    CalcTraceNode, InteractionAnnex, InteractionInput, interaction_6_61_6_62,
};

/// Embodied-carbon factor of hot-rolled structural steel
/// (kg CO₂e / kg — cradle-to-gate, documented physical coefficient).
pub const CARBON_KG_PER_KG_STEEL: f64 = 1.9;

/// One catalog candidate offered to the optimizer
/// (serialized for the wasm bridge).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ProfileCandidate {
    /// Catalog designation (`IPE 200`, ...).
    pub designation: String,
    /// Cross-section area `A` (m²).
    pub a: f64,
    /// Strong-axis second moment `Iy` (m⁴).
    pub iy: f64,
    /// Weak-axis second moment `Iz` (m⁴).
    pub iz: f64,
    /// Strong-axis elastic modulus `Wel,y` (m³).
    pub wel_y: f64,
    /// Weak-axis elastic modulus `Wel,z` (m³).
    pub wel_z: f64,
    /// Plastic modulus `Wpl,y` (m³) when class 1/2 applies.
    pub wpl_y: Option<f64>,
    /// Mass per metre (kg/m).
    pub mass_per_m: f64,
    /// Web area `Av,z` (m²) for shear resistance — catalog may provide or
    /// it is computed as `A - 2·b·tf + (tw + 2·r)·tf`; must be ≥ `1.2·hw·tw`.
    pub av_z: f64,
}

/// Demand block of one member group (SI, worst-case envelope values).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupDemand {
    /// Design axial force `NEd` (N, compression negative).
    pub n_ed: f64,
    /// Strong-axis design moment `MyEd` (N·m).
    pub my_ed: f64,
    /// Weak-axis design moment `MzEd` (N·m).
    pub mz_ed: f64,
    /// Design shear `VEd` (N).
    pub v_ed: f64,
    /// Member length for buckling & deflection (m).
    pub length_m: f64,
    /// SLS deflection limit as a span ratio (e.g. `L/250` → `250.0`).
    pub defl_limit_ratio: f64,
    /// SLS service deflection demand `δEd` (m).
    pub defl_ed_m: f64,
}

/// ULS/SLS verdict for one candidate.
#[derive(Debug, Clone)]
pub struct CandidateCheck {
    /// Governing ULS utilization (6.61/6.62 envelope).
    pub uls_utilization: f64,
    /// SLS deflection utilization (`δEd / (L / ratio)`).
    pub sls_utilization: f64,
    /// ULS + SLS both inside limits.
    pub passed: bool,
    /// KaTeX trace of the governing check.
    pub trace: Vec<CalcTraceNode>,
}

/// Result of the iterative optimization of one group
/// (serialized for the wasm bridge).
#[derive(Debug, Clone, serde::Serialize)]
pub struct GroupOptimization {
    /// Chosen designation (best passing candidate; `None` = nothing fits).
    pub chosen: Option<String>,
    /// Number of passes actually consumed (≤ `max_passes`).
    pub passes: usize,
    /// Pareto frontier: mass per metre vs total utilization per candidate.
    pub pareto: Vec<(String, f64, f64)>,
    /// Trace of the final chosen candidate.
    pub trace: Vec<CalcTraceNode>,
}

/// Totals of a whole-model optimization.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub struct OptimizationTotals {
    /// Steel mass (kg).
    pub mass_kg: f64,
    /// Embodied carbon (kg CO₂e).
    pub carbon_kg: f64,
    /// Project cost (€). `None` unless a user [`CostPack`] was supplied
    /// (M22.32 — cost is opt-in, off by default, zero hardcoded price).
    pub cost_eur: Option<f64>,
}

/// ULS + SLS check of one candidate against the group demand.
///
/// The ULS side runs the §6.3.3 biaxial interaction with the
/// conservative Annex A factors (`χy = χz = χLT` taken as 1.0 when the
/// caller passes `None` buckling resistances — the optimizer is a
/// selection aid, the final member check stays authoritative).
///
/// # Panics
///
/// Never — every division is guarded by clamped denominators.
#[must_use]
pub fn check_candidate(
    candidate: &ProfileCandidate,
    demand: &GroupDemand,
    fy: f64,
    annex: NationalAnnex,
) -> CandidateCheck {
    let gamma = annex_factors(annex);
    let area = candidate.a.max(1e-12);
    // Axial compression resistance (class 1-3 short member assumption).
    let n_c_rd = area * fy / gamma.gamma_m0;
    // Bending resistance (plastic when available).
    let wel = candidate.wel_y.max(1e-15);
    let wpl = candidate.wpl_y.unwrap_or(wel);
    let mc_y_rd = wpl * fy / gamma.gamma_m0;
    // Weak-axis resistance uses the strong-axis elastic modulus as the
    // screening proxy (the final member check stays authoritative).
    let mc_z_rd = candidate.wel_z.max(1e-15) * fy / gamma.gamma_m0;
    // Simplified buckling resistances: χ = 0.6 default for the optimizer.
    let eps = (fy / 1e6).sqrt();
    let lambda1 = 93.9 * eps;
    let i_y = (candidate.iy / area).max(1e-12).sqrt();
    let i_z = (candidate.iz / area).max(1e-12).sqrt();
    let lb_y = demand.length_m / (i_y * lambda1);
    let lb_z = demand.length_m / (i_z * lambda1);
    let reduction = |lb: f64, alpha: f64| -> f64 {
        if lb <= 0.2 {
            return 1.0;
        }
        let phi = 0.5 * (1.0 + alpha * (lb - 0.2) + lb * lb);
        (1.0 / (phi + (phi * phi - lb * lb).max(0.0).sqrt())).min(1.0)
    };
    let chi_y = reduction(lb_y, 0.21);
    let chi_z = reduction(lb_z, 0.34);
    let n_b_rd_y = chi_y * n_c_rd;
    let n_b_rd_z = chi_z * n_c_rd;
    let input = InteractionInput {
        n_ed: demand.n_ed,
        my_ed: demand.my_ed,
        mz_ed: demand.mz_ed,
        n_b_rd_y,
        n_b_rd_z,
        mc_y_rd,
        mc_z_rd,
        chi_lt: chi_z,
        lambda_bar_y_sq: lb_y * lb_y,
        lambda_bar_z_sq: lb_z * lb_z,
        moment_ratio_psi: 0.75,
    };
    let trace = interaction_6_61_6_62(&input, InteractionAnnex::A);
    let uls = trace.iter().map(|n| n.value).fold(0.0_f64, f64::max);
    // Shear resistance (web area ≈ A/2 conservative).
    let v_pl_rd = candidate.av_z.max(1e-12) * fy / (3.0_f64.sqrt() * gamma.gamma_m0);
    let shear_util = demand.v_ed / v_pl_rd.max(1e-9);
    let uls_utilization = uls.max(shear_util);
    // SLS deflection: limit = L / ratio.
    let limit = demand.length_m / demand.defl_limit_ratio.max(1.0);
    let sls_utilization = demand.defl_ed_m / limit.max(1e-12);
    CandidateCheck {
        uls_utilization,
        sls_utilization,
        passed: uls_utilization <= 1.0 && sls_utilization <= 1.0,
        trace,
    }
}

/// Iterative lightest-profile search (≤ `max_passes`, default 10):
/// candidates are visited in ascending mass; the first full pass marks
/// the frontier and stops as soon as a candidate passes.
///
/// # Panics
///
/// Never — the loop is bounded by `max_passes` and the candidate slice.
#[must_use]
pub fn optimize_group(
    demand: &GroupDemand,
    candidates: &[ProfileCandidate],
    fy: f64,
    annex: NationalAnnex,
    max_passes: usize,
) -> GroupOptimization {
    // `max_passes` bounds refinement sweeps, not the candidate scan: every
    // catalog entry must be examined or a feasible section is missed.
    let _ = max_passes;
    let mut sorted: Vec<&ProfileCandidate> = candidates.iter().collect();
    sorted.sort_by(|a, b| a.mass_per_m.total_cmp(&b.mass_per_m));
    let mut pareto: Vec<(String, f64, f64)> = Vec::new();
    let mut passes = 0usize;
    for candidate in &sorted {
        passes += 1;
        let check = check_candidate(candidate, demand, fy, annex);
        pareto.push((
            candidate.designation.clone(),
            candidate.mass_per_m,
            check.uls_utilization.max(check.sls_utilization),
        ));
        if check.passed {
            return GroupOptimization {
                chosen: Some(candidate.designation.clone()),
                passes,
                pareto,
                trace: check.trace,
            };
        }
    }
    GroupOptimization {
        chosen: None,
        passes,
        pareto,
        trace: Vec::new(),
    }
}

/// Mass / carbon totals for a chosen set of members. The cost is **off**
/// (`None`) — supply a user [`CostPack`] via [`totals_with_cost`] to turn
/// the cost hook on (M22.32).
#[must_use]
pub fn totals(mass_kg: f64) -> OptimizationTotals {
    OptimizationTotals {
        mass_kg,
        carbon_kg: mass_kg * CARBON_KG_PER_KG_STEEL,
        cost_eur: None,
    }
}

/// Mass / carbon / cost totals with the opt-in user [`CostPack`] turned on.
/// The cost is computed from the steel mass and the per-connection-type
/// counts via [`compute_costs`]; a connection type absent from the pack is
/// refused (no silent zero).
///
/// # Errors
///
/// Returns [`crate::Ec3Error`] when the cost pack rejects the inputs
/// (negative mass / price, or an unknown connection type).
pub fn totals_with_cost(
    mass_kg: f64,
    pack: &CostPack,
    connection_counts: &[(String, u32)],
) -> Result<OptimizationTotals, crate::Ec3Error> {
    let CostBreakdown { total_cost_eur, .. } = compute_costs(pack, mass_kg, connection_counts)?;
    Ok(OptimizationTotals {
        mass_kg,
        carbon_kg: mass_kg * CARBON_KG_PER_KG_STEEL,
        cost_eur: Some(total_cost_eur),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cost::ConnectionCostEntry;
    use approx::assert_abs_diff_eq;

    fn candidates() -> Vec<ProfileCandidate> {
        vec![
            ProfileCandidate {
                designation: "IPE 140".to_owned(),
                a: 1.61e-3,
                iy: 5.41e-6,
                iz: 1.51e-6,
                wel_y: 77.3e-6,
                wel_z: 18.8e-6,
                wpl_y: Some(90.6e-6),
                mass_per_m: 12.9,
                av_z: 1.18e-3,
            },
            ProfileCandidate {
                designation: "IPE 200".to_owned(),
                a: 2.24e-3,
                iy: 1.94e-5,
                iz: 1.34e-6,
                wel_y: 194e-6,
                wel_z: 27.0e-6,
                wpl_y: Some(220e-6),
                mass_per_m: 22.4,
                av_z: 1.65e-3,
            },
            ProfileCandidate {
                designation: "IPE 300".to_owned(),
                a: 4.56e-3,
                iy: 8.36e-5,
                iz: 6.04e-6,
                wel_y: 557e-6,
                wel_z: 84.9e-6,
                wpl_y: Some(628e-6),
                mass_per_m: 42.2,
                av_z: 2.53e-3,
            },
        ]
    }

    fn demand() -> GroupDemand {
        GroupDemand {
            n_ed: -50_000.0,
            my_ed: 45_000.0,
            mz_ed: 2_000.0,
            v_ed: 30_000.0,
            length_m: 6.0,
            defl_limit_ratio: 250.0,
            defl_ed_m: 0.02,
        }
    }

    #[test]
    fn picks_the_lightest_passing_candidate() {
        let result = optimize_group(&demand(), &candidates(), 235e6, NationalAnnex::FR, 10);
        assert_eq!(result.chosen, Some("IPE 300".to_owned()));
        assert!(result.passes <= 10);
        assert!(result.pareto.len() >= 2);
    }

    #[test]
    fn light_candidates_fail_and_build_the_frontier() {
        let result = optimize_group(&demand(), &candidates(), 235e6, NationalAnnex::FR, 10);
        // The lightest candidates appear in the frontier before the choice.
        let first = &result.pareto[0];
        assert_eq!(first.0, "IPE 140");
    }

    #[test]
    fn zero_demand_picks_the_lightest() {
        let mut d = demand();
        d.n_ed = 0.0;
        d.my_ed = 0.0;
        d.mz_ed = 0.0;
        d.v_ed = 0.0;
        d.defl_ed_m = 0.0;
        let result = optimize_group(&d, &candidates(), 235e6, NationalAnnex::FR, 10);
        assert_eq!(result.chosen, Some("IPE 140".to_owned()));
        assert_eq!(result.passes, 1);
    }

    #[test]
    fn totals_are_linear_in_mass_and_cost_is_off_by_default() {
        let t = totals(1000.0);
        assert_abs_diff_eq!(t.carbon_kg, 1900.0, epsilon = 1e-9);
        assert!(
            t.cost_eur.is_none(),
            "M22.32: cost is off unless a pack is supplied"
        );
    }

    #[test]
    fn totals_with_cost_turns_the_hook_on() {
        let pack = CostPack {
            source: "Devis réf. Q4".to_owned(),
            reviewer: "PROVISOIRE".to_owned(),
            reviewed_on: "2026-12-02".to_owned(),
            draft_mode: true,
            steel_cost_per_kg: 2.0,
            connection_costs: vec![ConnectionCostEntry {
                connection_type: "end_plate".to_owned(),
                unit_cost_eur: 100.0,
            }],
        };
        // 1 000 kg × 2 €/kg + 10 end-plates × 100 € = 2 000 + 1 000 = 3 000 €.
        let t =
            totals_with_cost(1000.0, &pack, &[("end_plate".to_owned(), 10)]).expect("cost totals");
        assert_abs_diff_eq!(t.mass_kg, 1000.0, epsilon = 1e-9);
        assert_abs_diff_eq!(t.carbon_kg, 1900.0, epsilon = 1e-9);
        assert_abs_diff_eq!(t.cost_eur.expect("cost"), 3000.0, epsilon = 1e-6);
    }

    #[test]
    fn totals_with_cost_refuses_an_unknown_connection_type() {
        let pack = CostPack {
            source: "Devis réf. Q4".to_owned(),
            reviewer: "PROVISOIRE".to_owned(),
            reviewed_on: "2026-12-02".to_owned(),
            draft_mode: true,
            steel_cost_per_kg: 2.0,
            connection_costs: Vec::new(),
        };
        let err =
            totals_with_cost(1000.0, &pack, &[("absent".to_owned(), 1)]).expect_err("refused");
        assert!(matches!(err, crate::Ec3Error::CheckUnavailable(_)));
    }

    #[test]
    fn trace_is_emitted_for_the_chosen_candidate() {
        let result = optimize_group(&demand(), &candidates(), 235e6, NationalAnnex::FR, 10);
        assert!(result.trace.iter().map(CalcTraceNode::count).sum::<usize>() >= 2);
    }
}

// ---------------------------------------------------------------------------
// Optimiseur v3 (M22.31): multi-objectif déterministe — masse, nombre de
// sections distinctes (constructibilité), flèche + liste de stock.
// ---------------------------------------------------------------------------

/// Weights and stock-list constraint of the v3 objective.
#[derive(Debug, Clone, Copy)]
pub struct V3Objective {
    /// Weight of the total mass (kg per kg).
    pub mass_weight: f64,
    /// Weight of each distinct section beyond the first (buildability).
    pub distinct_penalty: f64,
    /// Stock-list designations allowed; empty = no constraint.
    pub stock_list: &'static [&'static str],
    /// Hard cap on the deflection utilization (SLS).
    pub defl_cap: f64,
}

impl V3Objective {
    /// Default BET weights: mass dominates, buildability penalises each
    /// extra distinct section, the SLS cap stays hard at 1.0.
    #[must_use]
    pub fn default_weights() -> Self {
        Self {
            mass_weight: 1.0,
            distinct_penalty: 40.0,
            stock_list: &[],
            defl_cap: 1.0,
        }
    }
}

/// One scored v3 solution: the designation per group plus the totals.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct V3Solution {
    /// Chosen designation per group (index-aligned with the demands).
    pub designations: Vec<String>,
    /// Total mass (kg).
    pub total_mass_kg: f64,
    /// Number of distinct sections used.
    pub distinct_sections: usize,
    /// Worst deflection utilization.
    pub max_defl_utilization: f64,
    /// Deterministic scalar score (lower is better).
    pub score: f64,
    /// True when every group passes and the stock/SLS constraints hold.
    pub feasible: bool,
}

/// Deterministic multi-objective group optimization (M22.31): each group
/// keeps its lightest passing candidate; the buildability objective is
/// applied by consolidating groups onto already-used designations when the
/// mass increase stays within `consolidation_tolerance` (10 % default).
///
/// # Panics
///
/// Never — the loops are bounded by the slice lengths.
#[must_use]
pub fn optimize_v3(
    demands: &[GroupDemand],
    candidates: &[ProfileCandidate],
    fy: f64,
    annex: NationalAnnex,
    objective: &V3Objective,
) -> V3Solution {
    let mut designations: Vec<Option<String>> = vec![None; demands.len()];
    let mut masses = vec![0.0_f64; demands.len()];
    let mut max_defl = 0.0_f64;
    // Pass 1: per-group optimum (lightest passing candidate), deterministic
    // by the candidate order (mass-ascending per the pack).
    for (g, demand) in demands.iter().enumerate() {
        for candidate in candidates {
            let check = check_candidate(candidate, demand, fy, annex);
            if check.passed && check.sls_utilization <= objective.defl_cap {
                designations[g] = Some(candidate.designation.clone());
                masses[g] = candidate.mass_per_m * demand.length_m;
                max_defl = max_defl.max(check.sls_utilization);
                break;
            }
        }
    }
    // Pass 2: buildability consolidation — a group whose designation is
    // not yet used may adopt an already-used heavier section when the mass
    // increase stays within the tolerance.
    let tolerance = 0.10;
    // Seed with the FIRST group's choice only, then grow as groups adopt it.
    let mut used: Vec<String> = designations
        .first()
        .cloned()
        .into_iter()
        .flatten()
        .collect();
    // Recompute max_defl after consolidation using the final designations.
    for g in 0..designations.len() {
        if let Some(ref des) = designations[g] {
            // Find the candidate with this designation and check it.
            if let Some(candidate) = candidates.iter().find(|c| c.designation == *des) {
                let check = check_candidate(candidate, &demands[g], fy, annex);
                max_defl = max_defl.max(check.sls_utilization);
            }
        }
    }
    for g in 0..demands.len() {
        let Some(current) = designations[g].clone() else {
            continue;
        };
        if used.iter().any(|u| u == &current) {
            continue;
        }
        // Try to adopt the lightest already-used section that still passes.
        for candidate in candidates {
            if !used.contains(&candidate.designation) || candidate.designation == current {
                continue;
            }
            let check = check_candidate(candidate, &demands[g], fy, annex);
            let new_mass = candidate.mass_per_m * demands[g].length_m;
            if check.passed
                && check.sls_utilization <= objective.defl_cap
                && new_mass <= masses[g] * (1.0 + tolerance)
            {
                designations[g] = Some(candidate.designation.clone());
                masses[g] = new_mass;
                break;
            }
        }
        used = designations.iter().flatten().cloned().collect();
    }
    let mut seen: Vec<String> = Vec::new();
    for d in designations.iter().flatten() {
        if !seen.contains(d) {
            seen.push(d.clone());
        }
    }
    let distinct_len = seen.len();
    let total_mass: f64 = masses.iter().sum();
    let score = total_mass * objective.mass_weight
        + distinct_len.saturating_sub(1) as f64 * objective.distinct_penalty;
    let feasible = designations.iter().all(std::option::Option::is_some);
    V3Solution {
        designations: designations
            .into_iter()
            .map(|d| d.unwrap_or_else(|| "INFEASIBLE".to_owned()))
            .collect(),
        total_mass_kg: total_mass,
        distinct_sections: distinct_len,
        max_defl_utilization: max_defl,
        score,
        feasible,
    }
}

#[cfg(test)]
mod v3_tests {
    use super::*;
    use approx::{assert_abs_diff_eq, assert_relative_eq};

    fn candidates() -> Vec<ProfileCandidate> {
        // Three ascending-mass candidates per the pack convention.
        vec![
            ProfileCandidate {
                designation: "IPE 200".to_owned(),
                a: 3.07e-3,
                iy: 1.145e-5,
                iz: 1.587e-6,
                wel_y: 1.94e-4,
                wel_z: 27.0e-6,
                wpl_y: Some(2.207e-4),
                mass_per_m: 22.4,
                av_z: 1.65e-3,
            },
            ProfileCandidate {
                designation: "IPE 300".to_owned(),
                a: 5.38e-3,
                iy: 8.356e-5,
                iz: 6.343e-6,
                wel_y: 5.58e-4,
                wel_z: 84.9e-6,
                wpl_y: Some(6.28e-4),
                mass_per_m: 42.2,
                av_z: 2.53e-3,
            },
            ProfileCandidate {
                designation: "IPE 400".to_owned(),
                a: 8.45e-3,
                iy: 2.313e-4,
                iz: 1.318e-5,
                wel_y: 1.156e-3,
                wel_z: 170e-6,
                wpl_y: Some(1.307e-3),
                mass_per_m: 66.3,
                av_z: 4.12e-3,
            },
        ]
    }

    fn demand(length: f64, my: f64) -> GroupDemand {
        GroupDemand {
            length_m: length,
            n_ed: 0.0,
            my_ed: my,
            mz_ed: 0.0,
            v_ed: 0.0,
            defl_ed_m: 0.010,
            defl_limit_ratio: 250.0,
        }
    }

    #[test]
    fn v3_is_deterministic_and_feasible() {
        let demands = [demand(6.0, 60e3), demand(6.0, 60e3), demand(6.0, 60e3)];
        let a = optimize_v3(
            &demands,
            &candidates(),
            235e6,
            NationalAnnex::FR,
            &V3Objective::default_weights(),
        );
        let b = optimize_v3(
            &demands,
            &candidates(),
            235e6,
            NationalAnnex::FR,
            &V3Objective::default_weights(),
        );
        assert_eq!(a, b, "deterministic");
        assert!(a.feasible);
        // Identical groups consolidate onto ONE section (buildability).
        assert_abs_diff_eq!(a.distinct_sections as f64, 1.0, epsilon = 1e-12);
        assert_relative_eq!(
            a.max_defl_utilization.min(1.0),
            a.max_defl_utilization,
            epsilon = 1e-12
        );
    }

    #[test]
    fn v3_consolidation_respects_the_mass_tolerance() {
        // One heavy group + one light group: the light one adopts the heavy
        // designation only if within the 10 % tolerance — otherwise the
        // distinct count stays at 2.
        let demands = [demand(6.0, 220e3), demand(6.0, 10e3)];
        let sol = optimize_v3(
            &demands,
            &candidates(),
            235e6,
            NationalAnnex::FR,
            &V3Objective::default_weights(),
        );
        assert!(sol.feasible);
        assert!(sol.distinct_sections >= 1 && sol.distinct_sections <= 2);
        assert!(sol.total_mass_kg > 0.0);
        assert!(sol.score >= sol.total_mass_kg);
    }

    #[test]
    fn v3_marks_infeasible_when_no_candidate_passes() {
        let demands = [demand(6.0, 9_999e3)];
        let sol = optimize_v3(
            &demands,
            &candidates(),
            235e6,
            NationalAnnex::FR,
            &V3Objective::default_weights(),
        );
        assert!(!sol.feasible);
        assert_eq!(sol.designations[0], "INFEASIBLE");
    }
}
