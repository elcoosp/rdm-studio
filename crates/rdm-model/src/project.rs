//! The `.rdm` project file: canonical JSON + SHA-256 fingerprint.
//!
//! **v3.0.0 — schema v3 (M19.03/M19.04).** The canonical model now rides
//! the monotonic id arenas of `crate::arena`: every entity family carries
//! a `next_ids` counter (never-reused ids), and the schema grows the
//! `hinges` (member plastic hinges) and `stages` (construction stages)
//! families plus the resolved `hinge` id arena. The Rust structs are the
//! single source of truth; `docs/formats/rdm-v3.schema.json` mirrors them
//! for editor tooling.
//!
//! Loading is version-tolerant: a v1 or v2 payload parses into the same
//! structs (all v2/v3 fields are `#[serde(default)]`) and
//! [`ProjectFile::load_json`] runs the automatic migration chain
//! v1 → v2 (`migrate_to_v2`) → v3 (`migrate_to_v3`), keeping every
//! historical step (load-case definitions, groups, levels) untouched.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::Structure;

/// Current `.rdm` format version.
pub const PROJECT_FORMAT_VERSION: u32 = 3;

/// M19.02/M19.03: monotonic, never-reused id counters per entity family
/// (schema v3 `structure.next_ids`). The edit layer allocates new ids
/// through these counters; the undo of a deletion restores the recorded
/// id instead of re-allocating, so an id can never be reissued.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct NextIds {
    /// Next node id (monotonic, never reused).
    #[serde(default = "default_first_id")]
    pub node: u32,
    /// Next member id (monotonic, never reused).
    #[serde(default = "default_first_id")]
    pub member: u32,
    /// Next surface id (monotonic, never reused).
    #[serde(default = "default_first_id")]
    pub surface: u32,
    /// Next elementary load id (monotonic, never reused).
    #[serde(default = "default_first_id")]
    pub load: u32,
    /// Next member hinge id (monotonic, never reused).
    #[serde(default = "default_first_id")]
    pub hinge: u32,
    /// Next construction stage id (monotonic, never reused).
    #[serde(default = "default_first_id")]
    pub stage: u32,
}

fn default_first_id() -> u32 {
    1
}

impl Default for NextIds {
    fn default() -> Self {
        Self {
            node: 1,
            member: 1,
            surface: 1,
            load: 1,
            hinge: 1,
            stage: 1,
        }
    }
}

impl NextIds {
    /// Raises every counter past the ids already present in the model
    /// (the v2→v3 migration: an imported legacy payload must never
    /// re-issue an existing id).
    pub fn observe_structure(&mut self, structure: &Structure) {
        let Self {
            node,
            member,
            surface,
            load,
            hinge,
            stage,
        } = self;
        for n in &structure.nodes {
            if n.id >= *node {
                *node = n.id.saturating_add(1);
            }
        }
        for beam in &structure.beams {
            if beam.id >= *member {
                *member = beam.id.saturating_add(1);
            }
        }
        for surf in &structure.surfaces {
            if surf.id >= *surface {
                *surface = surf.id.saturating_add(1);
            }
        }
        for h in &structure.hinges {
            if h.id >= *hinge {
                *hinge = h.id.saturating_add(1);
            }
        }
        for s in &structure.stages {
            if s.id >= *stage {
                *stage = s.id.saturating_add(1);
            }
        }
        for surface_load in &structure.surface_loads {
            if surface_load.id >= *load {
                *load = surface_load.id.saturating_add(1);
            }
        }
        // Elementary loads have no persisted id (v2 legacy layout); their
        // arena identity is allocated by the handle on first edit.
        *load = (*load).max(structure.loads.len() as u32 + 1);
    }
}

/// Construction stage (schema v3, empty default): a named activation set
/// of members/nodes for staged-construction analysis (consumed by the
/// solver from M20+; the schema field is part of the v3 commitment).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Stage {
    /// Stable stage id.
    pub id: u32,
    /// Display name (`Phase 1 — noyau`, ...).
    pub name: String,
    /// Members activated in this stage.
    #[serde(default)]
    pub member_ids: Vec<u32>,
    /// Nodes activated in this stage.
    #[serde(default)]
    pub node_ids: Vec<u32>,
}

/// National Annex selector carried by the model settings (v1.7.0); the
/// normative factors live in `rdm-eurocode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NationalAnnex {
    /// French NA (default).
    #[default]
    FR,
    /// Belgian NA.
    BE,
    /// German NA.
    DE,
    /// UK NA.
    UK,
    /// Recommended values (no national choice).
    EN,
}

impl NationalAnnex {
    /// Wire code used by the UI (`FR` / `BE` / `DE` / `UK` / `EN`).
    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::FR => "FR",
            Self::BE => "BE",
            Self::DE => "DE",
            Self::UK => "UK",
            Self::EN => "EN",
        }
    }

    /// Parses a wire code; unknown codes fall back to the default.
    #[must_use]
    pub fn parse(code: &str) -> Self {
        match code.to_ascii_uppercase().as_str() {
            "BE" => Self::BE,
            "DE" => Self::DE,
            "UK" => Self::UK,
            "EN" => Self::EN,
            _ => Self::FR,
        }
    }
}

/// EN 1990 §6.4.3 combination method (v1.7.0): expression `6.10` or the
/// less conservative `6.10a` + `6.10b` pair.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CombinationMethod {
    /// Single expression `6.10` (default).
    #[default]
    Eq610,
    /// Alternatives `6.10a` + `6.10b`.
    Eq610ab,
}

/// Solver / standard settings of a model (v1.7.0, schema v2).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModelSettings {
    /// National Annex for the normative factors.
    #[serde(default)]
    pub national_annex: NationalAnnex,
    /// EN 1990 combination method.
    #[serde(default)]
    pub combination_method: CombinationMethod,
    /// v2.0.0: second-order P-Δ analysis — each case re-solves with the
    /// geometric stiffness `Kg(N)` assembled from the current axial force
    /// distribution until the displacement residual converges.
    #[serde(default)]
    pub p_delta: bool,
    /// MATH-11: P-Δ tangent-loop iteration cap (default 8).
    #[serde(default = "default_p_delta_max_passes")]
    pub p_delta_max_passes: usize,
    /// MATH-11: P-Δ relative displacement convergence tolerance (default 1e-9).
    #[serde(default = "default_p_delta_tol")]
    pub p_delta_tol: f64,
    /// Timoshenko shear deformation (`Φ = 12 EI / (G Av L²)`); default on,
    /// auto-disabled with a warning flag when `L / h < 8` (shear-dominated
    /// deep members still solve, but the flag marks the approximation).
    #[serde(default = "default_true")]
    pub shear_deformation: bool,
    /// 2D plane-frame mode: `Uy`, `Rx`, `Rz` DOFs are constrained.
    #[serde(default)]
    pub plane_frame_2d: bool,
}

fn default_true() -> bool {
    true
}

fn default_p_delta_max_passes() -> usize {
    8
}

fn default_p_delta_tol() -> f64 {
    1e-9
}

impl Default for ModelSettings {
    fn default() -> Self {
        Self {
            national_annex: NationalAnnex::FR,
            combination_method: CombinationMethod::Eq610,
            p_delta: false,
            p_delta_max_passes: default_p_delta_max_passes(),
            p_delta_tol: default_p_delta_tol(),
            shear_deformation: true,
            plane_frame_2d: false,
        }
    }
}

/// Category of a custom elementary load case (v1.7.0).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CaseCategory {
    /// Permanent actions.
    Permanent,
    /// Imposed / variable actions.
    Variable,
    /// Wind actions.
    Wind,
    /// Snow actions.
    Snow,
    /// Accidental actions.
    Accidental,
    /// Seismic actions.
    Seismic,
    /// Thermal actions.
    Temperature,
}

/// Custom elementary load case definition (v1.7.0, schema v2): the
/// canonical `G | Q | W | S | Acc` remain implicit; every additional case
/// is declared here with its EN 1990 Annex A1 ψ factors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoadCaseDef {
    /// Stable load-case id.
    pub id: u32,
    /// Short code used in reports (`Q2`, `S+`, `T1`, ...).
    pub code: String,
    /// Normative category driving the combination factors.
    pub category: CaseCategory,
    /// ψ0 combination factor (characteristic combinations).
    pub psi0: f64,
    /// ψ1 frequent-combination factor.
    pub psi1: f64,
    /// ψ2 quasi-permanent factor.
    pub psi2: f64,
    /// Whether the member self-weight joins this case.
    pub include_self_weight: bool,
}

impl LoadCaseDef {
    /// Builds a definition with explicit EN 1990 Annex A1 ψ values.
    #[must_use]
    pub fn new(
        id: u32,
        code: &str,
        category: CaseCategory,
        psi0: f64,
        psi1: f64,
        psi2: f64,
    ) -> Self {
        Self {
            id,
            code: code.to_owned(),
            category,
            psi0,
            psi1,
            psi2,
            include_self_weight: false,
        }
    }
}

/// Named group of members (v1.7.0): batch section / releases edits and
/// report filtering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemberGroup {
    /// Stable group id.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// Member ids belonging to the group.
    pub beam_ids: Vec<u32>,
}

/// Storey level (v1.7.0): elevation plane used by the UI and reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Level {
    /// Stable level id.
    pub id: u32,
    /// Elevation in metres (global Z).
    pub elevation: f64,
    /// Optional display name (`RDC`, `R+1`, ...).
    pub name: Option<String>,
}

/// Canonical on-disk representation of a project (`.rdm`, schema v3).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    /// Format version, currently 3.
    pub version: u32,
    /// Human-facing project name.
    pub name: String,
    /// The structural model (SI units, settings + load cases + groups).
    pub structure: Structure,
}

impl ProjectFile {
    /// Creates a v3 project from a model and a display name.
    pub fn new(name: impl Into<String>, structure: Structure) -> Self {
        Self {
            version: PROJECT_FORMAT_VERSION,
            name: name.into(),
            structure,
        }
    }

    /// Serializes the project to canonical JSON bytes.
    ///
    /// # Errors
    ///
    /// Returns the underlying [`serde_json::Error`] on serialization failure.
    pub fn to_canonical_json(&self) -> Result<Vec<u8>, serde_json::Error> {
        serde_json::to_vec(self)
    }

    /// Parses a project from JSON bytes (any schema version).
    ///
    /// # Errors
    ///
    /// Returns the underlying [`serde_json::Error`] on malformed payloads.
    pub fn from_json(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        serde_json::from_slice(bytes)
    }

    /// Parses a project and migrates it to schema v3 (v1 → v2 → v3 on
    /// load, every historical step preserved).
    ///
    /// # Errors
    ///
    /// Returns the underlying [`serde_json::Error`] on malformed payloads.
    pub fn load_json(bytes: &[u8]) -> Result<Self, serde_json::Error> {
        let mut project: Self = serde_json::from_slice(bytes)?;
        migrate_to_v3(&mut project);
        Ok(project)
    }

    /// SHA-256 fingerprint of the canonical serialization (hex-encoded).
    ///
    /// # Errors
    ///
    /// Propagates [`ProjectFile::to_canonical_json`] failures.
    pub fn fingerprint(&self) -> Result<String, serde_json::Error> {
        use core::fmt::Write as _;

        let bytes = self.to_canonical_json()?;
        let digest = Sha256::digest(&bytes);
        let mut hex = String::with_capacity(64);
        for byte in digest {
            let _ = write!(hex, "{byte:02x}");
        }
        Ok(hex)
    }
}

/// Automatic v1 → v2 migration (v1.7.0): bumps the version, synthesizes
/// the canonical load-case definitions with the EN 1990 Annex A1 ψ
/// values and groups members by section designation as the default
/// grouping. Idempotent on already-v2 payloads.
pub fn migrate_to_v2(project: &mut ProjectFile) {
    if project.structure.load_cases.is_empty() {
        project.structure.load_cases = canonical_load_cases();
    }
    if project.structure.groups.is_empty() {
        let mut groups: Vec<MemberGroup> = Vec::new();
        for beam in &project.structure.beams {
            if let Some(group) = groups.iter_mut().find(|g| g.name == beam.section_id) {
                group.beam_ids.push(beam.id);
            } else {
                groups.push(MemberGroup {
                    id: groups.len() as u32 + 1,
                    name: beam.section_id.clone(),
                    beam_ids: vec![beam.id],
                });
            }
        }
        project.structure.groups = groups;
    }
    project.version = PROJECT_FORMAT_VERSION;
}

/// Automatic migration to schema v3 (M19.04): runs the v1 → v2 pass
/// first, then seeds the monotonic id arenas from the imported ids
/// (a legacy payload must never re-issue an existing id) and defaults the
/// new `hinges` / `stages` families to empty. Idempotent on already-v3
/// payloads.
pub fn migrate_to_v3(project: &mut ProjectFile) {
    migrate_to_v2(project);
    let mut next_ids = project.structure.next_ids;
    next_ids.observe_structure(&project.structure);
    project.structure.next_ids = next_ids;
    project.version = PROJECT_FORMAT_VERSION;
}

/// The five canonical elementary cases with EN 1990 A1.1 ψ values.
#[must_use]
pub fn canonical_load_cases() -> Vec<LoadCaseDef> {
    vec![
        LoadCaseDef::new(1, "G", CaseCategory::Permanent, 1.0, 1.0, 1.0),
        LoadCaseDef::new(2, "Q", CaseCategory::Variable, 0.7, 0.5, 0.3),
        LoadCaseDef::new(3, "W", CaseCategory::Wind, 0.6, 0.2, 0.0),
        LoadCaseDef::new(4, "S", CaseCategory::Snow, 0.5, 0.2, 0.0),
        LoadCaseDef::new(5, "Acc", CaseCategory::Accidental, 1.0, 1.0, 1.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MaterialProperties;
    use crate::geometry::{Beam, Node, SectionProperties, SectionShape};

    fn sample() -> ProjectFile {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 2.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.sections.insert(
            "IPE 200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 2.85e-3,
                iy: 1.943e-5,
                iz: 1.424e-6,
                it: 6.846e-8,
                iw: Some(1.2746e-8),
                wel_y: 1.943e-4,
                wel_z: 2.847e-5,
                wpl_y: Some(2.206e-4),
                wpl_z: Some(4.461e-5),
                h: Some(0.2),
                b: Some(0.1),
                tw: Some(0.0056),
                tf: Some(0.0085),
                r: Some(0.012),
            },
        );
        s.materials.insert(
            "S235JR".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 81e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
        ProjectFile::new("Demo frame", s)
    }

    #[test]
    fn roundtrip_preserves_model_and_version() {
        let project = sample();
        let bytes = project.to_canonical_json().expect("serialize");
        let parsed = ProjectFile::from_json(&bytes).expect("parse");
        assert_eq!(parsed, project);
        assert_eq!(parsed.version, PROJECT_FORMAT_VERSION);
    }

    #[test]
    fn v1_payload_migrates_to_v2() {
        let v1 = r#"{
            "version": 1,
            "name": "Legacy",
            "structure": {
                "nodes": [{"id": 1, "x": 0.0, "y": 0.0, "z": 0.0},
                          {"id": 2, "x": 4.0, "y": 0.0, "z": 0.0}],
                "beams": [{"id": 1, "n1": 1, "n2": 2,
                           "section_id": "IPE 200", "material_id": "S235JR"}],
                "supports": [],
                "loads": [],
                "sections": {},
                "materials": {},
                "self_weight_enabled": true
            }
        }"#;
        let migrated = ProjectFile::load_json(v1.as_bytes()).expect("migrate");
        assert_eq!(migrated.version, 3);
        assert_eq!(migrated.name, "Legacy");
        assert_eq!(migrated.structure.load_cases.len(), 5);
        assert!(migrated.structure.settings.shear_deformation);
        assert_eq!(
            migrated.structure.settings.national_annex,
            NationalAnnex::FR
        );
        // The default grouping clusters members by section designation.
        assert_eq!(migrated.structure.groups.len(), 1);
        assert_eq!(migrated.structure.groups[0].beam_ids, vec![1]);
        // M19.04: the arenas are seeded past the imported ids and the new
        // v3 families default to empty.
        assert_eq!(migrated.structure.next_ids.node, 3);
        assert_eq!(migrated.structure.next_ids.member, 2);
        assert_eq!(migrated.structure.hinges.len(), 0);
        assert_eq!(migrated.structure.stages.len(), 0);
        // The migration is idempotent on an already-v3 payload.
        let bytes = migrated.to_canonical_json().expect("serialize");
        let again = ProjectFile::load_json(&bytes).expect("reload");
        assert_eq!(again, migrated);
    }

    #[test]
    fn v2_payload_migrates_to_v3_keeping_every_step() {
        // A schema-v2 payload: no `next_ids`, no `hinges`, no `stages`.
        let v2 = r#"{
            "version": 2,
            "name": "Historique",
            "structure": {
                "nodes": [{"id": 4, "x": 0.0, "y": 0.0, "z": 0.0},
                          {"id": 9, "x": 4.0, "y": 0.0, "z": 0.0}],
                "beams": [{"id": 12, "n1": 4, "n2": 9,
                           "section_id": "IPE 200", "material_id": "S235JR"}],
                "supports": [],
                "loads": [],
                "sections": {},
                "materials": {},
                "self_weight_enabled": true,
                "settings": {"shear_deformation": false},
                "load_cases": [
                    {"id": 1, "code": "G", "category": "Permanent",
                     "psi0": 1.0, "psi1": 1.0, "psi2": 1.0, "include_self_weight": true},
                    {"id": 7, "code": "Neige 2", "category": "Snow",
                     "psi0": 0.5, "psi1": 0.2, "psi2": 0.0, "include_self_weight": false}
                ],
                "groups": [{"id": 3, "name": "Poutres", "beam_ids": [12]}],
                "levels": [{"id": 2, "elevation": 3.25, "name": "R+1"}]
            }
        }"#;
        let migrated = ProjectFile::load_json(v2.as_bytes()).expect("migrate v2");
        assert_eq!(migrated.version, 3);
        // Every historical step survives the migration untouched.
        assert_eq!(migrated.structure.load_cases.len(), 2);
        assert_eq!(migrated.structure.load_cases[1].code, "Neige 2");
        assert_eq!(migrated.structure.groups[0].name, "Poutres");
        assert_eq!(migrated.structure.levels[0].name.as_deref(), Some("R+1"));
        assert!(!migrated.structure.settings.shear_deformation);
        // The id arenas are seeded past the highest imported ids.
        assert_eq!(migrated.structure.next_ids.node, 10);
        assert_eq!(migrated.structure.next_ids.member, 13);
        // Golden solve parity of migrated models (1e-12) is asserted in
        // `crates/rdm-api/src/golden.rs` (M19.04), which depends on both
        // the model and the solver.
    }

    #[test]
    fn fingerprint_is_stable_for_the_same_model() {
        let a = sample().fingerprint().expect("fp");
        let b = sample().fingerprint().expect("fp");
        assert_eq!(a, b);
        assert_eq!(a.len(), 64);
    }
}
