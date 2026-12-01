//! The note document model (M20.12 + M20.29): an ordered list of enabled
//! chapters, each holding typed blocks. Every numeric table cell carries
//! a trace reference into the [`rdm_trace::Graph`]; free-text blocks are
//! excluded from traceability **by design** and carry a visible marker
//! (M20.29). The DOCX and PDF engines render the same model.

use serde::{Deserialize, Serialize};

use crate::chapters::ChapterId;
use crate::i18n::NoteLocale;
use rdm_trace::TraceId;

/// A numeric table cell bound to a trace id — the G9 contract.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TracedValue {
    /// The formatted string actually printed (locale-formatted by the
    /// builder; G9 checks the source value, not the rendering).
    pub rendered: String,
    /// The exact numeric value (SI) the cell represents.
    pub value: f64,
    /// The trace node this number resolves to (graph id).
    pub trace_id: TraceId,
    /// Unit annotation printed after the number.
    #[serde(default)]
    pub unit: String,
}

/// A hand-typed free-text cell — allowed ONLY inside blocks marked
/// [`Block::FreeText`] or chapter-level free text (M20.29).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FreeTextCell {
    /// The literal text.
    pub text: String,
}

/// One table cell: traced (the normal case) or free text (marked blocks).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cell", rename_all = "snake_case")]
pub enum Cell {
    /// A number bound to the calculation graph.
    Traced(TracedValue),
    /// A string cell inside free-text or annotation contexts.
    Text(FreeTextCell),
}

impl Cell {
    /// Builds a traced cell.
    #[must_use]
    pub fn traced(rendered: impl Into<String>, value: f64, unit: &str, trace_id: TraceId) -> Cell {
        Cell::Traced(TracedValue {
            rendered: rendered.into(),
            value,
            trace_id,
            unit: unit.to_owned(),
        })
    }

    /// Builds a free-text cell.
    #[must_use]
    pub fn text(text: impl Into<String>) -> Cell {
        Cell::Text(FreeTextCell { text: text.into() })
    }

    /// The trace id of a traced cell (None for text cells).
    #[must_use]
    pub fn trace_id(&self) -> Option<&TraceId> {
        match self {
            Cell::Traced(value) => Some(&value.trace_id),
            Cell::Text(_) => None,
        }
    }

    /// The rendered text of the cell.
    #[must_use]
    pub fn rendered(&self) -> &str {
        match self {
            Cell::Traced(value) => &value.rendered,
            Cell::Text(text) => &text.text,
        }
    }
}

/// An embedded figure (diagram, deformed shape, 3D view, zone map).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Figure {
    /// PNG bytes (print resolution).
    pub png: Vec<u8>,
    /// Caption printed under the figure.
    pub caption: String,
    /// Accessibility alt text (asserted non-empty by M20.19 golden).
    pub alt_text: String,
    /// Print width in mm (A4 text width ≈ 170).
    pub width_mm: f64,
}

/// One content block of a chapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "block", rename_all = "snake_case")]
pub enum Block {
    /// A body paragraph (plain text).
    Paragraph {
        /// The paragraph text.
        text: String,
    },
    /// A numbered heading inside the chapter (level 2).
    Heading {
        /// The heading text.
        text: String,
    },
    /// A formula block: the shared AST (MathML/OMML/text) + substituted
    /// numbers line.
    Formula {
        /// The shared AST (M20.11).
        ast: rdm_trace::Math,
        /// Substituted numbers line (locale-formatted).
        substituted: String,
        /// The trace id of the formula node (Why? link).
        trace_id: Option<TraceId>,
    },
    /// A data table. Caption + header + rows; every numeric cell carries
    /// a trace reference (G9).
    Table {
        /// Table caption.
        caption: String,
        /// Header row (labels).
        header: Vec<String>,
        /// Body rows.
        rows: Vec<Vec<Cell>>,
        /// Repeat the header row on page breaks (M20.18).
        #[serde(default)]
        repeat_header: bool,
    },
    /// An embedded figure with alt text (M20.19).
    Figure {
        /// The figure payload.
        figure: Figure,
    },
    /// M20.29 — a user free-text block: persisted, EXCLUDED from
    /// traceability by design, printed with a visible marker
    /// (« Texte libre — hors traçabilité »).
    FreeText {
        /// The user text.
        text: String,
    },
}

impl Block {
    /// Every trace id the block references.
    #[must_use]
    pub fn trace_ids(&self) -> Vec<&TraceId> {
        match self {
            Block::Table { rows, .. } => rows.iter().flatten().filter_map(Cell::trace_id).collect(),
            Block::Formula { trace_id, .. } => trace_id.iter().collect(),
            Block::Paragraph { .. }
            | Block::Heading { .. }
            | Block::Figure { .. }
            | Block::FreeText { .. } => Vec::new(),
        }
    }
}

/// One chapter content: the id + its blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChapterContent {
    /// The chapter.
    pub id: ChapterId,
    /// Ordered blocks.
    pub blocks: Vec<Block>,
}

impl ChapterContent {
    /// Whether the chapter would print nothing (empty chapters are never
    /// printed — M20.12).
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }
}

/// The complete note document, locale + layout + cartouche included.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoteDocument {
    /// Note locale (FR default).
    pub locale: NoteLocale,
    /// Cartouche fields (already pre-filled from the firm profile).
    pub cartouche: crate::cartouche::Cartouche,
    /// Enabled chapters with content, in print order.
    pub chapters: Vec<ChapterContent>,
    /// SHA-256 model fingerprint (frozen).
    pub model_hash: String,
    /// ReproStamp compact rendering (solver version + pack hashes).
    pub repro_stamp: String,
    /// Normative packs listed in the standards chapter (pack, version,
    /// draft flag) — M20.22.
    pub packs: Vec<PackListing>,
    /// Indice of this revision.
    pub indice: String,
    /// The « tableau des évolutions » rows (empty for indice A).
    #[serde(default)]
    pub evolutions: Vec<crate::revisions::Evolution>,
}

/// M20.22 — one standards-pack row of the normative chapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PackListing {
    /// Pack id (`EN 1993-1-1`).
    pub pack: String,
    /// Version / edition.
    pub version: String,
    /// Draft flag (highlighted in the chapter).
    pub draft: bool,
    /// Content hash when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every numeric cell carries a trace id; free text carries none.
    #[test]
    fn cells_carry_trace_ids() {
        let traced = Cell::traced("12,5", 12.5, "kN", "abc".to_owned());
        assert_eq!(traced.trace_id(), Some(&"abc".to_owned()));
        let text = Cell::text("Appui linéaire");
        assert!(text.trace_id().is_none());
    }

    /// M20.29: free-text blocks are distinguishable from traced content.
    #[test]
    fn free_text_blocks_are_marked() {
        let block = Block::FreeText {
            text: "Observations du vérificateur : poutre B2 à revoir.".to_owned(),
        };
        assert!(
            block.trace_ids().is_empty(),
            "free text is outside the graph by design"
        );
        let traced_block = Block::Table {
            caption: "Réactions ELU".to_owned(),
            header: vec!["Appui".to_owned(), "Rz (kN)".to_owned()],
            rows: vec![vec![
                Cell::text("N1"),
                Cell::traced("42,0", 42.0e3, "kN", "t1".to_owned()),
            ]],
            repeat_header: true,
        };
        assert_eq!(traced_block.trace_ids(), vec![&"t1".to_owned()]);
    }

    /// The document model round-trips (persisted with revisions).
    #[test]
    fn document_serde_round_trip() {
        let doc = NoteDocument {
            locale: NoteLocale::Fr,
            cartouche: crate::cartouche::Cartouche::default(),
            chapters: vec![ChapterContent {
                id: ChapterId::Conclusions,
                blocks: vec![Block::Paragraph {
                    text: "Taux de travail maximal 0,87 ≤ 1,00.".to_owned(),
                }],
            }],
            model_hash: "abc".to_owned(),
            repro_stamp: "v3.1.0|abc".to_owned(),
            packs: vec![PackListing {
                pack: "EN 1993-1-1".to_owned(),
                version: "2005".to_owned(),
                draft: false,
                hash: None,
            }],
            indice: "A".to_owned(),
            evolutions: Vec::new(),
        };
        let json = serde_json::to_string(&doc).expect("doc serializes");
        let back: NoteDocument = serde_json::from_str(&json).expect("doc deserializes");
        assert_eq!(doc, back);
    }
}
