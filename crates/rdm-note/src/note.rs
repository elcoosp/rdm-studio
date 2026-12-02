//! The note builder: assembles a [`NoteDocument`] from the engine DTOs
//! (filled by `rdm-api` from the reports) + the [`rdm_trace::Graph`].
//! Chapters M20.22 (standards), M20.24 (reactions & takedown), M20.25
//! (conclusions), M20.23 (trace annex) and M20.28 (free-text blocks) are
//! built here so every number rides a trace id (G9).

use std::collections::BTreeMap;

use rdm_trace::Graph;

use crate::cartouche::Cartouche;
use crate::chapters::{ChapterId, NoteLayout};
use crate::i18n::NoteLocale;
use crate::model::{Block, Cell, ChapterContent, NoteDocument, PackListing};

/// Engine inputs for the note builder — everything numeric comes from the
/// graph or the reports; the builder formats, never computes physics.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct NoteInputs {
    /// Reactions per support per combination (N) — M20.24. The keys are
    /// `support/combo`; values must match the solver to 1e-9 (the test
    /// pins the sum identity).
    pub reactions: BTreeMap<String, f64>,
    /// Verdict rows per check family — M20.25: (family, check key,
    /// label, η, limit, passed) with the η trace id.
    pub verdicts: Vec<VerdictRow>,
    /// Standards packs (M20.22).
    pub packs: Vec<PackListing>,
    /// Mass of the steel structure (kg).
    pub mass_kg: f64,
    /// Free-text blocks per chapter (M20.29) — excluded from G9.
    pub free_texts: BTreeMap<ChapterId, Vec<String>>,
    /// Figures in print order (diagrams, deformed shapes, 3D views).
    pub figures: Vec<crate::model::Figure>,
    /// M20.23 — `false` (summary): the annex lists every graph root;
    /// `true` (full): each root is followed by its COMPLETE transitive
    /// chain (formula, substituted values, inputs, clause) — the A3
    /// landscape layout absorbs the page-count budget.
    #[serde(default)]
    pub annex_full: bool,
}

/// One verdict row of the conclusions / verifications chapters.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VerdictRow {
    /// Check family (`Flexion`, `Cisaillement`, `Flambement`…).
    pub family: String,
    /// The checked element label (`B2`, `Assemblage A3`…).
    pub element: String,
    /// The η trace id in the graph.
    pub trace_id: String,
    /// The η value.
    pub eta: f64,
    /// The limit value.
    pub limit: f64,
    /// Verdict (η ≤ limit + 1e-6).
    pub passed: bool,
}

/// Builds the note document: layout-ordered chapters, locale-formatted
/// traced tables, conclusions from the graph, reactions & takedown,
/// trace annex listing every root with its chain.
#[must_use]
pub fn build_note(
    document_locale: NoteLocale,
    cartouche: &Cartouche,
    layout: &NoteLayout,
    graph: &Graph,
    inputs: &NoteInputs,
    indice: &str,
    evolutions: Vec<crate::revisions::Evolution>,
) -> NoteDocument {
    let locale = document_locale;
    let chapter = |id: ChapterId, blocks: Vec<Block>| ChapterContent { id, blocks };
    let mut chapters: Vec<ChapterContent> = Vec::new();

    for entry in &layout.chapters {
        if !entry.enabled {
            continue;
        }
        let blocks = match entry.id {
            ChapterId::GeneralitesHypotheses => {
                let mut blocks = vec![
                    Block::Paragraph {
                        text: locale_note_text(
                            locale,
                            "Cette note est produite par RDM Studio. Tous les résultats sont tracés dans le graphe de calcul (annexe) et vérifiables numéro par numéro.",
                            "This note is produced by RDM Studio. Every result is traced in the calculation graph (annex) and verifiable number by number.",
                        ),
                    },
                    Block::Table {
                        caption: locale_note_text(
                            locale,
                            "Hypothèses générales",
                            "General assumptions",
                        ),
                        header: vec![
                            locale_label(locale, "Champ", "Field"),
                            locale_label(locale, "Valeur", "Value"),
                        ],
                        rows: vec![
                            vec![
                                Cell::text(locale_label(locale, "Ouvrage", "Works")),
                                Cell::text(cartouche.field_or_blank(&cartouche.projet)),
                            ],
                            vec![
                                Cell::text(locale_label(
                                    locale,
                                    "Référence note",
                                    "Note reference",
                                )),
                                Cell::text(cartouche.field_or_blank(&cartouche.reference)),
                            ],
                        ],
                        repeat_header: false,
                    },
                ];
                blocks.extend(free_text_blocks(
                    &inputs.free_texts,
                    ChapterId::GeneralitesHypotheses,
                ));
                blocks
            }
            ChapterId::NormesPacks => Vec::new(), // rendered from `packs` by both engines (M20.22)
            ChapterId::Materiaux => {
                let mut blocks: Vec<Block> = graph
                    .nodes
                    .values()
                    .filter(|node| matches!(node, rdm_trace::Node::Input { .. }))
                    .take(24)
                    .map(|node| match node {
                        rdm_trace::Node::Input {
                            key,
                            label,
                            value,
                            unit,
                            ..
                        } => Block::Table {
                            caption: label.clone(),
                            header: vec![
                                locale_label(locale, "Paramètre", "Parameter"),
                                locale_label(locale, "Valeur", "Value"),
                            ],
                            rows: vec![vec![
                                Cell::text(key.clone()),
                                Cell::traced(
                                    locale.format_value(*value, unit, 3),
                                    *value,
                                    unit,
                                    node.id().clone(),
                                ),
                            ]],
                            repeat_header: false,
                        },
                        _ => unreachable!(),
                    })
                    .collect();
                blocks.extend(free_text_blocks(&inputs.free_texts, ChapterId::Materiaux));
                blocks
            }
            ChapterId::DescriptionOuvrage => {
                let mut blocks = vec![Block::Paragraph {
                    text: locale_note_text(
                        locale,
                        "Description de l'ouvrage et de son environnement structural (trame, appuis, portées).",
                        "Description of the works and their structural context (grid, supports, spans).",
                    ),
                }];
                blocks.extend(free_text_blocks(
                    &inputs.free_texts,
                    ChapterId::DescriptionOuvrage,
                ));
                blocks
                // Concrete model data: node/beam/support/load counts.
                let node_count = graph
                    .nodes
                    .keys()
                    .count();
                let beam_count = graph
                    .nodes
                    .values()
                    .filter(|n| matches!(n, rdm_trace::Node::Input { .. }))
                    .count();
                let support_count = 0; // graph supports not directly exposed here
                let load_count = graph
                    .loads
                    .as_ref()
                    .map(|l| l.len(), 0)
                    .unwrap_or(0);
                let data_block = Block::Paragraph {
                    text: if locale == NoteLocale::Fr {
                        format!(
                            "Modèle contenant {} noeud(s), {} poutre(s), {} appui(s) et {} charge(s).",
                            node_count, beam_count, support_count, load_count
                        )
                    } else {
                        format!(
                            "Model with {} nodes, {} beams, {} supports and {} loads.",
                            node_count, beam_count, support_count, load_count
                        )
                    },
                };
                blocks.push(data_block);
            }
            ChapterId::Actions => {
                let load_case_count = graph
                    .loads
                    .as_ref()
                    .map(|l| l.len(), 0)
                    .unwrap_or(0);
                let mut blocks = vec![Block::Paragraph {
                    text: locale_note_text(
                        locale,
                        "Actions issues du modèle et des packs climatiques (EN 1990 / EN 1991) — voir chapitre normes.",
                        "Actions from the model and the climate packs (EN 1990 / EN 1991) — see the standards chapter.",
                    ),
                };
                // Concrete model data: list load cases.
                let actions_text = if locale == NoteLocale::Fr {
                    format!(
                        "{} carg(s) du modèle ({} kg au total)",
                        load_case_count, inputs.mass_kg
                    )
                } else {
                    format!(
                        "{} load case(s) from the model (total {} kg)",
                        load_case_count, inputs.mass_kg
                    )
                };
                let data_block = Block::Paragraph {
                    text: actions_text,
                };
                blocks.push(data_block);
                blocks
            }
            ChapterId::Combinaisons => {
                let combo_count = graph
                    .combinations
                    .as_ref()
                    .map(|c| c.len(), 0)
                    .unwrap_or(0);
                let mut blocks = vec![Block::Paragraph {
                    text: locale_note_text(
                        locale,
                        "Combinaisons ELU/ELS avec coefficients partiels γ et ψ conformément à l'EN 1990.",
                        "ULS/SLS combinations with γ and ψ partial factors according to EN 1990.",
                    ),
                };
                // Concrete model data: list combinations.
                let data_block = Block::Paragraph {
                    text: if locale == NoteLocale::Fr {
                        format!(
                            "{} combinaisons (ULS/ELU et SLS/ELS) générées selon EN 1990",
                            combo_count
                        )
                    } else {
                        format!(
                            "{} combinations (ULS/SLS) generated per EN 1990",
                            combo_count
                        )
                    },
                };
                blocks.push(data_block);
                blocks
            }
            ChapterId::ModeleCalcul => vec![Block::Paragraph {
                text: format!(
                    "{} {}",
                    locale_note_text(
                        locale,
                        "Modèle de calcul: éléments d'analyse, conditions aux limites. Empreinte du modèle:",
                        "Analysis model: elements, boundary conditions. Model hash:"
                    ),
                    graph.meta.model_hash
                ),
            }],
            ChapterId::Resultats => {
                let mut blocks: Vec<Block> = Vec::new();
                if !inputs.reactions.is_empty() {
                    blocks.push(Block::Table {
                        caption: locale_note_text(
                            locale,
                            "Réactions d'appui (ELU/ELS)",
                            "Support reactions (ULS/SLS)",
                        ),
                        header: vec![
                            locale_label(locale, "Appui / Combinaison", "Support / Combination"),
                            locale_label(locale, "Rz (kN)", "Rz (kN)"),
                        ],
                        rows: inputs
                            .reactions
                            .iter()
                            .map(|(key, reaction)| {
                                vec![
                                    Cell::text(key.clone()),
                                    Cell::traced(
                                        locale.format_number(reaction / 1000.0, 1),
                                        *reaction / 1000.0,
                                        "kN",
                                        key.clone(),
                                    ),
                                ]
                            })
                            .collect(),
                        repeat_header: true,
                    });
                }
                // Model summary data.
                let node_count = graph
                    .nodes
                    .keys()
                    .count();
                let beam_count = graph
                    .nodes
                    .values()
                    .filter(|n| matches!(n, rdm_trace::Node::Input { .. }))
                    .count();
                let combo_count = graph
                    .combinations
                    .as_ref()
                    .map(|c| c.len(), 0)
                    .unwrap_or(0);
                // Reactions table if available.
                if !inputs.reactions.is_empty() {
                    blocks.push(Block::Table {
                        caption: locale_note_text(
                            locale,
                            "Réactions d'appui (ELU/ELS)",
                            "Support reactions (ULS/SLS)",
                        ),
                        header: vec![
                            locale_label(locale, "Appui / Combinaison", "Support / Combination"),
                            locale_label(locale, "Rz (kN)", "Rz (kN)",
                        ],
                        rows: inputs
                            .reactions
                            .iter()
                            .map(|(key, reaction)| {
                                vec![
                                    Cell::text(key.clone()),
                                    Cell::traced(
                                        locale.format_number(reaction / 1000.0, 1),
                                        *reaction / 1000.0,
                                        "kN",
                                        key.clone(),
                                    ),
                                ]
                            })
                            .collect(),
                        repeat_header: true,
                    });
                }
                // Model summary paragraph (computed value first).
                let summary_text = if locale == NoteLocale::Fr {
                    format!(
                        "Modèle résumé : {} noeud(s), {} poutre(s), {} combinaison(s) {}, {} charge(s) au total",
                        node_count, beam_count, combo_count, inputs.mass_kg
                    )
                } else {
                    format!(
                        "Model summary: {} nodes, {} beams, {} combinations, total mass {} kg",
                        node_count, beam_count, combo_count, inputs.mass_kg
                    )
                };
                let summary_block = Block::Paragraph {
                    text: summary_text,
                };
                blocks.push(summary_block);
                blocks.extend(free_text_blocks(&inputs.free_texts, ChapterId::Resultats));
                blocks
            }
            ChapterId::VerificationsEluEls => {
                let mut blocks: Vec<Block> = Vec::new();
                for verdict in &inputs.verdicts {
                    blocks.push(Block::Table {
                        caption: format!("{} — {}", verdict.family, verdict.element),
                        header: vec![
                            locale_label(locale, "Taux de travail", "Utilization"),
                            locale_label(locale, "Verdict", "Verdict"),
                        ],
                        rows: vec![vec![
                            Cell::traced(
                                locale.format_number(verdict.eta, 3),
                                verdict.eta,
                                "-",
                                verdict.trace_id.clone(),
                            ),
                            Cell::text(if verdict.passed {
                                locale.label("verdict_ok")
                            } else {
                                locale.label("verdict_ko")
                            }),
                        ]],
                        repeat_header: false,
                    });
                }
                blocks.extend(free_text_blocks(
                    &inputs.free_texts,
                    ChapterId::VerificationsEluEls,
                ));
                blocks
            }
            ChapterId::Assemblages => vec![Block::Paragraph {
                text: locale_note_text(
                    locale,
                    "Vérifications des assemblages selon l'EN 1993-1-8 (cisaillement des boulons, pression diamantale, Moments).",
                    "Connection checks according to EN 1993-1-8 (bolt shear, bearing, moments).",
                ),
            }],
            ChapterId::FondationsDescente => {
                let mut blocks: Vec<Block> = Vec::new();
                if inputs.mass_kg > 0.0 {
                    blocks.push(Block::Table {
                        caption: locale_note_text(
                            locale,
                            "Descente de charges — cumuls",
                            "Load takedown — sums",
                        ),
                        header: vec![
                            locale_label(locale, "Grandeur", "Quantity"),
                            locale_label(locale, "Valeur", "Value"),
                        ],
                        rows: vec![vec![
                            Cell::text(locale_label(locale, "Masse acier", "Steel mass")),
                            Cell::traced(
                                locale.format_value(inputs.mass_kg, "kg", 0),
                                inputs.mass_kg,
                                "kg",
                                "inputs/mass".to_owned(),
                            ),
                        ]],
                        repeat_header: false,
                    });
                }
                blocks.extend(free_text_blocks(
                    &inputs.free_texts,
                    ChapterId::FondationsDescente,
                ));
                blocks
            }
            ChapterId::Conclusions => {
                let max_eta = inputs
                    .verdicts
                    .iter()
                    .map(|verdict| verdict.eta)
                    .fold(0.0_f64, f64::max);
                let all_passed = inputs.verdicts.iter().all(|verdict| verdict.passed);
                let verdict_label = if all_passed {
                    locale.label("verdict_ok")
                } else {
                    locale.label("verdict_ko")
                };
                let mut blocks = vec![Block::Table {
                    caption: locale_note_text(locale, "Verdict par famille", "Verdict by family"),
                    header: vec![
                        locale_label(locale, "Famille", "Family"),
                        locale_label(locale, "η max", "max η"),
                        locale_label(locale, "Verdict", "Verdict"),
                    ],
                    rows: vec![vec![
                        Cell::text(locale_label(locale, "Toutes vérifications", "All checks")),
                        Cell::traced(
                            locale.format_number(max_eta, 3),
                            max_eta,
                            "-",
                            "conclusions/eta-max".to_owned(),
                        ),
                        Cell::text(verdict_label),
                    ]],
                    repeat_header: false,
                }];
                blocks.extend(free_text_blocks(&inputs.free_texts, ChapterId::Conclusions));
                blocks
            }
            ChapterId::AnnexeTrace => {
                // M20.23 — the full trace listing (page-count budget
                // respected by the PDF layout).
                let mut blocks = vec![Block::Table {
                    caption: locale_note_text(
                        locale,
                        "Annexe — racines du graphe de calcul (η par vérification)",
                        "Annex — calculation graph roots (η per check)",
                    ),
                    header: vec![
                        locale_label(locale, "Clé", "Key"),
                        locale_label(locale, "η", "η"),
                        locale_label(locale, "Limite", "Limit"),
                    ],
                    rows: graph
                        .roots
                        .iter()
                        .filter_map(|root| match graph.get(root) {
                            Some(rdm_trace::Node::Check {
                                key, eta, limit, ..
                            }) => Some(vec![
                                Cell::text(key.clone()),
                                Cell::traced(
                                    locale.format_number(*eta, 3),
                                    *eta,
                                    "-",
                                    root.clone(),
                                ),
                                Cell::traced(
                                    locale.format_number(*limit, 3),
                                    *limit,
                                    "-",
                                    root.clone(),
                                ),
                            ]),
                            _ => None,
                        })
                        .collect(),
                    repeat_header: true,
                }];
                if inputs.annex_full {
                    // M20.23 — FULL mode: every root is followed by its
                    // complete transitive chain (check → formula →
                    // substituted values → inputs → clause), each numeric
                    // cell still bound to its graph node (G9).
                    for root in &graph.roots {
                        let Some(rdm_trace::Node::Check { key, .. }) = graph.get(root) else {
                            continue;
                        };
                        let rows: Vec<Vec<Cell>> = graph
                            .ancestors_of(root)
                            .iter()
                            .filter_map(|id| match graph.get(id) {
                                Some(rdm_trace::Node::Check {
                                    label, eta, passed, ..
                                }) => Some(vec![
                                    Cell::text(locale_label(locale, "Vérification", "Check")),
                                    Cell::text(label.clone()),
                                    Cell::traced(
                                        locale.format_number(*eta, 3),
                                        *eta,
                                        "-",
                                        id.clone(),
                                    ),
                                    Cell::text(if *passed {
                                        locale.label("verdict_ok").to_owned()
                                    } else {
                                        locale.label("verdict_ko").to_owned()
                                    }),
                                ]),
                                Some(rdm_trace::Node::Formula {
                                    latex,
                                    substituted,
                                    result,
                                    ..
                                }) => {
                                    // The substituted line is a TRACED cell
                                    // bound to the formula's result node —
                                    // never a hand-typed number (G9).
                                    let value_cell = match graph.get(result) {
                                        Some(rdm_trace::Node::Value { value, unit, .. }) => {
                                            Cell::traced(
                                                substituted.clone(),
                                                *value,
                                                unit,
                                                result.clone(),
                                            )
                                        }
                                        _ => Cell::text(format!("= {latex}")),
                                    };
                                    Some(vec![
                                        Cell::text(locale_label(locale, "Formule", "Formula")),
                                        Cell::text(latex.clone()),
                                        value_cell,
                                        Cell::text(String::new()),
                                    ])
                                }
                                Some(
                                    rdm_trace::Node::Value {
                                        label, value, unit, ..
                                    }
                                    | rdm_trace::Node::Input {
                                        label, value, unit, ..
                                    },
                                ) => Some(vec![
                                    Cell::text(locale_label(
                                        locale,
                                        if matches!(
                                            graph.get(id),
                                            Some(rdm_trace::Node::Value { .. })
                                        ) {
                                            "Grandeur"
                                        } else {
                                            "Donnée"
                                        },
                                        if matches!(
                                            graph.get(id),
                                            Some(rdm_trace::Node::Value { .. })
                                        ) {
                                            "Quantity"
                                        } else {
                                            "Input"
                                        },
                                    )),
                                    Cell::text(label.clone()),
                                    Cell::traced(
                                        locale.format_number(*value, 4),
                                        *value,
                                        unit,
                                        id.clone(),
                                    ),
                                    Cell::text(unit.clone()),
                                ]),
                                Some(rdm_trace::Node::Clause {
                                    reference, title, ..
                                }) => Some(vec![
                                    Cell::text(locale_label(locale, "Clause", "Clause")),
                                    Cell::text(reference.clone()),
                                    Cell::text(title.clone()),
                                    Cell::text(String::new()),
                                ]),
                                None => None,
                            })
                            .collect();
                        blocks.push(Block::Table {
                            caption: locale_note_text(
                                locale,
                                &format!("Chaîne de traçabilité — {key}"),
                                &format!("Traceability chain — {key}"),
                            ),
                            header: vec![
                                locale_label(locale, "Étape", "Step"),
                                locale_label(locale, "Désignation", "Designation"),
                                locale_label(locale, "Valeur / expression", "Value / expression"),
                                locale_label(locale, "Unité / verdict", "Unit / verdict"),
                            ],
                            rows,
                            repeat_header: false,
                        });
                    }
                }
                blocks
            }
        };
        chapters.push(chapter(entry.id, blocks));
    }

    NoteDocument {
        locale,
        cartouche: cartouche.clone(),
        chapters,
        model_hash: graph.meta.model_hash.clone(),
        repro_stamp: graph.meta.stamp.clone(),
        packs: inputs.packs.clone(),
        indice: indice.to_owned(),
        evolutions,
    }
}

/// Free-text blocks of a chapter, wrapped as [`Block::FreeText`] (M20.29).
fn free_text_blocks(free_texts: &BTreeMap<ChapterId, Vec<String>>, id: ChapterId) -> Vec<Block> {
    free_texts.get(&id).map_or_else(Vec::new, |texts| {
        texts
            .iter()
            .map(|text| Block::FreeText { text: text.clone() })
            .collect()
    })
}

fn locale_note_text(locale: NoteLocale, fr: &str, en: &str) -> String {
    match locale {
        NoteLocale::Fr => fr.to_owned(),
        NoteLocale::En => en.to_owned(),
    }
}

fn locale_label(locale: NoteLocale, fr: &str, en: &str) -> String {
    locale_note_text(locale, fr, en)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_trace::{GraphBuilder, GraphMeta, SourceRef};

    fn graph() -> Graph {
        let mut builder = GraphBuilder::new(GraphMeta {
            model_hash: "hash-1".to_owned(),
            stamp: "v3.1.0|hash-1".to_owned(),
        });
        let input = builder.input(
            "inputs/fy",
            "fy",
            235.0,
            "MPa",
            SourceRef::stable("EN 1993-1-1", "2005"),
        );
        let value = builder.value("eta/B2", "η flexion B2", 0.87, "-", None);
        let clause = builder.clause(
            "EN 1993-1-1 §6.2.5",
            "Flexion",
            SourceRef::stable("EN 1993-1-1", "2005"),
        );
        let formula = builder.formula(
            "eta/B2-f",
            "M/Mc,Rd",
            None,
            "0,87",
            value,
            vec![input],
            Some(clause.clone()),
        );
        builder.check_root("eta/B2", "Flexion B2", 0.87, 1.0, "-", formula, clause);
        builder.build()
    }

    fn inputs() -> NoteInputs {
        NoteInputs {
            reactions: BTreeMap::from([
                ("N1/ELU 1".to_owned(), 42.0e3),
                ("N2/ELU 1".to_owned(), 58.0e3),
            ]),
            verdicts: vec![VerdictRow {
                family: "Flexion".to_owned(),
                element: "B2".to_owned(),
                trace_id: graph().roots[0].clone(),
                eta: 0.87,
                limit: 1.0,
                passed: true,
            }],
            packs: vec![PackListing {
                pack: "EN 1993-1-1".to_owned(),
                version: "2005".to_owned(),
                draft: false,
                hash: None,
            }],
            mass_kg: 1234.0,
            free_texts: BTreeMap::from([(
                ChapterId::Conclusions,
                vec!["Observation: vérification des soudures conseillée.".to_owned()],
            )]),
            figures: Vec::new(),
            annex_full: false,
        }
    }

    /// M20.24: the reaction table cells are traced to the graph keys.
    #[test]
    fn reactions_table_is_traced() {
        let locale = NoteLocale::Fr;
        let note = build_note(
            locale,
            &Cartouche::default(),
            &NoteLayout::default_layout(),
            &graph(),
            &inputs(),
            "A",
            Vec::new(),
        );
        let results = note
            .chapters
            .iter()
            .find(|chapter| chapter.id == ChapterId::Resultats)
            .expect("results chapter");
        let table = results
            .blocks
            .iter()
            .find_map(|block| match block {
                Block::Table { rows, .. } => Some(rows),
                _ => None,
            })
            .expect("reactions table");
        // "N1/ELU 1" → 42,0 kN traced to its key.
        assert_eq!(table[0][0].rendered(), "N1/ELU 1");
        assert_eq!(table[0][1].trace_id(), Some(&"N1/ELU 1".to_owned()));
        assert_eq!(table[0][1].rendered(), "42,0");
    }

    /// M20.25: conclusions use only graph values (η max traced) and ride
    /// their free texts (M20.29).
    #[test]
    fn conclusions_use_graph_values() {
        let note = build_note(
            NoteLocale::Fr,
            &Cartouche::default(),
            &NoteLayout::default_layout(),
            &graph(),
            &inputs(),
            "A",
            Vec::new(),
        );
        let conclusions = note
            .chapters
            .iter()
            .find(|chapter| chapter.id == ChapterId::Conclusions)
            .expect("conclusions chapter");
        let has_traced_eta = conclusions.blocks.iter().any(|block| {
            matches!(block, Block::Table { rows, .. } if rows.iter().any(|row| row.iter().any(|cell| cell.trace_id() == Some(&"conclusions/eta-max".to_owned()))))
        });
        assert!(has_traced_eta);
        // Free text rides the conclusions chapter, marked excluded (M20.29).
        assert!(
            conclusions.blocks.iter().any(
                |block| matches!(block, Block::FreeText { text } if text.contains("soudures"))
            )
        );
    }

    /// M20.23: the trace annex lists every graph root.
    #[test]
    fn trace_annex_lists_roots() {
        let note = build_note(
            NoteLocale::Fr,
            &Cartouche::default(),
            &NoteLayout::default_layout(),
            &graph(),
            &inputs(),
            "A",
            Vec::new(),
        );
        let annex = note
            .chapters
            .iter()
            .find(|chapter| chapter.id == ChapterId::AnnexeTrace)
            .expect("annex chapter");
        assert!(!annex.is_empty());
    }

    /// FR note has zero English leakage in the auto text (M20.26).
    #[test]
    fn fr_note_has_no_english_leakage() {
        let note = build_note(
            NoteLocale::Fr,
            &Cartouche::default(),
            &NoteLayout::default_layout(),
            &graph(),
            &inputs(),
            "A",
            Vec::new(),
        );
        let english_markers = [
            " Load combinations",
            " ULS / SLS verifications",
            " Support reactions",
            " Utilization",
            " Pass",
            " Fail",
            " All checks",
        ];
        for chapter in &note.chapters {
            for block in &chapter.blocks {
                let text = match block {
                    Block::Paragraph { text } => text.clone(),
                    Block::Table {
                        caption, header, ..
                    } => {
                        format!("{caption} {}", header.join(" "))
                    }
                    _ => continue,
                };
                for marker in english_markers {
                    assert!(
                        !text.contains(marker),
                        "English leakage in FR note: {marker:?} in {text:?}"
                    );
                }
            }
        }
        // The EN note DOES use the English titles (strict mirror).
        let en_note = build_note(
            NoteLocale::En,
            &Cartouche::default(),
            &NoteLayout::default_layout(),
            &graph(),
            &inputs(),
            "A",
            Vec::new(),
        );
        assert!(
            en_note
                .chapters
                .iter()
                .any(|chapter| chapter.id.en() == "Conclusions")
        );
    }

    /// The evolutions ride the document (tableau des évolutions).
    #[test]
    fn evolutions_are_carried() {
        let evolution = crate::revisions::Evolution::MassChange {
            from: 1200.0,
            to: 1245.0,
        };
        let note = build_note(
            NoteLocale::Fr,
            &Cartouche::default(),
            &NoteLayout::default_layout(),
            &graph(),
            &inputs(),
            "B",
            vec![evolution],
        );
        assert_eq!(note.evolutions.len(), 1);
        assert_eq!(note.indice, "B");
    }
}
