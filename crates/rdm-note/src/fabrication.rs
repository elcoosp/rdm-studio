//! M22.33 — fabrication information chapter block.
//!
//! Records the project's execution class (NF EN 1090-2 `EXC1..EXC4`) and
//! corrosivity class (ISO 12944-5 `C1..CX`) as a descriptive chapter block of
//! the note de calcul, with the zinc first-maintenance thickness bound to the
//! calculation graph (G9). The crate is pure: it consumes a [`FabricationPack`]
//! DTO (mirroring `crates/rdm-eurocode/data/fabrication_classes.json`, filled
//! by `rdm-api`) and never touches the solver.

use serde::{Deserialize, Serialize};

use crate::chapters::ChapterId;
use crate::i18n::NoteLocale;
use crate::model::{Block, Cell, ChapterContent};
use rdm_trace::TraceId;

/// One EXC class row of the fabrication pack (NF EN 1090-2, Tableau B.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExcClassRow {
    /// Class designation (`EXC1`..`EXC4`).
    pub class: String,
    /// Normative description.
    pub description: String,
    /// Reliability class (`RC1`..`RC3`).
    pub reliability_class: String,
}

/// One corrosivity class row (ISO 12944-5).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CorrosionClassRow {
    /// Class designation (`C1`..`CX`).
    pub class: String,
    /// Normative description.
    pub description: String,
    /// Zinc thickness for the first maintenance (µm).
    pub zinc_first_maintenance_um: f64,
}

/// Fabrication data pack DTO (mirrors
/// `crates/rdm-eurocode/data/fabrication_classes.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabricationPack {
    /// Source of the pack (standard + clause + edition + annex).
    pub source_pack: String,
    /// Reviewer status (draft until a human signs it).
    pub reviewer: String,
    /// Review date.
    pub reviewed_on: String,
    /// Draft mode flag (ROADMAP §5).
    pub draft_mode: bool,
    /// EXC class rows.
    pub exc_classes: Vec<ExcClassRow>,
    /// Corrosivity class rows.
    pub corrosion_classes: Vec<CorrosionClassRow>,
}

impl FabricationPack {
    /// Looks up an EXC class row by designation.
    #[must_use]
    pub fn exc(&self, class: &str) -> Option<&ExcClassRow> {
        self.exc_classes.iter().find(|row| row.class == class)
    }

    /// Looks up a corrosivity class row by designation.
    #[must_use]
    pub fn corrosion(&self, class: &str) -> Option<&CorrosionClassRow> {
        self.corrosion_classes.iter().find(|row| row.class == class)
    }
}

/// The project's fabrication choices (filled by the engineer).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FabricationSpec {
    /// Chosen execution class (`EXC1`..`EXC4`).
    pub exc_class: String,
    /// Chosen corrosivity class (`C1`..`CX`).
    pub corrosion_class: String,
}

/// Builds the fabrication chapter block: a heading, a table listing the
/// chosen EXC class, corrosivity class and the zinc first-maintenance
/// thickness (traced into the graph), and a draft marker when the pack is
/// unsigned. The block is attached to the « Description de l'ouvrage »
/// chapter (fabrication requirements are part of the works description).
///
/// `zinc_trace_id` is the graph node id returned by the trace builder for
/// the zinc input datum (G9 contract: the cell resolves to a real node).
///
/// # Errors
///
/// Returns [`crate::NoteError::InvalidReference`] when the spec names a
/// class absent from the pack (no silent fallback).
pub fn fabrication_chapter(
    spec: &FabricationSpec,
    pack: &FabricationPack,
    locale: NoteLocale,
    zinc_trace_id: &TraceId,
) -> Result<ChapterContent, crate::NoteError> {
    let exc = pack.exc(&spec.exc_class).ok_or_else(|| {
        crate::NoteError::InvalidReference(format!(
            "EXC class « {} » absent from the fabrication pack",
            spec.exc_class
        ))
    })?;
    let corrosion = pack.corrosion(&spec.corrosion_class).ok_or_else(|| {
        crate::NoteError::InvalidReference(format!(
            "corrosivity class « {} » absent from the fabrication pack",
            spec.corrosion_class
        ))
    })?;
    let heading = match locale {
        NoteLocale::Fr => "Exigences de fabrication (NF EN 1090-2 / ISO 12944-5)",
        NoteLocale::En => "Fabrication requirements (NF EN 1090-2 / ISO 12944-5)",
    };
    let caption = match locale {
        NoteLocale::Fr => "Classes d'exécution et de corrosivité",
        NoteLocale::En => "Execution and corrosivity classes",
    };
    let item_label = match locale {
        NoteLocale::Fr | NoteLocale::En => "Item",
    };
    let value_label = match locale {
        NoteLocale::Fr => "Valeur",
        NoteLocale::En => "Value",
    };
    let source_label = match locale {
        NoteLocale::Fr => "Référence",
        NoteLocale::En => "Reference",
    };
    let exc_item = match locale {
        NoteLocale::Fr => "Classe d'exécution",
        NoteLocale::En => "Execution class",
    };
    let corrosion_item = match locale {
        NoteLocale::Fr => "Classe de corrosivité",
        NoteLocale::En => "Corrosivity class",
    };
    let zinc_item = match locale {
        NoteLocale::Fr => "Zinc — 1er entretien",
        NoteLocale::En => "Zinc — first maintenance",
    };
    let exc_ref = "NF EN 1090-2 Tableau B.1";
    let corrosion_ref = "ISO 12944-5";
    let zinc_rendered = format_zinc(corrosion.zinc_first_maintenance_um, locale);
    let mut blocks = vec![
        Block::Heading {
            text: heading.to_owned(),
        },
        Block::Table {
            caption: caption.to_owned(),
            header: vec![
                item_label.to_owned(),
                value_label.to_owned(),
                source_label.to_owned(),
            ],
            rows: vec![
                vec![
                    Cell::text(exc_item),
                    Cell::text(format!("{} — {}", exc.class, exc.description)),
                    Cell::text(exc_ref),
                ],
                vec![
                    Cell::text(corrosion_item),
                    Cell::text(format!("{} — {}", corrosion.class, corrosion.description)),
                    Cell::text(corrosion_ref),
                ],
                vec![
                    Cell::text(zinc_item),
                    Cell::traced(
                        zinc_rendered,
                        corrosion.zinc_first_maintenance_um,
                        "µm",
                        zinc_trace_id.clone(),
                    ),
                    Cell::text(corrosion_ref),
                ],
            ],
            repeat_header: false,
        },
    ];
    if pack.draft_mode {
        let draft_text = match locale {
            NoteLocale::Fr => {
                "Pack fabrication brouillon — à signer par un ingénieur avant production."
            }
            NoteLocale::En => {
                "Fabrication pack is a draft — to be signed by an engineer before production."
            }
        };
        blocks.push(Block::Paragraph {
            text: draft_text.to_owned(),
        });
    }
    Ok(ChapterContent {
        id: ChapterId::DescriptionOuvrage,
        blocks,
    })
}

/// Locale-formats the zinc thickness (« 200 µm » FR / « 200 µm » EN).
fn format_zinc(value_um: f64, _locale: NoteLocale) -> String {
    // Integer µm — no decimal comma needed for a whole-micron table value.
    format!("{} µm", value_um.round() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::NoteLocale;
    use rdm_trace::{GraphBuilder, GraphMeta, SourceRef};

    fn pack() -> FabricationPack {
        FabricationPack {
            source_pack: "NF EN 1090-2:2018 + ISO 12944-5".to_owned(),
            reviewer: "PROVISOIRE".to_owned(),
            reviewed_on: "2026-12-01".to_owned(),
            draft_mode: true,
            exc_classes: vec![
                ExcClassRow {
                    class: "EXC2".to_owned(),
                    description: "Bâtiments courants".to_owned(),
                    reliability_class: "RC2".to_owned(),
                },
                ExcClassRow {
                    class: "EXC3".to_owned(),
                    description: "Conséquences élevées".to_owned(),
                    reliability_class: "RC2/RC3".to_owned(),
                },
            ],
            corrosion_classes: vec![CorrosionClassRow {
                class: "C3".to_owned(),
                description: "corrosivité moyenne".to_owned(),
                zinc_first_maintenance_um: 200.0,
            }],
        }
    }

    fn graph_with_zinc(zinc_um: f64) -> (rdm_trace::Graph, TraceId) {
        let mut builder = GraphBuilder::new(GraphMeta {
            model_hash: "m9".to_owned(),
            stamp: "v3.3.0|m9".to_owned(),
        });
        let zinc_id = builder.input(
            "fabrication/zinc_first_maintenance_um",
            "Zinc — 1er entretien",
            zinc_um,
            "µm",
            SourceRef::stable("ISO 12944-5", "2018"),
        );
        (builder.build(), zinc_id)
    }

    #[test]
    fn builds_the_fabrication_block_with_a_traced_zinc_cell() {
        let (graph, zinc_id) = graph_with_zinc(200.0);
        let chapter = fabrication_chapter(
            &FabricationSpec {
                exc_class: "EXC2".to_owned(),
                corrosion_class: "C3".to_owned(),
            },
            &pack(),
            NoteLocale::Fr,
            &zinc_id,
        )
        .expect("chapter");
        assert_eq!(chapter.id, ChapterId::DescriptionOuvrage);
        assert!(chapter.blocks.len() >= 2);
        // The zinc cell is traced and carries the pack value.
        let table = chapter
            .blocks
            .iter()
            .find_map(|b| match b {
                Block::Table { rows, .. } => Some(rows),
                _ => None,
            })
            .expect("table");
        let zinc_cell = &table[2][1];
        match zinc_cell {
            Cell::Traced(value) => {
                assert_eq!(value.trace_id, zinc_id);
                assert_abs_diff_eq!(value.value, 200.0, epsilon = 1e-9);
                assert!(graph.get(&value.trace_id).is_some());
            }
            Cell::Text(_) => panic!("the zinc value must be traced, not free text"),
        }
    }

    #[test]
    fn g9_audit_passes_when_the_zinc_trace_resolves() {
        let (graph, zinc_id) = graph_with_zinc(200.0);
        let chapter = fabrication_chapter(
            &FabricationSpec {
                exc_class: "EXC2".to_owned(),
                corrosion_class: "C3".to_owned(),
            },
            &pack(),
            NoteLocale::Fr,
            &zinc_id,
        )
        .expect("chapter");
        let doc = crate::model::NoteDocument {
            locale: NoteLocale::Fr,
            cartouche: crate::cartouche::Cartouche::default(),
            chapters: vec![chapter],
            model_hash: "m9".to_owned(),
            repro_stamp: "v3.3.0|m9".to_owned(),
            packs: Vec::new(),
            indice: "A".to_owned(),
            evolutions: Vec::new(),
        };
        assert_eq!(crate::g9::audit_note(&doc, &graph).len(), 0);
    }

    #[test]
    fn unknown_class_is_refused_never_silent() {
        let (_, zinc_id) = graph_with_zinc(200.0);
        let err = fabrication_chapter(
            &FabricationSpec {
                exc_class: "EXC9".to_owned(),
                corrosion_class: "C3".to_owned(),
            },
            &pack(),
            NoteLocale::Fr,
            &zinc_id,
        )
        .expect_err("refused");
        assert!(matches!(err, crate::NoteError::InvalidReference(_)));
        assert!(err.to_string().contains("EXC9"));
    }

    #[test]
    fn en_locale_mirrors_the_fr_block() {
        let (_, zinc_id) = graph_with_zinc(200.0);
        let fr = fabrication_chapter(
            &FabricationSpec {
                exc_class: "EXC2".to_owned(),
                corrosion_class: "C3".to_owned(),
            },
            &pack(),
            NoteLocale::Fr,
            &zinc_id,
        )
        .expect("fr");
        let en = fabrication_chapter(
            &FabricationSpec {
                exc_class: "EXC2".to_owned(),
                corrosion_class: "C3".to_owned(),
            },
            &pack(),
            NoteLocale::En,
            &zinc_id,
        )
        .expect("en");
        let fr_heading = fr.blocks.first();
        let en_heading = en.blocks.first();
        assert!(
            matches!(fr_heading, Some(Block::Heading { text }) if text.contains("fabrication"))
        );
        assert!(
            matches!(en_heading, Some(Block::Heading { text }) if text.contains("Fabrication"))
        );
    }

    use approx::assert_abs_diff_eq;
}
