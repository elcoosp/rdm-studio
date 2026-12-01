//! M21.23 — DXF export (R12 ASCII): layers by family, colours by
//! section, member tags, grid lines, level marks and the M21.13
//! annotations (dimensions exported as extension + dimension lines with
//! their measured text — R12 has no native dimension entity the
//! round-trip can rely on).
//!
//! The round-trip contract (`export → import_dxf → clean_topology`) is
//! pinned by a test: the imported topology equals the exported model.

use std::fmt::Write as _;

use rdm_model::{AnnotationKind, GridDirection, MemberRole, Structure};

use crate::modify::PropertyClass;

/// Wire layer names of the export (family → DXF layer).
pub const LAYER_NODES: &str = "RDM-NOEUDS";
pub const LAYER_GRID: &str = "RDM-GRILLE";
pub const LAYER_LEVELS: &str = "RDM-NIVEAUX";
pub const LAYER_DIMS: &str = "RDM-COTES";
pub const LAYER_TAGS: &str = "RDM-ETIQUETTES";

/// DXF layer of a member family (role-driven).
#[must_use]
pub fn member_layer(role: Option<&MemberRole>) -> &'static str {
    match role {
        Some(MemberRole::Purlin) => "RDM-PANNES",
        Some(MemberRole::Rail) => "RDM-LISSES",
        Some(MemberRole::SagRod) => "RDM-CHEVRONNEMENT",
        Some(MemberRole::Bracing) => "RDM-CONTREVENT",
        Some(MemberRole::Secondary) => "RDM-SECONDAIRE",
        Some(MemberRole::Custom(_) | MemberRole::Primary) | None => "RDM-PRINCIPAL",
    }
}

/// Deterministic ACI colour (1..=7) of a section designation — the
/// dessinateur sees a stable colour per profile family.
#[must_use]
pub fn section_color(section_id: &str) -> u32 {
    let mut hash = 5381_u32;
    for byte in section_id.bytes() {
        hash = hash.wrapping_mul(33).wrapping_add(u32::from(byte));
    }
    hash % 7 + 1
}

/// Toggle indices of [`DxfExportOptions::toggles`].
pub mod toggle {
    /// Emit node texts (ids) on `RDM-NOEUDS`.
    pub const NODE_TAGS: usize = 0;
    /// Emit member tags (`B12 · IPE 200`) at midpoints.
    pub const MEMBER_TAGS: usize = 1;
    /// Emit grid axis lines and labels.
    pub const GRIDS: usize = 2;
    /// Emit level marks (elevation texts).
    pub const LEVELS: usize = 3;
    /// Emit the annotation entities (dimensions, tags).
    pub const ANNOTATIONS: usize = 4;
}

/// Export payload options (toggle order documented in [`toggle`]).
#[derive(Debug, Clone)]
pub struct DxfExportOptions {
    /// `[node_tags, member_tags, grids, levels, annotations]`.
    pub toggles: [bool; 5],
}

impl Default for DxfExportOptions {
    fn default() -> Self {
        Self {
            toggles: [true, true, true, true, true],
        }
    }
}

/// Exports the model to an ASCII DXF R12 payload.
#[must_use]
pub fn export_dxf(structure: &Structure, project_name: &str, options: &DxfExportOptions) -> String {
    let mut out = String::with_capacity(structure.beams.len() * 96 + 2048);
    out.push_str("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1009\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n");
    // Layers table: every family layer used by the model.
    out.push_str("0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n");
    let mut layers: Vec<&'static str> = vec![
        LAYER_NODES,
        LAYER_GRID,
        LAYER_LEVELS,
        LAYER_DIMS,
        LAYER_TAGS,
    ];
    for beam in &structure.beams {
        let role = structure.member_roles.get(&beam.id);
        let layer = member_layer(role);
        if !layers.contains(&layer) {
            layers.push(layer);
        }
    }
    let _ = writeln!(out, "70\n{}", layers.len());
    for (index, layer) in layers.iter().enumerate() {
        let _ = writeln!(
            out,
            "0\nLAYER\n2\n{layer}\n70\n0\n62\n{}\n6\nCONTINUOUS",
            (index % 7) + 1
        );
    }
    out.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    // Members: LINE per member, layer by family, colour by section.
    for beam in &structure.beams {
        let (Ok(n1), Ok(n2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
            continue;
        };
        let role = structure.member_roles.get(&beam.id);
        let color = section_color(&beam.section_id);
        let _ = line(
            &mut out,
            member_layer(role),
            color,
            [n1.x, n1.y, n1.z],
            [n2.x, n2.y, n2.z],
        );
        if options.toggles[toggle::MEMBER_TAGS] {
            let mid = [
                n1.x.midpoint(n2.x),
                n1.y.midpoint(n2.y),
                n1.z.midpoint(n2.z),
            ];
            let _ = text(
                &mut out,
                LAYER_TAGS,
                color,
                mid,
                0.2,
                &format!("B{} · {}", beam.id, beam.section_id),
            );
        }
    }
    // Nodes.
    if options.toggles[toggle::NODE_TAGS] {
        for node in &structure.nodes {
            let _ = text(
                &mut out,
                LAYER_NODES,
                7,
                [node.x, node.y, node.z],
                0.15,
                &format!("N{}", node.id),
            );
        }
    }
    // Grid axes: an infinite line drawn 5 m beyond the model extent.
    if options.toggles[toggle::GRIDS] {
        let extent = model_extent(structure);
        for axis in &structure.grids {
            let color = section_color(&axis.label);
            match axis.direction {
                GridDirection::AlongX => {
                    let _ = line(
                        &mut out,
                        LAYER_GRID,
                        color,
                        [extent.min[0] - 1.0, axis.position_m, 0.0],
                        [extent.max[0] + 1.0, axis.position_m, 0.0],
                    );
                    let _ = text(
                        &mut out,
                        LAYER_GRID,
                        color,
                        [extent.max[0] + 1.5, axis.position_m, 0.0],
                        0.3,
                        &axis.label,
                    );
                }
                GridDirection::AlongY => {
                    let _ = line(
                        &mut out,
                        LAYER_GRID,
                        color,
                        [axis.position_m, extent.min[1] - 1.0, 0.0],
                        [axis.position_m, extent.max[1] + 1.0, 0.0],
                    );
                    let _ = text(
                        &mut out,
                        LAYER_GRID,
                        color,
                        [axis.position_m, extent.max[1] + 1.5, 0.0],
                        0.3,
                        &axis.label,
                    );
                }
            }
        }
    }
    // Levels: elevation marks at the model left edge.
    if options.toggles[toggle::LEVELS] {
        let extent = model_extent(structure);
        for level in &structure.levels {
            let _ = text(
                &mut out,
                LAYER_LEVELS,
                3,
                [extent.min[0] - 1.0, extent.min[1], level.elevation],
                0.25,
                &match &level.name {
                    Some(name) => format!("{name} (+{:.2} m)", level.elevation),
                    None => format!("+{:.2} m", level.elevation),
                },
            );
        }
    }
    // Annotations (M21.13): dimensions as extension + dimension lines,
    // level marks and tags as texts.
    if options.toggles[toggle::ANNOTATIONS] {
        for annotation in &structure.annotations {
            match annotation.kind {
                AnnotationKind::LinearDimension => {
                    let color = section_color(&annotation.label);
                    let label = if annotation.label.is_empty() {
                        format!("{:.3}", distance(annotation.p1, annotation.p2))
                    } else {
                        annotation.label.clone()
                    };
                    let _ = line(&mut out, LAYER_DIMS, color, annotation.p1, annotation.p2);
                    let mid = [
                        annotation.p1[0].midpoint(annotation.p2[0]) + annotation.offset[0],
                        annotation.p1[1].midpoint(annotation.p2[1]) + annotation.offset[1],
                        annotation.p1[2].midpoint(annotation.p2[2]) + annotation.offset[2],
                    ];
                    let _ = text(&mut out, LAYER_DIMS, color, mid, 0.18, &label);
                }
                AnnotationKind::LevelMark => {
                    let label = if annotation.label.is_empty() {
                        format!("+{:.2} m", annotation.p1[2])
                    } else {
                        annotation.label.clone()
                    };
                    let _ = text(&mut out, LAYER_LEVELS, 3, annotation.p1, 0.2, &label);
                }
                AnnotationKind::MemberTag | AnnotationKind::NodeTag | AnnotationKind::LoadTag => {
                    let _ = text(
                        &mut out,
                        LAYER_TAGS,
                        7,
                        annotation.p1,
                        0.18,
                        &annotation.label,
                    );
                }
            }
        }
    }
    let _ = write!(out, "0\nENDSEC\n0\nEOF\n");
    let _ = project_name;
    out
}

/// Bounding box of the node cloud (empty-safe: falls back to 0..1).
fn model_extent(structure: &Structure) -> crate::geom::Aabb {
    let mut extent = crate::geom::Aabb::empty();
    for node in &structure.nodes {
        extent.include([node.x, node.y, node.z]);
    }
    if extent.is_empty() {
        extent.include([0.0; 3]);
        extent.include([1.0; 3]);
    }
    extent
}

/// Euclidean distance between two points.
fn distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    crate::geom::dist2(a, b).sqrt()
}

/// Writes one DXF `LINE` entity.
fn line(out: &mut String, layer: &str, color: u32, a: [f64; 3], b: [f64; 3]) -> std::fmt::Result {
    writeln!(out, "0\nLINE\n8\n{layer}\n62\n{color}")?;
    writeln!(out, "10\n{}\n20\n{}\n30\n{}", a[0], a[1], a[2])?;
    writeln!(out, "11\n{}\n21\n{}\n31\n{}", b[0], b[1], b[2])
}

/// Writes one DXF `TEXT` entity.
fn text(
    out: &mut String,
    layer: &str,
    color: u32,
    p: [f64; 3],
    height_m: f64,
    value: &str,
) -> std::fmt::Result {
    writeln!(out, "0\nTEXT\n8\n{layer}\n62\n{color}")?;
    writeln!(out, "10\n{}\n20\n{}\n30\n{}", p[0], p[1], p[2])?;
    writeln!(out, "40\n{height_m}\n1\n{}", value.replace('\\', "\\\\"))
}

/// Property-class helper re-exported for the match-properties palette
/// entry (kept here so the CAD command list has a single import site).
#[must_use]
pub fn match_property_classes() -> &'static [PropertyClass] {
    &[
        PropertyClass::Section,
        PropertyClass::Material,
        PropertyClass::Releases,
        PropertyClass::Roll,
        PropertyClass::BucklingFactors,
        PropertyClass::Behavior,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Annotation, Beam, GridAxis, GridKind, Node};

    fn sample() -> Structure {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.member_roles.insert(1, MemberRole::Purlin);
        s.grids.push(GridAxis {
            id: 1,
            label: "1".to_owned(),
            direction: rdm_model::GridDirection::AlongY,
            position_m: 0.0,
            kind: GridKind::Number,
        });
        s.levels.push(rdm_model::Level {
            id: 1,
            elevation: 0.0,
            name: Some("RDC".to_owned()),
        });
        s.annotations.push(Annotation {
            id: 1,
            kind: AnnotationKind::LinearDimension,
            label: String::new(),
            p1: [0.0, 0.0, 0.0],
            p2: [6.0, 0.0, 0.0],
            offset: [0.0, -0.5, 0.0],
        });
        crate::edit_ops::sync_arena(&mut s);
        s
    }

    #[test]
    fn export_contains_layers_colours_and_tags() {
        let s = sample();
        let dxf = export_dxf(&s, "Hall", &DxfExportOptions::default());
        assert!(dxf.contains("RDM-PANNES"), "role layer present");
        assert!(dxf.contains("RDM-GRILLE"));
        assert!(dxf.contains("RDM-COTES"));
        assert!(dxf.contains("B1 · IPE 200"));
        assert!(dxf.contains("RDC (+0.00 m)"));
        assert!(dxf.contains("6.000"), "measured dimension text");
        assert!(dxf.ends_with("0\nENDSEC\n0\nEOF\n"));
    }

    #[test]
    fn section_colours_are_deterministic_and_in_palette() {
        let c = section_color("IPE 200");
        assert!((1..=7).contains(&c));
        assert_eq!(c, section_color("IPE 200"));
    }

    #[test]
    fn round_trip_import_equals_the_model() {
        let s = sample();
        let dxf = export_dxf(
            &s,
            "Hall",
            &DxfExportOptions {
                toggles: [false, false, false, false, false],
            },
        );
        let segments = crate::dxf_importer::import_dxf(dxf.as_bytes()).expect("re-import");
        let topology = crate::topology_cleaner::clean_topology(&segments, 1e-6).expect("clean");
        assert_eq!(topology.beams.len(), s.beams.len());
        assert_eq!(topology.nodes.len(), s.nodes.len());
        // The member endpoints match the model (any orientation).
        let exported = (topology.beams[0].n1, topology.beams[0].n2);
        let n1 = &topology.nodes[exported.0 as usize - 1].position;
        let n2 = &topology.nodes[exported.1 as usize - 1].position;
        let model_n1 = s.node(1).expect("node");
        let model_n2 = s.node(2).expect("node");
        let close = |a: &[f64; 3], b: &[f64; 3]| {
            (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() < 1e-9
        };
        assert!(
            (close(n1, &[model_n1.x, model_n1.y, model_n1.z])
                && close(n2, &[model_n2.x, model_n2.y, model_n2.z]))
                || (close(n1, &[model_n2.x, model_n2.y, model_n2.z])
                    && close(n2, &[model_n1.x, model_n1.y, model_n1.z]))
        );
    }

    #[test]
    fn imported_entity_count_covers_every_exported_family() {
        let s = sample();
        let dxf = export_dxf(&s, "Hall", &DxfExportOptions::default());
        let segments = crate::dxf_importer::import_dxf(dxf.as_bytes()).expect("re-import");
        // 1 member + 1 grid line + 1 dimension line = 3 LINE entities;
        // TEXT entities are skipped by the importer (listed as skipped
        // in the M21.21 wizard report).
        assert_eq!(segments.len(), 3);
    }

    #[test]
    fn layer_names_follow_the_roles() {
        assert_eq!(member_layer(None), "RDM-PRINCIPAL");
        assert_eq!(member_layer(Some(&MemberRole::Bracing)), "RDM-CONTREVENT");
        assert_eq!(member_layer(Some(&MemberRole::SagRod)), "RDM-CHEVRONNEMENT");
        assert_abs_diff_eq!(f64::from(match_property_classes().len() as u32), 6.0);
    }
}
