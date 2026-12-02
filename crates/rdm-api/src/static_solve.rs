//! Static solve domain (M18.02): the `.rdm` solve report with EN 1990
//! combinations and EN 1993-1-1 checks, span/station internal forces,
//! cross-section stress grids, the EC3 `CalcTrace`, min/max envelopes,
//! connection checks, influence lines, moving-load trains, checkerboard
//! pattern envelopes, LM1 deck envelopes and the SLS inter-storey drift.
//!
//! Extracted verbatim from `bindings/rdm-wasm/src/lib.rs` (M18.02); errors
//! surfaced as [`ApiFault`] instead of `JsValue`.

use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

use rdm_eurocode::{Factors, build_combinations, member_check};
use rdm_model::LoadCase;
use rdm_solver::{
    AxleTrain, ResponseKind, SolveError, SolvedModel, build_elements, span_loads_local,
    station_forces, superimpose, train_envelope, validate_and_solve,
};

use crate::support::{
    ApiFault, ApiResult, beam_length, cached_solved_model, cached_structure, combination_weights,
    resolve_strict,
};

/// One case of the solve report (flat arrays, SI units).
#[derive(Debug, Clone, Serialize)]
pub struct CaseReport {
    /// Elementary case code (`G`, `Q`, `W`, `S`, `Acc`).
    pub code: String,
    /// Global displacements `[6n]` (m / rad).
    pub displacements: Vec<f64>,
    /// Support reactions `[6n]` (N / N·m).
    pub reactions: Vec<f64>,
    /// Local beam end forces `[12m]` (N / N·m).
    pub beam_end_forces: Vec<f64>,
}

/// Combination-level result for one beam.
#[derive(Debug, Clone, Serialize)]
pub struct BeamCombinationResult {
    /// Beam id.
    pub beam_id: u32,
    /// Maximum EN 1993-1-1 utilization of the member (0.0 when no check applies).
    pub utilization: f64,
    /// Resistance name of the governing check at the max utilization
    /// (v1.3.0), e.g. `Mb,Rd`, `Nb,Rd,z`, `Von Mises`.
    pub governing_check: String,
    /// Every individual check ratio at the governing station (v1.4.0):
    /// `NEd/Npl,Rd`, `Nb,Rd,y`, `Nb,Rd,z`, `Mb,Rd`, `Vpl,Rd`, `Von Mises`.
    pub checks: Vec<(String, f64)>,
    /// Governing cross-section class 1..=4 (v1.4.0, `None` = n/a).
    pub class_index: Option<u8>,
    /// Flexural buckling factor y (v1.4.0, `None` = tension/no check).
    pub chi_y: Option<f64>,
    /// Flexural buckling factor z (v1.4.0).
    pub chi_z: Option<f64>,
    /// LTB factor χLT (v1.4.0, `None` = laterally restrained).
    pub chi_lt: Option<f64>,
    /// Governing bending resistance (v1.4.0, N·m) — `Mb,Rd` under LTB,
    /// otherwise the elastic `Mel,Rd`, for the uPlot capacity line.
    pub m_rd: f64,
    /// Maximum von Mises stress over the span stations (v1.3.0, Pa).
    pub max_sigma_vm: f64,
    /// Midspan elastic deflection proxy: local transverse deflection at the
    /// span middle, in metres (unsigned).
    pub midspan_deflection: f64,
    /// Plastic axial resistance `Npl,Rd` (v1.6.0, N) at the governing station.
    pub n_pl_rd: f64,
    /// Plastic shear resistance `Vpl,Rd` (v1.6.0, N) at the governing station.
    pub v_pl_rd: f64,
    /// Elastic critical LTB moment `Mcr` (v1.6.0, N·m) when the check applies.
    pub m_cr: Option<f64>,
    /// Non-dimensional LTB slenderness `λLT` (v1.6.0) when the check applies.
    pub lambda_lt: Option<f64>,
    /// Member length (v1.6.0, m) for the SLS allowance readouts.
    pub length: f64,
    /// (M22-audit R3) SLS vertical deflection limits (m) for the three EN
    /// 1990 serviceability denominators — `[L/200, L/250, L/300]`. The
    /// renderer selects the applicable one (cantilever → L/200, beam →
    /// L/250, prestige/cladding → L/300) instead of hardcoding `L/250`.
    pub sls_deflection_limits: [f64; 3],
}

/// One ULS/SLS combination result.
#[derive(Debug, Clone, Serialize)]
pub struct CombinationReport {
    /// `ULS` or `SLS`.
    pub kind: String,
    /// Human-readable superposition, e.g. `1.35G + 1.50Q`.
    pub label: String,
    /// (v1.6.0) Elementary-case multipliers of this combination
    /// (`("G", 1.35)`, `("Q", 1.50)`, ...) so Step 5 superposes the exact
    /// ELU reactions across every case instead of a hardcoded 1.35/1.50.
    pub multipliers: Vec<(String, f64)>,
    /// Per-beam results, aligned with the model beam order.
    pub beams: Vec<BeamCombinationResult>,
    /// (M22-audit R3) Superposed support reactions `[6n]` (N / N·m),
    /// aligned with the model node order — `reactions[node*6 + dof]`. The
    /// report renderer reads this directly instead of recombining
    /// `rx += factor * (r[ni] ?? 0)` from elementary-case arrays
    /// client-side (a fabrication path when the case vector is short).
    pub reactions: Vec<f64>,
}

/// (M22-audit R3) Per-beam governing internal-force envelope over all ULS
/// combinations — `[min, max]` of each end-force component. The report
/// renderer reads these directly instead of recombining elementary-case
/// arrays client-side.
#[derive(Debug, Clone, Serialize)]
pub struct BeamEnvelope {
    /// Beam id.
    pub beam_id: u32,
    /// `[min, max]` axial force `N` (N) over all ULS combinations.
    pub n: [f64; 2],
    /// `[min, max]` shear `Vy` (N).
    pub vy: [f64; 2],
    /// `[min, max]` shear `Vz` (N).
    pub vz: [f64; 2],
    /// `[min, max]` torsion `Mx` (N·m).
    pub mx: [f64; 2],
    /// `[min, max]` bending `My` (N·m).
    pub my: [f64; 2],
    /// `[min, max]` bending `Mz` (N·m).
    pub mz: [f64; 2],
}

/// (M22-audit R3) A material designation resolved against the EN catalog
/// (`resolve_properties`) — the actual nominal SI strengths the report
/// renders in the *matériaux* chapter instead of a hardcoded `STEEL_GRADES`
/// table. An unknown designation is simply absent from this list, so the
/// renderer prints `—` rather than fabricating S235 properties in a
/// legally-signed note de calcul.
#[derive(Debug, Clone, Serialize)]
pub struct ResolvedMaterial {
    /// Catalog designation (`S235JR`, `S355`, ...).
    pub designation: String,
    /// Young's modulus `E` (Pa).
    pub e: f64,
    /// Shear modulus `G` (Pa).
    pub g: f64,
    /// Poisson's ratio (dimensionless).
    pub nu: f64,
    /// Density `rho` (`kg/m³`).
    pub rho: f64,
    /// Nominal yield strength `f_y` (Pa).
    pub fy: f64,
    /// Nominal ultimate strength `f_u` (Pa).
    pub fu: f64,
    /// Linear thermal expansion coefficient `alpha_t` (1/K).
    pub alpha_t: f64,
}

/// Complete typed report returned to the worker.
#[derive(Debug, Clone, Serialize)]
pub struct SolveReport {
    /// Node count of the solved model.
    pub n_nodes: usize,
    /// Beam count of the solved model.
    pub n_beams: usize,
    /// One entry per solved elementary case.
    pub cases: Vec<CaseReport>,
    /// ULS/SLS superpositions with Eurocode checks.
    pub combinations: Vec<CombinationReport>,
    /// v2.1.0: ids of the TensionOnly / CompressionOnly members the
    /// behavior iteration deactivated (residual axial force < 1e-3 N).
    pub inactive_beam_ids: Vec<u32>,
    /// (M22-audit R3) Per-beam governing internal-force envelope over all
    /// ULS combinations. The report renderer reads these directly instead
    /// of recombining elementary-case end-force arrays client-side.
    pub governing_envelopes: Vec<BeamEnvelope>,
    /// (M22-audit R3) Material designations resolved against the EN catalog
    /// by `resolve_properties` — the actual nominal strengths (`fy`, `fu`,
    /// `E`, `rho`) the *matériaux* chapter renders instead of a hardcoded
    /// `STEEL_GRADES` table. The web store's `project.structure.materials`
    /// is empty for catalog grades (they are re-derived by designation at
    /// solve time), so the only honest source of these numbers is the
    /// solver-resolved table surfaced here.
    pub materials: Vec<ResolvedMaterial>,
}

/// Builds the full report (validation + solve + combinations + EC3 checks).
///
/// # Errors
///
/// Returns an [`ApiFault`] when validation, assembly, factorization or the
/// normative checks fail.
pub fn build_solve_report(project_json: &str) -> ApiResult<SolveReport> {
    let structure = resolve_strict(project_json)?;
    let solved = validate_and_solve(&structure)?;
    report_from_parts(&structure, &solved)
}

/// M18.05/M18.10: progress/cancel-aware variant of [`build_solve_report`]
/// — the desktop command layer streams the outer behavior-iteration
/// passes through a Tauri `Channel` and honours the cancel command with
/// a cancelled fault.
///
/// # Errors
///
/// Same contract as [`build_solve_report`], plus cancellation.
pub fn build_solve_report_with_progress(
    project_json: &str,
    progress: &dyn rdm_solver::ProgressSink,
    cancel: &dyn rdm_solver::CancelToken,
) -> ApiResult<SolveReport> {
    if cancel.is_cancelled() {
        return Err(ApiFault::new("cancelled", "solve cancelled"));
    }
    let structure = resolve_strict(project_json)?;
    let solved = rdm_solver::validate_and_solve_with_progress(&structure, progress, cancel)
        .map_err(ApiFault::from)?;
    report_from_parts(&structure, &solved)
}

/// Shared tail of [`build_solve_report`] / [`build_solve_report_with_progress`].
fn report_from_parts(
    structure: &rdm_model::Structure,
    solved: &SolvedModel,
) -> ApiResult<SolveReport> {
    let mut cases = Vec::new();
    for (case, solution) in &solved.cases {
        cases.push(CaseReport {
            code: case.code().to_owned(),
            displacements: solution.displacements.clone(),
            reactions: solution.reactions.clone(),
            beam_end_forces: solution.beam_end_forces.clone(),
        });
    }

    let (combinations, governing_envelopes) = build_combination_reports(structure, solved)?;
    // (M22-audit R3) surface the solver-resolved material table so the report
    // renders the actual nominal strengths instead of a hardcoded
    // `STEEL_GRADES` lookup. `structure.materials` is populated by
    // `resolve_properties` against the EN catalog; an unknown designation is
    // simply absent (the renderer prints `—`, never S235).
    let materials = structure
        .materials
        .iter()
        .map(|(designation, m)| ResolvedMaterial {
            designation: designation.clone(),
            e: m.e,
            g: m.g,
            nu: m.nu,
            rho: m.rho,
            fy: m.fy,
            fu: m.fu,
            alpha_t: m.alpha_t,
        })
        .collect();
    Ok(SolveReport {
        n_nodes: solved.n_nodes,
        n_beams: solved.n_beams,
        cases,
        combinations,
        inactive_beam_ids: solved.inactive_beam_ids.clone(),
        governing_envelopes,
        materials,
    })
}

/// Typed output of [`build_solve_report`] as canonical JSON (the JSON
/// adapter kept for the wasm bridge / desktop command layer, M18.03).
///
/// # Errors
///
/// Propagates the solve fault; serialization faults surface as
/// `internal`.
pub fn build_solve_report_json(project_json: &str) -> ApiResult<String> {
    serde_json::to_string(&build_solve_report(project_json)?)
        .map_err(|e| ApiFault::new("internal", e.to_string()))
}

fn build_combination_reports(
    structure: &rdm_model::Structure,
    solved: &SolvedModel,
) -> ApiResult<(Vec<CombinationReport>, Vec<BeamEnvelope>)> {
    let present: Vec<LoadCase> = solved.cases.iter().map(|(c, _)| *c).collect();
    let combos = build_combinations(&present, &Factors::default());
    let mut reports = Vec::new();
    let elements = build_elements(structure)?;

    // M22-audit R3: governing internal-force envelopes per beam, accumulated
    // across ULS combinations. Initialized to `[+inf, -inf]` so the first
    // ULS combo seeds both bounds; a beam with no ULS combo stays at the
    // zero envelope (rendered as a fault indicator, never a fabricated 0).
    let mut envelopes: Vec<BeamEnvelope> = structure
        .beams
        .iter()
        .map(|beam| BeamEnvelope {
            beam_id: beam.id,
            n: [f64::INFINITY, f64::NEG_INFINITY],
            vy: [f64::INFINITY, f64::NEG_INFINITY],
            vz: [f64::INFINITY, f64::NEG_INFINITY],
            mx: [f64::INFINITY, f64::NEG_INFINITY],
            my: [f64::INFINITY, f64::NEG_INFINITY],
            mz: [f64::INFINITY, f64::NEG_INFINITY],
        })
        .collect();

    for combo in &combos {
        let (_u, reactions, f) = superimpose(solved, &combo.multipliers)?;
        let is_uls = combo.kind.code() == "ULS";
        if is_uls {
            for (index, _beam) in structure.beams.iter().enumerate() {
                let base = 12 * index;
                let block = &f[base..base + 12];
                let env = &mut envelopes[index];
                // End-i (0..6) and end-j (6..12): take min/max across both
                // ends for each of the 6 components [N, Vy, Vz, Mx, My, Mz].
                for k in 0..6 {
                    let a = block[k];
                    let b = block[k + 6];
                    let lo = a.min(b);
                    let hi = a.max(b);
                    let slot = match k {
                        0 => &mut env.n,
                        1 => &mut env.vy,
                        2 => &mut env.vz,
                        3 => &mut env.mx,
                        4 => &mut env.my,
                        _ => &mut env.mz,
                    };
                    slot[0] = slot[0].min(lo);
                    slot[1] = slot[1].max(hi);
                }
            }
        }
        let multipliers: Vec<(String, f64)> = combo
            .multipliers
            .iter()
            .map(|(case, factor)| (case.code().to_owned(), *factor))
            .collect();
        let mut beams = Vec::with_capacity(structure.beams.len());
        for (index, beam) in structure.beams.iter().enumerate() {
            let section = structure.sections.get(&beam.section_id);
            let material = structure.materials.get(&beam.material_id);
            let (
                utilization,
                deflection,
                governing_check,
                max_sigma_vm,
                checks,
                class_index,
                chi_y,
                chi_z,
                chi_lt,
                m_rd,
                n_pl_rd,
                v_pl_rd,
                m_cr,
                lambda_lt,
                length,
            ) = match (section, material) {
                (Some(section), Some(material)) => {
                    // M22-audit R5: a beam whose endpoints are missing is a
                    // model error, not a 0-length member (a 0 length
                    // fabricates infinite slenderness in the EC3 check).
                    let length = beam_length(structure, beam).ok_or_else(|| {
                        ApiFault::invalid_model(format!(
                            "beam {} references a missing node",
                            beam.id
                        ))
                    })?;
                    // v1.0.0 bug 3: evaluate the EN 1993-1-1 check at span
                    // stations [0, 0.25, 0.5, 0.75, 1] — end forces alone
                    // miss midspan sagging (PL/4, qL²/8). Span loads are
                    // superposed with the same combination weights.
                    let data = &elements[index];
                    let mut spans = rdm_solver::SpanLoads::default();
                    for (case, weight) in &combo.multipliers {
                        if *weight == 0.0 {
                            continue;
                        }
                        let case_spans = span_loads_local(structure, data, *case)?;
                        for &(a, fy, fz) in &case_spans.points {
                            spans.points.push((a, weight * fy, weight * fz));
                        }
                        for &(qy1, qy2, qz1, qz2) in &case_spans.trapezoids {
                            spans.trapezoids.push((
                                weight * qy1,
                                weight * qy2,
                                weight * qz1,
                                weight * qz2,
                            ));
                        }
                    }
                    let end = 12 * index;
                    let block = &f[end..end + 12];
                    let mut utilization = 0.0f64;
                    let mut governing_check = String::from("-");
                    let mut governing_detail: Option<rdm_eurocode::MemberCheck> = None;
                    let mut max_sigma_vm = 0.0f64;
                    for ratio in rdm_solver::member_stations(&spans) {
                        let forces = station_forces(block, &spans, length, ratio);
                        // v1.3.0: von Mises stress (Pa) at every station.
                        if let Ok(sigma_vm) = rdm_eurocode::von_mises_stress(
                            forces.n_axial,
                            forces.my,
                            forces.mz,
                            forces.vz,
                            forces.t,
                            section,
                        ) {
                            max_sigma_vm = max_sigma_vm.max(sigma_vm.abs());
                        }
                        // v2.0.0: true moment gradient ψ from the two end
                        // moments of the superposed block (clamped to the
                        // Table 6.3 domain); the annex comes from the model
                        // settings. The end-force block layout is
                        // `[N, Vy, Vz, T, My, Mz] × (start, end)`.
                        let my_start = block[4];
                        let my_end = block[10];
                        let psi = if my_start.abs() > 1e-9 {
                            (my_end / my_start).clamp(-1.0, 1.0)
                        } else {
                            1.0
                        };
                        let check = member_check(rdm_eurocode::MemberCheckInput {
                            beam_id: beam.id,
                            length,
                            k_buckling: (beam.k_buckling_y, beam.k_buckling_z),
                            section,
                            material,
                            forces: (forces.n_axial, forces.my, forces.mz, forces.vz, forces.t),
                            moment_ratio_psi: psi,
                            national_annex: structure.settings.national_annex,
                            combination: combo.label(),
                        });
                        if let Ok(check) = check
                            && let Some((name, value)) =
                                check.utilizations.iter().max_by(|a, b| a.1.total_cmp(&b.1))
                            && *value > utilization
                        {
                            utilization = *value;
                            name.clone_into(&mut governing_check);
                            // v1.4.0: keep the whole check for the UI.
                            governing_detail = Some(check);
                        }
                    }
                    // v1.4.0: full EC3 detail from the governing station.
                    let (
                        checks,
                        class_index,
                        chi_y,
                        chi_z,
                        chi_lt,
                        m_rd,
                        n_pl_rd,
                        v_pl_rd,
                        m_cr,
                        lambda_lt,
                    ) = match governing_detail {
                        Some(detail) => {
                            let m_rd_elastic = section.wel_y * material.fy / rdm_eurocode::GAMMA_M0;
                            let m_rd = detail.ltb.as_ref().map_or(m_rd_elastic, |ltb| ltb.m_b_rd);
                            (
                                detail.utilizations,
                                detail.class.map(rdm_eurocode::Classification::as_u8),
                                detail.chi.map(|chi| chi.0),
                                detail.chi.map(|chi| chi.1),
                                detail.ltb.as_ref().map(|ltb| ltb.chi_lt),
                                m_rd,
                                detail.n_pl_rd,
                                detail.v_pl_rd,
                                detail.ltb.as_ref().map(|ltb| ltb.m_cr),
                                detail.ltb.as_ref().map(|ltb| ltb.lambda_lt),
                            )
                        }
                        None => (
                            Vec::new(),
                            None,
                            None,
                            None,
                            None,
                            0.0,
                            0.0,
                            0.0,
                            None,
                            None,
                        ),
                    };
                    let deflection = rdm_solver::midspan_deflection_metric(
                        structure,
                        solved,
                        index,
                        &combo.multipliers,
                    )?;
                    (
                        utilization,
                        deflection,
                        governing_check,
                        max_sigma_vm,
                        checks,
                        class_index,
                        chi_y,
                        chi_z,
                        chi_lt,
                        m_rd,
                        n_pl_rd,
                        v_pl_rd,
                        m_cr,
                        lambda_lt,
                        length,
                    )
                }
                _ => (
                    0.0,
                    0.0,
                    String::from("-"),
                    0.0,
                    Vec::new(),
                    None,
                    None,
                    None,
                    None,
                    0.0,
                    0.0,
                    0.0,
                    None,
                    None,
                    0.0,
                ),
            };
            beams.push(BeamCombinationResult {
                beam_id: beam.id,
                utilization,
                governing_check,
                checks,
                class_index,
                chi_y,
                chi_z,
                chi_lt,
                m_rd,
                max_sigma_vm,
                midspan_deflection: deflection,
                n_pl_rd,
                v_pl_rd,
                m_cr,
                lambda_lt,
                length,
                sls_deflection_limits: [length / 200.0, length / 250.0, length / 300.0],
            });
        }
        reports.push(CombinationReport {
            kind: combo.kind.code().to_owned(),
            label: combo.label(),
            multipliers,
            beams,
            reactions,
        });
    }

    // Beams with no ULS combination keep the `[+inf, -inf]` sentinel —
    // collapse those to a zero envelope so the serialized payload is finite
    // (the renderer treats a zero envelope as "no ULS check applies", never
    // as a fabricated non-zero force).
    for env in &mut envelopes {
        for slot in [
            &mut env.n,
            &mut env.vy,
            &mut env.vz,
            &mut env.mx,
            &mut env.my,
            &mut env.mz,
        ] {
            if !slot[0].is_finite() {
                slot[0] = 0.0;
            }
            if !slot[1].is_finite() {
                slot[1] = 0.0;
            }
        }
    }

    Ok((reports, envelopes))
}

/// Position of one beam id in the model (`Sparse` fault when unknown).
fn beam_index(structure: &rdm_model::Structure, beam_id: u32) -> Result<usize, SolveError> {
    structure
        .beams
        .iter()
        .position(|b| b.id == beam_id)
        .ok_or_else(|| SolveError::Sparse {
            message: format!("unknown beam id {beam_id}"),
        })
}

/// Serializable internal forces at one span station.
#[derive(Debug, Clone, Serialize)]
pub struct SpanForcesDto {
    /// Ratio along the member (0..1).
    pub ratio: f64,
    /// Axial force N (N).
    pub n: f64,
    /// Bending My (N·m).
    pub my: f64,
    /// Bending Mz (N·m).
    pub mz: f64,
    /// Shear Vz (N).
    pub vz: f64,
    /// Torsional moment T (v1.6.0, N·m) — the 5th internal-force curve.
    pub t: f64,
}

/// n-point internal-force sampling of one member under a combination
/// (Step 4 docked diagrams).
///
/// # Errors
///
/// Returns an [`ApiFault`] on invalid inputs.
pub fn beam_span_forces(
    project_json: &str,
    beam_id: u32,
    combo_kind: &str,
    n_ratios: usize,
) -> ApiResult<Vec<SpanForcesDto>> {
    // v1.6.0: cached factorization — repeated scrubs reuse the solved
    // model when the project JSON is unchanged.
    let solved = cached_solved_model(project_json)?;
    let structure = resolve_strict(project_json)?;
    let index = beam_index(&structure, beam_id)?;
    let weights = combination_weights(&solved, combo_kind).ok_or_else(|| SolveError::Sparse {
        message: format!("unknown combination kind {combo_kind}"),
    })?;
    let state = rdm_solver::superimposed_beam_state(&structure, &solved, &weights, index)?;
    let n = n_ratios.max(2);
    let stations = rdm_solver::beam_forces_at(&state, n).map_err(SolveError::Load)?;
    Ok(stations
        .iter()
        .map(|(a, f)| SpanForcesDto {
            ratio: *a,
            n: f.n_axial,
            my: f.my,
            mz: f.mz,
            vz: f.vz,
            t: f.t,
        })
        .collect())
}

/// Serializable stress point.
#[derive(Debug, Clone, Serialize)]
pub struct StressPointDto {
    /// Local horizontal coordinate (m).
    pub y: f64,
    /// Local vertical coordinate (m).
    pub z: f64,
    /// Von Mises equivalent stress (Pa).
    pub sigma_vm: f64,
}

/// Serializable cross-section stress grid.
#[derive(Debug, Clone, Serialize)]
pub struct StressGridDto {
    /// Section extremes `(y0, y1, z0, z1)` in m.
    pub bounds: (f64, f64, f64, f64),
    /// Grid points.
    pub points: Vec<StressPointDto>,
}

/// `sigma_vM(y, z)` cross-section grid at one span station (Step 4 heatmap).
///
/// # Errors
///
/// Returns an [`ApiFault`] on invalid inputs.
pub fn section_stress_grid(
    project_json: &str,
    beam_id: u32,
    combo_kind: &str,
    ratio: f64,
    grid_n: usize,
) -> ApiResult<StressGridDto> {
    // v1.6.0: cached factorization — repeated scrubs reuse the solved
    // model when the project JSON is unchanged.
    let solved = cached_solved_model(project_json)?;
    let structure = resolve_strict(project_json)?;
    let index = beam_index(&structure, beam_id)?;
    let weights = combination_weights(&solved, combo_kind).ok_or(SolveError::Sparse {
        message: format!("unknown combination kind {combo_kind}"),
    })?;
    let state = rdm_solver::superimposed_beam_state(&structure, &solved, &weights, index)?;
    let beam = &structure.beams[index];
    let section = structure.sections.get(&beam.section_id).ok_or({
        SolveError::Sparse {
            message: format!("unknown section {}", beam.section_id),
        }
    })?;
    let length = beam_length(&structure, beam).ok_or(SolveError::Sparse {
        message: format!("beam {beam_id} has unresolved endpoints (missing nodes)"),
    })?;
    let forces = rdm_solver::station_forces(&state.end_forces, &state.spans, length, ratio);
    let grid = rdm_solver::von_mises_grid(section, forces, grid_n);
    Ok(StressGridDto {
        bounds: grid.bounds,
        points: grid
            .points
            .iter()
            .map(|p| StressPointDto {
                y: p.y,
                z: p.z,
                sigma_vm: p.sigma_vm,
            })
            .collect(),
    })
}

/// v1.8.0: KaTeX `CalcTrace` tree of one member — the worst-case
/// biaxial interaction (6.61/6.62) with substituted numbers.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
#[allow(clippy::too_many_lines)]
pub fn member_calc_trace(
    project_json: &str,
    beam_index_req: usize,
) -> ApiResult<Vec<rdm_eurocode::CalcTraceNode>> {
    // v2.0.2: real EC3 CalcTrace — superposed ULS demands across every EN
    // 1990 combination, Table 6.2 buckling curves, 6.49 chi per axis and
    // the §6.3.2.2 LTB reduction, all through the one-entry caches.
    let structure = cached_structure(project_json)?;
    let solved = cached_solved_model(project_json)?;
    let Some(beam) = structure.beams.get(beam_index_req) else {
        return Err(ApiFault::invalid_model(format!(
            "beam index {beam_index_req} out of range"
        )));
    };
    let Some(section) = structure.sections.get(&beam.section_id) else {
        return Err(ApiFault::invalid_model(format!(
            "unknown section {}",
            beam.section_id
        )));
    };
    let Some(material) = structure.materials.get(&beam.material_id) else {
        return Err(ApiFault::invalid_model(format!(
            "unknown material {}",
            beam.material_id
        )));
    };
    let combos = rdm_eurocode::build_combinations_v2(
        &structure.load_cases,
        structure.settings.combination_method,
    );
    let case_map: BTreeMap<String, rdm_model::LoadCase> = structure
        .load_cases
        .iter()
        .map(|def| match def.category {
            rdm_model::CaseCategory::Permanent => {
                (def.code.clone(), rdm_model::LoadCase::Permanent)
            }
            rdm_model::CaseCategory::Variable => (def.code.clone(), rdm_model::LoadCase::Variable),
            rdm_model::CaseCategory::Wind => (def.code.clone(), rdm_model::LoadCase::Wind),
            rdm_model::CaseCategory::Snow => (def.code.clone(), rdm_model::LoadCase::Snow),
            _ => (def.code.clone(), rdm_model::LoadCase::Acceleration),
        })
        .collect();
    let mut n_ed = 0.0_f64;
    let mut my_ed = 0.0_f64;
    let mut mz_ed = 0.0_f64;
    for (_kind, _label, weights) in &combos {
        let weighted: Vec<(rdm_model::LoadCase, f64)> = weights
            .iter()
            .filter_map(|(code, f)| case_map.get(code).map(|c| (*c, *f)))
            .collect();
        let Ok((_, _, f)) = rdm_solver::superimpose(&solved, &weighted) else {
            continue;
        };
        let base = 12 * beam_index_req;
        n_ed = n_ed.min(f[base]);
        my_ed = my_ed.max(f[base + 4].abs().max(f[base + 10].abs()));
        mz_ed = mz_ed.max(f[base + 5].abs().max(f[base + 11].abs()));
    }
    let length = match (structure.node(beam.n1), structure.node(beam.n2)) {
        (Ok(a), Ok(b)) => ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt(),
        _ => 0.0,
    };
    let gamma = rdm_eurocode::annex_factors(structure.settings.national_annex);
    let lcr_y = beam.k_buckling_y * length;
    let lcr_z = beam.k_buckling_z * length;
    let ncr_y = rdm_eurocode::euler_critical_force(material.e, section.iy, lcr_y);
    let ncr_z = rdm_eurocode::euler_critical_force(material.e, section.iz, lcr_z);
    let lambda_bar_y_sq = if ncr_y > 0.0 {
        section.a * material.fy / ncr_y
    } else {
        1.0
    };
    let lambda_bar_z_sq = if ncr_z > 0.0 {
        section.a * material.fy / ncr_z
    } else {
        1.0
    };
    let chi_y = rdm_eurocode::buckling_curve_rolled(section, true)
        .ok()
        .map_or(0.6, |curve| {
            rdm_eurocode::flexural_buckling_chi(curve, lambda_bar_y_sq.sqrt())
        });
    let chi_z = rdm_eurocode::buckling_curve_rolled(section, false)
        .ok()
        .map_or(0.6, |curve| {
            rdm_eurocode::flexural_buckling_chi(curve, lambda_bar_z_sq.sqrt())
        });
    let chi_lt = rdm_eurocode::lateral_torsional_buckling(section, material, length, 1.0)
        .ok()
        .flatten()
        .map_or(1.0, |ltb| ltb.chi_lt);
    let n_b_rd_y = chi_y * section.a * material.fy / gamma.gamma_m1;
    let n_b_rd_z = chi_z * section.a * material.fy / gamma.gamma_m1;
    // R5-ratified: plastic modulus Wpl falls back to elastic Wel when the
    // catalog ships only the elastic section modulus (conservative capacity).
    let mc_y_rd = section.wpl_y.unwrap_or(section.wel_y) * material.fy / gamma.gamma_m0;
    let mc_z_rd = section.wel_z * material.fy / gamma.gamma_m0;
    let input = rdm_eurocode::InteractionInput {
        n_ed,
        my_ed,
        mz_ed,
        n_b_rd_y,
        n_b_rd_z,
        mc_y_rd,
        mc_z_rd,
        chi_lt,
        lambda_bar_y_sq,
        lambda_bar_z_sq,
        moment_ratio_psi: 0.75,
    };
    let annex = if structure.settings.national_annex == rdm_model::NationalAnnex::EN {
        rdm_eurocode::InteractionAnnex::B
    } else {
        rdm_eurocode::InteractionAnnex::A
    };
    Ok(rdm_eurocode::interaction_6_61_6_62(&input, annex))
}

/// v1.8.0: min/max envelopes of N/My/Mz/Vz/T across the ULS
/// combinations produced by `build_combinations_v2`.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn compute_envelopes(project_json: &str) -> ApiResult<Vec<rdm_solver::BeamEnvelope>> {
    // v2.0.1: parse + resolve + solve all through the one-entry caches —
    // a bare parse alone leaves the section/material tables empty, which
    // made every envelope mount fault inside `build_elements` (silently
    // swallowed by the UI as "no envelopes").
    let structure = cached_structure(project_json)?;
    let combos = rdm_eurocode::build_combinations_v2(
        &structure.load_cases,
        structure.settings.combination_method,
    );
    // v2.0.1: reuse the one-entry factorization cache — every envelope
    // mount no longer re-solves the model from scratch in the worker.
    let solved = cached_solved_model(project_json)?;
    let case_map: BTreeMap<String, rdm_model::LoadCase> = structure
        .load_cases
        .iter()
        .map(|def| match def.category {
            rdm_model::CaseCategory::Permanent => {
                (def.code.clone(), rdm_model::LoadCase::Permanent)
            }
            rdm_model::CaseCategory::Variable => (def.code.clone(), rdm_model::LoadCase::Variable),
            rdm_model::CaseCategory::Wind => (def.code.clone(), rdm_model::LoadCase::Wind),
            rdm_model::CaseCategory::Snow => (def.code.clone(), rdm_model::LoadCase::Snow),
            _ => (def.code.clone(), rdm_model::LoadCase::Acceleration),
        })
        .collect();
    let weighted: Vec<(String, Vec<(rdm_model::LoadCase, f64)>)> = combos
        .iter()
        .map(|(_kind, label, weights)| {
            (
                label.clone(),
                weights
                    .iter()
                    .filter_map(|(code, f)| case_map.get(code).map(|c| (*c, *f)))
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    let combos_ref: Vec<(&str, &[(rdm_model::LoadCase, f64)])> = weighted
        .iter()
        .map(|(label, weights)| (label.as_str(), weights.as_slice()))
        .collect();
    rdm_solver::compute_envelopes(&structure, &solved, &combos_ref)
        .map_err(|e| ApiFault::new(e.fault_kind(), e.to_string()))
}

/// Serializable echo + result payload of [`ec3_connection_check`].
#[derive(Debug, Clone, Serialize)]
pub struct ConnectionResultDto {
    /// Joint topology code (`end_plate` | `fin_plate` | `gusset`).
    pub topology: String,
    /// French topology label (`Platine d'about`, ...).
    pub topology_label: String,
    /// Bolt grade code (`8.8`, ...).
    pub grade: String,
    /// Bolt size code (`M20`, ...).
    pub size: String,
    /// Total bolt count `rows × cols`.
    pub n_bolts: usize,
    /// Pitch along the load direction (m).
    pub p1: f64,
    /// Gauge across the load direction (m).
    pub p2: f64,
    /// End distance (m).
    pub e1: f64,
    /// Edge distance (m).
    pub e2: f64,
    /// Connected plate thickness (m).
    pub plate_t: f64,
    /// Clearance hole diameter (m).
    pub d0: f64,
    /// Steel grade of the connected plates (`S355`, ...).
    pub steel_grade: String,
    /// Fillet weld throat thickness (m, 0 = bolted only).
    pub weld_throat_a: f64,
    /// Total weld length (m).
    pub weld_length: f64,
    /// Design actions auto-imported / provided (SI).
    pub n_ed: f64,
    pub v_ed: f64,
    pub m_ed: f64,
    /// Clause-by-clause EN 1993-1-8 trace.
    pub trace: Vec<rdm_eurocode::CalcTraceNode>,
    /// Governing utilization `η` (0..∞).
    pub utilization: f64,
    /// Title of the governing check node.
    pub governing: String,
    /// Per-bolt shear resistance `F_v,Rd` (N).
    pub fv_rd: f64,
    /// Per-bolt bearing resistance `F_b,Rd` (N).
    pub fb_rd: f64,
    /// Per-bolt tension resistance `F_t,Rd` (N).
    pub ft_rd: f64,
    /// Block tearing resistance `V_eff,1,Rd` (N).
    pub v_eff_rd: f64,
    /// Fillet weld design resistance `F_w,Rd` (N, 0 = bolted only).
    pub fw_rd: f64,
}

/// Extracts the ULS envelope design actions `(N, V, M)` of one member:
/// station-wise `max |My|`, `max |Vz|` and `max |N|` over the first ULS
/// combination — the "active ULS envelope" of the results step.
fn uls_envelope_forces(project_json: &str, beam_id: u32) -> Result<(f64, f64, f64), SolveError> {
    let solved = cached_solved_model(project_json)?;
    let weights = combination_weights(&solved, "ULS").ok_or_else(|| SolveError::Sparse {
        message: "no ULS combination".into(),
    })?;
    let structure = cached_structure(project_json)?;
    let index = beam_index(&structure, beam_id)?;
    let state = rdm_solver::superimposed_beam_state(&structure, &solved, &weights, index)
        .map_err(SolveError::Load)?;
    let stations = rdm_solver::beam_forces_at(&state, 11).map_err(SolveError::Load)?;
    let mut n_max = 0.0_f64;
    let mut v_max = 0.0_f64;
    let mut m_max = 0.0_f64;
    for (_, f) in &stations {
        n_max = n_max.max(f.n_axial.abs());
        v_max = v_max.max(f.vz.abs());
        m_max = m_max.max(f.my.abs());
    }
    Ok((n_max, v_max, m_max))
}

/// M12.1: complete EN 1993-1-8 steel-connection check — bolt shear
/// (Table 3.4 `α_v`), bearing (`k_1, α_b`), tension (`k_2`), the combined
/// shear+tension interaction, block tearing (§3.10.2) and the §4.5.3
/// directional fillet-weld check, for the end-plate / fin-plate / gusset
/// studio topologies. When `project_json` + `beam_id` are supplied the
/// design actions `(N_Ed, V_Ed, M_Ed)` are auto-imported from the active
/// ULS envelope of that member.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn ec3_connection_check(input_json: &str) -> ApiResult<ConnectionResultDto> {
    let raw: serde_json::Value = serde_json::from_str(input_json)
        .map_err(|e| ApiFault::invalid_model(format!("bad connection input: {e}")))?;
    // R5-ratified (lines below, raw["<field>"].as_<ty>().unwrap_or(<default>)):
    // every field of ConnectionInput is an OPTIONAL user-supplied EC3 joint
    // parameter carrying a code-standard default (M20 bolt, S355 steel, 8.8
    // grade, p1=0.08 m, …). Absent → default is the documented "unspecified
    // → standard value" contract (rule 2), NOT physics fabrication. n_ed/m_ed
    // default to 0 (no axial/moment demand) only when the auto-import below
    // also finds nothing, which is the correct unloaded-joint state.
    let mut input = rdm_eurocode::ConnectionInput {
        topology: rdm_eurocode::JointTopology::parse(
            raw["topology"].as_str().unwrap_or("fin_plate"),
        ),
        grade: rdm_eurocode::BoltGrade::parse(raw["grade"].as_str().unwrap_or("8.8")),
        size: rdm_eurocode::BoltSize::parse(raw["size"].as_str().unwrap_or("M20")),
        threads_in_plane: raw["threads_in_plane"].as_bool().unwrap_or(true),
        n_rows: raw["n_rows"].as_u64().unwrap_or(4).max(1) as usize,
        n_cols: raw["n_cols"].as_u64().unwrap_or(2).max(1) as usize,
        p1: raw["p1"].as_f64().unwrap_or(0.08),
        p2: raw["p2"].as_f64().unwrap_or(0.09),
        e1: raw["e1"].as_f64().unwrap_or(0.05),
        e2: raw["e2"].as_f64().unwrap_or(0.04),
        plate_t: raw["plate_t"].as_f64().unwrap_or(0.012),
        steel_grade: raw["steel_grade"].as_str().unwrap_or("S355").to_owned(),
        weld_throat_a: raw["weld_throat_a"].as_f64().unwrap_or(0.004),
        weld_length: raw["weld_length"].as_f64().unwrap_or(0.30),
        n_ed: raw["n_ed"].as_f64().unwrap_or(0.0),
        v_ed: raw["v_ed"].as_f64().unwrap_or(100.0e3),
        m_ed: raw["m_ed"].as_f64().unwrap_or(0.0),
    };
    // Auto-import of the design internal forces from the active ULS
    // envelope (M12.1): the studio sends the project + member id instead
    // of hand-typed forces.
    if raw["project_json"].is_string() && raw["beam_id"].as_u64().is_some() {
        // R5-ratified: guarded by the enclosing is_string()/is_some() check,
        // so the unwrap_or_default extracts the present value (no fabrication).
        let project_json = raw["project_json"].as_str().unwrap_or_default();
        let beam_id = raw["beam_id"].as_u64().unwrap_or_default() as u32;
        let (n, v, m) = uls_envelope_forces(project_json, beam_id).map_err(ApiFault::from)?;
        input.n_ed = n;
        input.v_ed = v;
        input.m_ed = m;
    }
    let result = rdm_eurocode::ec3_connection_check(&input);
    Ok(ConnectionResultDto {
        topology: match input.topology {
            rdm_eurocode::JointTopology::EndPlate => "end_plate",
            rdm_eurocode::JointTopology::FinPlate => "fin_plate",
            rdm_eurocode::JointTopology::Gusset => "gusset",
        }
        .to_owned(),
        topology_label: input.topology.label().to_owned(),
        grade: input.grade.code().to_owned(),
        size: match input.size {
            rdm_eurocode::BoltSize::M12 => "M12",
            rdm_eurocode::BoltSize::M16 => "M16",
            rdm_eurocode::BoltSize::M20 => "M20",
            rdm_eurocode::BoltSize::M24 => "M24",
            rdm_eurocode::BoltSize::M27 => "M27",
            rdm_eurocode::BoltSize::M30 => "M30",
            rdm_eurocode::BoltSize::M36 => "M36",
        }
        .to_owned(),
        n_bolts: input.n_rows * input.n_cols,
        p1: input.p1,
        p2: input.p2,
        e1: input.e1,
        e2: input.e2,
        plate_t: input.plate_t,
        d0: input.size.hole(),
        steel_grade: input.steel_grade.clone(),
        weld_throat_a: input.weld_throat_a,
        weld_length: input.weld_length,
        n_ed: input.n_ed,
        v_ed: input.v_ed,
        m_ed: input.m_ed,
        trace: result.trace,
        utilization: result.utilization,
        governing: result.governing,
        fv_rd: result.fv_rd,
        fb_rd: result.fb_rd,
        ft_rd: result.ft_rd,
        v_eff_rd: result.v_eff_rd,
        fw_rd: result.fw_rd,
    })
}

/// Serializable influence-line payload (M12.2).
#[derive(Debug, Clone, Serialize)]
pub struct InfluenceLineDto {
    /// Member id.
    pub beam_id: u32,
    /// Response code (`uz` | `My` | `Vy` | `N` | `Rz`).
    pub response: String,
    /// Station ratios `x/L ∈ [0, 1]`.
    pub ratios: Vec<f64>,
    /// Influence ordinate `η(x)` at each station (response per N of load).
    pub values: Vec<f64>,
    /// Interpolated `η` at the requested `station_ratio` (scrubber).
    pub at_station: f64,
    /// Member span (m).
    pub span_m: f64,
}

/// M12.2: influence line `η(x)` of one response function along a member —
/// a unit vertical load walks the span and the response is sampled at
/// `n_stations + 1` positions. `response_kind` is one of `uz`, `My`,
/// `Vy`, `N`, `Rz`; `station_ratio ∈ [0, 1]` is the current scrubber
/// position (interpolated ordinate returned in `at_station`).
///
/// # Errors
///
/// Returns an [`ApiFault`] on invalid inputs.
pub fn influence_line(
    project_json: &str,
    beam_id: u32,
    station_ratio: f64,
    response_kind: &str,
) -> ApiResult<InfluenceLineDto> {
    let structure = cached_structure(project_json)?;
    let index = beam_index(&structure, beam_id)?;
    let response = ResponseKind::parse(response_kind);
    let values = rdm_solver::influence_line(&structure, index, response, 24)?;
    let (Some(p1), Some(p2)) = (
        structure.node(structure.beams[index].n1).ok(),
        structure.node(structure.beams[index].n2).ok(),
    ) else {
        return Err(ApiFault::from(SolveError::Sparse {
            message: format!("beam {beam_id} references missing nodes"),
        }));
    };
    let span = ((p2.x - p1.x).powi(2) + (p2.y - p1.y).powi(2) + (p2.z - p1.z).powi(2)).sqrt();
    let ratio = station_ratio.clamp(0.0, 1.0);
    let n = values.len().saturating_sub(1);
    let scaled = ratio * f64::from(n.max(1) as u32);
    let i = (scaled as usize).min(n);
    let frac = scaled - i as f64;
    // R5-ratified: i is clamped to ≤ n above, so values.get(i) is always in
    // range; unwrap_or_default/unwrap_or(lo) are bounds-safe interpolation
    // guards, not fabricated response values.
    let lo = values.get(i).copied().unwrap_or_default();
    let hi = values.get((i + 1).min(n)).copied().unwrap_or(lo);
    let at_station = lo + (hi - lo) * frac;
    Ok(InfluenceLineDto {
        beam_id,
        response: response.code().to_owned(),
        ratios: (0..=n)
            .map(|k| f64::from(k as u32) / f64::from(n.max(1) as u32))
            .collect(),
        values,
        at_station,
        span_m: span,
    })
}

/// M12.2: moving-load envelope of one member crossed by an axle train —
/// EN 1991-2 LM1 tandem (`{"preset": "lm1"}`) or a custom train
/// (`{"wheel_loads_n": [...], "axle_spacings_m": [...]}` — *Pont roulant*
/// wheel groups included). The train walks `n_positions + 1` placements
/// and the governing `(Mmax, Mmin, Vmax, Nmax, Rmax, uz_max)` envelope is
/// returned with the governing position ratio.
///
/// # Errors
///
/// Returns an [`ApiFault`] on invalid inputs.
pub fn moving_load_train(
    project_json: &str,
    beam_id: u32,
    train_json: &str,
    n_positions: usize,
) -> ApiResult<rdm_solver::TrainEnvelope> {
    let structure = cached_structure(project_json)?;
    let index = beam_index(&structure, beam_id)?;
    let train_spec: serde_json::Value = serde_json::from_str(train_json)
        .map_err(|e| SolveError::InvalidModel {
            message: format!("bad train payload: {e}"),
        })
        .map_err(ApiFault::from)?;
    let train = if train_spec["preset"].as_str() == Some("lm1") {
        AxleTrain::lm1_tandem()
    } else if train_spec["preset"].as_str() == Some("pont_roulant") {
        AxleTrain::bridge_crane(
            // R5-ratified: optional crane-preset params; absent → standard
            // 25 kN wheel / 3 m end-carriage spacing (preset defaults).
            train_spec["wheel_load_n"].as_f64().unwrap_or(25_000.0),
            train_spec["end_carriage_spacing_m"].as_f64().unwrap_or(3.0),
        )
    } else {
        // Custom train: n wheel loads with n − 1 axle spacings.
        let loads = train_spec["wheel_loads_n"].as_array().map_or_else(
            || vec![300_000.0],
            |a| {
                a.iter()
                    .filter_map(serde_json::Value::as_f64)
                    .collect::<Vec<f64>>()
            },
        );
        let spacings = train_spec["axle_spacings_m"]
            .as_array()
            .map_or_else(Vec::new, |a| {
                a.iter()
                    .filter_map(serde_json::Value::as_f64)
                    .collect::<Vec<f64>>()
            });
        AxleTrain {
            wheel_loads_n: if loads.is_empty() {
                vec![300_000.0]
            } else {
                loads
            },
            axle_spacings_m: spacings,
            // R5-ratified: optional wheel spacing; absent (0) means a single
            // tandem axle (no spacing), the correct degenerate train.
            wheel_spacing_m: train_spec["wheel_spacing_m"].as_f64().unwrap_or(0.0),
        }
    };
    train_envelope(&structure, index, &train, n_positions.clamp(4, 96)).map_err(ApiFault::from)
}

/// Per-beam min/max envelope across the checkerboard sub-cases.
#[derive(Debug, Clone, Serialize)]
pub struct PatternBeamEnvelope {
    /// Beam id.
    pub beam_id: u32,
    /// `[min, max]` of the member end moment `My` (N·m).
    pub my: [f64; 2],
    /// `[min, max]` of the member end shear `Vz` (N).
    pub vz: [f64; 2],
    /// `[min, max]` of the member axial force `N` (N).
    pub n: [f64; 2],
}

/// Serializable checkerboard pattern-load envelope (M12.4).
#[derive(Debug, Clone, Serialize)]
pub struct PatternEnvelopeDto {
    /// Number of detected spans.
    pub n_spans: usize,
    /// `pattern_live_loads(n_spans)` multipliers (all-loaded + 2 alternating).
    pub patterns: Vec<Vec<f64>>,
    /// Beam ids assigned to each span index.
    pub span_beam_ids: Vec<Vec<u32>>,
    /// Per-beam governing envelope across the pattern sub-cases (SI).
    pub beams: Vec<PatternBeamEnvelope>,
}

/// M12.4: EN 1990 pattern (checkerboard) variable sub-cases — the spans
/// of the X-aligned continuous members are detected from the vertical
/// supports, `pattern_live_loads` builds the all-loaded + 2 alternating
/// multipliers, each sub-case is solved with the scaled Variable loads
/// and the per-beam governing envelope is returned.
///
/// # Errors
///
/// Returns an [`ApiFault`] on invalid inputs.
#[allow(clippy::too_many_lines)]
pub fn pattern_loads_envelope(project_json: &str) -> ApiResult<PatternEnvelopeDto> {
    let structure = cached_structure(project_json)?;
    // Span detection: X-aligned beams chain into segments split at
    // nodes with a vertical (Uz) restraint.
    let supported: HashSet<u32> = structure
        .supports
        .iter()
        .filter(|s| s.locked_dofs.len() > 2 && s.locked_dofs[2])
        .map(|s| s.node_id)
        .collect();
    let mut span_of_beam: HashMap<u32, usize> = HashMap::new();
    let mut span_beam_ids: Vec<Vec<u32>> = Vec::new();
    // Walk each X-aligned beam chain from a supported start node.
    let x_beams: Vec<&rdm_model::Beam> = structure
        .beams
        .iter()
        .filter(|b| {
            let (Ok(n1), Ok(n2)) = (structure.node(b.n1), structure.node(b.n2)) else {
                return false;
            };
            let dx = (n2.x - n1.x).abs();
            dx > 1e-6 && dx > 1.4 * (n2.y - n1.y).abs().max((n2.z - n1.z).abs())
        })
        .collect();
    for start_beam in &x_beams {
        if span_of_beam.contains_key(&start_beam.id) {
            continue;
        }
        // Walk forward from n2 (and backward from n1) building the
        // ordered chain until a support or a dead end.
        let mut chain: Vec<&rdm_model::Beam> = Vec::new();
        let mut backward: Vec<&rdm_model::Beam> = Vec::new();
        let mut cursor_node = start_beam.n2;
        chain.push(start_beam);
        loop {
            if supported.contains(&cursor_node) {
                break;
            }
            let next = x_beams
                .iter()
                .find(|b| b.n1 == cursor_node && !span_of_beam.contains_key(&b.id));
            match next {
                Some(b) => {
                    chain.push(b);
                    cursor_node = b.n2;
                }
                None => break,
            }
        }
        let mut back_node = start_beam.n1;
        loop {
            if supported.contains(&back_node) {
                break;
            }
            let prev = x_beams
                .iter()
                .find(|b| b.n2 == back_node && !span_of_beam.contains_key(&b.id));
            match prev {
                Some(b) => {
                    backward.insert(0, b);
                    back_node = b.n1;
                }
                None => break,
            }
        }
        // Split the ordered chain into spans at supported nodes.
        let mut ordered = backward;
        ordered.extend(chain);
        let mut current_span: Vec<u32> = Vec::new();
        for beam in ordered {
            if span_of_beam.contains_key(&beam.id) {
                continue;
            }
            current_span.push(beam.id);
            if supported.contains(&beam.n2) {
                let span_index = span_beam_ids.len();
                for id in &current_span {
                    span_of_beam.insert(*id, span_index);
                }
                span_beam_ids.push(current_span.clone());
                current_span.clear();
            }
        }
        if !current_span.is_empty() {
            let span_index = span_beam_ids.len();
            for id in &current_span {
                span_of_beam.insert(*id, span_index);
            }
            span_beam_ids.push(current_span);
        }
    }
    let n_spans = span_beam_ids.len();
    if n_spans == 0 {
        return Ok(PatternEnvelopeDto {
            n_spans: 0,
            patterns: Vec::new(),
            span_beam_ids: Vec::new(),
            beams: Vec::new(),
        });
    }
    let patterns = rdm_eurocode::pattern_live_loads(n_spans);
    let mut beams: Vec<PatternBeamEnvelope> = structure
        .beams
        .iter()
        .map(|b| PatternBeamEnvelope {
            beam_id: b.id,
            my: [f64::INFINITY, f64::NEG_INFINITY],
            vz: [f64::INFINITY, f64::NEG_INFINITY],
            n: [f64::INFINITY, f64::NEG_INFINITY],
        })
        .collect();
    for pattern in &patterns {
        let mut s = structure.as_ref().clone();
        s.loads.clear();
        for load in &structure.loads {
            if load.case != LoadCase::Variable {
                s.loads.push(*load);
                continue;
            }
            let beam_of = match &load.kind {
                rdm_model::LoadKind::Trapezoid { beam_id, .. }
                | rdm_model::LoadKind::PointOnSpan { beam_id, .. } => Some(*beam_id),
                _ => None,
            };
            let multiplier = beam_of
                .and_then(|id| span_of_beam.get(&id))
                .and_then(|span| pattern.get(*span))
                .copied()
                // R5-ratified: a span absent from the pattern map carries
                // multiplier 1.0 (unfactored) — the correct default load factor.
                .unwrap_or(1.0);
            if multiplier.abs() < 1.0e-12 {
                continue;
            }
            let mut scaled = *load;
            match &mut scaled.kind {
                rdm_model::LoadKind::Trapezoid { q_start, q_end, .. } => {
                    *q_start *= multiplier;
                    *q_end *= multiplier;
                }
                rdm_model::LoadKind::PointOnSpan { forces, .. } => {
                    forces.fx *= multiplier;
                    forces.fy *= multiplier;
                    forces.fz *= multiplier;
                }
                _ => {}
            }
            s.loads.push(scaled);
        }
        let solved = rdm_solver::validate_and_solve(&s)?;
        let Some((_, sol)) = solved.cases.iter().find(|(c, _)| *c == LoadCase::Variable) else {
            return Err(ApiFault::from(SolveError::Sparse {
                message: "Variable case missing".into(),
            }));
        };
        for (i, _beam) in structure.beams.iter().enumerate() {
            let base = 12 * i;
            // M22-audit S0: a short solver output vector is an indexing
            // regression, not a zero-force state — fabricating `0.0` would
            // make the EC3 envelope silently pass. Surface a fault instead.
            let my = sol.beam_end_forces.get(base + 4).copied().ok_or_else(|| {
                ApiFault::invalid_model(format!(
                    "beam {i} end-force vector short at index {} (got {} entries)",
                    base + 4,
                    sol.beam_end_forces.len()
                ))
            })?;
            let vz = sol.beam_end_forces.get(base + 2).copied().ok_or_else(|| {
                ApiFault::invalid_model(format!(
                    "beam {i} end-force vector short at index {} (got {} entries)",
                    base + 2,
                    sol.beam_end_forces.len()
                ))
            })?;
            let n = sol.beam_end_forces.get(base).copied().ok_or_else(|| {
                ApiFault::invalid_model(format!(
                    "beam {i} end-force vector short at index {base} (got {} entries)",
                    sol.beam_end_forces.len()
                ))
            })?;
            let entry = &mut beams[i];
            entry.my[0] = entry.my[0].min(my);
            entry.my[1] = entry.my[1].max(my);
            entry.vz[0] = entry.vz[0].min(vz);
            entry.vz[1] = entry.vz[1].max(vz);
            entry.n[0] = entry.n[0].min(n);
            entry.n[1] = entry.n[1].max(n);
        }
    }
    Ok(PatternEnvelopeDto {
        n_spans,
        patterns,
        span_beam_ids,
        beams,
    })
}

/// Serializable pre-solve diagnostic (v1.6.0, `rdm_model::ModelIssue`).
#[derive(Debug, Clone, Serialize)]
pub struct ModelIssueDto {
    /// Stable machine code (`orphan_node`, `unconstrained_rigid_body`, ...).
    pub code: String,
    /// Entity the issue is about (node/beam id, `*` for global findings).
    pub subject: String,
    /// Pedagogical explanation (EN).
    pub message: String,
}

/// Structured pre-solve validation of the `.rdm` JSON (v1.6.0): returns the
/// full `ModelIssue` list from `rdm_model::validate_model` so Steps 1–3 can
/// surface live badges BEFORE a solve is attempted.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn validate_model_issues(project_json: &str) -> ApiResult<Vec<ModelIssueDto>> {
    let mut structure = resolve_strict(project_json)?;
    crate::support::resolve_properties(&mut structure);
    let issues = rdm_model::validate_model(&structure)
        .err()
        // R5-ratified: a valid model (Ok) yields no issues — None → empty vec
        // is the correct "no problems found" semantics, not a fabricated value.
        .unwrap_or_default();
    Ok(issues
        .iter()
        .map(|issue| ModelIssueDto {
            code: issue.code.slug().to_owned(),
            subject: issue.subject.clone(),
            message: issue.message.clone(),
        })
        .collect())
}

/// v1.8.0: EN 1990 combination set for the schema-v2 ψ table
/// (`6.10` or `6.10a/b` per the model settings) + SLS families.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn build_combinations_v2(
    project_json: &str,
) -> ApiResult<Vec<rdm_eurocode::en1990::CombinationRecipe>> {
    let project = crate::support::parse_project(project_json).map_err(ApiFault::invalid_model)?;
    Ok(rdm_eurocode::build_combinations_v2(
        &project.structure.load_cases,
        project.structure.settings.combination_method,
    ))
}

/// M12.3: SLS inter-storey drift check of the storey levels
/// (`d_r / h ≤ 1/300` or `1/500`) — solves the model, superposes the SLS
/// combination and pairs the nodes vertically between consecutive levels.
///
/// # Errors
///
/// Returns an [`ApiFault`] on invalid inputs.
pub fn storey_drift(
    project_json: &str,
    limit_denominator: u32,
) -> ApiResult<rdm_solver::StoreyDriftReport> {
    let structure = cached_structure(project_json)?;
    rdm_solver::interstorey_drift(&structure, limit_denominator.max(100)).map_err(ApiFault::from)
}

/// v2.0.0: EN 1991-2 LM1 moving-load envelope of one deck beam — the
/// tandem crossing the span in `n_positions` placements (max support
/// reaction, N).
///
/// # Errors
///
/// Returns an [`ApiFault`] on invalid inputs.
pub fn moving_loads_envelope(
    project_json: &str,
    beam_index_req: usize,
    n_positions: usize,
) -> ApiResult<f64> {
    // v2.0.1: parse + resolve through the cache — same family as the other
    // engine endpoints (an unresolved structure faults the assembly).
    let structure = cached_structure(project_json)?;
    rdm_solver::tandem_envelope(&structure, beam_index_req, n_positions.clamp(1, 24))
        .map_err(ApiFault::from)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;
    use rdm_model::{Beam, Node, Structure, Support};

    use crate::support::resolve_properties;

    fn demo_project() -> String {
        // Simply supported IPE 200 beam, 4 m, point load 10 kN at midspan.
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        // Pin + torsional restraint (prevents free spin about the axis).
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true, true, true, true, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        // Fork support at node 2: Uy+Uz (restrains the yaw rigid mode).
        s.supports.push(Support {
            node_id: 2,
            locked_dofs: [false, true, true, false, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.loads.push(rdm_model::Load {
            case: LoadCase::Variable,
            kind: rdm_model::LoadKind::PointOnSpan {
                beam_id: 1,
                position_ratio: 0.5,
                forces: rdm_model::GlobalForces::vertical(-10_000.0),
            },
        });
        serde_json::to_string(&rdm_model::ProjectFile::new("demo", s)).unwrap()
    }

    #[test]
    fn report_contains_cases_and_combinations() {
        let report = build_solve_report(&demo_project()).unwrap();
        assert_eq!(report.n_nodes, 2);
        assert_eq!(report.n_beams, 1);
        assert!(report.cases.iter().any(|c| c.code == "G"));
        assert!(report.cases.iter().any(|c| c.code == "Q"));
        let uls = report
            .combinations
            .iter()
            .find(|c| c.kind == "ULS")
            .expect("ULS combination present");
        assert_eq!(uls.label, "1.35G + 1.50Q");
        let beam = &uls.beams[0];
        assert!(beam.utilization > 0.0);
    }

    /// v1.4.0: the combination result exposes every individual EC3
    /// ratio, the buckling factors and the governing bending resistance.
    #[test]
    fn combination_result_exposes_full_ec3_detail() {
        let report = build_solve_report(&demo_project()).unwrap();
        let uls = report
            .combinations
            .iter()
            .find(|c| c.kind == "ULS")
            .expect("ULS combination present");
        let beam = &uls.beams[0];
        assert!(!beam.checks.is_empty(), "checks must list every ratio");
        assert!(
            beam.checks.iter().any(|(name, _)| name == "NEd/Npl,Rd"),
            "axial ratio present, got {:?}",
            beam.checks
        );
        assert!(beam.utilization > 0.0);
        assert_ne!(beam.governing_check, "-");
        assert!(beam.m_rd > 0.0, "governing bending resistance > 0");
    }

    /// M11.1: a beam referencing a composite section solves natively —
    /// the persisted definition resolves into the section table before
    /// validation and the EN 1993-1-1 pass verifies the projected dims.
    #[test]
    fn composite_section_beam_solves_natively() {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "PRS-300", "S235JR"));
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true, true, true, true, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.supports.push(Support {
            node_id: 2,
            locked_dofs: [false, true, true, false, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.loads.push(rdm_model::Load {
            case: LoadCase::Variable,
            kind: rdm_model::LoadKind::PointOnSpan {
                beam_id: 1,
                position_ratio: 0.5,
                forces: rdm_model::GlobalForces::vertical(-10_000.0),
            },
        });
        s.custom_sections.push(rdm_model::CompositeSectionDef {
            name: "PRS-300".to_owned(),
            grade: rdm_model::SteelGrade::S355,
            elements: vec![
                rdm_model::CompositeElement {
                    kind: rdm_model::CompositeElementKind::Plate {
                        length: 0.2,
                        thickness: 0.012,
                    },
                    dy: 0.0,
                    dz: 0.144,
                    theta: 0.0,
                    mirror_y: false,
                    mirror_z: false,
                },
                rdm_model::CompositeElement {
                    kind: rdm_model::CompositeElementKind::Plate {
                        length: 0.2,
                        thickness: 0.012,
                    },
                    dy: 0.0,
                    dz: -0.144,
                    theta: 0.0,
                    mirror_y: false,
                    mirror_z: false,
                },
                rdm_model::CompositeElement {
                    kind: rdm_model::CompositeElementKind::Plate {
                        length: 0.276,
                        thickness: 0.008,
                    },
                    dy: 0.0,
                    dz: 0.0,
                    theta: core::f64::consts::FRAC_PI_2,
                    mirror_y: false,
                    mirror_z: false,
                },
            ],
        });
        let json = serde_json::to_string(&rdm_model::ProjectFile::new("composite", s)).unwrap();

        // No unknown_section diagnostic: the composite resolves natively.
        let mut structure = rdm_model::ProjectFile::load_json(json.as_bytes())
            .unwrap()
            .structure;
        resolve_properties(&mut structure);
        assert!(
            rdm_model::validate_model(&structure).is_ok(),
            "composite model must validate"
        );
        assert!(structure.sections.contains_key("PRS-300"));

        let report = build_solve_report(&json).unwrap();
        assert_eq!(report.n_beams, 1);
        let uls = report
            .combinations
            .iter()
            .find(|c| c.kind == "ULS")
            .expect("ULS combination present");
        let beam = &uls.beams[0];
        assert!(
            beam.utilization > 0.0,
            "EC3 check must run on the composite"
        );
        assert!(beam.class_index.is_some(), "classification present");
        assert!(beam.m_rd > 0.0, "bending resistance present");
    }

    #[test]
    fn midspan_deflection_matches_analytical_value() {
        let report = build_solve_report(&demo_project()).unwrap();
        let sls = report
            .combinations
            .iter()
            .find(|c| c.kind == "SLS")
            .unwrap();
        // SLS = G + Q: midspan point load + self-weight UDL.
        // Point load: P L^3 / 48 E I; self-weight: 5 (rho A g) L^4 / 384 E I.
        let q_self = 7850.0 * 2.848e-3 * 9.80665;
        let expected = 10_000.0 * 64.0 / (48.0 * 210e9 * 1.943e-5)
            + 5.0 * q_self * 256.0 / (384.0 * 210e9 * 1.943e-5);
        assert_relative_eq!(sls.beams[0].midspan_deflection, expected, epsilon = 1e-9);
    }

    #[test]
    fn malformed_json_is_a_clean_fault() {
        let err = build_solve_report("nope").unwrap_err();
        assert_eq!(err.kind, crate::support::ApiFaultKind::InvalidModel);
        assert!(err.message.contains("malformed"));
    }

    #[test]
    fn resolve_properties_fills_catalog_entries() {
        let project: rdm_model::ProjectFile = serde_json::from_str(&demo_project()).unwrap();
        let mut structure = project.structure;
        assert!(structure.sections.is_empty());
        resolve_properties(&mut structure);
        assert!(structure.sections.contains_key("IPE 200"));
        assert!(structure.materials.contains_key("S235JR"));
    }

    /// v1.6.0: the combination report carries the exact EN 1990
    /// multipliers so Step 5 superposes ELU reactions across all cases.
    #[test]
    fn combination_report_exposes_multipliers() {
        let report = build_solve_report(&demo_project()).unwrap();
        let uls = report
            .combinations
            .iter()
            .find(|c| c.kind == "ULS")
            .expect("ULS present");
        assert_eq!(uls.multipliers.len(), 2);
        assert_eq!(uls.multipliers[0].0, "G");
        assert!((uls.multipliers[0].1 - 1.35).abs() < 1e-12);
        assert!((uls.multipliers[1].1 - 1.5).abs() < 1e-12);
    }

    /// v1.6.0: every beam result carries Npl,Rd / Vpl,Rd / length so the
    /// Step 4 diagnostic rail reports the full EC3 resistance set.
    #[test]
    fn beam_result_exposes_resistances_and_length() {
        let report = build_solve_report(&demo_project()).unwrap();
        let uls = report
            .combinations
            .iter()
            .find(|c| c.kind == "ULS")
            .expect("ULS present");
        let beam = &uls.beams[0];
        assert!(beam.n_pl_rd > 0.0, "Npl,Rd must be positive");
        assert!(beam.v_pl_rd > 0.0, "Vpl,Rd must be positive");
        assert!((beam.length - 4.0).abs() < 1e-9, "member length 4 m");
    }

    /// v1.6.0: the span-force sampling exposes the torsional moment T
    /// (5th internal-force curve).
    #[test]
    fn span_forces_expose_torsion() {
        let project_json = demo_project();
        let report = build_solve_report(&project_json).unwrap();
        assert!(!report.cases.is_empty());
        // The pure pipeline behind `beam_span_forces` fills `t` from the
        // end-force block; assert on the DTO construction path via the
        // cached solve + sampling used by the wasm entry.
        let solved = cached_solved_model(&project_json).expect("cached solve");
        let mut project: rdm_model::ProjectFile = serde_json::from_str(&project_json).unwrap();
        resolve_properties(&mut project.structure);
        let weights = combination_weights(&solved, "ULS").expect("ULS weights");
        let state = rdm_solver::superimposed_beam_state(&project.structure, &solved, &weights, 0)
            .expect("state");
        let stations = rdm_solver::beam_forces_at(&state, 3).expect("stations");
        assert_eq!(stations.len(), 3);
        // Torsion stays finite (zero for this load case, but present).
        assert!(stations.iter().all(|(_, f)| f.t.is_finite()));
    }

    /// v1.6.0: the solve cache returns the SAME solved model for a repeated
    /// project JSON (identity via Rc pointer equality) and re-solves when
    /// the JSON changes.
    #[test]
    fn solve_cache_reuses_factorized_model() {
        let json = demo_project();
        let first = cached_solved_model(&json).expect("first solve");
        let second = cached_solved_model(&json).expect("cached solve");
        assert!(
            std::rc::Rc::ptr_eq(&first, &second),
            "identical JSON must hit the cache"
        );
        // Mutating the name changes the serialized JSON -> fresh solve.
        let mut project: rdm_model::ProjectFile = serde_json::from_str(&json).unwrap();
        project.name = "Muté".to_owned();
        let other =
            cached_solved_model(&serde_json::to_string(&project).unwrap()).expect("re-solve");
        assert!(!std::rc::Rc::ptr_eq(&first, &other), "new JSON re-solves");
    }
}
