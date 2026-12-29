//! M24 — lifting and handling studies.
//!
//! M24.01 introduces the persisted [`LiftingStudy`] entity: load mass,
//! centre of gravity, lift points, hook and rigging. All coordinates are
//! strict SI metres (`m`) and mass is kilograms (`kg`). The normative
//! lifting checks (EN 13001 / EN 1991-3 / EN 1993-6 / EN 13155) consume
//! these inputs in later milestones; this module stores data only.

use serde::{Deserialize, Serialize};

/// A 3D point in global coordinates (m).
pub type Point3 = [f64; 3];

/// A lifting study attached to a project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftingStudy {
    /// Stable study id within the project.
    pub id: u32,
    /// Human-facing study name.
    pub name: String,
    /// Mass of the lifted load (kg).
    pub load_mass_kg: f64,
    /// Centre of gravity of the lifted load (m).
    pub cog: Point3,
    /// Hook / crane attachment point.
    pub hook: Hook,
    /// Points on the lifted body where rigging attaches.
    #[serde(default)]
    pub lift_points: Vec<LiftPoint>,
    /// Rigging legs connecting the hook to the lift points.
    #[serde(default)]
    pub rigging: Vec<RiggingLeg>,
}

/// The hook position of a lifting study.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Hook {
    /// Hook point in global coordinates (m).
    pub position: Point3,
}

/// One attachment point on the lifted body.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftPoint {
    /// Stable id of the lift point within its study.
    pub id: u32,
    /// Attachment point in global coordinates (m).
    pub position: Point3,
    /// Optional human label (for example `Élingue A`).
    #[serde(default)]
    pub label: Option<String>,
}

/// One rigging leg between the hook and a lift point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RiggingLeg {
    /// The [`LiftPoint::id`] this leg attaches to.
    pub lift_point_id: u32,
    /// Kind of rigging element.
    pub kind: RiggingKind,
    /// Optional nominal length (m); `None` derives the length from geometry.
    #[serde(default)]
    pub length_m: Option<f64>,
}

/// Kind of rigging element carried by a study.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiggingKind {
    /// A wire-rope or chain sling leg.
    Sling,
    /// A spreader or lifting-beam leg.
    Spreader,
    /// A rigid lifting beam.
    Beam,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Node, ProjectFile, Structure};

    fn study() -> LiftingStudy {
        LiftingStudy {
            id: 1,
            name: "Levage poutre 12 t".to_owned(),
            load_mass_kg: 12_000.0,
            cog: [1.0, 0.0, 0.5],
            hook: Hook {
                position: [1.0, 0.0, 5.0],
            },
            lift_points: vec![
                LiftPoint {
                    id: 1,
                    position: [0.0, 0.0, 0.8],
                    label: Some("Élingue A".to_owned()),
                },
                LiftPoint {
                    id: 2,
                    position: [2.0, 0.0, 0.8],
                    label: None,
                },
            ],
            rigging: vec![
                RiggingLeg {
                    lift_point_id: 1,
                    kind: RiggingKind::Sling,
                    length_m: None,
                },
                RiggingLeg {
                    lift_point_id: 2,
                    kind: RiggingKind::Sling,
                    length_m: Some(4.2),
                },
            ],
        }
    }

    #[test]
    fn lifting_study_round_trips_through_the_project_file() {
        let mut structure = Structure::default();
        structure.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        structure.lifting_studies.push(study());

        let project = ProjectFile::new("Levage", structure);
        let json = project.to_canonical_json().expect("serialize project");
        let text = String::from_utf8(json.clone()).expect("utf8");
        assert!(text.contains("\"lifting_studies\""));

        let parsed = ProjectFile::from_json(&json).expect("deserialize project");
        assert_eq!(parsed.structure.lifting_studies, vec![study()]);
    }

    #[test]
    fn legacy_projects_without_lifting_studies_migrate_to_empty() {
        let legacy = r#"{"version":2,"name":"Portique","structure":{"nodes":[],"beams":[],"supports":[],"loads":[],"sections":{},"materials":{},"self_weight_enabled":true}}"#;
        let project = ProjectFile::load_json(legacy.as_bytes()).expect("migrate legacy project");
        assert_eq!(
            project.structure.lifting_studies,
            Vec::<LiftingStudy>::new()
        );
        assert_eq!(project.version, crate::PROJECT_FORMAT_VERSION);
    }
}
