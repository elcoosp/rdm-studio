//! M21.13 — dimensions, level marks and tags, exported to DXF (via
//! [`crate::dxf_export`]) and to the PDF pipeline (an annotation
//! schedule annex rendered by `rdm-note`'s PDF/A engine).

use rdm_model::{Annotation, AnnotationKind, Structure};

/// Annotation editing errors.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum AnnotationError {
    /// The annotation id does not exist.
    #[error("unknown annotation {id}")]
    UnknownAnnotation {
        /// Missing annotation id.
        id: u32,
    },
    /// A linear dimension needs two distinct points.
    #[error("a linear dimension needs two distinct points")]
    DegenerateDimension,
}

/// Adds a linear dimension between two points with the measured length
/// as its label (metres, 3 decimals).
///
/// # Errors
///
/// Returns [`AnnotationError::DegenerateDimension`] when the two anchor
/// points coincide.
pub fn add_linear_dimension(
    structure: &mut Structure,
    p1: [f64; 3],
    p2: [f64; 3],
    offset: [f64; 3],
) -> Result<u32, AnnotationError> {
    if crate::geom::dist2(p1, p2) < 1e-18 {
        return Err(AnnotationError::DegenerateDimension);
    }
    let id = next_annotation_id(structure);
    structure.annotations.push(Annotation {
        id,
        kind: AnnotationKind::LinearDimension,
        label: format!("{:.3}", crate::geom::dist2(p1, p2).sqrt()),
        p1,
        p2,
        offset,
    });
    Ok(id)
}

/// Adds a level (elevation) mark at `p` labelled from the elevation.
#[must_use]
pub fn add_level_mark(structure: &mut Structure, p: [f64; 3]) -> u32 {
    let id = next_annotation_id(structure);
    structure.annotations.push(Annotation {
        id,
        kind: AnnotationKind::LevelMark,
        label: format!("+{:.2} m", p[2]),
        p1: p,
        p2: p,
        offset: [0.0; 3],
    });
    id
}

/// Adds a member tag (`B12 · IPE 200`) anchored at the member midpoint.
///
/// # Errors
///
/// Returns [`AnnotationError::UnknownAnnotation`] — reuses the error
/// enum for the unknown-member case (message names the member).
pub fn add_member_tag(structure: &mut Structure, member_id: u32) -> Result<u32, AnnotationError> {
    let beam = structure
        .beam(member_id)
        .map_err(|_| AnnotationError::UnknownAnnotation { id: member_id })?
        .clone();
    let (Ok(n1), Ok(n2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
        return Err(AnnotationError::UnknownAnnotation { id: member_id });
    };
    let id = next_annotation_id(structure);
    structure.annotations.push(Annotation {
        id,
        kind: AnnotationKind::MemberTag,
        label: format!("B{} · {}", beam.id, beam.section_id),
        p1: [
            n1.x.midpoint(n2.x),
            n1.y.midpoint(n2.y),
            n1.z.midpoint(n2.z),
        ],
        p2: [
            n1.x.midpoint(n2.x),
            n1.y.midpoint(n2.y),
            n1.z.midpoint(n2.z),
        ],
        offset: [0.0; 3],
    });
    Ok(id)
}

/// Adds a load tag with a free label (`-12.5 kN · G`).
#[must_use]
pub fn add_load_tag(structure: &mut Structure, p: [f64; 3], label: &str) -> u32 {
    let id = next_annotation_id(structure);
    structure.annotations.push(Annotation {
        id,
        kind: AnnotationKind::LoadTag,
        label: label.to_owned(),
        p1: p,
        p2: p,
        offset: [0.0; 3],
    });
    id
}

/// Deletes an annotation.
///
/// # Errors
///
/// Returns [`AnnotationError::UnknownAnnotation`] for missing ids.
pub fn delete_annotation(
    structure: &mut Structure,
    annotation_id: u32,
) -> Result<(), AnnotationError> {
    let before = structure.annotations.len();
    structure.annotations.retain(|a| a.id != annotation_id);
    if structure.annotations.len() == before {
        return Err(AnnotationError::UnknownAnnotation { id: annotation_id });
    }
    Ok(())
}

/// Next dense annotation id.
fn next_annotation_id(structure: &Structure) -> u32 {
    structure
        .annotations
        .iter()
        .map(|a| a.id)
        .max()
        .unwrap_or(0)
        .saturating_add(1)
}

/// One schedule row of the annotation sheet (PDF annex + DXF table).
#[derive(Debug, Clone, PartialEq)]
pub struct AnnotationRow {
    /// Annotation id.
    pub id: u32,
    /// Kind wire code (`DIM`, `NIV`, `ETQ`).
    pub kind: &'static str,
    /// Label text.
    pub label: String,
    /// Anchor `x` (m).
    pub x: f64,
    /// Anchor `y` (m).
    pub y: f64,
    /// Anchor `z` (m).
    pub z: f64,
}

/// Builds the schedule rows of every annotation, ordered by id.
#[must_use]
pub fn annotation_schedule(structure: &Structure) -> Vec<AnnotationRow> {
    structure
        .annotations
        .iter()
        .map(|a| AnnotationRow {
            id: a.id,
            kind: match a.kind {
                AnnotationKind::LinearDimension => "DIM",
                AnnotationKind::LevelMark => "NIV",
                AnnotationKind::MemberTag | AnnotationKind::NodeTag | AnnotationKind::LoadTag => {
                    "ETQ"
                }
            },
            label: a.label.clone(),
            x: a.p1[0],
            y: a.p1[1],
            z: a.p1[2],
        })
        .collect()
}

/// Renders the annotation schedule as a PDF annex (`rdm-note` PDF/A
/// engine, A4 portrait, French locale — the schedule rides the note
/// pipeline so the visa / model-hash machinery applies unchanged).
///
/// # Errors
///
/// Propagates the underlying [`rdm_note::NoteError`].
pub fn annotation_sheet_pdf(
    structure: &Structure,
    project_name: &str,
    model_hash: &str,
) -> Result<Vec<u8>, rdm_note::NoteError> {
    use rdm_note::chapters::ChapterId;
    use rdm_note::i18n::NoteLocale;
    use rdm_note::model::{Block, Cell, ChapterContent, NoteDocument};

    let rows = annotation_schedule(structure);
    let table = Block::Table {
        caption: "Cotes et annotations du modèle".to_owned(),
        header: vec![
            "Id".to_owned(),
            "Type".to_owned(),
            "Libellé".to_owned(),
            "X (m)".to_owned(),
            "Y (m)".to_owned(),
            "Z (m)".to_owned(),
        ],
        rows: rows
            .iter()
            .map(|r| {
                vec![
                    Cell::text(r.id.to_string()),
                    Cell::text(r.kind),
                    Cell::text(r.label.clone()),
                    Cell::text(format!("{:.3}", r.x)),
                    Cell::text(format!("{:.3}", r.y)),
                    Cell::text(format!("{:.3}", r.z)),
                ]
            })
            .collect(),
        repeat_header: true,
    };
    let document = NoteDocument {
        locale: NoteLocale::Fr,
        cartouche: rdm_note::cartouche::Cartouche {
            projet: project_name.to_owned(),
            ..rdm_note::cartouche::Cartouche::default()
        },
        chapters: vec![ChapterContent {
            id: ChapterId::AnnexeTrace,
            blocks: vec![
                Block::Paragraph {
                    text: format!(
                        "Feuille de cotes générée par {} : {} annotation(s).",
                        rdm_model::brand::BRAND_NAME,
                        rows.len()
                    ),
                },
                table,
            ],
        }],
        model_hash: model_hash.to_owned(),
        repro_stamp: format!("{} — feuille de cotes", rdm_model::brand::BRAND_NAME),
        packs: Vec::new(),
        indice: "A".to_owned(),
        evolutions: Vec::new(),
    };
    rdm_note::pdf::render_pdf(&document)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{Beam, Node};

    fn beam_model() -> Structure {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s
    }

    #[test]
    fn dimensions_carry_the_measured_label() {
        let mut s = beam_model();
        let id = add_linear_dimension(&mut s, [0.0, 0.0, 0.0], [6.0, 0.0, 0.0], [0.0, -0.5, 0.0])
            .expect("dimension");
        let annotation = s
            .annotations
            .iter()
            .find(|a| a.id == id)
            .expect("annotation");
        assert_eq!(annotation.label, "6.000");
        assert!(matches!(annotation.kind, AnnotationKind::LinearDimension));
        assert!(add_linear_dimension(&mut s, [1.0; 3], [1.0; 3], [0.0; 3]).is_err());
    }

    #[test]
    fn level_marks_and_member_tags_autolabel() {
        let mut s = beam_model();
        let mark = add_level_mark(&mut s, [3.0, 0.0, 4.5]);
        let tag = add_member_tag(&mut s, 1).expect("tag");
        assert_eq!(s.annotations.len(), 2);
        let mark_label = s
            .annotations
            .iter()
            .find(|a| a.id == mark)
            .expect("mark")
            .label
            .clone();
        assert_eq!(mark_label, "+4.50 m");
        let tag_id = tag;
        let tag_label = s
            .annotations
            .iter()
            .find(|a| a.id == tag_id)
            .expect("tag")
            .label
            .clone();
        assert_eq!(tag_label, "B1 · IPE 200");
        assert!(add_member_tag(&mut s, 99).is_err());
        delete_annotation(&mut s, tag_id).expect("delete");
        assert!(matches!(
            delete_annotation(&mut s, tag_id),
            Err(AnnotationError::UnknownAnnotation { .. })
        ));
    }

    #[test]
    fn schedule_lists_every_annotation_with_coordinates() {
        let mut s = beam_model();
        let mark = add_level_mark(&mut s, [3.0, 0.0, 4.5]);
        let tag = add_load_tag(&mut s, [1.0, 0.0, 0.0], "-12.5 kN · G");
        let _ = (mark, tag);
        let rows = annotation_schedule(&s);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].kind, "NIV");
        assert_abs_diff_eq!(rows[0].z, 4.5, epsilon = 1e-12);
        assert_eq!(rows[1].kind, "ETQ");
    }

    #[test]
    fn pdf_sheet_renders_with_magic_bytes_and_hash() {
        let mut s = beam_model();
        add_linear_dimension(&mut s, [0.0, 0.0, 0.0], [6.0, 0.0, 0.0], [0.0, -0.5, 0.0])
            .expect("dimension");
        let mark = add_level_mark(&mut s, [3.0, 0.0, 4.5]);
        let _ = mark;
        let pdf = annotation_sheet_pdf(&s, "Hall 24 m", "abc123").expect("pdf");
        assert!(pdf.len() > 500);
        assert!(pdf.starts_with(b"%PDF-"));
        // The schedule content lands in the PDF text stream.
        let text = String::from_utf8_lossy(&pdf);
        assert!(text.contains("abc123"), "model hash present");
    }
}
