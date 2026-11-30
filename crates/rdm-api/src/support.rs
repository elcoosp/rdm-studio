//! Shared endpoint plumbing: the typed [`ApiFault`], project parsing,
//! catalog resolution and the one-entry parse/factorization caches that
//! back the engine endpoints (extracted from `bindings/rdm-wasm/src/lib.rs`,
//! M18.02).

use std::collections::BTreeMap;
use std::rc::Rc;

use serde::Serialize;

use rdm_model::{LoadCase, MaterialProperties, SectionProperties, Structure};
use rdm_solver::{SolveError, SolvedModel};

use rdm_eurocode::{Factors, build_combinations};

/// Machine-readable fault surfaced to both shells (the wasm bridge
/// serialized this exact payload as `SolveFault` before M18.02).
#[derive(Debug, Clone, Serialize)]
pub struct ApiFault {
    /// Machine-readable kind (`invalid_model`, `mechanism`, `sparse`,
    /// `Cad`, `Fem2d`, `Parametric`, `surface`, ...).
    pub kind: String,
    /// Pedagogical message (EN).
    pub message: String,
}

impl ApiFault {
    /// Builds a fault from a kind and a message.
    pub fn new(kind: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
        }
    }

    /// The `invalid_model` fault of a malformed payload.
    pub fn invalid_model(message: impl Into<String>) -> Self {
        Self::new("invalid_model", message)
    }
}

/// Endpoint result: a typed payload or an [`ApiFault`].
pub type ApiResult<T> = Result<T, ApiFault>;

/// Maximum accepted CAD payload (v1.6.0 security guard): buffers above
/// 25 MiB are rejected BEFORE parsing so a hostile upload cannot pin the
/// engine in an OOM-bound DXF/STEP scan.
pub const MAX_CAD_BYTES: usize = 25 * 1024 * 1024;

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

/// Parses a `.rdm` JSON payload into a [`rdm_model::ProjectFile`]
/// (schema-migrating loader).
///
/// # Errors
///
/// Returns an [`ApiFault`] of kind `invalid_model` on malformed payloads.
pub fn parse_project(project_json: &str) -> Result<rdm_model::ProjectFile, String> {
    rdm_model::ProjectFile::load_json(project_json.as_bytes())
        .map_err(|e| format!("invalid .rdm payload: {e}"))
}

/// Parses a `.rdm` payload as strict JSON (no migration) — the path the
/// solve endpoints use.
///
/// # Errors
///
/// Returns [`SolveError::InvalidModel`] on malformed payloads.
pub fn parse_project_strict(project_json: &str) -> Result<rdm_model::ProjectFile, SolveError> {
    serde_json::from_str(project_json).map_err(|e| SolveError::InvalidModel {
        message: format!("malformed .rdm payload: {e}"),
    })
}

/// Parses + resolves a payload through the strict path (the solve family).
///
/// # Errors
///
/// Propagates [`SolveError`].
pub fn resolve_strict(project_json: &str) -> Result<Structure, SolveError> {
    let project = parse_project_strict(project_json)?;
    let mut structure = project.structure;
    resolve_properties(&mut structure);
    Ok(structure)
}

/// Parses + resolves a payload through the migrating path (the analysis
/// family), wrapped as an [`ApiFault`].
///
/// # Errors
///
/// Propagates the parse fault.
pub fn resolve_migrating(project_json: &str) -> ApiResult<Structure> {
    let project = parse_project(project_json).map_err(ApiFault::invalid_model)?;
    let mut structure = project.structure;
    resolve_properties(&mut structure);
    Ok(structure)
}

/// Span of one beam (`None` when an endpoint node is missing).
pub(crate) fn beam_length(structure: &Structure, beam: &rdm_model::Beam) -> Option<f64> {
    let n1 = structure.node(beam.n1).ok()?;
    let n2 = structure.node(beam.n2).ok()?;
    Some(((n2.x - n1.x).powi(2) + (n2.y - n1.y).powi(2) + (n2.z - n1.z).powi(2)).sqrt())
}

/// Combination weights for the requested kind (`ULS`/`SLS`).
pub(crate) fn combination_weights(
    solved: &SolvedModel,
    kind: &str,
) -> Option<Vec<(LoadCase, f64)>> {
    let present: Vec<LoadCase> = solved.cases.iter().map(|(c, _)| *c).collect();
    let combos = build_combinations(&present, &Factors::default());
    combos
        .iter()
        .find(|c| c.kind.code() == kind)
        .map(|c| c.multipliers.clone())
}

thread_local! {
    static SOLVE_CACHE: std::cell::RefCell<Option<(String, Rc<SolvedModel>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Solves `project_json` through the one-entry factorization cache.
///
/// # Errors
///
/// Propagates [`SolveError`] when parsing, validation or factorization
/// fails.
pub fn cached_solved_model(project_json: &str) -> Result<Rc<SolvedModel>, SolveError> {
    SOLVE_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some((key, solved)) = slot.as_ref()
            && key == project_json
        {
            return Ok(Rc::clone(solved));
        }
        let structure = resolve_strict(project_json)?;
        let solved = Rc::new(rdm_solver::validate_and_solve(&structure)?);
        *slot = Some((project_json.to_owned(), Rc::clone(&solved)));
        Ok(solved)
    })
}

thread_local! {
    /// v2.0.1: parsed-structure cache for analyses that need the model but
    /// not the factorization (linear buckling) — repeated endpoint mounts
    /// skip the re-parse + `resolve_properties` walk.
    static PARSE_CACHE: std::cell::RefCell<Option<(String, Rc<Structure>)>> =
        const { std::cell::RefCell::new(None) };
}

/// Parses `project_json` through the one-entry parse cache.
///
/// # Errors
///
/// Propagates [`SolveError`] on malformed payloads.
pub fn cached_structure(project_json: &str) -> Result<Rc<Structure>, SolveError> {
    PARSE_CACHE.with(|cell| {
        let mut slot = cell.borrow_mut();
        if let Some((key, structure)) = slot.as_ref()
            && key == project_json
        {
            return Ok(Rc::clone(structure));
        }
        let structure = resolve_strict(project_json)?;
        let structure = Rc::new(structure);
        *slot = Some((project_json.to_owned(), Rc::clone(&structure)));
        Ok(structure)
    })
}
