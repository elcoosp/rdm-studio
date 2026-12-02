//! M20.09 — the G9 traceability audit. The harness walks every table of
//! the rendered note and asserts each numeric cell resolves to a valid
//! trace id in the calculation graph. A hand-typed number in a non-free
//! context is a G9 violation (the negative test pins the failure).

use rdm_trace::Graph;

use crate::model::{Block, Cell, NoteDocument};

/// One G9 violation with its location.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct G9Violation {
    /// Chapter id the violation sits in (snake_case).
    pub chapter: String,
    /// Block index inside the chapter.
    pub block_index: usize,
    /// Row / column inside the table (when applicable).
    pub row: Option<usize>,
    pub column: Option<usize>,
    /// What went wrong.
    pub reason: String,
}

impl G9Violation {
    /// Renders the violation as an audit line.
    #[must_use]
    pub fn describe(&self) -> String {
        match (self.row, self.column) {
            (Some(row), Some(column)) => format!(
                "G9: {}[block {}/table r{}c{}] — {}",
                self.chapter, self.block_index, row, column, self.reason
            ),
            _ => format!(
                "G9: {}[block {}] — {}",
                self.chapter, self.block_index, self.reason
            ),
        }
    }
}

/// Audits a note document against the graph: every traced cell must
/// resolve to a node of the graph; free-text blocks are ignored ONLY
/// because they are marked [`Block::FreeText`] (M20.29); a string cell
/// inside a regular table that *looks numeric* is a violation (a
/// hand-typed number must ride a trace id).
///
/// An empty violation list means the note is fully traceable (G9 green).
#[must_use]
pub fn audit_note(document: &NoteDocument, graph: &Graph) -> Vec<G9Violation> {
    let mut violations = Vec::new();
    for chapter in &document.chapters {
        for (block_index, block) in chapter.blocks.iter().enumerate() {
            match block {
                Block::Table { rows, .. } => {
                    for (row_index, row) in rows.iter().enumerate() {
                        for (column_index, cell) in row.iter().enumerate() {
                            match cell {
                                Cell::Traced(value) => {
                                    let Some(node) = graph.get(&value.trace_id) else {
                                        violations.push(G9Violation {
                                            chapter: format!("{:?}", chapter.id),
                                            block_index,
                                            row: Some(row_index),
                                            column: Some(column_index),
                                            reason: format!(
                                                "trace id {} absent from the graph",
                                                value.trace_id
                                            ),
                                        });
                                        continue;
                                    };
                                    // The traced number must agree with the
                                    // graph node it claims to resolve to — a
                                    // hand-edited value is a G9 violation.
                                    let check_mismatch = match node {
                                        rdm_trace::Node::Check {
                                            eta, limit, unit, ..
                                        } => {
                                            let ok =
                                                values_agree(value.value, &value.unit, *eta, unit)
                                                    || values_agree(
                                                        value.value,
                                                        &value.unit,
                                                        *limit,
                                                        unit,
                                                    );
                                            if ok { None } else { Some((*eta, unit.clone())) }
                                        }
                                        _ => match node_numeric(node) {
                                            Some((nv, nu))
                                                if !values_agree(
                                                    value.value,
                                                    &value.unit,
                                                    nv,
                                                    &nu,
                                                ) =>
                                            {
                                                Some((nv, nu))
                                            }
                                            _ => None,
                                        },
                                    };
                                    if let Some((node_value, node_unit)) = check_mismatch {
                                        violations.push(G9Violation {
                                            chapter: format!("{:?}", chapter.id),
                                            block_index,
                                            row: Some(row_index),
                                            column: Some(column_index),
                                            reason: format!(
                                                "traced value {} {} disagrees with graph node {} {}",
                                                value.value, value.unit, node_value, node_unit
                                            ),
                                        });
                                    }
                                }
                                Cell::Text(text) => {
                                    if looks_numeric(&text.text) {
                                        violations.push(G9Violation {
                                            chapter: format!("{:?}", chapter.id),
                                            block_index,
                                            row: Some(row_index),
                                            column: Some(column_index),
                                            reason: format!(
                                                "hand-typed number \"{}\" without a trace id",
                                                text.text
                                            ),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                Block::Formula { trace_id, .. } => {
                    if let Some(id) = trace_id
                        && graph.get(id).is_none()
                    {
                        violations.push(G9Violation {
                            chapter: format!("{:?}", chapter.id),
                            block_index,
                            row: None,
                            column: None,
                            reason: format!("formula trace id {id} absent from the graph"),
                        });
                    }
                }
                // M20.29: free-text blocks are excluded from traceability
                // by design — no audit, the marker prints in the engines.
                Block::FreeText { .. } | Block::Heading { .. } | Block::Figure { .. } => {}
                Block::Paragraph { text } => {
                    // Paragraphs must not smuggle raw numbers either: a
                    // numeric-only paragraph body is a violation.
                    if looks_numeric(text) {
                        violations.push(G9Violation {
                            chapter: format!("{:?}", chapter.id),
                            block_index,
                            row: None,
                            column: None,
                            reason: "numeric-only paragraph outside the graph".to_owned(),
                        });
                    }
                }
            }
        }
    }
    violations
}

/// The numeric `(value, unit)` a graph node carries, when it has one.
/// `Formula` / `Clause` nodes carry no number to compare against.
fn node_numeric(node: &rdm_trace::Node) -> Option<(f64, String)> {
    use rdm_trace::Node;
    match node {
        // `Input` and `Value` both carry the same `(value, unit)` pair — one
        // is a user-entered leaf, the other a computed leaf; the numeric
        // extraction is identical, so the arms are merged (clippy::match_same_arms).
        Node::Input { value, unit, .. } | Node::Value { value, unit, .. } => {
            Some((*value, unit.clone()))
        }
        Node::Check { eta, unit, .. } => Some((*eta, unit.clone())),
        Node::Formula { .. } | Node::Clause { .. } => None,
    }
}

/// Relative closeness within `tol` (absolute floor of 1.0 so sub-unit
/// utilizations keep a sane tolerance). Non-finite operands never fail.
fn relative_close(a: f64, b: f64, tol: f64) -> bool {
    if !a.is_finite() || !b.is_finite() {
        return true;
    }
    let diff = (a - b).abs();
    let scale = a.abs().max(b.abs()).max(1.0);
    diff <= tol * scale
}

/// Whether a traced cell value agrees with its graph node, allowing for a
/// display-unit scale (`1e3` / `1e6` / `1e-3`) when the units differ.
fn values_agree(cell_value: f64, cell_unit: &str, node_value: f64, node_unit: &str) -> bool {
    if !cell_value.is_finite() || !node_value.is_finite() {
        return true;
    }
    if relative_close(cell_value, node_value, 1e-2) {
        return true;
    }
    if cell_unit != node_unit {
        for scale in [1e3_f64, 1e6, 1e-3] {
            if relative_close(cell_value * scale, node_value, 1e-2)
                || relative_close(cell_value, node_value * scale, 1e-2)
            {
                return true;
            }
        }
    }
    false
}

/// Detects numeric-only strings (« 12,5 », « 0.87 » — numbers belong to
/// the graph, never to free text).
fn looks_numeric(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    let normalized = trimmed.replace(['\u{202f}', ' '], "");
    let core = normalized
        .trim_start_matches(['-', '+'])
        .trim_end_matches(|c: char| c.is_alphabetic() || c == '%' || c == '·')
        .replace(',', ".");
    if core.is_empty() {
        return false;
    }
    core.parse::<f64>().is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chapters::ChapterId;
    use crate::i18n::NoteLocale;
    use crate::model::{ChapterContent, NoteDocument, PackListing};
    use rdm_trace::{GraphBuilder, GraphMeta, SourceRef};

    fn meta() -> GraphMeta {
        GraphMeta {
            model_hash: "m9".to_owned(),
            stamp: "v3.1.0|m9".to_owned(),
        }
    }

    fn graph_with_cell_value() -> Graph {
        let mut builder = GraphBuilder::new(meta());
        let input = builder.input(
            "inputs/N1/rz",
            "Réaction N1",
            42.0e3,
            "N",
            SourceRef::stable("model", "v3"),
        );
        let value = builder.value("results/N1/rz", "Rz N1", 42.0e3, "N", None);
        let clause = builder.clause(
            "model §résultats",
            "Réactions",
            SourceRef::stable("model", "v3"),
        );
        let formula = builder.formula(
            "results/N1/rz-f",
            "R = ΣP",
            None,
            "42,0",
            value,
            vec![input],
            Some(clause.clone()),
        );
        builder.check_root(
            "results/N1/rz",
            "Réaction",
            42.0e3,
            1.0e9,
            "N",
            formula,
            clause,
        );
        builder.build()
    }

    fn document_with(chapter_blocks: Vec<Block>) -> NoteDocument {
        NoteDocument {
            locale: NoteLocale::Fr,
            cartouche: crate::cartouche::Cartouche::default(),
            chapters: vec![ChapterContent {
                id: ChapterId::Resultats,
                blocks: chapter_blocks,
            }],
            model_hash: "m9".to_owned(),
            repro_stamp: "v3.1.0|m9".to_owned(),
            packs: vec![PackListing {
                pack: "EN 1990".to_owned(),
                version: "2002".to_owned(),
                draft: false,
                hash: None,
            }],
            indice: "A".to_owned(),
            evolutions: Vec::new(),
        }
    }

    /// G9 green: traced cells resolve, free text with prose passes.
    #[test]
    fn traced_table_passes_the_audit() {
        let graph = graph_with_cell_value();
        let doc = document_with(vec![Block::Table {
            caption: "Réactions".to_owned(),
            header: vec!["Appui".to_owned(), "Rz (kN)".to_owned()],
            rows: vec![vec![
                Cell::text("N1"),
                Cell::traced("42,0", 42.0e3, "kN", graph.roots[0].clone()),
            ]],
            repeat_header: true,
        }]);
        assert_eq!(audit_note(&doc, &graph).len(), 0);
    }

    /// G9 red: a hand-typed number (no trace id) fails, with location.
    #[test]
    fn hand_typed_number_fails_the_audit() {
        let graph = graph_with_cell_value();
        let doc = document_with(vec![Block::Table {
            caption: "Réactions".to_owned(),
            header: vec!["Appui".to_owned(), "Rz (kN)".to_owned()],
            rows: vec![vec![Cell::text("N1"), Cell::text("42,0")]],
            repeat_header: true,
        }]);
        let violations = audit_note(&doc, &graph);
        assert_eq!(violations.len(), 1);
        assert!(violations[0].describe().contains("hand-typed number"));
        assert!(violations[0].describe().contains("r0c1"));
    }

    /// G9 red: a trace id absent from the graph fails.
    #[test]
    fn unmapped_trace_id_fails_the_audit() {
        let graph = graph_with_cell_value();
        let doc = document_with(vec![Block::Table {
            caption: "Réactions".to_owned(),
            header: vec!["Rz (kN)".to_owned()],
            rows: vec![vec![Cell::traced(
                "42,0",
                42.0e3,
                "kN",
                "missing-id".to_owned(),
            )]],
            repeat_header: true,
        }]);
        let violations = audit_note(&doc, &graph);
        assert_eq!(violations.len(), 1);
        assert!(violations[0].describe().contains("absent from the graph"));
    }

    /// M20.29: marked free-text blocks are the ONLY ignored blocks.
    #[test]
    fn free_text_blocks_are_ignored_marked_blocks_only() {
        let graph = graph_with_cell_value();
        let doc = document_with(vec![
            Block::FreeText {
                text: "Note manuscrite : 42,0 kN mesuré sur site.".to_owned(),
            },
            Block::Paragraph {
                text: "Le tableau ci-dessous résume les réactions d'appui.".to_owned(),
            },
        ]);
        assert_eq!(audit_note(&doc, &graph).len(), 0);
        // A numeric-only paragraph outside a free-text block violates G9.
        let bad = document_with(vec![Block::Paragraph {
            text: "42,0".to_owned(),
        }]);
        assert_eq!(audit_note(&bad, &graph).len(), 1);
    }

    /// Text cells that are not numeric never violate.
    #[test]
    fn prose_cells_never_violate() {
        let graph = graph_with_cell_value();
        let doc = document_with(vec![Block::Table {
            caption: "Hypothèses".to_owned(),
            header: vec!["Nom".to_owned()],
            rows: vec![vec![Cell::text("Acier S235 — exigences du client")]],
            repeat_header: false,
        }]);
        assert_eq!(audit_note(&doc, &graph).len(), 0);
    }
}
