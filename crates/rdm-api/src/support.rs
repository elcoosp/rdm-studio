//! Shared endpoint plumbing: the typed [`ApiFault`], project parsing,
//! catalog resolution and the one-entry parse/factorization caches that
//! back the engine endpoints (extracted from `bindings/rdm-wasm/src/lib.rs`,
//! M18.02).

use std::collections::BTreeMap;
use std::rc::Rc;

use serde::Serialize;

use rdm_model::{CanonicalHashError, LoadCase, MaterialProperties, SectionProperties, Structure};
use rdm_solver::{SolveError, SolvedModel};

use rdm_entitlements::{Entitlements, Feature, LicenseRequiredError};
use rdm_eurocode::{Factors, build_combinations};

/// Strongly-typed machine fault kind (M22-audit R2). Every variant
/// serializes to its snake_case name, so the wire payload stays the exact
/// `{kind: "snake_case", message: "..."}` contract the WASM bridge and the
/// desktop shell already serialize — but the Rust side is now an exhaustive
/// enum, not a `String`. A new fault domain adds one variant and the
/// `from_kind` / `as_str` match arms; the compiler flags every missed site.
///
/// The `ApiFault` carrier remains a struct (`{ kind, message }`) rather than
/// a `#[serde(tag = "kind")]` enum because `serde_wasm_bindgen::to_value`
/// silently emits `{}` for tagged enums with struct-variant fields (the
/// `Load` serialization bug documented in AGENTS.md §2.4). Keeping `kind`
/// as a typed enum field on a plain struct preserves the wire shape AND
/// gives compile-time exhaustiveness without that hazard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiFaultKind {
    InvalidModel,
    InvalidGeometry,
    InvalidPayload,
    Mechanism,
    Load,
    Sparse,
    Surface,
    Cancelled,
    Internal,
    Solver,
    CadParse,
    Dynamics,
    CheckUnavailable,
    UnknownMaterial,
    UnknownProfile,
    PackParse,
    EndPlate,
    TimeHistory,
    Progress,
    Catalog,
    Parametric,
    /// A gated Pro/Team endpoint was called without the entitlement (Open-Core
    /// Entitlements). The structured `{ feature, required_plan }` detail lives
    /// on [`LicenseRequiredError`]; the message carries the same for the wire.
    LicenseRequired,
}

impl ApiFaultKind {
    /// Canonical snake_case wire string of this variant.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidModel => "invalid_model",
            Self::InvalidGeometry => "invalid_geometry",
            Self::InvalidPayload => "invalid_payload",
            Self::Mechanism => "mechanism",
            Self::Load => "load",
            Self::Sparse => "sparse",
            Self::Surface => "surface",
            Self::Cancelled => "cancelled",
            Self::Internal => "internal",
            Self::Solver => "solver",
            Self::CadParse => "cad_parse",
            Self::Dynamics => "dynamics",
            Self::CheckUnavailable => "check_unavailable",
            Self::UnknownMaterial => "unknown_material",
            Self::UnknownProfile => "unknown_profile",
            Self::PackParse => "pack_parse",
            Self::EndPlate => "end_plate",
            Self::TimeHistory => "time_history",
            Self::Progress => "progress",
            Self::Catalog => "catalog",
            Self::Parametric => "parametric",
            Self::LicenseRequired => "license_required",
        }
    }

    /// Maps a runtime `kind` string (from `SolveError::fault_kind()` or a
    /// legacy `ApiFault::new("...", ...)` site) to the typed variant. Unknown
    /// strings collapse to [`ApiFaultKind::Internal`] so a forward-compatible
    /// new kind from a not-yet-rebuilt dependency surfaces as a generic
    /// internal fault instead of panicking; the `every_fault_kind_maps`
    /// test pins every `fault_kind()` string to a non-`Internal` variant.
    #[must_use]
    pub fn from_kind_str(kind: &str) -> Self {
        match kind {
            "invalid_model" => Self::InvalidModel,
            "invalid_geometry" => Self::InvalidGeometry,
            "invalid_payload" => Self::InvalidPayload,
            "mechanism" => Self::Mechanism,
            "load" => Self::Load,
            "sparse" => Self::Sparse,
            "surface" => Self::Surface,
            "cancelled" => Self::Cancelled,
            "solver" => Self::Solver,
            "cad_parse" => Self::CadParse,
            "dynamics" => Self::Dynamics,
            "check_unavailable" => Self::CheckUnavailable,
            "unknown_material" => Self::UnknownMaterial,
            "unknown_profile" => Self::UnknownProfile,
            "pack_parse" => Self::PackParse,
            "end_plate" => Self::EndPlate,
            "time_history" => Self::TimeHistory,
            "progress" => Self::Progress,
            "catalog" => Self::Catalog,
            "parametric" => Self::Parametric,
            "license_required" => Self::LicenseRequired,
            // `"internal"` and any unknown kind collapse to `Internal`
            // (forward-compat) — the `every_solver_fault_kind_maps` test
            // pins every `fault_kind()` string to a non-`Internal` variant.
            _ => Self::Internal,
        }
    }
}

impl From<&str> for ApiFaultKind {
    fn from(kind: &str) -> Self {
        Self::from_kind_str(kind)
    }
}

impl std::fmt::Display for ApiFaultKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Machine-readable fault surfaced to both shells (the wasm bridge
/// serialized this exact payload as `SolveFault` before M18.02).
#[derive(Debug, Clone, Serialize)]
pub struct ApiFault {
    /// Typed machine kind (serializes to its snake_case name).
    pub kind: ApiFaultKind,
    /// Pedagogical message (EN).
    pub message: String,
}

impl ApiFault {
    /// Builds a fault from a kind and a message. `kind` accepts the typed
    /// [`ApiFaultKind`] (preferred) or a legacy `&str` (mapped via
    /// [`ApiFaultKind::from_kind_str`]).
    pub fn new(kind: impl Into<ApiFaultKind>, message: impl Into<String>) -> Self {
        Self {
            kind: kind.into(),
            message: message.into(),
        }
    }

    /// The `invalid_model` fault of a malformed payload.
    pub fn invalid_model(message: impl Into<String>) -> Self {
        Self::new(ApiFaultKind::InvalidModel, message)
    }
}

/// M22-audit R3 (Part 4): a canonical-hash failure (a dangling id ref) is
/// an `invalid_model` fault — the model cannot be content-hashed, so its
/// repro stamp is unavailable.
impl From<CanonicalHashError> for ApiFault {
    fn from(err: CanonicalHashError) -> Self {
        Self::invalid_model(err.to_string())
    }
}

/// Open-Core Entitlements: a [`LicenseRequiredError`] from
/// `Entitlements::require` becomes a typed `license_required` fault carrying
/// the feature id and the required plan in its message (the structured detail
/// stays on [`LicenseRequiredError`] for the IPC bridge).
impl From<LicenseRequiredError> for ApiFault {
    fn from(err: LicenseRequiredError) -> Self {
        Self::new(
            ApiFaultKind::LicenseRequired,
            format!(
                "feature {} requires plan {}",
                err.feature, err.required_plan
            ),
        )
    }
}

/// Declarative Pro/Team endpoint gate: returns `Ok(())` when `entitlements`
/// grants `feature`, otherwise the typed [`ApiFault`] a guarded endpoint
/// surfaces via `?`. The desktop command layer calls this before delegating to
/// the engine endpoint; the web app mirrors it client-side via
/// `useEntitlement` / `useGatedAction`.
///
/// # Errors
///
/// Returns a `license_required` fault when the feature is not granted.
pub fn require_feature(entitlements: &Entitlements, feature: Feature) -> Result<(), ApiFault> {
    entitlements.require(feature).map_err(ApiFault::from)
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

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_solver::{LoadVectorError, SolveError, stiffness::ElementError};

    /// Every `ApiFaultKind` variant round-trips through `as_str` ↔
    /// `from_kind_str` — a new variant added without a match arm fails here.
    #[test]
    fn api_fault_kind_round_trips() {
        let all = [
            ApiFaultKind::InvalidModel,
            ApiFaultKind::InvalidGeometry,
            ApiFaultKind::InvalidPayload,
            ApiFaultKind::Mechanism,
            ApiFaultKind::Load,
            ApiFaultKind::Sparse,
            ApiFaultKind::Surface,
            ApiFaultKind::Cancelled,
            ApiFaultKind::Internal,
            ApiFaultKind::Solver,
            ApiFaultKind::CadParse,
            ApiFaultKind::Dynamics,
            ApiFaultKind::CheckUnavailable,
            ApiFaultKind::UnknownMaterial,
            ApiFaultKind::UnknownProfile,
            ApiFaultKind::PackParse,
            ApiFaultKind::EndPlate,
            ApiFaultKind::TimeHistory,
            ApiFaultKind::Progress,
            ApiFaultKind::Catalog,
            ApiFaultKind::Parametric,
            ApiFaultKind::LicenseRequired,
        ];
        for kind in all {
            let s = kind.as_str();
            assert_eq!(ApiFaultKind::from_kind_str(s), kind, "{s} round-trip");
        }
    }

    /// An unknown kind string collapses to `Internal` (forward-compat) —
    /// never panics.
    #[test]
    fn unknown_kind_collapses_to_internal() {
        assert_eq!(
            ApiFaultKind::from_kind_str("no_such_kind"),
            ApiFaultKind::Internal
        );
        assert_eq!(ApiFaultKind::from_kind_str(""), ApiFaultKind::Internal);
    }

    /// The wire payload stays `{kind: "snake_case", message: "..."}` — the
    /// exact contract the wasm bridge and desktop shell serialize.
    #[test]
    fn api_fault_serializes_to_kind_message() {
        let fault = ApiFault::invalid_model("bad node");
        let json = serde_json::to_value(&fault).expect("serialize");
        assert_eq!(json["kind"], "invalid_model");
        assert_eq!(json["message"], "bad node");
    }

    /// Every `fault_kind()` string the solver emits maps to a typed,
    /// non-`Internal` variant — the "no silent collapse" guarantee (a
    /// Eurocode fault must surface its real domain, not a generic internal).
    #[test]
    fn every_solver_fault_kind_maps_to_non_internal() {
        let solve_errors = [
            SolveError::InvalidModel {
                message: "x".to_owned(),
            },
            SolveError::UnstableMechanism {
                message: "x".to_owned(),
            },
            SolveError::Load(LoadVectorError::UnknownBeam(1)),
            SolveError::Sparse {
                message: "x".to_owned(),
            },
            SolveError::Cancelled,
        ];
        for err in &solve_errors {
            let kind = ApiFaultKind::from(err.fault_kind());
            assert_ne!(
                kind,
                ApiFaultKind::Internal,
                "SolveError {err:?} collapsed to Internal"
            );
        }
        let load_errors = [
            LoadVectorError::Element(ElementError::MemberMechanism { component: 0 }),
            LoadVectorError::UnknownBeam(1),
            LoadVectorError::UnknownProperty(1),
        ];
        for err in &load_errors {
            let kind = ApiFaultKind::from(err.fault_kind());
            assert_ne!(kind, ApiFaultKind::Internal, "{err:?}");
        }
    }

    /// `From<SolveError>` carries the typed kind + message end-to-end.
    #[test]
    fn from_solve_error_carries_typed_kind() {
        let err = SolveError::UnstableMechanism {
            message: "sway".to_owned(),
        };
        let fault = ApiFault::from(err);
        assert_eq!(fault.kind, ApiFaultKind::Mechanism);
        assert!(fault.message.contains("sway"));
    }

    /// Open-Core Entitlements: the `license_required` fault round-trips and
    /// `require_feature` maps the structured error end-to-end.
    #[test]
    fn license_required_fault_and_guard_map_the_structured_error() {
        use rdm_entitlements::PlanTier;
        let ent = Entitlements::community();
        // The guard returns a license_required fault for a gated feature.
        let fault = require_feature(&ent, Feature::ConnectionsEc3).expect_err("gated");
        assert_eq!(fault.kind, ApiFaultKind::LicenseRequired);
        assert_eq!(fault.kind.as_str(), "license_required");
        assert_eq!(
            ApiFaultKind::from_kind_str("license_required"),
            ApiFaultKind::LicenseRequired
        );
        assert!(fault.message.contains("connections_ec3"));
        assert!(fault.message.contains("pro"));
        // The From<LicenseRequiredError> impl carries the same detail.
        let direct = ApiFault::from(LicenseRequiredError {
            feature: Feature::SharedFirmLibraries,
            required_plan: PlanTier::Team,
        });
        assert_eq!(direct.kind, ApiFaultKind::LicenseRequired);
        assert!(direct.message.contains("shared_firm_libraries"));
        assert!(direct.message.contains("team"));
    }
}
