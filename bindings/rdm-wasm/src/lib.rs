//! WASM facade of the RDM Studio core (ARCHITECTURE.md §5, `bindings/rdm-wasm`).
//!
//! The worker calls:
//! - [`catalog_sections`] / [`catalog_materials`] for the UI pickers,
//! - [`solve`] which validates the `.rdm` JSON model, solves every
//!   elementary case through the sparse Cholesky and returns a typed report
//!   (per-case displacements/reactions/end forces + ULS/SLS combinations
//!   with Eurocode 3 utilizations).
//!
//! Zero-copy buffers live in [`buffers`]; the report payload itself uses
//! `serde-wasm-bindgen` (structured pass-through, §2.2).

pub mod buffers;

use std::collections::BTreeMap;

use serde::Serialize;
use wasm_bindgen::prelude::*;

use rdm_eurocode::{Factors, build_combinations, member_check};
use rdm_model::{LoadCase, MaterialProperties, SectionProperties, Structure};
use rdm_solver::{
    AxleTrain, Fem2dReport, Fem2dSpec, ResponseKind, SolveError, SolvedModel, build_elements,
    solve_fem2d, span_loads_local, station_forces, superimpose, train_envelope, validate_and_solve,
    von_mises_grid,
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
}

/// Summary of one profile designation for the UI pickers.
#[derive(Debug, Clone, Serialize)]
pub struct SectionSummary {
    /// EN designation (e.g. `IPE 200`, `CHS 114.3x6`).
    pub designation: String,
    /// Series family (`IPE`, `HEA`, ...).
    pub family: String,
    /// Governing standard (e.g. `EN 10365`).
    pub standard: String,
}

/// Model errors surfaced to JS.
#[derive(Debug, Clone, Serialize)]
pub struct SolveFault {
    /// Machine-readable kind (`invalid_model`, `mechanism`, `sparse`...).
    pub kind: String,
    /// Pedagogical message (EN).
    pub message: String,
}

impl From<&SolveError> for SolveFault {
    fn from(err: &SolveError) -> Self {
        let (kind, message) = match err {
            SolveError::InvalidModel { message } => ("invalid_model", message.clone()),
            SolveError::UnstableMechanism { message } => ("mechanism", message.clone()),
            SolveError::Load(err) => ("load", err.to_string()),
            SolveError::Sparse { message } => ("sparse", message.clone()),
        };
        Self {
            kind: kind.to_owned(),
            message,
        }
    }
}

/// Resolves the section/material tables of a structure from the embedded
/// catalogs (mutates `sections`/`materials` only when a designation is
/// known; unknown ids stay and validation reports them). M11.1: composite
/// sections declared on `Structure::custom_sections` resolve natively into
/// the same table so beams referencing them solve and verify like any
/// catalog profile.
pub fn resolve_properties(structure: &mut Structure) {
    let profiles = rdm_eurocode::profile_catalog();
    let materials = rdm_eurocode::material_catalog();
    let mut sections: BTreeMap<String, SectionProperties> = BTreeMap::new();
    for beam in &structure.beams {
        if let Ok(props) = profiles.properties(&beam.section_id) {
            sections.insert(beam.section_id.clone(), props);
        }
    }
    for def in &structure.custom_sections {
        if let Ok(result) = rdm_cad::compute_composite_section(def) {
            sections.insert(def.name.clone(), result.section_properties);
        }
    }
    let mut mats: BTreeMap<String, MaterialProperties> = BTreeMap::new();
    for beam in &structure.beams {
        if let Ok(props) = materials.properties(&beam.material_id) {
            mats.insert(beam.material_id.clone(), props);
        }
    }
    structure.sections.extend(sections);
    structure.materials.extend(mats);
}

/// Builds the full report (validation + solve + combinations + EC3 checks).
///
/// # Errors
///
/// Returns [`SolveError`] when validation, assembly, factorization or the
/// normative checks fail.
pub fn build_solve_report(project_json: &str) -> Result<SolveReport, SolveError> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| SolveError::InvalidModel {
            message: format!("malformed .rdm payload: {e}"),
        })?;
    let mut structure = project.structure;
    resolve_properties(&mut structure);
    let solved = validate_and_solve(&structure)?;

    let mut cases = Vec::new();
    for (case, solution) in &solved.cases {
        cases.push(CaseReport {
            code: case.code().to_owned(),
            displacements: solution.displacements.clone(),
            reactions: solution.reactions.clone(),
            beam_end_forces: solution.beam_end_forces.clone(),
        });
    }

    let combinations = build_combination_reports(&structure, &solved)?;
    Ok(SolveReport {
        n_nodes: solved.n_nodes,
        n_beams: solved.n_beams,
        cases,
        combinations,
        inactive_beam_ids: solved.inactive_beam_ids.clone(),
    })
}

fn build_combination_reports(
    structure: &Structure,
    solved: &SolvedModel,
) -> Result<Vec<CombinationReport>, SolveError> {
    let present: Vec<LoadCase> = solved.cases.iter().map(|(c, _)| *c).collect();
    let combos = build_combinations(&present, &Factors::default());
    let mut reports = Vec::new();
    let elements = build_elements(structure)?;

    for combo in &combos {
        let (_u, _r, f) = superimpose(solved, &combo.multipliers)?;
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
                    let length = beam_length(structure, beam).unwrap_or(0.0);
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
                    for ratio in rdm_solver::STATIONS {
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
            });
        }
        reports.push(CombinationReport {
            kind: combo.kind.code().to_owned(),
            label: combo.label(),
            multipliers,
            beams,
        });
    }
    Ok(reports)
}

fn beam_length(structure: &Structure, beam: &rdm_model::Beam) -> Option<f64> {
    let n1 = structure.node(beam.n1).ok()?;
    let n2 = structure.node(beam.n2).ok()?;
    Some(((n2.x - n1.x).powi(2) + (n2.y - n1.y).powi(2) + (n2.z - n1.z).powi(2)).sqrt())
}

// --------------------------------------------------------------------------
// Modal + section-cut engines (v1.0.0)
// --------------------------------------------------------------------------

/// Serializable modal DTO (solver types stay serde-free).
#[derive(Debug, Clone, Serialize)]
pub struct ModeShapeDto {
    /// 1-based mode index.
    pub mode_index: usize,
    /// Natural frequency (Hz).
    pub frequency_hz: f64,
    /// Circular frequency (rad/s).
    pub omega: f64,
    /// Global modal displacements `[6n]`.
    pub displacements: Vec<f64>,
    /// v2.1.0: effective modal mass ratios `[X, Y, Z]` in `0.0..=1.0`
    /// (fraction of the total structural mass participating per direction).
    pub effective_mass_ratios: [f64; 3],
}

/// Serializable modal report.
#[derive(Debug, Clone, Serialize)]
pub struct ModalReportDto {
    /// Number of extracted modes.
    pub n_modes: usize,
    /// Modes, ascending frequency.
    pub modes: Vec<ModeShapeDto>,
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

/// Combination weights for the requested kind (`ULS`/`SLS`).
fn combination_weights(solved: &SolvedModel, kind: &str) -> Option<Vec<(LoadCase, f64)>> {
    let present: Vec<LoadCase> = solved.cases.iter().map(|(c, _)| *c).collect();
    let combos = build_combinations(&present, &Factors::default());
    combos
        .iter()
        .find(|c| c.kind.code() == kind)
        .map(|c| c.multipliers.clone())
}

// --------------------------------------------------------------------------
// wasm_bindgen wrappers
// --------------------------------------------------------------------------

/// Serializable section outline metadata for the 3D extrusion (bug 2).
#[derive(Debug, Clone, Serialize)]
pub struct SectionShapeDto {
    /// Profile designation (`IPE 200`, ...).
    pub designation: String,
    /// Shape family name (`DoubleSymmetricI`, ...).
    pub shape: String,
    /// Overall depth h (m).
    pub h: Option<f64>,
    /// Flange width b (m).
    pub b: Option<f64>,
    /// Web thickness tw (m).
    pub tw: Option<f64>,
    /// Flange thickness tf (m).
    pub tf: Option<f64>,
    /// Cross-sectional area A (v1.6.0, m²) so `computeModelMassKg` uses the
    /// exact catalog area with zero extra worker roundtrips.
    pub a: f64,
}

/// Lists every profile with its true SI outline dimensions (bug 2: real
/// extruded profiles instead of 80 mm square boxes).
///
/// # Errors
///
/// Returns a `JsValue` fault when serialization fails.
#[wasm_bindgen]
pub fn catalog_section_shapes() -> Result<JsValue, JsValue> {
    let profiles = rdm_eurocode::profile_catalog();
    let shapes: Vec<SectionShapeDto> = profiles
        .designations()
        .into_iter()
        .filter_map(|d| {
            let props = profiles.properties(d).ok()?;
            Some(SectionShapeDto {
                designation: d.to_owned(),
                shape: format!("{:?}", props.shape),
                h: props.h,
                b: props.b,
                tw: props.tw,
                tf: props.tf,
                a: props.a,
            })
        })
        .collect();
    serde_wasm_bindgen::to_value(&shapes).map_err(Into::into)
}

/// Serializable EN 10365 properties for the Step 1 inspector.
#[derive(Debug, Clone, Serialize)]
pub struct SectionPropertiesDto {
    /// Profile designation.
    pub designation: String,
    /// Area A (m²).
    pub a: f64,
    /// Strong-axis second moment Iy (m⁴).
    pub iy: f64,
    /// Weak-axis second moment Iz (m⁴).
    pub iz: f64,
    /// St-Venant torsion constant It (m⁴).
    pub it: f64,
    /// Warping constant Iw (m⁶, optional).
    pub iw: Option<f64>,
    /// Elastic strong-axis modulus Wely (m³).
    pub wel_y: f64,
    /// Plastic strong-axis modulus Wply (m³, optional).
    pub wpl_y: Option<f64>,
    /// Linear mass (kg/m).
    pub mass_per_m: f64,
}

/// Full catalog properties of one designation (EN 10365 inspector row).
///
/// # Errors
///
/// Returns a `JsValue` fault when the designation is unknown or
/// serialization fails.
#[wasm_bindgen]
pub fn catalog_section_properties(designation: &str) -> Result<JsValue, JsValue> {
    let profiles = rdm_eurocode::profile_catalog();
    let outcome = (|| {
        let props = profiles
            .properties(designation)
            .map_err(|e| e.to_string())?;
        let mass_per_m = props.a * 7850.0;
        Ok(SectionPropertiesDto {
            designation: designation.to_owned(),
            a: props.a,
            iy: props.iy,
            iz: props.iz,
            it: props.it,
            iw: props.iw,
            wel_y: props.wel_y,
            wpl_y: props.wpl_y,
            mass_per_m,
        })
    })();
    match outcome {
        Ok(dto) => serde_wasm_bindgen::to_value(&dto).map_err(Into::into),
        Err(message) => serde_wasm_bindgen::to_value(&SolveFault {
            kind: "Catalog".to_owned(),
            message,
        })
        .map_err(Into::into),
    }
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
    /// Torsional moment T (v1.6.0, N·m) — the 5th uPlot curve.
    pub t: f64,
}

// --------------------------------------------------------------------------
// v1.6.0 solve cache: the last (project_json, solved model) pair is kept
// alive in a thread-local slot so `section_stress_grid` / `beam_span_forces`
// reuse the already-factorized Cholesky while scrubbing x ∈ [0, L] — the
// 40-IPC waterfall (validate + assemble + factorize on EVERY scrub frame)
// collapses to a plain struct clone of the DTOs (< 0.05 ms per call).
// --------------------------------------------------------------------------

thread_local! {
    static SOLVE_CACHE: std::cell::RefCell<Option<(String, std::rc::Rc<SolvedModel>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Solves `project_json` through the one-entry factorization cache.
///
/// # Errors
///
/// Propagates [`SolveError`] when parsing, validation or factorization
/// fails.
fn cached_solved_model(project_json: &str) -> Result<std::rc::Rc<SolvedModel>, SolveError> {
    SOLVE_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some((key, solved)) = slot.as_ref()
            && key == project_json
        {
            return Ok(std::rc::Rc::clone(solved));
        }
        let project: rdm_model::ProjectFile =
            serde_json::from_str(project_json).map_err(|e| SolveError::InvalidModel {
                message: format!("malformed .rdm payload: {e}"),
            })?;
        let mut structure = project.structure;
        resolve_properties(&mut structure);
        let solved = std::rc::Rc::new(validate_and_solve(&structure)?);
        *slot = Some((project_json.to_owned(), std::rc::Rc::clone(&solved)));
        Ok(solved)
    })
}

thread_local! {
    /// v2.0.1: parsed-structure cache for analyses that need the model but
    /// not the factorization (linear buckling) — repeated endpoint mounts
    /// skip the re-parse + `resolve_properties` walk.
    static PARSE_CACHE: std::cell::RefCell<Option<(String, std::rc::Rc<rdm_model::Structure>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Parses `project_json` through the one-entry parse cache.
///
/// # Errors
///
/// Propagates [`SolveError`] on malformed payloads.
fn cached_structure(project_json: &str) -> Result<std::rc::Rc<rdm_model::Structure>, SolveError> {
    PARSE_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some((key, structure)) = slot.as_ref()
            && key == project_json
        {
            return Ok(std::rc::Rc::clone(structure));
        }
        let project: rdm_model::ProjectFile =
            serde_json::from_str(project_json).map_err(|e| SolveError::InvalidModel {
                message: format!("malformed .rdm payload: {e}"),
            })?;
        let mut structure = project.structure;
        resolve_properties(&mut structure);
        let structure = std::rc::Rc::new(structure);
        *slot = Some((project_json.to_owned(), std::rc::Rc::clone(&structure)));
        Ok(structure)
    })
}

/// n-point internal-force sampling of one member under a combination
/// (Step 4 docked diagrams).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on invalid inputs.
#[wasm_bindgen]
pub fn beam_span_forces(
    project_json: &str,
    beam_id: u32,
    combo_kind: &str,
    n_ratios: usize,
) -> Result<JsValue, JsValue> {
    let outcome = (|| -> Result<Vec<SpanForcesDto>, SolveError> {
        // v1.6.0: cached factorization — repeated scrubs reuse the solved
        // model when the project JSON is unchanged.
        let solved = cached_solved_model(project_json)?;
        let project: rdm_model::ProjectFile =
            serde_json::from_str(project_json).map_err(|e| SolveError::InvalidModel {
                message: format!("malformed .rdm payload: {e}"),
            })?;
        let mut structure = project.structure;
        resolve_properties(&mut structure);
        let index =
            structure
                .beams
                .iter()
                .position(|b| b.id == beam_id)
                .ok_or(SolveError::Sparse {
                    message: format!("unknown beam id {beam_id}"),
                })?;
        let weights = combination_weights(&solved, combo_kind).ok_or(SolveError::Sparse {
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
    })();
    match outcome {
        Ok(dtos) => serde_wasm_bindgen::to_value(&dtos).map_err(Into::into),
        Err(err) => {
            let fault: SolveFault = SolveFault::from(&err);
            serde_wasm_bindgen::to_value(&fault).map_err(Into::into)
        }
    }
}

/// Lists every profile designation of the embedded catalogs.
///
/// # Errors
///
/// Returns a [`JsValue`] fault when serialization fails.
#[wasm_bindgen]
pub fn catalog_sections() -> Result<JsValue, JsValue> {
    let profiles = rdm_eurocode::profile_catalog();
    let summaries: Vec<SectionSummary> = profiles
        .designations()
        .iter()
        .filter_map(|d| {
            profiles.entry(d).ok().map(|entry| SectionSummary {
                designation: entry.designation.clone(),
                family: format!("{:?}", entry.family),
                standard: entry.family.standard().to_owned(),
            })
        })
        .collect();
    serde_wasm_bindgen::to_value(&summaries).map_err(Into::into)
}

/// Lists every material designation of the embedded catalog.
///
/// # Errors
///
/// Returns a [`JsValue`] fault when serialization fails.
#[wasm_bindgen]
pub fn catalog_materials() -> Result<JsValue, JsValue> {
    let materials = rdm_eurocode::material_catalog();
    serde_wasm_bindgen::to_value(&materials.designations()).map_err(Into::into)
}

/// v2.0.2: migrates a legacy `.rdm` payload to the canonical v2 JSON
/// (`migrate_to_v2` + catalog resolution round-trip through the worker).
///
/// # Errors
///
/// Returns a serialized [`SolveFault`] on malformed payloads.
#[wasm_bindgen]
pub fn migrate_project_json(project_json: &str) -> Result<String, JsValue> {
    let project = rdm_model::ProjectFile::load_json(project_json.as_bytes())
        .map_err(|e| fault_err("InvalidModel", format!("invalid .rdm payload: {e}")))?;
    project
        .to_canonical_json()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|e| fault_err("InvalidModel", format!("canonical write failed: {e}")))
}

/// Solves the `.rdm` JSON project and returns the typed report.
///
/// # Errors
///
/// Returns a serialized [`SolveFault`] on any model, solve or check failure.
#[wasm_bindgen]
pub fn solve(project_json: &str) -> Result<JsValue, JsValue> {
    match build_solve_report(project_json) {
        Ok(report) => serde_wasm_bindgen::to_value(&report).map_err(Into::into),
        Err(err) => {
            let fault: SolveFault = SolveFault::from(&err);
            serde_wasm_bindgen::to_value(&fault).map_err(Into::into)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_relative_eq;
    use rdm_model::{Beam, Node, Support};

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

    /// v1.4.0: the canonical SHA-256 fingerprint is a 64-char hex string.
    #[test]
    fn project_fingerprint_returns_64_char_hex() {
        let text = project_fingerprint_structure(&demo_project()).expect("fingerprint");
        assert_eq!(text.len(), 64, "sha-256 hex length, got {text}");
        assert!(
            text.chars().all(|c| c.is_ascii_hexdigit()),
            "hex alphabet only: {text}"
        );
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
        let fault = SolveFault::from(&err);
        assert_eq!(fault.kind, "invalid_model");
        assert!(fault.message.contains("malformed"));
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

    /// v1.6.0: the parametric generator emits a complete `.rdm` project
    /// whose model passes pre-solve validation once properties resolve.
    #[test]
    fn generate_parametric_produces_valid_project() {
        let params = r#"
            { "template": "WarrenTruss", "span_m": 24.0, "height_m": 3.0,
              "bays": 4, "primary_section": "IPE 200",
              "secondary_section": "IPE 140", "material_id": "S235JR" }
        "#;
        let json =
            generate_parametric_json(params, "Treillis param").expect("parametric generation");
        let mut project: rdm_model::ProjectFile = serde_json::from_str(&json).expect("parse");
        assert_eq!(project.name, "Treillis param");
        assert_eq!(project.structure.nodes.len(), 9);
        assert_eq!(project.structure.beams.len(), 15);
        resolve_properties(&mut project.structure);
        assert!(
            rdm_model::validate_model(&project.structure).is_ok(),
            "generated model must validate once properties resolve"
        );
    }

    #[test]
    fn generate_parametric_rejects_bad_params() {
        let err = generate_parametric_json(
            r#"{ "template": "WarrenTruss", "span_m": -4.0, "height_m": 3.0,
                 "bays": 4, "primary_section": "IPE 200",
                 "secondary_section": "IPE 140", "material_id": "S235JR" }"#,
            "x",
        )
        .expect_err("negative span rejected");
        assert!(err.contains("span_m"));
    }

    /// v1.6.0: structured pre-solve diagnostics surface machine codes.
    #[test]
    fn validate_model_issues_reports_structured_diagnostics() {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.nodes.push(Node::new(3, 8.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        let project = rdm_model::ProjectFile::new("orphan", s);
        let issues = rdm_model::validate_model(&project.structure)
            .err()
            .unwrap_or_default();
        let orphan = issues
            .iter()
            .find(|i| i.code.slug() == "orphan_node")
            .expect("orphan node 3 must surface");
        assert_eq!(orphan.subject, "3");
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

/// Natural frequencies and mode shapes (v1.0.0 Step 4 KPI 4 + modal table).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on invalid models or solver
/// failure.
#[wasm_bindgen]
pub fn modal_analysis(project_json: &str, n_modes: usize) -> Result<JsValue, JsValue> {
    let outcome = (|| -> Result<ModalReportDto, SolveError> {
        let project: rdm_model::ProjectFile =
            serde_json::from_str(project_json).map_err(|e| SolveError::InvalidModel {
                message: format!("malformed .rdm payload: {e}"),
            })?;
        let mut structure = project.structure;
        resolve_properties(&mut structure);
        let _solved = validate_and_solve(&structure)?;
        // v1.3.0: clean exposure of up to 6 eigenmodes (clamp the request).
        let report = rdm_solver::modal_analysis(&structure, n_modes.clamp(1, 6)).map_err(|e| {
            SolveError::Sparse {
                message: e.to_string(),
            }
        })?;
        Ok(ModalReportDto {
            n_modes: report.n_modes,
            modes: report
                .modes
                .iter()
                .map(|m| ModeShapeDto {
                    mode_index: m.mode_index,
                    frequency_hz: m.frequency_hz,
                    omega: m.omega,
                    displacements: m.displacements.clone(),
                    effective_mass_ratios: m.effective_mass_ratios,
                })
                .collect(),
        })
    })();
    match outcome {
        Ok(dto) => serde_wasm_bindgen::to_value(&dto).map_err(Into::into),
        Err(err) => {
            let fault: SolveFault = SolveFault::from(&err);
            serde_wasm_bindgen::to_value(&fault).map_err(Into::into)
        }
    }
}

/// `sigma_vM(y, z)` cross-section grid at one span station (Step 4 heatmap).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on invalid inputs.
#[wasm_bindgen]
pub fn section_stress_grid(
    project_json: &str,
    beam_id: u32,
    combo_kind: &str,
    ratio: f64,
    grid_n: usize,
) -> Result<JsValue, JsValue> {
    let outcome = (|| -> Result<StressGridDto, SolveError> {
        // v1.6.0: cached factorization — repeated scrubs reuse the solved
        // model when the project JSON is unchanged.
        let solved = cached_solved_model(project_json)?;
        let project: rdm_model::ProjectFile =
            serde_json::from_str(project_json).map_err(|e| SolveError::InvalidModel {
                message: format!("malformed .rdm payload: {e}"),
            })?;
        let mut structure = project.structure;
        resolve_properties(&mut structure);
        let index =
            structure
                .beams
                .iter()
                .position(|b| b.id == beam_id)
                .ok_or(SolveError::Sparse {
                    message: format!("unknown beam id {beam_id}"),
                })?;
        let weights = combination_weights(&solved, combo_kind).ok_or({
            SolveError::Sparse {
                message: format!("unknown combination kind {combo_kind}"),
            }
        })?;
        let state = rdm_solver::superimposed_beam_state(&structure, &solved, &weights, index)?;
        let beam = &structure.beams[index];
        let section = structure.sections.get(&beam.section_id).ok_or({
            SolveError::Sparse {
                message: format!("unknown section {}", beam.section_id),
            }
        })?;
        let length = beam_length(&structure, beam).unwrap_or(1.0);
        let forces = rdm_solver::station_forces(&state.end_forces, &state.spans, length, ratio);
        let grid = von_mises_grid(section, forces, grid_n);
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
    })();
    match outcome {
        Ok(dto) => serde_wasm_bindgen::to_value(&dto).map_err(Into::into),
        Err(err) => {
            let fault: SolveFault = SolveFault::from(&err);
            serde_wasm_bindgen::to_value(&fault).map_err(Into::into)
        }
    }
}

/// Imports a DXF drawing as a fresh `.rdm` model (v1.0.0 Step 1 CAD modal):
/// `LINE` / polyline entities become members, coincident nodes merge within
/// a 1 mm tolerance and T/X intersections split. Every member gets the
/// default `IPE 200` / `S235JR` designation; the user refines afterwards.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on parse or topology failure.
#[wasm_bindgen]
pub fn import_dxf(bytes: &[u8], project_name: &str) -> Result<JsValue, JsValue> {
    let outcome = import_cad_structure(bytes, "import.dxf", project_name);
    match outcome {
        Ok(json) => serde_wasm_bindgen::to_value(&json).map_err(Into::into),
        Err(message) => serde_wasm_bindgen::to_value(&SolveFault {
            kind: "Cad".to_owned(),
            message,
        })
        .map_err(Into::into),
    }
}

/// Imports a `.dxf`, `.step`/`.stp` or `.igs`/`.iges` wireframe as a
/// `.rdm` project JSON (v1.3.0): extension-dispatched CAD import with
/// dense sequential 1-based member ids.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on unsupported extensions,
/// parse failures or empty topologies.
#[wasm_bindgen]
pub fn import_cad(bytes: &[u8], filename: &str, project_name: &str) -> Result<JsValue, JsValue> {
    let outcome = import_cad_structure(bytes, filename, project_name);
    match outcome {
        Ok(json) => serde_wasm_bindgen::to_value(&json).map_err(Into::into),
        Err(message) => serde_wasm_bindgen::to_value(&SolveFault {
            kind: "Cad".to_owned(),
            message,
        })
        .map_err(Into::into),
    }
}

/// Pure fingerprint helper behind [`project_fingerprint`] (native-testable).
///
/// # Errors
///
/// Returns a message string on malformed payloads or canonicalization
/// failures.
fn project_fingerprint_structure(project_json: &str) -> Result<String, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    project.fingerprint().map_err(|e| e.to_string())
}

/// Deterministic SHA-256 fingerprint of the canonical `.rdm`
/// serialization (v1.4.0): surfaces on the Step 5 A4 sheet and the
/// Takumi PDF so every printed note carries a verifiable model hash.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn project_fingerprint(project_json: &str) -> Result<JsValue, JsValue> {
    let outcome = project_fingerprint_structure(project_json);
    match outcome {
        Ok(hash) => serde_wasm_bindgen::to_value(&hash).map_err(Into::into),
        Err(message) => serde_wasm_bindgen::to_value(&SolveFault {
            kind: "InvalidModel".to_owned(),
            message,
        })
        .map_err(Into::into),
    }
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
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn validate_model_issues(project_json: &str) -> Result<JsValue, JsValue> {
    let outcome = (|| -> Result<Vec<ModelIssueDto>, SolveError> {
        let project: rdm_model::ProjectFile =
            serde_json::from_str(project_json).map_err(|e| SolveError::InvalidModel {
                message: format!("malformed .rdm payload: {e}"),
            })?;
        // M11.1: resolve catalog + composite sections first so beams
        // referencing a custom composite don't raise `unknown_section`.
        let mut structure = project.structure;
        resolve_properties(&mut structure);
        let issues = rdm_model::validate_model(&structure)
            .err()
            .unwrap_or_default();
        Ok(issues
            .iter()
            .map(|issue| ModelIssueDto {
                code: issue.code.slug().to_owned(),
                subject: issue.subject.clone(),
                message: issue.message.clone(),
            })
            .collect())
    })();
    match outcome {
        Ok(dtos) => serde_wasm_bindgen::to_value(&dtos).map_err(Into::into),
        Err(err) => {
            let fault: SolveFault = SolveFault::from(&err);
            serde_wasm_bindgen::to_value(&fault).map_err(Into::into)
        }
    }
}

/// Pure parametric generation used by [`generate_parametric_structure`]
/// (native-testable): builds the `.rdm` project JSON from typed parameters.
///
/// # Errors
///
/// Returns a message string on malformed parameters or serialization
/// failure.
fn generate_parametric_json(params_json: &str, project_name: &str) -> Result<String, String> {
    let params: rdm_cad::ParametricParams =
        serde_json::from_str(params_json).map_err(|e| format!("parametric payload: {e}"))?;
    let structure = rdm_cad::generate_structure(&params).map_err(|e| e.to_string())?;
    let project = rdm_model::ProjectFile::new(project_name, structure);
    serde_json::to_string(&project).map_err(|e| e.to_string())
}

/// Parametric structure generator (v1.6.0 Step 1 configurator): builds a
/// complete `.rdm` project from one of the four templates
/// (`WarrenTruss`, `PortalFrame`, `Cantilever`, `ContinuousBeam`) with
/// configurable `span_m` / `height_m` / `bays` and section designations.
///
/// `params_json` shape:
/// `{ "template": "WarrenTruss", "span_m": 24, "height_m": 3, "bays": 4,
///    "primary_section": "IPE 200", "secondary_section": "IPE 140",
///    "material_id": "S235JR" }`.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed parameters.
#[wasm_bindgen]
pub fn generate_parametric_structure(
    params_json: &str,
    project_name: &str,
) -> Result<JsValue, JsValue> {
    let outcome = generate_parametric_json(params_json, project_name);
    match outcome {
        Ok(json) => serde_wasm_bindgen::to_value(&json).map_err(Into::into),
        Err(message) => serde_wasm_bindgen::to_value(&SolveFault {
            kind: "Parametric".to_owned(),
            message,
        })
        .map_err(Into::into),
    }
}

/// Maximum accepted CAD payload (v1.6.0 security guard): buffers above
/// 25 MiB are rejected BEFORE parsing so a hostile upload cannot pin the
/// worker in an OOM-bound DXF/STEP scan.
pub const MAX_CAD_BYTES: usize = 25 * 1024 * 1024;

/// Pure CAD -> `.rdm` import used by [`import_cad`] / [`import_dxf`]
/// (testable off-wasm). Dispatches on the filename extension.
///
/// # Errors
///
/// Returns a message string on oversized payloads, parse or topology
/// failure.
fn import_cad_structure(
    bytes: &[u8],
    filename: &str,
    project_name: &str,
) -> Result<String, String> {
    if bytes.len() > MAX_CAD_BYTES {
        return Err(format!(
            "Fichier CAO trop volumineux : {:.1} Mo (maximum 25 Mo).",
            bytes.len() as f64 / (1024.0 * 1024.0)
        ));
    }
    let segments = rdm_cad::import_cad(bytes, filename).map_err(|e| e.to_string())?;
    let topology = rdm_cad::clean_topology(&segments, 1e-3).map_err(|e| e.to_string())?;
    let nodes: Vec<rdm_model::Node> = topology
        .nodes
        .iter()
        .map(|n| rdm_model::Node::new(n.id, n.position[0], n.position[1], n.position[2]))
        .collect();
    // v1.1.0 bug 1: dense sequential 1-based member ids (the previous
    // `n1.max(n2)` colliding id scheme silently dropped members).
    let beams: Vec<rdm_model::Beam> = topology
        .beams
        .iter()
        .enumerate()
        .map(|(idx, b)| rdm_model::Beam::frame((idx + 1) as u32, b.n1, b.n2, "IPE 200", "S235JR"))
        .collect();
    let structure = rdm_model::Structure {
        nodes,
        beams,
        supports: Vec::new(),
        loads: Vec::new(),
        sections: BTreeMap::new(),
        materials: BTreeMap::new(),
        settings: rdm_model::ModelSettings::default(),
        load_cases: Vec::new(),
        groups: Vec::new(),
        levels: Vec::new(),
        custom_sections: Vec::new(),
        self_weight_enabled: true,
    };
    let project = rdm_model::ProjectFile {
        version: 1,
        name: project_name.to_owned(),
        structure,
    };
    serde_json::to_string(&project).map_err(|e| e.to_string())
}

/// Pure helper behind [`solve_fem2d_json`] (native-testable).
///
/// # Errors
///
/// Returns a message string on malformed payloads or solve failures.
fn solve_fem2d_structure(spec_json: &str) -> Result<Fem2dReport, String> {
    let spec: Fem2dSpec =
        serde_json::from_str(spec_json).map_err(|e| format!("malformed fem2d spec: {e}"))?;
    let r = solve_fem2d(&spec).map_err(|e| e.to_string());
    r
}

/// Solves a 2D FEM spec (strict SI JSON) with the plane stress / plane
/// strain (CST/LST) or DKT Kirchhoff plate-bending solvers: returns the
/// mesh vertices & triangles, nodal DOF values (plane `ux, uy`; plate
/// `w, θx, θy`), smoothed nodal fields (plane `sigma_vm, sigma_1, sigma_2,
/// theta_p`; plate `w, m_x, m_y, m_xy, v_x, v_y`) and the peak extrema
/// telemetry (incl. the Kirsch `Kt` ratio when a pressure traction drives
/// a plane model).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads, invalid
/// specs, degenerate geometry or unstable (insufficiently restrained)
/// models.
#[wasm_bindgen]
pub fn solve_fem2d_json(spec_json: &str) -> Result<JsValue, JsValue> {
    let outcome = solve_fem2d_structure(spec_json);
    match outcome {
        Ok(report) => serde_wasm_bindgen::to_value(&report).map_err(Into::into),
        Err(message) => serde_wasm_bindgen::to_value(&SolveFault {
            kind: "Fem2d".to_owned(),
            message,
        })
        .map_err(Into::into),
    }
}

#[cfg(test)]
mod dxf_import_tests {
    use super::*;

    const TWO_BEAM_DXF: &str = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nRDM\n10\n0.0\n11\n4.0\n20\n0.0\n21\n0.0\n30\n0.0\n31\n0.0\n0\nLINE\n8\nRDM\n10\n4.0\n11\n4.0\n20\n0.0\n21\n0.0\n30\n0.0\n31\n3.0\n0\nENDSEC\n0\nEOF\n";

    #[test]
    fn import_dxf_assigns_sequential_distinct_beam_ids() {
        let json =
            import_cad_structure(TWO_BEAM_DXF.as_bytes(), "plan.dxf", "plan").expect("import");
        let project: rdm_model::ProjectFile = serde_json::from_str(&json).expect("parse");
        let ids: Vec<u32> = project.structure.beams.iter().map(|b| b.id).collect();
        assert_eq!(project.structure.beams.len(), 2);
        assert_eq!(ids, vec![1, 2], "ids must be dense 1..n, got {ids:?}");
    }

    #[test]
    fn import_dxf_rejects_garbage() {
        assert!(import_cad_structure(b"junk", "junk.dxf", "x").is_err());
    }

    /// v1.6.0: CAD buffers above 25 MiB are rejected before any parse.
    #[test]
    fn import_cad_rejects_oversized_buffers() {
        let oversized = vec![0u8; MAX_CAD_BYTES + 1];
        let err =
            import_cad_structure(&oversized, "huge.dxf", "huge").expect_err("must reject > 25 MiB");
        assert!(err.contains("trop volumineux"), "got {err}");
        // Exactly at the limit the guard passes (parse then fails on
        // content, but the size message is absent).
        let at_limit = vec![0u8; MAX_CAD_BYTES];
        let err_at_limit = import_cad_structure(&at_limit, "max.dxf", "max")
            .expect_err("garbage content still fails");
        assert!(!err_at_limit.contains("trop volumineux"));
    }
}

// ---------------------------------------------------------------------------
// v1.8.0 / v1.9.0 — Wave 3 surface: validation suite, calc trace,
// envelopes, EN 1990 v2 combinations, EN 1991 generators, custom
// sections, optimizer, buckling, seismic, BIM exports, ModelSession.
// ---------------------------------------------------------------------------

fn parse_project(project_json: &str) -> Result<rdm_model::ProjectFile, String> {
    rdm_model::ProjectFile::load_json(project_json.as_bytes())
        .map_err(|e| format!("invalid .rdm payload: {e}"))
}

fn fault_js(kind: &str, message: String) -> Result<JsValue, JsValue> {
    serde_wasm_bindgen::to_value(&SolveFault {
        kind: kind.to_owned(),
        message,
    })
    .map_err(Into::into)
}

/// v1.9.0: the same fault payload as a bare `Err` value (for functions
/// returning `Result<String, JsValue>`).
fn fault_err(kind: &str, message: String) -> JsValue {
    serde_wasm_bindgen::to_value(&SolveFault {
        kind: kind.to_owned(),
        message,
    })
    .unwrap_or_else(|_| JsValue::from_str("fault"))
}

/// v1.8.0: the 41 closed-form benchmarks, executed live in the wasm
/// module — the in-app Validation modal renders this list.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on serialization failure.
#[wasm_bindgen]
pub fn run_validation_suite() -> Result<JsValue, JsValue> {
    let results = rdm_solver::run_validation_suite();
    serde_wasm_bindgen::to_value(&results).map_err(Into::into)
}

/// v1.8.0: EN 1990 combination set for the schema-v2 ψ table
/// (`6.10` or `6.10a/b` per the model settings) + SLS families.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn build_combinations_v2_json(project_json: &str) -> Result<JsValue, JsValue> {
    match parse_project(project_json) {
        Ok(project) => {
            let combos = rdm_eurocode::build_combinations_v2(
                &project.structure.load_cases,
                project.structure.settings.combination_method,
            );
            serde_wasm_bindgen::to_value(&combos).map_err(Into::into)
        }
        Err(message) => fault_js("InvalidModel", message),
    }
}

/// v1.8.0: KaTeX `CalcTrace` tree of one member — the worst-case
/// biaxial interaction (6.61/6.62) with substituted numbers.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn member_calc_trace(project_json: &str, beam_index: usize) -> Result<JsValue, JsValue> {
    // v2.0.2: real EC3 CalcTrace — superposed ULS demands across every EN
    // 1990 combination, Table 6.2 buckling curves, 6.49 chi per axis and
    // the §6.3.2.2 LTB reduction, all through the one-entry caches.
    let structure = match cached_structure(project_json) {
        Ok(s) => s,
        Err(e) => return fault_js("SolveError", e.to_string()),
    };
    let solved = match cached_solved_model(project_json) {
        Ok(s) => s,
        Err(e) => return fault_js("SolveError", e.to_string()),
    };
    let Some(beam) = structure.beams.get(beam_index) else {
        return fault_js(
            "InvalidModel",
            format!("beam index {beam_index} out of range"),
        );
    };
    let Some(section) = structure.sections.get(&beam.section_id) else {
        return fault_js(
            "InvalidModel",
            format!("unknown section {}", beam.section_id),
        );
    };
    let Some(material) = structure.materials.get(&beam.material_id) else {
        return fault_js(
            "InvalidModel",
            format!("unknown material {}", beam.material_id),
        );
    };
    let combos = rdm_eurocode::build_combinations_v2(
        &structure.load_cases,
        structure.settings.combination_method,
    );
    let case_map: std::collections::BTreeMap<String, rdm_model::LoadCase> = structure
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
        let base = 12 * beam_index;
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
    };
    let annex = if structure.settings.national_annex == rdm_model::NationalAnnex::EN {
        rdm_eurocode::InteractionAnnex::B
    } else {
        rdm_eurocode::InteractionAnnex::A
    };
    let trace = rdm_eurocode::interaction_6_61_6_62(&input, annex);
    serde_wasm_bindgen::to_value(&trace).map_err(Into::into)
}

/// v1.8.0: min/max envelopes of N/My/Mz/Vz/T across the ULS
/// combinations produced by `build_combinations_v2`.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn compute_envelopes_json(project_json: &str) -> Result<JsValue, JsValue> {
    // v2.0.1: parse + resolve + solve all through the one-entry caches —
    // `parse_project` alone leaves the section/material tables empty, which
    // made every envelope mount fault inside `build_elements` (silently
    // swallowed by the UI as "no envelopes").
    let structure = match cached_structure(project_json) {
        Ok(s) => s,
        Err(e) => return fault_js("SolveError", e.to_string()),
    };
    let combos = rdm_eurocode::build_combinations_v2(
        &structure.load_cases,
        structure.settings.combination_method,
    );
    // v2.0.1: reuse the one-entry factorization cache — every envelope
    // mount no longer re-solves the model from scratch in the worker.
    let solved = match cached_solved_model(project_json) {
        Ok(s) => s,
        Err(e) => return fault_js("SolveError", e.to_string()),
    };
    let case_map: std::collections::BTreeMap<String, rdm_model::LoadCase> = structure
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
    match rdm_solver::compute_envelopes(&structure, &solved, &combos_ref) {
        Ok(envelopes) => serde_wasm_bindgen::to_value(&envelopes).map_err(Into::into),
        Err(e) => fault_js("SolveError", e.to_string()),
    }
}

/// v1.8.0: custom parametric section preview
/// (`kind`: `WeldedI|Rhs|Chs|SolidRect|SolidRound`).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on unknown kinds.
#[wasm_bindgen]
pub fn custom_section_preview(
    kind: &str,
    h: f64,
    b: f64,
    tw: f64,
    tf: f64,
) -> Result<JsValue, JsValue> {
    let section = match kind {
        "WeldedI" | "PRS" => rdm_eurocode::welded_i(h, b, tw, tf),
        "Rhs" => rdm_eurocode::rectangular_hollow(h, b, tw),
        "Chs" => rdm_eurocode::circular_hollow(h, tw),
        "SolidRect" => rdm_eurocode::solid_rect(h, b),
        "SolidRound" => rdm_eurocode::solid_round(h),
        _ => {
            return fault_js(
                "InvalidModel",
                format!("unknown custom section kind {kind}"),
            );
        }
    };
    serde_wasm_bindgen::to_value(&section).map_err(Into::into)
}

/// M11.1: exact analytical preview of a composite cross-section
/// (`def_json` = a serialized `CompositeSectionDef`). Returns the full
/// [`rdm_cad::CompositeSectionResult`] — geometry outlines for the studio
/// canvas, every mechanical property and the projected
/// `SectionProperties` the solver consumes.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn compute_composite_section(def_json: &str) -> Result<String, JsValue> {
    let def: rdm_model::CompositeSectionDef = serde_json::from_str(def_json).map_err(|e| {
        fault_err(
            "InvalidModel",
            format!("malformed composite section payload: {e}"),
        )
    })?;
    let result = rdm_cad::compute_composite_section(&def)
        .map_err(|err| fault_err("InvalidModel", err.to_string()))?;
    serde_json::to_string(&result).map_err(|e| fault_err("InvalidModel", e.to_string()))
}

/// v1.8.0: EN 1991 action generators (`kind`: `imposed|snow|wind`),
/// returning the load DTOs to append to the model.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn generate_env_loads_json(
    kind: &str,
    beam_id: u32,
    value: f64,
    tributary_m: f64,
) -> Result<JsValue, JsValue> {
    use rdm_eurocode::{ImposedCategory, WindParameters, imposed_load, snow_load, wind_load};
    let load = match kind {
        "imposed" => {
            let category = match value as u32 {
                1 => ImposedCategory::A,
                2 => ImposedCategory::B,
                3 => ImposedCategory::C,
                4 => ImposedCategory::D,
                _ => ImposedCategory::E,
            };
            imposed_load(beam_id, category, tributary_m)
        }
        "snow" => snow_load(beam_id, value * 1000.0, 15.0, tributary_m),
        "wind" => wind_load(
            beam_id,
            &WindParameters {
                vb: value,
                z: 10.0,
                exposure: 1.0,
                cf: 1.3,
                area_m2: tributary_m,
            },
        ),
        _ => return fault_js("InvalidModel", format!("unknown EN 1991 kind {kind}")),
    };
    // v2.1.1: serialize through serde_json as a STRING — serde_wasm_bindgen
    // cannot represent the internally-tagged flattened `Load` enum and used
    // to hand back `[{}]`, poisoning the model with case-less loads.
    match serde_json::to_string(&vec![load]) {
        Ok(json) => Ok(JsValue::from_str(&json)),
        Err(e) => fault_js("InvalidModel", format!("serialize loads: {e}")),
    }
}

/// M12.3: one optimizer row per member GROUP (named groups share a single
/// uniform profile); members outside any group keep their own row.
#[derive(Debug, Clone, Serialize)]
struct OptimizedGroupDto {
    beam_ids: Vec<u32>,
    group_name: Option<String>,
    /// True when the row aggregates a named member group (M13.0: the modal
    /// renders the group label prominently for these rows).
    is_group: bool,
    chosen: Option<String>,
    passes: usize,
    pareto: Vec<(String, f64, f64)>,
}

/// v1.8.0: iterative EC3 section optimizer over the catalog-like
/// candidate list supplied by the caller.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn optimize_sections_json(
    project_json: &str,
    candidates_json: &str,
) -> Result<JsValue, JsValue> {
    let candidates: Vec<rdm_eurocode::ProfileCandidate> =
        match serde_json::from_str(candidates_json) {
            Ok(c) => c,
            Err(e) => return fault_js("InvalidModel", format!("bad candidates: {e}")),
        };
    // v2.0.1: parse + resolve through the cache — the mass totals read the
    // resolved section table instead of an always-empty one.
    let structure = match cached_structure(project_json) {
        Ok(s) => s,
        Err(e) => return fault_js("SolveError", e.to_string()),
    };
    // v2.0.1: reuse the one-entry factorization cache — the optimizer and
    // the solve share the same factorization instead of doubling it.
    let solved = match cached_solved_model(project_json) {
        Ok(s) => s,
        Err(e) => return fault_js("SolveError", e.to_string()),
    };
    let fy = structure.materials.values().next().map_or(235e6, |m| m.fy);
    let mut group_of_beam: std::collections::HashMap<u32, (usize, String)> =
        std::collections::HashMap::new();
    for (gi, group) in structure.groups.iter().enumerate() {
        for id in &group.beam_ids {
            group_of_beam.insert(*id, (gi, group.name.clone()));
        }
    }
    let member_demand = |index: usize, beam: &rdm_model::Beam| -> (f64, f64, f64) {
        let base = 12 * index;
        let mut n = 0.0_f64;
        let mut my = 0.0_f64;
        for (_, sol) in &solved.cases {
            n = n.min(sol.beam_end_forces[base]);
            my = my.max(sol.beam_end_forces[base + 4].abs());
        }
        let length = match (structure.node(beam.n1), structure.node(beam.n2)) {
            (Ok(a), Ok(b)) => {
                ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt()
            }
            _ => 4.0,
        };
        (n, my, length)
    };
    let demand_for = |members: &[(usize, u32, String)]| -> rdm_eurocode::GroupDemand {
        let mut n = 0.0_f64;
        let mut my = 0.0_f64;
        let mut length = 0.0_f64;
        for (index, _id, _name) in members {
            let beam = &structure.beams[*index];
            let (bn, bmy, blen) = member_demand(*index, beam);
            n = n.min(bn);
            my = my.max(bmy);
            length = length.max(blen);
        }
        rdm_eurocode::GroupDemand {
            n_ed: n,
            my_ed: my,
            mz_ed: 0.0,
            v_ed: 0.0,
            length_m: if length > 0.0 { length } else { 4.0 },
            defl_limit_ratio: 250.0,
            defl_ed_m: 0.0,
        }
    };
    let mut members_by_group: Vec<Vec<(usize, u32, String)>> =
        vec![Vec::new(); structure.groups.len()];
    let mut ungrouped: Vec<(usize, u32, String)> = Vec::new();
    for (index, beam) in structure.beams.iter().enumerate() {
        match group_of_beam.get(&beam.id) {
            Some((gi, name)) => members_by_group[*gi].push((index, beam.id, name.clone())),
            None => ungrouped.push((index, beam.id, String::new())),
        }
    }
    let mut results: Vec<OptimizedGroupDto> = Vec::new();
    for members in members_by_group.iter().chain(std::iter::once(&ungrouped)) {
        if members.is_empty() {
            continue;
        }
        let group_name = members
            .iter()
            .map(|(_, _, name)| name.clone())
            .find(|name| !name.is_empty());
        let demand = demand_for(members);
        let opt = rdm_eurocode::optimize_group(
            &demand,
            &candidates,
            fy,
            structure.settings.national_annex,
            10,
        );
        results.push(OptimizedGroupDto {
            beam_ids: members.iter().map(|(_, id, _)| *id).collect(),
            is_group: group_name.is_some(),
            group_name,
            chosen: opt.chosen,
            passes: opt.passes,
            pareto: opt.pareto,
        });
    }
    let totals = rdm_eurocode::totals(
        structure
            .beams
            .iter()
            .map(|beam| {
                results
                    .iter()
                    .find(|r| r.beam_ids.contains(&beam.id))
                    .and_then(|r| r.chosen.as_ref())
                    .and_then(|designation| {
                        candidates.iter().find(|c| &c.designation == designation)
                    })
                    .map_or(
                        structure
                            .sections
                            .get(&beam.section_id)
                            .map_or(0.0, |sec| sec.a * 7850.0),
                        |c| c.mass_per_m,
                    )
            })
            .sum(),
    );
    serde_wasm_bindgen::to_value(&(results, totals)).map_err(Into::into)
}

/// v1.9.0: linear buckling — top `n_modes` critical load factors.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn buckling_analysis_json(project_json: &str, n_modes: usize) -> Result<JsValue, JsValue> {
    // v2.0.1: parse + resolve through the one-entry cache — repeated mounts
    // reuse the parsed structure (no fresh serde walk per call).
    let structure = match cached_structure(project_json) {
        Ok(s) => s,
        Err(e) => return fault_js("SolveError", e.to_string()),
    };
    match rdm_solver::buckling_analysis(&structure, n_modes) {
        Ok(report) => serde_wasm_bindgen::to_value(&report).map_err(Into::into),
        Err(e) => fault_js("SolveError", e.to_string()),
    }
}

/// Pure helper behind [`seismic_spectrum_json`] (native-testable).
///
/// # Errors
///
/// Returns a message string on malformed payloads.
fn seismic_spectrum_ordinals(
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    periods_json: &str,
) -> Result<Vec<f64>, String> {
    let ground_type = parse_ground_type(ground);
    let kind = parse_spectrum_kind(spectrum);
    let periods: Vec<f64> =
        serde_json::from_str(periods_json).map_err(|e| format!("bad periods: {e}"))?;
    Ok(periods
        .iter()
        .map(|t| rdm_solver::elastic_spectrum(*t, ag_g, ground_type, kind))
        .collect())
}

/// v1.9.0: EN 1998-1 elastic spectrum sampled on the given periods (s).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn seismic_spectrum_json(
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    periods_json: &str,
) -> Result<JsValue, JsValue> {
    match seismic_spectrum_ordinals(ag_g, ground, spectrum, periods_json) {
        Ok(values) => serde_wasm_bindgen::to_value(&values).map_err(Into::into),
        Err(message) => fault_js("InvalidModel", message),
    }
}

/// Serializable per-mode seismic contribution (M14.0).
#[derive(Debug, Clone, Serialize)]
pub struct SeismicModeContributionDto {
    /// 1-based mode index.
    pub mode_index: usize,
    /// Natural frequency (Hz).
    pub frequency_hz: f64,
    /// Natural period (s).
    pub period_s: f64,
    /// Effective modal mass ratio of the requested direction (fraction).
    pub mass_ratio: f64,
    /// Spectral ordinate `Se(T)` (× g) on the §3.2.2.2 elastic spectrum.
    pub spectral_g: f64,
}

/// SRSS / CQC combined seismic modal report (M14.0: the Der Kiureghian
/// `ρij` correlation of `combine_cqc` is exposed to the Step 4 studio).
#[derive(Debug, Clone, Serialize)]
pub struct SeismicCombineReportDto {
    /// Combination method (`srss` | `cqc`).
    pub method: String,
    /// Ground type letter (`A`..`E`).
    pub ground: String,
    /// Spectrum kind (`Type1` | `Type2`).
    pub spectrum: String,
    /// Peak ground acceleration (× g).
    pub ag_g: f64,
    /// Excitation direction (`X` | `Y` | `Z`).
    pub direction: String,
    /// Per-mode spectral contributions.
    pub modes: Vec<SeismicModeContributionDto>,
    /// Combined response (× g).
    pub combined_g: f64,
    /// Cumulative effective modal mass ratio of the taken modes.
    pub cumulative_mass_ratio: f64,
}

/// Pure helper behind [`generate_climatic_loads_json`] (native-testable).
///
/// # Errors
///
/// Returns a message string on malformed payloads or generator failures.
fn generate_climatic_loads_structure(
    project_json: &str,
    params_json: &str,
) -> Result<rdm_climate::ClimateReport, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    let params: rdm_climate::ClimateParams =
        serde_json::from_str(params_json).map_err(|e| format!("malformed climatic params: {e}"))?;
    rdm_climate::generate_climatic_loads(&project, &params).map_err(|e| e.to_string())
}

/// M14.1: EN 1991-1-4 wind & EN 1991-1-3 snow climatic load generator —
/// projects the terrain-adapted peak velocity pressure `qp(z)` and the
/// roof/wall `cpe,10` zones plus the `μi·Ce·Ct·sk` snow loads onto the
/// portal-frame members as tributary line loads (SI N/m, cases `W`/`S`).
/// Returns the full report (summary + preview + canonical `Load` array)
/// as a JSON STRING — `Vec<Load>` must never ride `serde_wasm_bindgen`
/// directly (the `#[serde(tag + flatten)]` enum collapses to `{}`).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn generate_climatic_loads_json(
    project_json: &str,
    params_json: &str,
) -> Result<JsValue, JsValue> {
    match generate_climatic_loads_structure(project_json, params_json) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(payload) => Ok(JsValue::from_str(&payload)),
            Err(e) => fault_js("SolveError", e.to_string()),
        },
        Err(message) => fault_js("SolveError", message),
    }
}

/// Pure helper behind [`auto_buckling_lengths_json`] (native-testable):
/// global `αcr` + sway classification + per-column `k_y`/`k_z`.
///
/// # Errors
///
/// Returns a message string on malformed payloads or solve failures.
fn auto_buckling_structure(project_json: &str) -> Result<AutoBucklingReportDto, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    let mut structure = project.structure;
    resolve_properties(&mut structure);
    // Global elastic critical load factor (first buckling mode).
    let buckling = rdm_solver::buckling_analysis(&structure, 1).map_err(|e| e.to_string())?;
    let alpha_cr = buckling.modes.first().map(|m| m.lambda_cr).unwrap_or(0.0);
    let sway = rdm_solver::SwayClass::from_alpha_cr(alpha_cr);
    // Design axial forces of the Permanent case drive the per-column k.
    let axials = rdm_solver::permanent_axial_forces(&structure).map_err(|e| e.to_string())?;
    let elements = build_elements(&structure).map_err(|e| e.to_string())?;
    let node_position = |node_id: u32| -> Option<[f64; 3]> {
        structure
            .nodes
            .iter()
            .find(|n| n.id == node_id)
            .map(|n| [n.x, n.y, n.z])
    };
    let mut columns = Vec::new();
    for (index, data) in elements.iter().enumerate() {
        // Columns: members whose axis is near-vertical (dz / L > 0.85).
        let beam = structure
            .beams
            .iter()
            .find(|b| b.id == data.beam_id)
            .ok_or_else(|| format!("beam {} vanished", data.beam_id))?;
        let Some(start) = node_position(beam.n1) else {
            continue;
        };
        let Some(end) = node_position(beam.n2) else {
            continue;
        };
        let dz = end[2] - start[2];
        let length = ((end[0] - start[0]).powi(2) + (end[1] - start[1]).powi(2) + dz * dz).sqrt();
        if length <= 1.0e-9 || dz.abs() / length < 0.85 {
            continue;
        }
        let n_ed = axials.get(index).copied().unwrap_or(0.0);
        let lengths = rdm_solver::column_buckling_lengths(&structure, beam.id, n_ed)
            .map_err(|e| e.to_string())?;
        columns.push(lengths);
    }
    Ok(AutoBucklingReportDto {
        alpha_cr,
        sway: sway == rdm_solver::SwayClass::Sway,
        columns,
    })
}

/// Serializable auto-buckling report (M14.2).
#[derive(Debug, Clone, Serialize)]
pub struct AutoBucklingReportDto {
    /// Global elastic critical load factor `αcr = Fcr/FEd`.
    pub alpha_cr: f64,
    /// `true` when the frame is sway-sensitive (`αcr < 10`).
    pub sway: bool,
    /// Per-column recommended effective length factors.
    pub columns: Vec<rdm_solver::ColumnBucklingLengths>,
}

/// M14.2: EN 1993-1-1 §5.2.2 sway classifier + auto buckling lengths —
/// returns `αcr`, the sway badge and the recommended `(ky, kz)` of every
/// column (exact local spring-column eigenvalue with the Wood `η1/η2`
/// restraint ratios), as a JSON string.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn auto_buckling_lengths_json(project_json: &str) -> Result<JsValue, JsValue> {
    match auto_buckling_structure(project_json) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(payload) => Ok(JsValue::from_str(&payload)),
            Err(e) => fault_js("SolveError", e.to_string()),
        },
        Err(message) => fault_js("SolveError", message),
    }
}

/// Pure helper behind [`pushover_analysis_json`] (native-testable).
///
/// # Errors
///
/// Returns a message string on malformed payloads or solve failures.
fn pushover_structure(
    project_json: &str,
    params_json: &str,
) -> Result<rdm_solver::PushoverReport, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    let params: rdm_solver::PushoverParams =
        serde_json::from_str(params_json).map_err(|e| format!("malformed pushover params: {e}"))?;
    let mut structure = project.structure;
    resolve_properties(&mut structure);
    rdm_solver::pushover_analysis(&structure, &params).map_err(|e| e.to_string())
}

/// M14.3: nonlinear plastic-hinge pushover analysis (EN 1998-1) — the
/// capacity curve `(δ, λ)` plus the hinge formation sequence, returned
/// as a JSON string.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn pushover_analysis_json(project_json: &str, params_json: &str) -> Result<JsValue, JsValue> {
    match pushover_structure(project_json, params_json) {
        Ok(report) => match serde_json::to_string(&report) {
            Ok(payload) => Ok(JsValue::from_str(&payload)),
            Err(e) => fault_js("SolveError", e.to_string()),
        },
        Err(message) => fault_js("SolveError", message),
    }
}

/// Parses `A`..`E` into a [`rdm_solver::GroundType`].
fn parse_ground_type(ground: &str) -> rdm_solver::GroundType {
    match ground {
        "A" => rdm_solver::GroundType::A,
        "B" => rdm_solver::GroundType::B,
        "C" => rdm_solver::GroundType::C,
        "D" => rdm_solver::GroundType::D,
        _ => rdm_solver::GroundType::E,
    }
}

/// Parses `Type1`/`Type2` into a [`rdm_solver::SpectrumType`].
fn parse_spectrum_kind(spectrum: &str) -> rdm_solver::SpectrumType {
    match spectrum {
        "Type1" | "type1" => rdm_solver::SpectrumType::Type1,
        _ => rdm_solver::SpectrumType::Type2,
    }
}

/// Pure helper behind [`seismic_modal_combine_json`] (native-testable):
/// runs the modal analysis, attaches the §3.2.2.2 spectral ordinate of
/// every mode and combines the responses with SRSS or CQC.
///
/// # Errors
///
/// Returns a message string on malformed payloads or solve failures.
fn seismic_modal_combine_structure(
    project_json: &str,
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    method: &str,
    direction: &str,
) -> Result<SeismicCombineReportDto, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    let mut structure = project.structure;
    resolve_properties(&mut structure);
    let ground_type = parse_ground_type(ground);
    let kind = parse_spectrum_kind(spectrum);
    let direction_index = match direction {
        "X" => 0usize,
        "Y" => 1,
        _ => 2,
    };
    let report = rdm_solver::modal_analysis(&structure, 6).map_err(|e| e.to_string())?;
    let responses: Vec<rdm_solver::ModalResponse> = report
        .modes
        .iter()
        .map(|m| {
            let period_s = if m.frequency_hz > 1e-9 {
                1.0 / m.frequency_hz
            } else {
                0.0
            };
            let spectral_g = rdm_solver::elastic_spectrum(period_s, ag_g, ground_type, kind);
            rdm_solver::ModalResponse {
                mode_index: m.mode_index,
                frequency_hz: m.frequency_hz,
                mass_ratio: m.effective_mass_ratios[direction_index],
                spectral_g,
            }
        })
        .collect();
    let combined_g = match method {
        "cqc" => rdm_solver::combine_cqc(&responses),
        _ => rdm_solver::combine_srss(&responses),
    };
    let modes = responses
        .iter()
        .map(|r| SeismicModeContributionDto {
            mode_index: r.mode_index,
            frequency_hz: r.frequency_hz,
            period_s: if r.frequency_hz > 1e-9 {
                1.0 / r.frequency_hz
            } else {
                0.0
            },
            mass_ratio: r.mass_ratio,
            spectral_g: r.spectral_g,
        })
        .collect();
    Ok(SeismicCombineReportDto {
        method: if method == "cqc" {
            "cqc".to_owned()
        } else {
            "srss".to_owned()
        },
        ground: ground.to_owned(),
        spectrum: if kind == rdm_solver::SpectrumType::Type1 {
            "Type1".to_owned()
        } else {
            "Type2".to_owned()
        },
        ag_g,
        direction: direction.to_owned(),
        modes,
        combined_g,
        cumulative_mass_ratio: rdm_solver::cumulative_mass_ratio(&responses),
    })
}

/// M14.0: SRSS / CQC modal combination of the seismic response — the
/// `cqc` method applies the Der Kiureghian `ρij` correlation so closely
/// spaced modes no longer cancel (EN 1998-1 §B.1).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn seismic_modal_combine_json(
    project_json: &str,
    ag_g: f64,
    ground: &str,
    spectrum: &str,
    method: &str,
    direction: &str,
) -> Result<JsValue, JsValue> {
    let outcome =
        seismic_modal_combine_structure(project_json, ag_g, ground, spectrum, method, direction);
    match outcome {
        Ok(report) => serde_wasm_bindgen::to_value(&report).map_err(Into::into),
        Err(message) => fault_js("SolveError", message),
    }
}

/// v1.9.0: BIM exports — `format` in
/// `ifc4 | saf | opensees | solver | gltf` (string payload).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn export_bim(project_json: &str, format: &str) -> Result<String, JsValue> {
    let project = match parse_project(project_json) {
        Ok(p) => p,
        Err(message) => return Err(fault_err("InvalidModel", message)),
    };
    let outcome: Option<String> = match format {
        "ifc4" => Some(rdm_cad::export_ifc4_structural(&project)),
        "saf" => rdm_cad::export_saf_json(&project).ok(),
        "opensees" => Some(rdm_cad::export_opensees_tcl(&project)),
        "solver" => rdm_cad::export_solver_json(&project).ok(),
        "gltf" => rdm_cad::export_gltf(&project).ok(),
        _ => None,
    };
    outcome.ok_or_else(|| fault_err("InvalidModel", format!("unknown BIM format {format}")))
}

/// v1.8.0 stateful session: caches the parsed model + solved cases so
/// follow-up case superpositions (`solve_case_rhs`) skip the
/// factorization entirely (< 2 ms) and model deltas re-solve on demand.
impl Default for ModelSession {
    fn default() -> Self {
        Self::new()
    }
}

#[wasm_bindgen]
pub struct ModelSession {
    project: Option<rdm_model::ProjectFile>,
    solved: Option<rdm_solver::SolvedModel>,
    canceled: bool,
}

#[wasm_bindgen]
impl ModelSession {
    /// Creates an empty session.
    #[wasm_bindgen(constructor)]
    pub fn new() -> Self {
        Self {
            project: None,
            solved: None,
            canceled: false,
        }
    }

    /// Opens (and migrates to schema v2) a `.rdm` payload.
    ///
    /// # Errors
    ///
    /// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
    #[wasm_bindgen]
    pub fn open_model(&mut self, project_json: &str) -> Result<(), JsValue> {
        self.canceled = false;
        match parse_project(project_json) {
            Ok(project) => {
                self.project = Some(project);
                self.solved = None;
                Ok(())
            }
            Err(message) => Err(fault_err("InvalidModel", message)),
        }
    }

    /// Applies a full model replacement (latest-wins semantics live in
    /// the worker client; the session simply swaps the model).
    ///
    /// # Errors
    ///
    /// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
    #[wasm_bindgen]
    pub fn apply_delta(&mut self, project_json: &str) -> Result<(), JsValue> {
        self.open_model(project_json)
    }

    /// Solves every elementary case and caches the result.
    ///
    /// # Errors
    ///
    /// Returns a `SolveFault`-shaped `JsValue` on solve failure.
    #[wasm_bindgen]
    pub fn solve_session(&mut self) -> Result<bool, JsValue> {
        if self.canceled {
            return Ok(false);
        }
        let Some(project) = self.project.as_ref() else {
            return Err(fault_err("InvalidModel", "no model open".to_owned()));
        };
        match rdm_solver::solve_model(&project.structure) {
            Ok(solved) => {
                self.solved = Some(solved);
                Ok(true)
            }
            Err(e) => Err(fault_err("SolveError", e.to_string())),
        }
    }

    /// Superposed response for `(case, weight)` pairs from the cached
    /// solve — no refactorization, the < 2 ms hot path.
    ///
    /// # Errors
    ///
    /// Returns a `SolveFault`-shaped `JsValue` when nothing is cached or
    /// a case is missing.
    #[wasm_bindgen]
    pub fn solve_case_rhs(&self, weights_json: &str) -> Result<JsValue, JsValue> {
        let Some(solved) = self.solved.as_ref() else {
            return Err(fault_err(
                "InvalidModel",
                "no cached solve — call solve_session".to_owned(),
            ));
        };
        let weights: Vec<(rdm_model::LoadCase, f64)> = match serde_json::from_str(weights_json) {
            Ok(w) => w,
            Err(e) => return Err(fault_err("InvalidModel", format!("bad weights: {e}"))),
        };
        match rdm_solver::superimpose(solved, &weights) {
            Ok((u, r, f)) => serde_wasm_bindgen::to_value(&(u, r, f)).map_err(Into::into),
            Err(e) => fault_js("SolveError", e.to_string()),
        }
    }

    /// Cancels any pending work (the worker client polls this flag).
    #[wasm_bindgen]
    pub fn cancel(&mut self) {
        self.canceled = true;
    }

    /// Whether the session holds a cached factorization.
    #[wasm_bindgen]
    pub fn has_cached_solve(&self) -> bool {
        self.solved.is_some()
    }
}

use rdm_eurocode::{
    AluminiumAlloy, ConcreteClass, LoadDuration, TimberProduct, ec2_flexure_as, ec2_shear,
    ec3_fillet_weld, ec3_fire_check, ec3_joint_bolt_shear, ec5_timber_bending, ec9_aluminium_check,
};

/// v2.0.0: multi-material normative check dispatcher — `kind` selects
/// `ec2_beam` (concrete flexure+shear), `ec5_timber`, `ec3_joint`,
/// `ec3_fire` or `ec9_aluminium`; every result is a `CalcTraceNode` tree.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
#[allow(clippy::too_many_lines)]
pub fn multi_material_check_json(kind: &str, params_json: &str) -> Result<JsValue, JsValue> {
    let params: serde_json::Value = match serde_json::from_str(params_json) {
        Ok(v) => v,
        Err(e) => return fault_js("InvalidModel", format!("bad params: {e}")),
    };
    let p = |field: &str, default: f64| -> f64 { params[field].as_f64().unwrap_or(default) };
    let trace: Vec<rdm_eurocode::CalcTraceNode> = match kind {
        "ec2_beam" => {
            let class = match params["class"].as_str().unwrap_or("C30") {
                "C25" => ConcreteClass::C25,
                "C30" => ConcreteClass::C30,
                "C35" => ConcreteClass::C35,
                "C40" => ConcreteClass::C40,
                "C45" => ConcreteClass::C45,
                _ => ConcreteClass::C50,
            };
            let mut nodes = ec2_flexure_as(
                p("m_ed", 0.0),
                p("effective_depth", 0.45),
                p("width", 0.25),
                class,
                p("fyk_steel", 500e6),
            );
            nodes.extend(ec2_shear(
                p("v_ed", 0.0),
                p("width", 0.25),
                p("effective_depth", 0.45),
                class,
                p("as_tension", 1.0e-3),
                p("asw_per_s", 1.0e-3),
                p("fywd", 500e6),
            ));
            nodes
        }
        "ec5_timber" => {
            let product = match params["product"].as_str().unwrap_or("C24") {
                "GL24h" => TimberProduct::Gl24h,
                "GL28h" => TimberProduct::Gl28h,
                _ => TimberProduct::C24,
            };
            let duration = match params["load_duration"].as_str().unwrap_or("MediumTerm") {
                "Permanent" => LoadDuration::Permanent,
                "ShortTerm" => LoadDuration::ShortTerm,
                _ => LoadDuration::MediumTerm,
            };
            ec5_timber_bending(
                p("m_ed", 0.0),
                p("wel", 1.0e-4),
                product,
                params["service_class"].as_u64().unwrap_or(1) as u8,
                duration,
                p("kdef", 0.8),
            )
        }
        "ec3_joint" => {
            let mut nodes = ec3_joint_bolt_shear(
                p("n_bolts", 4.0),
                p("bolt_area", 2.01e-4),
                p("fub", 800e6),
                p("v_ed", 0.0),
            );
            nodes.extend(ec3_fillet_weld(
                p("throat_a", 0.004),
                p("weld_length", 0.1),
                p("fu", 360e6),
                p("beta_w", 0.8),
                p("weld_force", 0.0),
            ));
            nodes
        }
        "ec3_fire" => ec3_fire_check(
            p("utilization_mu0", 0.55),
            params["rating_minutes"].as_u64().unwrap_or(60) as u32,
            p("section_temperature", 480.0),
        ),
        "ec9_aluminium" => {
            let alloy = match params["alloy"].as_str().unwrap_or("6082-T6") {
                "6061-T6" => AluminiumAlloy::Alloy6061T6,
                _ => AluminiumAlloy::Alloy6082T6,
            };
            ec9_aluminium_check(p("n_ed", 0.0), p("area", 1.0e-3), alloy, p("chi", 0.7))
        }
        _ => {
            return fault_js(
                "InvalidModel",
                format!("unknown multi-material kind {kind}"),
            );
        }
    };
    serde_wasm_bindgen::to_value(&trace).map_err(Into::into)
}

/// v2.0.0: EN 1991-2 LM1 moving-load envelope of one deck beam — the
/// tandem crossing the span in `n_positions` placements (max support
/// reaction, N).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn moving_loads_envelope_json(
    project_json: &str,
    beam_index: usize,
    n_positions: usize,
) -> Result<JsValue, JsValue> {
    // v2.0.1: parse + resolve through the cache — same family as the other
    // engine endpoints (an unresolved structure faults the assembly).
    let structure = match cached_structure(project_json) {
        Ok(s) => s,
        Err(e) => return fault_js("SolveError", e.to_string()),
    };
    match rdm_solver::tandem_envelope(&structure, beam_index, n_positions.clamp(1, 24)) {
        Ok(envelope) => serde_wasm_bindgen::to_value(&envelope).map_err(Into::into),
        Err(e) => fault_js("SolveError", e.to_string()),
    }
}

// ---------------------------------------------------------------------------
// M12 — connections, influence lines, member groups / drift, BIM import
// ---------------------------------------------------------------------------

/// Serializable echo + result payload of [`ec3_connection_check`].
#[derive(Debug, Clone, Serialize)]
struct ConnectionResultDto {
    /// Joint topology code (`end_plate` | `fin_plate` | `gusset`).
    topology: String,
    /// French topology label (`Platine d'about`, ...).
    topology_label: String,
    /// Bolt grade code (`8.8`, ...).
    grade: String,
    /// Bolt size code (`M20`, ...).
    size: String,
    /// Total bolt count `rows × cols`.
    n_bolts: usize,
    /// Pitch along the load direction (m).
    p1: f64,
    /// Gauge across the load direction (m).
    p2: f64,
    /// End distance (m).
    e1: f64,
    /// Edge distance (m).
    e2: f64,
    /// Connected plate thickness (m).
    plate_t: f64,
    /// Clearance hole diameter (m).
    d0: f64,
    /// Steel grade of the connected plates (`S355`, ...).
    steel_grade: String,
    /// Fillet weld throat thickness (m, 0 = bolted only).
    weld_throat_a: f64,
    /// Total weld length (m).
    weld_length: f64,
    /// Design actions auto-imported / provided (SI).
    n_ed: f64,
    v_ed: f64,
    m_ed: f64,
    /// Clause-by-clause EN 1993-1-8 trace.
    trace: Vec<rdm_eurocode::CalcTraceNode>,
    /// Governing utilization `η` (0..∞).
    utilization: f64,
    /// Title of the governing check node.
    governing: String,
    /// Per-bolt shear resistance `F_v,Rd` (N).
    fv_rd: f64,
    /// Per-bolt bearing resistance `F_b,Rd` (N).
    fb_rd: f64,
    /// Per-bolt tension resistance `F_t,Rd` (N).
    ft_rd: f64,
    /// Block tearing resistance `V_eff,1,Rd` (N).
    v_eff_rd: f64,
    /// Fillet weld design resistance `F_w,Rd` (N, 0 = bolted only).
    fw_rd: f64,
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
    let index = structure
        .beams
        .iter()
        .position(|b| b.id == beam_id)
        .ok_or_else(|| SolveError::Sparse {
            message: format!("unknown beam id {beam_id}"),
        })?;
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
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn ec3_connection_check(input_json: &str) -> Result<JsValue, JsValue> {
    let raw: serde_json::Value = serde_json::from_str(input_json)
        .map_err(|e| fault_err("InvalidModel", format!("bad connection input: {e}")))?;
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
    let mut forces_source = String::from("manual");
    if raw["project_json"].is_string() && raw["beam_id"].as_u64().is_some() {
        let project_json = raw["project_json"].as_str().unwrap_or_default();
        let beam_id = raw["beam_id"].as_u64().unwrap_or_default() as u32;
        match uls_envelope_forces(project_json, beam_id) {
            Ok((n, v, m)) => {
                input.n_ed = n;
                input.v_ed = v;
                input.m_ed = m;
                forces_source = "uls_envelope".into();
            }
            Err(e) => return fault_js("SolveError", e.to_string()),
        }
    }
    let result = rdm_eurocode::ec3_connection_check(&input);
    let dto = ConnectionResultDto {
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
    };
    let _ = forces_source;
    serde_wasm_bindgen::to_value(&dto).map_err(Into::into)
}

/// Serializable influence-line payload (M12.2).
#[derive(Debug, Clone, Serialize)]
struct InfluenceLineDto {
    /// Member id.
    beam_id: u32,
    /// Response code (`uz` | `My` | `Vy` | `N` | `Rz`).
    response: String,
    /// Station ratios `x/L ∈ [0, 1]`.
    ratios: Vec<f64>,
    /// Influence ordinate `η(x)` at each station (response per N of load).
    values: Vec<f64>,
    /// Interpolated `η` at the requested `station_ratio` (scrubber).
    at_station: f64,
    /// Member span (m).
    span_m: f64,
}

/// M12.2: influence line `η(x)` of one response function along a member —
/// a unit vertical load walks the span and the response is sampled at
/// `n_stations + 1` positions. `response_kind` is one of `uz`, `My`,
/// `Vy`, `N`, `Rz`; `station_ratio ∈ [0, 1]` is the current scrubber
/// position (interpolated ordinate returned in `at_station`).
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on invalid inputs.
#[wasm_bindgen]
pub fn influence_line_json(
    project_json: &str,
    beam_id: u32,
    station_ratio: f64,
    response_kind: &str,
) -> Result<JsValue, JsValue> {
    let outcome = (|| -> Result<InfluenceLineDto, SolveError> {
        let structure = cached_structure(project_json)?;
        let index =
            structure
                .beams
                .iter()
                .position(|b| b.id == beam_id)
                .ok_or(SolveError::Sparse {
                    message: format!("unknown beam id {beam_id}"),
                })?;
        let response = ResponseKind::parse(response_kind);
        let values = rdm_solver::influence_line(&structure, index, response, 24)?;
        let (Some(p1), Some(p2)) = (
            structure.node(structure.beams[index].n1).ok(),
            structure.node(structure.beams[index].n2).ok(),
        ) else {
            return Err(SolveError::Sparse {
                message: format!("beam {beam_id} references missing nodes"),
            });
        };
        let span = ((p2.x - p1.x).powi(2) + (p2.y - p1.y).powi(2) + (p2.z - p1.z).powi(2)).sqrt();
        let ratio = station_ratio.clamp(0.0, 1.0);
        let n = values.len().saturating_sub(1);
        let scaled = ratio * f64::from(n.max(1) as u32);
        let i = (scaled as usize).min(n);
        let frac = scaled - i as f64;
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
    })();
    match outcome {
        Ok(dto) => serde_wasm_bindgen::to_value(&dto).map_err(Into::into),
        Err(err) => fault_js("SolveError", err.to_string()),
    }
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
/// Returns a `SolveFault`-shaped `JsValue` on invalid inputs.
#[wasm_bindgen]
pub fn moving_load_train_json(
    project_json: &str,
    beam_id: u32,
    train_json: &str,
    n_positions: usize,
) -> Result<JsValue, JsValue> {
    let outcome = (|| -> Result<rdm_solver::TrainEnvelope, SolveError> {
        let structure = cached_structure(project_json)?;
        let index =
            structure
                .beams
                .iter()
                .position(|b| b.id == beam_id)
                .ok_or(SolveError::Sparse {
                    message: format!("unknown beam id {beam_id}"),
                })?;
        let train_spec: serde_json::Value =
            serde_json::from_str(train_json).map_err(|e| SolveError::InvalidModel {
                message: format!("bad train payload: {e}"),
            })?;
        let train = if train_spec["preset"].as_str() == Some("lm1") {
            AxleTrain::lm1_tandem()
        } else if train_spec["preset"].as_str() == Some("pont_roulant") {
            AxleTrain::bridge_crane(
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
                wheel_spacing_m: train_spec["wheel_spacing_m"].as_f64().unwrap_or(0.0),
            }
        };
        train_envelope(&structure, index, &train, n_positions.clamp(4, 96))
    })();
    match outcome {
        Ok(envelope) => serde_wasm_bindgen::to_value(&envelope).map_err(Into::into),
        Err(err) => fault_js("SolveError", err.to_string()),
    }
}

/// Serializable checkerboard pattern-load envelope (M12.4).
#[derive(Debug, Clone, Serialize)]
struct PatternEnvelopeDto {
    /// Number of detected spans.
    n_spans: usize,
    /// `pattern_live_loads(n_spans)` multipliers (all-loaded + 2 alternating).
    patterns: Vec<Vec<f64>>,
    /// Beam ids assigned to each span index.
    span_beam_ids: Vec<Vec<u32>>,
    /// Per-beam governing envelope across the pattern sub-cases (SI).
    beams: Vec<PatternBeamEnvelope>,
}

/// Per-beam min/max envelope across the checkerboard sub-cases.
#[derive(Debug, Clone, Serialize)]
struct PatternBeamEnvelope {
    /// Beam id.
    beam_id: u32,
    /// `[min, max]` of the member end moment `My` (N·m).
    my: [f64; 2],
    /// `[min, max]` of the member end shear `Vz` (N).
    vz: [f64; 2],
    /// `[min, max]` of the member axial force `N` (N).
    n: [f64; 2],
}

/// M12.4: EN 1990 pattern (checkerboard) variable sub-cases — the spans
/// of the X-aligned continuous members are detected from the vertical
/// supports, `pattern_live_loads` builds the all-loaded + 2 alternating
/// multipliers, each sub-case is solved with the scaled Variable loads
/// and the per-beam governing envelope is returned.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on invalid inputs.
#[wasm_bindgen]
pub fn pattern_loads_envelope_json(project_json: &str) -> Result<JsValue, JsValue> {
    let outcome = (|| -> Result<PatternEnvelopeDto, SolveError> {
        let structure = cached_structure(project_json)?;
        // Span detection: X-aligned beams chain into segments split at
        // nodes with a vertical (Uz) restraint.
        let supported: std::collections::HashSet<u32> = structure
            .supports
            .iter()
            .filter(|s| s.locked_dofs.len() > 2 && s.locked_dofs[2])
            .map(|s| s.node_id)
            .collect();
        let mut span_of_beam: std::collections::HashMap<u32, usize> =
            std::collections::HashMap::new();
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
                return Err(SolveError::Sparse {
                    message: "Variable case missing".into(),
                });
            };
            for (i, _beam) in structure.beams.iter().enumerate() {
                let base = 12 * i;
                let my = sol.beam_end_forces.get(base + 4).copied().unwrap_or(0.0);
                let vz = sol.beam_end_forces.get(base + 2).copied().unwrap_or(0.0);
                let n = sol.beam_end_forces.get(base).copied().unwrap_or(0.0);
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
    })();
    match outcome {
        Ok(dto) => serde_wasm_bindgen::to_value(&dto).map_err(Into::into),
        Err(err) => fault_js("SolveError", err.to_string()),
    }
}

/// M12.3: SLS inter-storey drift check of the storey levels
/// (`d_r / h ≤ 1/300` or `1/500`) — solves the model, superposes the SLS
/// combination and pairs the nodes vertically between consecutive levels.
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on invalid inputs.
#[wasm_bindgen]
pub fn storey_drift_json(project_json: &str, limit_denominator: u32) -> Result<JsValue, JsValue> {
    let outcome = (|| -> Result<rdm_solver::StoreyDriftReport, SolveError> {
        let structure = cached_structure(project_json)?;
        rdm_solver::interstorey_drift(&structure, limit_denominator.max(100))
    })();
    match outcome {
        Ok(report) => serde_wasm_bindgen::to_value(&report).map_err(Into::into),
        Err(e) => fault_js("SolveError", e.to_string()),
    }
}

/// M12.5: bidirectional BIM import — `.ifc` (IFC4 structural STEP
/// text) or `.saf.json` (SAF structural analysis format) text parsed
/// into a fresh `.rdm` project JSON string. Inverse of [`export_bim`].
///
/// # Errors
///
/// Returns a `SolveFault`-shaped `JsValue` on malformed payloads.
#[wasm_bindgen]
pub fn import_bim(text: &str, format: &str, name: &str) -> Result<JsValue, JsValue> {
    let outcome = (|| -> Result<String, SolveError> {
        let structure = match format {
            "ifc" => Ok(rdm_cad::import_ifc4_structural(text)),
            "saf" | "saf_json" => {
                rdm_cad::import_saf_json(text).map_err(|e| SolveError::InvalidModel {
                    message: format!("invalid SAF payload: {e}"),
                })
            }
            _ => Err(SolveError::InvalidModel {
                message: format!("unknown BIM format {format}"),
            }),
        }?;
        let project = rdm_model::ProjectFile::new(name, structure);
        project
            .to_canonical_json()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .map_err(|e| SolveError::InvalidModel {
                message: format!("canonical write failed: {e}"),
            })
    })();
    match outcome {
        // v2.5.0: return the payload as a STRING (JsValue::from_str) exactly
        // like [`import_cad`] — the CAD dialog JSON.parse()s it, and
        // serde_wasm_bindgen::to_value would hand back an object so
        // JSON.parse("[object Object]") would reject the import.
        Ok(json) => Ok(JsValue::from_str(&json)),
        Err(err) => fault_js("SolveError", err.to_string()),
    }
}

#[cfg(test)]
mod fem2d_tests {
    use super::*;

    /// The native 2D endpoint solves a small simply-supported DKT plate and
    /// reports consistent mesh/field/telemetry payloads.
    #[test]
    fn solve_fem2d_plate_reports_mesh_fields_and_extrema() {
        let spec = rdm_solver::Fem2dSpec {
            theory: rdm_solver::FemTheory::PlateBending,
            element: rdm_solver::PlaneElement::Cst,
            outer: vec![[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]],
            holes: vec![],
            h_max: 0.4,
            h_refine: None,
            thickness: 0.02,
            material: rdm_solver::FemMaterial { e: 30.0e9, nu: 0.3 },
            edge_restraints: vec![
                rdm_solver::EdgeRestraint::Pinned,
                rdm_solver::EdgeRestraint::Pinned,
                rdm_solver::EdgeRestraint::Pinned,
                rdm_solver::EdgeRestraint::Pinned,
            ],
            edge_pressure: 0.0,
            area_pressure: 10.0e3,
            point_loads: vec![],
        };
        let spec_json = serde_json::to_string(&spec).expect("serialize spec");
        let report = solve_fem2d_structure(&spec_json).expect("plate solves");
        assert_eq!(report.element, "dkt");
        assert_eq!(report.dofs_per_node, 3);
        assert_eq!(report.field_names.len(), 6);
        assert_eq!(report.nodal_fields.len(), report.vertices.len());
        assert!(report.telemetry.u_max > 0.0, "peak |w| must be positive");
        assert!(report.telemetry.m_max > 0.0, "peak |m| must be positive");
        assert_eq!(report.triangles.len(), report.telemetry.n_elements);

        // malformed payload → typed fault message
        assert!(solve_fem2d_structure("not json").is_err());
        // unstable model (no restraints) → typed fault message
        let mut free = spec.clone();
        free.edge_restraints = vec![rdm_solver::EdgeRestraint::Free; 4];
        let free_json = serde_json::to_string(&free).expect("serialize");
        let err = solve_fem2d_structure(&free_json).expect_err("unstable model fails");
        assert!(
            err.contains("unstable") || err.contains("factorization"),
            "got {err}"
        );
    }
}

#[cfg(test)]
mod seismic_combine_tests {
    use super::*;
    use rdm_model::Support;

    /// Two parallel simply-supported spans (4.0 m and 4.78 m, two elements
    /// each) — their first vertical modes are closely spaced (β ≈ 0.7,
    /// ρ ≈ 0.071), so the CQC correlation must lift the combined response
    /// measurably above SRSS while the pair stays tractable for the
    /// deflated inverse iteration. Midspan nodes carry free `Uz` DOFs so
    /// the vertical modes hold real effective modal mass.
    fn parallel_spans_project() -> String {
        let mut s = Structure::default();
        s.nodes.push(rdm_model::Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(rdm_model::Node::new(2, 2.0, 0.0, 0.0));
        s.nodes.push(rdm_model::Node::new(3, 4.0, 0.0, 0.0));
        s.nodes.push(rdm_model::Node::new(4, 0.0, 1.0, 0.0));
        s.nodes.push(rdm_model::Node::new(5, 2.39, 1.0, 0.0));
        s.nodes.push(rdm_model::Node::new(6, 4.78, 1.0, 0.0));
        s.beams
            .push(rdm_model::Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(3, 4, 5, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(4, 5, 6, "IPE 200", "S235JR"));
        // Pin (+ torsion lock) at the first end, roller (Ux released) at the
        // other; midspan nodes stay fully free so Uz carries modal mass.
        for (node_id, pinned) in [(1u32, true), (3, false), (4, true), (6, false)] {
            s.supports.push(Support {
                node_id,
                locked_dofs: [true, true, true, pinned, false, false],
                spring_stiffness: [0.0; 6],
                incline: None,
                settlement: [0.0; 6],
            });
        }
        serde_json::to_string(&rdm_model::ProjectFile::new("seisme", s)).expect("serialize project")
    }

    #[test]
    fn cqc_lifts_closely_spaced_modes_over_srss() {
        let project = parallel_spans_project();
        let srss = seismic_modal_combine_structure(&project, 0.25, "A", "Type1", "srss", "Z")
            .expect("srss combines");
        let cqc = seismic_modal_combine_structure(&project, 0.25, "A", "Type1", "cqc", "Z")
            .expect("cqc combines");
        assert!(cqc.combined_g >= srss.combined_g, "CQC ≥ SRSS");
        assert!(
            cqc.combined_g > srss.combined_g * 1.02,
            "closely spaced modes must correlate strictly: {} vs {}",
            cqc.combined_g,
            srss.combined_g
        );
        // The two near-degenerate modes carry the dominant Z mass ratios.
        assert!(srss.modes.len() >= 2, "at least two modes extracted");
        // Report metadata round-trips.
        assert_eq!(srss.method, "srss");
        assert_eq!(cqc.method, "cqc");
        assert_eq!(srss.direction, "Z");
        // Per-mode payloads are consistent: period = 1/frequency.
        let first = &srss.modes[0];
        assert!((first.period_s * first.frequency_hz - 1.0).abs() < 1e-9);
        assert!(first.spectral_g > 0.0);
        assert!(srss.cumulative_mass_ratio > 0.0);
    }

    #[test]
    fn ascending_branch_ordinals_flow_through_the_helper() {
        // Ground D Type 1: S = 1.35, TB = 0.20 → Se(0) = ag·S exactly.
        let parsed =
            seismic_spectrum_ordinals(0.3, "D", "Type1", "[0.0, 0.1, 0.2]").expect("ordinals");
        let expected = [
            0.3 * 1.35,
            0.3 * 1.35 * (1.0 + (0.1 / 0.2) * 1.5),
            0.3 * 1.35 * 2.5,
        ];
        for (got, want) in parsed.iter().zip(expected.iter()) {
            assert!((got - want).abs() < 1e-9, "got {got}, want {want}");
        }
    }

    #[test]
    fn malformed_project_payload_fails_with_a_message() {
        let err = seismic_modal_combine_structure("not json", 0.25, "A", "Type1", "cqc", "Z")
            .expect_err("malformed payload fails");
        assert!(err.contains("malformed"));
    }
}

#[cfg(test)]
mod m14_tests {
    use super::*;

    /// Portal frame with gravity (compression in the columns) + a lateral
    /// wind push — the M14 auto-buckling & pushover demo model.
    fn portal_project() -> String {
        let mut s = Structure::default();
        s.materials.insert(
            "S235".to_owned(),
            rdm_model::MaterialProperties {
                e: 210e9,
                g: 80.8e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
            },
        );
        s.sections.insert(
            "IPE".to_owned(),
            rdm_model::SectionProperties {
                shape: rdm_model::SectionShape::General,
                a: 0.005,
                iy: 1.0e-5,
                iz: 1.0e-6,
                it: 1.0e-7,
                iw: None,
                wel_y: 1.0e-4,
                wel_z: 1.0e-5,
                wpl_y: Some(2.5e-4),
                wpl_z: Some(2.5e-5),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.01),
                tf: Some(0.01),
                r: Some(0.0),
            },
        );
        for (id, x, z) in [
            (1u32, 0.0, 0.0),
            (2, 0.0, 3.0),
            (3, 4.0, 3.0),
            (4, 4.0, 0.0),
        ] {
            s.nodes.push(rdm_model::Node::new(id, x, 0.0, z));
        }
        s.beams.push(rdm_model::Beam::frame(1, 1, 2, "IPE", "S235"));
        s.beams.push(rdm_model::Beam::frame(2, 2, 3, "IPE", "S235"));
        s.beams.push(rdm_model::Beam::frame(3, 3, 4, "IPE", "S235"));
        s.supports.push(rdm_model::Support::fixed(1));
        s.supports.push(rdm_model::Support::fixed(4));
        s.loads.push(rdm_model::Load {
            case: rdm_model::LoadCase::Permanent,
            kind: rdm_model::LoadKind::Nodal {
                node_id: 2,
                forces: rdm_model::GlobalForces {
                    fx: 0.0,
                    fy: 0.0,
                    fz: -50_000.0,
                    mx: 0.0,
                    my: 0.0,
                    mz: 0.0,
                },
            },
        });
        s.loads.push(rdm_model::Load {
            case: rdm_model::LoadCase::Wind,
            kind: rdm_model::LoadKind::Nodal {
                node_id: 2,
                forces: rdm_model::GlobalForces {
                    fx: 0.0,
                    fy: 2_000.0,
                    fz: 0.0,
                    mx: 0.0,
                    my: 0.0,
                    mz: 0.0,
                },
            },
        });
        serde_json::to_string(&rdm_model::ProjectFile::new("portique", s)).expect("serialize")
    }

    #[test]
    fn auto_buckling_reports_alpha_cr_sway_and_column_factors() {
        let project = portal_project();
        let report = auto_buckling_structure(&project).expect("auto buckling runs");
        assert!(report.alpha_cr > 0.0, "αcr positive");
        // Two columns classified; compressed ones get clamped factors,
        // tension members skip the check entirely (k = 0).
        assert_eq!(report.columns.len(), 2, "columns detected");
        for column in &report.columns {
            if column.n_ed < 0.0 {
                assert!(column.k_y >= 0.5 && column.k_y <= 2.0);
                assert!(column.k_z >= 0.5 && column.k_z <= 2.0);
            } else {
                assert!(column.k_y == 0.0 && column.k_z == 0.0);
            }
        }
        // The sway badge flips around the EN threshold.
        assert_eq!(
            rdm_solver::SwayClass::from_alpha_cr(report.alpha_cr) == rdm_solver::SwayClass::Sway,
            report.sway
        );
        let err = auto_buckling_structure("bad json").expect_err("malformed fails");
        assert!(err.contains("malformed"));
    }

    #[test]
    fn pushover_produces_capacity_curve_and_hinges() {
        let project = portal_project();
        let report = pushover_structure(&project, "{}").expect("pushover runs");
        assert!(!report.points.is_empty(), "capacity points");
        assert!(report.points[0].lambda > 0.0);
        assert!(report.points[0].displacement_m >= 0.0);
        assert!(report.points[0].base_shear_n >= 0.0);
        assert!(report.monitored_node > 0, "monitored node resolved");
        let err = pushover_structure("bad", "{}").expect_err("malformed fails");
        assert!(err.contains("malformed"));
    }
}

#[cfg(test)]
mod climate_tests {
    use super::*;

    /// M14.1: the climatic generator runs through the native helper on a
    /// small portal frame and reports wind + snow line loads.
    #[test]
    fn climatic_generator_produces_wind_and_snow_loads() {
        let mut s = rdm_model::Structure::default();
        for (id, x, z) in [
            (1u32, 0.0, 0.0),
            (2, 0.0, 5.0),
            (3, 6.0, 0.0),
            (4, 6.0, 5.0),
            (5, 3.0, 6.5),
        ] {
            s.nodes.push(rdm_model::Node::new(id, x, 0.0, z));
        }
        s.beams
            .push(rdm_model::Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(2, 3, 4, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(3, 2, 5, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(4, 5, 4, "IPE 200", "S235JR"));
        let project =
            serde_json::to_string(&rdm_model::ProjectFile::new("vent", s)).expect("serialize");
        let report = generate_climatic_loads_structure(&project, "{}").expect("generates");
        // 2 wall loads (D + E) + roof wind zones + snow on both slopes.
        assert!(report.loads.len() >= 6, "at least 6 line loads");
        assert!(report.wind.qp > 0.0);
        assert!((report.snow.sk - 650.0).abs() < 1e-9, "zone C1 base");
        assert!((report.snow.s - 520.0).abs() < 1e-9, "s = 0.8·1·1·650");
        assert_eq!(report.n_columns, 2);
        // Malformed payloads fail with a message.
        let err =
            generate_climatic_loads_structure("not json", "{}").expect_err("bad project fails");
        assert!(err.contains("malformed"));
        let err = generate_climatic_loads_structure(&project, "{\"frame_spacing_m\":0}")
            .expect_err("bad spacing fails");
        assert!(err.contains("frame_spacing_m"));
    }
}

#[cfg(test)]
mod ifc_roundtrip_tests {
    use super::*;

    /// M13.0: the exact E2E flow — export_bim("ifc4") then import_bim("ifc").
    #[test]
    fn ifc4_export_then_import_bim_roundtrips() {
        let mut s = rdm_model::Structure::default();
        for k in 0..4u32 {
            s.nodes.push(rdm_model::Node::new(
                k + 1,
                f64::from(k) * 3.0,
                0.0,
                if k >= 2 { 3.0 } else { 0.0 },
            ));
        }
        s.beams
            .push(rdm_model::Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(2, 3, 4, "HEA 200", "S235JR"));
        let project = rdm_model::ProjectFile::new("E2E", s);
        let project_json = project
            .to_canonical_json()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .expect("canonical json");

        // Export path (same rdm_cad calls the wasm wrappers forward to).
        let exported = rdm_cad::export_ifc4_structural(&project);
        assert!(exported.contains("IFCCARTESIANPOINT"));
        // Import path (same call the CAD dialog makes through import_bim).
        let structure = rdm_cad::import_ifc4_structural(&exported);
        let reproject = rdm_model::ProjectFile::new("Roundtrip", structure);
        let imported = reproject
            .to_canonical_json()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .expect("canonical json");
        let parsed: rdm_model::ProjectFile =
            serde_json::from_str(&imported).expect("parse imported project");
        assert_eq!(parsed.structure.nodes.len(), 4);
        assert_eq!(parsed.structure.beams.len(), 2);
        assert_eq!(parsed.structure.beams[0].section_id, "IPE 200");
    }
}
