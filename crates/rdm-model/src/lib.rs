//! Canonical 3D structural model for the studio (brand identity: [`brand`]).
//!
//! Everything in this crate uses **strict SI units** (`m`, `N`, `Pa`, `rad`,
//! `kg/m³`), as mandated by `ARCHITECTURE.md` §19.4. Display conversions
//! (`mm`, `kN`, `MPa`) live exclusively in `apps/web`.
//!
//! The crate is the root of the dependency graph: every other domain crate
//! (`rdm-eurocode`, `rdm-solver`) may depend on `rdm-model`, and nothing ever
//! depends on the Web layer from here.
//!
//! # Layout
//!
//! - `geometry` module: [`Node`] and [`Beam`] (the 12-DOF frame element)
//! - `boundary` module: [`Support`] (6-DOF restraint matrix per node)
//! - `loads` module: elementary load cases (`G`, `Q`, `W`, `S`, `Acc`)
//! - `validator` module: pre-solve validation with pedagogical diagnostics
//! - `project` module: the `.rdm` canonical JSON file + SHA-256 fingerprint

pub mod arena;
pub mod boundary;
pub mod brand;
pub mod cad_entities;
pub mod canonical_hash;
pub mod composite;
pub mod geometry;
pub mod hinge;
pub mod index;
pub mod lifting;
pub mod loads;
pub mod project;
pub mod surface;
pub mod units;
pub mod validator;

pub use arena::{Arena, IdAllocator, LoadId, MemberId, NodeId, SurfaceId};
pub use boundary::Support;
pub use cad_entities::{
    Annotation, AnnotationKind, GridAxis, GridDirection, GridKind, Layer, MemberKind, MemberRole,
    MemberRoles, SavedSelection, SelectionFilter,
};
pub use canonical_hash::{CanonicalHashError, canonical_model_bytes, canonical_model_hash};
pub use composite::{CompositeElement, CompositeElementKind, CompositeSectionDef, SteelGrade};
pub use geometry::{Beam, MemberBehavior, Node, SectionProperties, SectionShape};
pub use hinge::{HingeKind, MemberHinge};
pub use index::StructureIndex;
pub use lifting::{Hook, LiftPoint, LiftingStudy, Point3, RiggingKind, RiggingLeg};
pub use loads::{Direction, GlobalForces, Load, LoadCase, LoadKind};
pub use project::{
    CaseCategory, CombinationMethod, Level, LoadCaseDef, MemberGroup, ModelSettings, NationalAnnex,
    PROJECT_FORMAT_VERSION, ProjectFile, canonical_load_cases,
};
pub use surface::{
    LineSupport, Surface, SurfaceIssue, SurfaceLoad, SurfaceLoadKind, validate_surface,
    validate_surface_all,
};
pub use validator::{ModelIssue, ModelIssueCode, validate_model};

use std::collections::BTreeMap;

/// Material constants used by the solver and the Eurocode checks.
///
/// All values are nominal SI magnitudes (`Pa`, dimensionless, `kg/m³`).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaterialProperties {
    /// Young's modulus `E` (Pa).
    pub e: f64,
    /// Shear modulus `G` (Pa).
    pub g: f64,
    /// Poisson's ratio (dimensionless).
    pub nu: f64,
    /// Density `rho` (`kg/m³`) used for automatic self-weight.
    pub rho: f64,
    /// Nominal yield strength `f_y` (Pa).
    pub fy: f64,
    /// Nominal ultimate strength `f_u` (Pa).
    pub fu: f64,
    /// Linear thermal expansion coefficient `alpha_t` (1/K, EN 1991-1-5).
    /// MATH-07: the former solver hardcoded the steel value `1.2e-5`, giving
    /// wrong thermal forces for aluminium (`2.3e-5`), concrete (`1.0e-5`) and
    /// timber. Defaults to the steel value for backward compatibility.
    #[serde(default = "default_alpha_t")]
    pub alpha_t: f64,
}

/// Default linear thermal expansion coefficient (structural steel, 1/K).
#[must_use]
pub fn default_alpha_t() -> f64 {
    1.2e-5
}

/// The complete calculation model handed to the solver.
///
/// Sections and materials are stored as resolved property tables keyed by the
/// `section_id` / `material_id` strings referenced by [`Beam`]. The web layer
/// resolves catalog designations into these tables through `rdm-wasm`; the
/// solver never reads the normative catalogs directly.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Structure {
    /// Model nodes in global Cartesian coordinates (m).
    pub nodes: Vec<Node>,
    /// Frame elements (12-DOF Euler-Bernoulli beams).
    pub beams: Vec<Beam>,
    /// Restraints applied at nodes.
    pub supports: Vec<Support>,
    /// Nodal, point-on-span and trapezoidal loads grouped by elementary case.
    pub loads: Vec<Load>,
    /// Section property table keyed by designation (SI units).
    pub sections: BTreeMap<String, SectionProperties>,
    /// Material property table keyed by designation (SI units).
    pub materials: BTreeMap<String, MaterialProperties>,
    /// When true (the default) each beam's self-weight `rho * A * g` is added
    /// to the `Permanent` case, per ARCHITECTURE.md section 6.1.
    pub self_weight_enabled: bool,
    /// v1.7.0 (schema v2): solver / standard settings.
    #[serde(default)]
    pub settings: project::ModelSettings,
    /// v1.7.0 (schema v2): custom elementary load-case definitions.
    #[serde(default)]
    pub load_cases: Vec<project::LoadCaseDef>,
    /// v1.7.0 (schema v2): named member groups.
    #[serde(default)]
    pub groups: Vec<project::MemberGroup>,
    /// v1.7.0 (schema v2): storey levels.
    #[serde(default)]
    pub levels: Vec<Level>,
    /// M11.1: user-authored built-up cross-sections. Beams reference them
    /// through `section_id == CompositeSectionDef::name`; the WASM bridge
    /// resolves the exact mechanical properties into `sections` before
    /// validation and solving.
    #[serde(default)]
    pub custom_sections: Vec<composite::CompositeSectionDef>,
    /// M15.17: slabs / shear walls / diaphragms (planar polygons).
    #[serde(default)]
    pub surfaces: Vec<Surface>,
    /// M15.26: surface loads (pressure, self-weight, hydrostatic, thermal,
    /// edge line loads) grouped by elementary case.
    #[serde(default)]
    pub surface_loads: Vec<SurfaceLoad>,
    /// M15.23: elastic line supports along surface edges (per-metre DOF
    /// stiffness).
    #[serde(default)]
    pub line_supports: Vec<LineSupport>,
    /// M19.03 (schema v3): monotonic id arenas — the next never-reused id
    /// per entity family (nodes, members, surfaces, loads, hinges,
    /// stages). Seeded from the payload on load; the edit layer
    /// (`ProjectHandle`) allocates through it.
    #[serde(default)]
    pub next_ids: project::NextIds,
    /// M19.03 (schema v3): member plastic hinges (empty default — carried
    /// by the schema, consumed by the pushover hinge condensation).
    #[serde(default)]
    pub hinges: Vec<hinge::MemberHinge>,
    /// M19.03 (schema v3): construction stages (empty default).
    #[serde(default)]
    pub stages: Vec<project::Stage>,
    /// M21.01: structural grid axes (plan lines `A, B, …` / `1, 2, …`).
    #[serde(default)]
    pub grids: Vec<cad_entities::GridAxis>,
    /// M21.11: drawing layers (visibility + lock state persisted).
    #[serde(default)]
    pub layers: Vec<cad_entities::Layer>,
    /// M21.10: member role table (purlins, rails, bracing, …).
    #[serde(default)]
    pub member_roles: cad_entities::MemberRoles,
    /// M21.13: dimensions, level marks and tags.
    #[serde(default)]
    pub annotations: Vec<cad_entities::Annotation>,
    /// M21.10: named saved selection sets.
    #[serde(default)]
    pub saved_selections: Vec<cad_entities::SavedSelection>,
    /// M21.34: members whose section the optimiser must never change.
    #[serde(default)]
    pub locked_members: Vec<u32>,
    /// M24.01: lifting and handling studies (load mass, CoG, lift points,
    /// hook and rigging).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lifting_studies: Vec<lifting::LiftingStudy>,
}

impl Default for Structure {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            beams: Vec::new(),
            supports: Vec::new(),
            loads: Vec::new(),
            sections: BTreeMap::new(),
            materials: BTreeMap::new(),
            self_weight_enabled: true,
            settings: project::ModelSettings::default(),
            load_cases: Vec::new(),
            groups: Vec::new(),
            levels: Vec::new(),
            custom_sections: Vec::new(),
            surfaces: Vec::new(),
            surface_loads: Vec::new(),
            line_supports: Vec::new(),
            next_ids: project::NextIds::default(),
            hinges: Vec::new(),
            stages: Vec::new(),
            grids: Vec::new(),
            layers: Vec::new(),
            member_roles: BTreeMap::new(),
            annotations: Vec::new(),
            saved_selections: Vec::new(),
            locked_members: Vec::new(),
            lifting_studies: Vec::new(),
        }
    }
}

impl Structure {
    /// Returns the position of the node with the given id.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::UnknownNode`] when `node_id` does not exist.
    pub fn node(&self, node_id: u32) -> Result<&Node, ModelError> {
        self.nodes
            .iter()
            .find(|n| n.id == node_id)
            .ok_or(ModelError::UnknownNode { id: node_id })
    }

    /// Returns the beam with the given id.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::UnknownBeam`] when `beam_id` does not exist.
    pub fn beam(&self, beam_id: u32) -> Result<&Beam, ModelError> {
        self.beams
            .iter()
            .find(|b| b.id == beam_id)
            .ok_or(ModelError::UnknownBeam { id: beam_id })
    }

    /// Global DOF offset of a node: node `i` owns DOFs `6i .. 6i + 6`.
    ///
    /// DOF order within a node is `[Ux, Uy, Uz, Rx, Ry, Rz]`.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::UnknownNode`] when `node_id` does not exist.
    pub fn dof_offset(&self, node_id: u32) -> Result<usize, ModelError> {
        let idx = self
            .nodes
            .iter()
            .position(|n| n.id == node_id)
            .ok_or(ModelError::UnknownNode { id: node_id })?;
        Ok(6 * idx)
    }
}

/// Domain errors shared by the model layer.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ModelError {
    /// A node id referenced by a beam, support or load does not exist.
    #[error("unknown node id {id}")]
    UnknownNode {
        /// Missing node id.
        id: u32,
    },
    /// A beam id referenced by a load does not exist.
    #[error("unknown beam id {id}")]
    UnknownBeam {
        /// Missing beam id.
        id: u32,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dof_offset_follows_node_order() {
        let mut s = Structure::default();
        s.nodes.push(Node::new(10, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(20, 1.0, 0.0, 0.0));
        assert_abs_diff_eq!(s.dof_offset(10).unwrap() as f64, 0.0);
        assert_abs_diff_eq!(s.dof_offset(20).unwrap() as f64, 6.0);
        assert_eq!(s.dof_offset(99), Err(ModelError::UnknownNode { id: 99 }));
    }

    use approx::assert_abs_diff_eq;
}
