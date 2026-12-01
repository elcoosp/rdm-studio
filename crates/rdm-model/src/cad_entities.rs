//! CAD metadata entities (M21): structural grids, drawing layers,
//! annotations, member roles and saved selections.
//!
//! These entities ride the canonical `Structure` schema as
//! `#[serde(default)]` families, so a v3 payload written before M21 loads
//! unchanged (empty metadata) and a M21-written payload loads in any
//! older runtime that ignores unknown keys. They are pure metadata: the
//! solver never reads them, the CAD layer and the UI do.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Direction a grid axis line runs in plan (M21.01).
///
/// An axis "along X" is a straight line parallel to the global X axis,
/// placed at `y = position_m`; the perpendicular placement coordinate is
/// on Y. Convention (mirrored by [`GridAxis::default_label`]): axes along
/// X are lettered (`A`, `B`, …), axes along Y are numbered (`1`, `2`, …).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridDirection {
    /// Axis line parallel to global X (lettered by convention).
    AlongX,
    /// Axis line parallel to global Y (numbered by convention).
    AlongY,
}

/// Labeling convention of a grid axis (M21.01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GridKind {
    /// Lettered axis (`A`, `B`, …, skipping `I` and `O` as drawing-office
    /// practice dictates).
    Letter,
    /// Numbered axis (`1`, `2`, …).
    Number,
}

/// One structural grid axis: an infinite straight line in plan the
/// dessinateur snaps nodes onto and that attached nodes follow when the
/// axis is moved (M21.01 done-criterion).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GridAxis {
    /// Stable axis id.
    pub id: u32,
    /// Display label (`A`, `B`, `1`, `2`, …).
    pub label: String,
    /// Direction the axis line runs.
    pub direction: GridDirection,
    /// Placement offset on the perpendicular axis (m).
    pub position_m: f64,
    /// Labeling convention.
    pub kind: GridKind,
}

impl GridAxis {
    /// Next label of a labeling sequence: `A, B, …, H, J, K, …` (letters
    /// skip `I` and `O`) and `1, 2, 3, …` for numbers.
    #[must_use]
    pub fn next_label(kind: GridKind, previous: &[String]) -> String {
        match kind {
            GridKind::Number => {
                let mut max = 0_u32;
                for label in previous {
                    if let Ok(n) = label.parse::<u32>() {
                        max = max.max(n);
                    }
                }
                (max + 1).to_string()
            }
            GridKind::Letter => {
                let letters = "ABCDEFGHJKLMNPQRSTUVWXYZ";
                let mut best = 0_usize;
                for label in previous {
                    if let Some(index) = letters.find(label.to_ascii_uppercase().as_str()) {
                        best = best.max(index + 1);
                    }
                }
                letters
                    .chars()
                    .nth(best)
                    .map_or_else(|| "A".to_owned(), String::from)
            }
        }
    }
}

/// Functional role of a member (M21.10 filter dimension; assigned by the
/// M21.16 purlin / M21.17 bracing generators).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemberRole {
    /// Primary structure (columns, main beams, rafters).
    Primary,
    /// Secondary structure (roof purlins, wall rails, bracing).
    Secondary,
    /// Roof purlin (panne).
    Purlin,
    /// Wall rail (lisse).
    Rail,
    /// Sag rod tying purlins against sagging (contreventement de panne).
    SagRod,
    /// Bracing member (contreventement).
    Bracing,
    /// User-defined role.
    Custom(String),
}

impl MemberRole {
    /// Short wire code used by filters and DXF layers (`PRL`, `BRA`, …).
    #[must_use]
    pub fn code(&self) -> &str {
        match self {
            Self::Primary => "PRI",
            Self::Secondary => "SEC",
            Self::Purlin => "PRL",
            Self::Rail => "RAI",
            Self::SagRod => "SAG",
            Self::Bracing => "BRA",
            Self::Custom(_) => "CST",
        }
    }
}

/// A drawing layer (M21.11): membership + visibility/lock state that
/// persists in the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Layer {
    /// Stable layer id.
    pub id: u32,
    /// Display name (`Pannes`, `Contreventement`, …).
    pub name: String,
    /// Whether the layer is shown in the viewport.
    pub visible: bool,
    /// Whether the layer members reject edits.
    pub locked: bool,
    /// Member ids on this layer.
    pub member_ids: Vec<u32>,
}

/// Kind of an annotation entity (M21.13).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnnotationKind {
    /// Linear dimension between two points.
    LinearDimension,
    /// Level (elevation) mark at one point.
    LevelMark,
    /// Member tag (id + section callout).
    MemberTag,
    /// Node tag.
    NodeTag,
    /// Load tag (value + case).
    LoadTag,
}

/// An annotation entity (M21.13): dimension, level mark or tag, exported
/// to DXF and the report PDF.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Annotation {
    /// Stable annotation id.
    pub id: u32,
    /// Kind driving the symbol drawn in DXF/PDF.
    pub kind: AnnotationKind,
    /// Free label (displayed text; dimensions carry their measured text
    /// when empty).
    pub label: String,
    /// First anchor point (m). Level marks use only `p1`.
    pub p1: [f64; 3],
    /// Second anchor point (m). Unused (equal to `p1`) for point marks.
    pub p2: [f64; 3],
    /// Label offset from the measured line (m).
    pub offset: [f64; 3],
}

/// Member kind filter dimension (M21.10).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MemberKind {
    /// Rigid frame member (no releases).
    Frame,
    /// Pinned truss member (axial releases).
    Truss,
}

/// A selection filter (M21.10): every filled dimension must match; an
/// empty dimension matches everything.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SelectionFilter {
    /// Explicit member ids (wins over every other dimension when set).
    pub member_ids: Option<Vec<u32>>,
    /// Section designations.
    pub sections: Vec<String>,
    /// Material designations.
    pub materials: Vec<String>,
    /// Member roles.
    pub roles: Vec<MemberRole>,
    /// Levels the member midpoint lies on (tolerance 1e-6 m).
    pub level_ids: Vec<u32>,
    /// Frame / truss kinds.
    pub kinds: Vec<MemberKind>,
}

/// A named, saved selection set (M21.10).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedSelection {
    /// Stable selection id.
    pub id: u32,
    /// Display name.
    pub name: String,
    /// The persisted filter.
    pub filter: SelectionFilter,
}

/// Role table of a model (`member id → role`); members without an entry
/// default to [`MemberRole::Primary`].
pub type MemberRoles = BTreeMap<u32, MemberRole>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letter_sequence_skips_i_and_o() {
        let seq: Vec<String> = vec!["A".to_owned(), "B".to_owned()];
        assert_eq!(GridAxis::next_label(GridKind::Letter, &seq), "C");
        let up_to_h: Vec<String> = ["A", "B", "C", "D", "E", "F", "G", "H"]
            .iter()
            .map(|s| (*s).to_owned())
            .collect();
        assert_eq!(GridAxis::next_label(GridKind::Letter, &up_to_h), "J");
        let up_to_n: Vec<String> = [
            "A", "B", "C", "D", "E", "F", "G", "H", "J", "K", "L", "M", "N",
        ]
        .iter()
        .map(|s| (*s).to_owned())
        .collect();
        assert_eq!(GridAxis::next_label(GridKind::Letter, &up_to_n), "P");
    }

    #[test]
    fn number_sequence_increments_max() {
        let seq: Vec<String> = ["1", "2", "3"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(GridAxis::next_label(GridKind::Number, &seq), "4");
        // Gaps in the sequence do not confuse the next label.
        let gapped: Vec<String> = ["1", "3"].iter().map(|s| (*s).to_owned()).collect();
        assert_eq!(GridAxis::next_label(GridKind::Number, &gapped), "4");
    }

    #[test]
    fn metadata_payloads_roundtrip_through_serde() {
        let axis = GridAxis {
            id: 1,
            label: "A".to_owned(),
            direction: GridDirection::AlongX,
            position_m: 4.5,
            kind: GridKind::Letter,
        };
        let json = serde_json::to_string(&axis).expect("serialize");
        let parsed: GridAxis = serde_json::from_str(&json).expect("parse");
        assert_eq!(parsed, axis);
        let role_json = serde_json::to_string(&MemberRole::Custom("Élingue".to_owned()))
            .expect("serialize role");
        let role: MemberRole = serde_json::from_str(&role_json).expect("parse role");
        assert_eq!(role, MemberRole::Custom("Élingue".to_owned()));
    }
}
