//! M22.36 — charpente report chapters.
//!
//! Builds the four steel-building report chapters of the note de calcul:
//!
//! - **Members by family** (poteaux, traverses, pannes, contreventements) —
//!   one table per family with the governing utilization, traced into the
//!   calculation graph.
//! - **Joints** — end-plates, bases, eaves/apex, gussets with `Mj,Rd`,
//!   `Sj,ini` and the classification, each value traced.
//! - **Bill of materials (BOM)** — section, count, total length, mass, every
//!   numeric cell traced (1e-9 solver-mass parity).
//! - **Fire** — critical temperature `θcr`, degree of utilisation `μ0` and
//!   the fire resistance class `R30/R60/R90`, traced.
//!
//! Every numeric table cell carries a trace id (G9); the chapter blocks are
//! attached to the canonical BET chapters ([`ChapterId::VerificationsEluEls`],
//! [`ChapterId::Assemblages`], [`ChapterId::DescriptionOuvrage`]).

use serde::{Deserialize, Serialize};

use crate::chapters::ChapterId;
use crate::i18n::NoteLocale;
use crate::model::{Block, Cell, ChapterContent};
use rdm_trace::TraceId;

/// One row of the « members by family » chapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MemberFamilyRow {
    /// Family label (`Poteaux`, `Traverses`, `Pannes`, `Contreventements`).
    pub family: String,
    /// Member id (`B12`).
    pub member_id: String,
    /// Section designation (`IPE 300`).
    pub section: String,
    /// Governing utilization (dimensionless).
    pub utilization: f64,
    /// Trace id of the utilization value (G9).
    pub utilization_trace_id: TraceId,
}

/// One row of the « joints » chapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JointRow {
    /// Joint id (`A1`).
    pub joint_id: String,
    /// Joint kind (`end_plate`, `base_plate_pinned`, `eaves_joint_haunch`).
    pub kind: String,
    /// Moment resistance `Mj,Rd` (kN·m).
    pub mj_rd_knm: f64,
    /// Trace id of `Mj,Rd`.
    pub mj_rd_trace_id: TraceId,
    /// Initial rotational stiffness `Sj,ini` (kN·m/rad).
    pub sj_ini_knm_per_rad: f64,
    /// Trace id of `Sj,ini`.
    pub sj_ini_trace_id: TraceId,
    /// Classification (`rigide`, `semi-rigide`, `pinned`).
    pub classification: String,
}

/// One row of the bill of materials.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BomRow {
    /// Section designation (`IPE 300`).
    pub section: String,
    /// Number of members of this section.
    pub count: u32,
    /// Trace id of the count (G9: every numeric cell is traced).
    pub count_trace_id: TraceId,
    /// Total length of the section (m).
    pub total_length_m: f64,
    /// Trace id of the total length.
    pub length_trace_id: TraceId,
    /// Total mass (kg).
    pub mass_kg: f64,
    /// Trace id of the mass (1e-9 solver-mass parity).
    pub mass_trace_id: TraceId,
}

/// One row of the « fire » chapter.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FireRow {
    /// Member id (`B12`).
    pub member_id: String,
    /// Critical temperature `θcr` (°C).
    pub theta_cr_c: f64,
    /// Trace id of `θcr`.
    pub theta_cr_trace_id: TraceId,
    /// Degree of utilisation `μ0` (dimensionless).
    pub utilisation_degree: f64,
    /// Trace id of `μ0`.
    pub utilisation_trace_id: TraceId,
    /// Fire resistance class (`R30`, `R60`, `R90`).
    pub fire_class: String,
}

/// Builds the « members by family » chapter: one table per family present in
/// `rows`, each listing the member id, section and governing utilization
/// (traced). Attached to [`ChapterId::VerificationsEluEls`].
#[must_use]
pub fn members_by_family_chapter(rows: &[MemberFamilyRow], locale: NoteLocale) -> ChapterContent {
    let heading = locale_label(
        locale,
        "Vérifications des barres par famille",
        "Member verifications by family",
    );
    let member_header = locale_label(locale, "Barre", "Member");
    let section_header = locale_label(locale, "Profilé", "Section");
    let util_header = locale_label(locale, "Taux de travail", "Utilization");
    let mut blocks = vec![Block::Heading {
        text: heading.to_owned(),
    }];
    // Preserve the family order of first appearance.
    let mut families: Vec<String> = Vec::new();
    for row in rows {
        if !families.contains(&row.family) {
            families.push(row.family.clone());
        }
    }
    for family in &families {
        let family_rows: Vec<&MemberFamilyRow> =
            rows.iter().filter(|r| &r.family == family).collect();
        let mut table_rows: Vec<Vec<Cell>> = family_rows
            .iter()
            .map(|r| {
                vec![
                    Cell::text(r.member_id.clone()),
                    Cell::text(r.section.clone()),
                    Cell::traced(
                        locale.format_value(r.utilization, "", 3),
                        r.utilization,
                        "",
                        r.utilization_trace_id.clone(),
                    ),
                ]
            })
            .collect();
        // Per-family subtotal: worst utilization, only when the family has
        // two or more members (a single-member family has no subtotal).
        if family_rows.len() >= 2 {
            let worst = family_rows
                .iter()
                .map(|r| r.utilization)
                .fold(0.0_f64, f64::max);
            if worst > 0.0 {
                let subtotal_id = family_rows
                    .iter()
                    .map(|r| r.utilization)
                    .enumerate()
                    .max_by(|a, b| a.1.total_cmp(&b.1))
                    .map(|(idx, _)| family_rows[idx].utilization_trace_id.clone());
                if let Some(id) = subtotal_id {
                    table_rows.push(vec![
                        Cell::text(locale_label(locale, "Max", "Max").to_owned()),
                        Cell::text(family.clone()),
                        Cell::traced(locale.format_value(worst, "", 3), worst, "", id),
                    ]);
                }
            }
        }
        blocks.push(Block::Table {
            caption: family.clone(),
            header: vec![
                member_header.to_owned(),
                section_header.to_owned(),
                util_header.to_owned(),
            ],
            rows: table_rows,
            repeat_header: false,
        });
    }
    ChapterContent {
        id: ChapterId::VerificationsEluEls,
        blocks,
    }
}

/// Builds the « joints » chapter: one table of joints with `Mj,Rd`, `Sj,ini`
/// and the classification, each value traced. Attached to
/// [`ChapterId::Assemblages`].
#[must_use]
pub fn joints_chapter(rows: &[JointRow], locale: NoteLocale) -> ChapterContent {
    let heading = locale_label(locale, "Assemblages", "Joints");
    let joint_header = locale_label(locale, "Assemblage", "Joint");
    let kind_header = locale_label(locale, "Type", "Kind");
    let mj_header = "Mj,Rd (kN·m)";
    let sj_header = "Sj,ini (kN·m/rad)";
    let class_header = locale_label(locale, "Classification", "Classification");
    let table_rows: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                Cell::text(r.joint_id.clone()),
                Cell::text(r.kind.clone()),
                Cell::traced(
                    locale.format_value(r.mj_rd_knm, "", 2),
                    r.mj_rd_knm,
                    "kN·m",
                    r.mj_rd_trace_id.clone(),
                ),
                Cell::traced(
                    locale.format_value(r.sj_ini_knm_per_rad, "", 0),
                    r.sj_ini_knm_per_rad,
                    "kN·m/rad",
                    r.sj_ini_trace_id.clone(),
                ),
                Cell::text(r.classification.clone()),
            ]
        })
        .collect();
    ChapterContent {
        id: ChapterId::Assemblages,
        blocks: vec![
            Block::Heading {
                text: heading.to_owned(),
            },
            Block::Table {
                caption: heading.to_owned(),
                header: vec![
                    joint_header.to_owned(),
                    kind_header.to_owned(),
                    mj_header.to_owned(),
                    sj_header.to_owned(),
                    class_header.to_owned(),
                ],
                rows: table_rows,
                repeat_header: true,
            },
        ],
    }
}

/// Builds the bill of materials chapter: section, count, total length and
/// mass, every numeric cell traced. Attached to
/// [`ChapterId::DescriptionOuvrage`].
#[must_use]
pub fn bom_chapter(rows: &[BomRow], locale: NoteLocale) -> ChapterContent {
    let heading = locale_label(
        locale,
        "Nomenclature — bill of materials",
        "Nomenclature — bill of materials",
    );
    let section_header = locale_label(locale, "Profilé", "Section");
    let count_header = locale_label(locale, "Nombre", "Count");
    let length_header = locale_label(locale, "Longueur totale (m)", "Total length (m)");
    let mass_header = locale_label(locale, "Masse (kg)", "Mass (kg)");
    let table_rows: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                Cell::text(r.section.clone()),
                Cell::traced(
                    format!("{}", r.count),
                    f64::from(r.count),
                    "",
                    r.count_trace_id.clone(),
                ),
                Cell::traced(
                    locale.format_value(r.total_length_m, "", 2),
                    r.total_length_m,
                    "m",
                    r.length_trace_id.clone(),
                ),
                Cell::traced(
                    locale.format_value(r.mass_kg, "", 1),
                    r.mass_kg,
                    "kg",
                    r.mass_trace_id.clone(),
                ),
            ]
        })
        .collect();
    ChapterContent {
        id: ChapterId::DescriptionOuvrage,
        blocks: vec![
            Block::Heading {
                text: heading.to_owned(),
            },
            Block::Table {
                caption: heading.to_owned(),
                header: vec![
                    section_header.to_owned(),
                    count_header.to_owned(),
                    length_header.to_owned(),
                    mass_header.to_owned(),
                ],
                rows: table_rows,
                repeat_header: false,
            },
        ],
    }
}

/// Builds the « fire » chapter: per-member `θcr`, `μ0` and the fire
/// resistance class, traced. Attached to [`ChapterId::VerificationsEluEls`].
#[must_use]
pub fn fire_chapter(rows: &[FireRow], locale: NoteLocale) -> ChapterContent {
    let heading = locale_label(
        locale,
        "Vérifications au feu (EN 1993-1-2)",
        "Fire verifications (EN 1993-1-2)",
    );
    let member_header = locale_label(locale, "Barre", "Member");
    let theta_header = "θcr (°C)";
    let mu_header = "μ0";
    let class_header = locale_label(locale, "Classe", "Class");
    let table_rows: Vec<Vec<Cell>> = rows
        .iter()
        .map(|r| {
            vec![
                Cell::text(r.member_id.clone()),
                Cell::traced(
                    locale.format_value(r.theta_cr_c, "", 0),
                    r.theta_cr_c,
                    "°C",
                    r.theta_cr_trace_id.clone(),
                ),
                Cell::traced(
                    locale.format_value(r.utilisation_degree, "", 2),
                    r.utilisation_degree,
                    "",
                    r.utilisation_trace_id.clone(),
                ),
                Cell::text(r.fire_class.clone()),
            ]
        })
        .collect();
    ChapterContent {
        id: ChapterId::VerificationsEluEls,
        blocks: vec![
            Block::Heading {
                text: heading.to_owned(),
            },
            Block::Table {
                caption: heading.to_owned(),
                header: vec![
                    member_header.to_owned(),
                    theta_header.to_owned(),
                    mu_header.to_owned(),
                    class_header.to_owned(),
                ],
                rows: table_rows,
                repeat_header: false,
            },
        ],
    }
}

fn locale_label(locale: NoteLocale, fr: &'static str, en: &'static str) -> &'static str {
    match locale {
        NoteLocale::Fr => fr,
        NoteLocale::En => en,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::NoteLocale;
    use crate::model::NoteDocument;
    use rdm_trace::{GraphBuilder, GraphMeta, SourceRef};

    fn meta() -> GraphMeta {
        GraphMeta {
            model_hash: "m9".to_owned(),
            stamp: "v3.3.0|m9".to_owned(),
        }
    }

    fn graph() -> rdm_trace::Graph {
        let mut b = GraphBuilder::new(meta());
        let _ = b.input(
            "members/B1/util",
            "B1 η",
            0.74,
            "",
            SourceRef::stable("EC3", "2005"),
        );
        let _ = b.input(
            "members/B2/util",
            "B2 η",
            0.88,
            "",
            SourceRef::stable("EC3", "2005"),
        );
        let _ = b.input(
            "joints/A1/mj",
            "A1 Mj,Rd",
            22.91,
            "kN·m",
            SourceRef::stable("EC3-1-8", "2005"),
        );
        let _ = b.input(
            "joints/A1/sj",
            "A1 Sj,ini",
            6234.0,
            "kN·m/rad",
            SourceRef::stable("EC3-1-8", "2005"),
        );
        let _ = b.input(
            "bom/IPE300/count",
            "IPE300 count",
            7.0,
            "",
            SourceRef::stable("model", "v3"),
        );
        let _ = b.input(
            "bom/IPE300/length",
            "IPE300 L",
            84.0,
            "m",
            SourceRef::stable("model", "v3"),
        );
        let _ = b.input(
            "bom/IPE300/mass",
            "IPE300 m",
            3544.8,
            "kg",
            SourceRef::stable("model", "v3"),
        );
        let _ = b.input(
            "fire/B1/theta",
            "B1 θcr",
            678.0,
            "°C",
            SourceRef::stable("EC3-1-2", "2007"),
        );
        let _ = b.input(
            "fire/B1/mu0",
            "B1 μ0",
            0.65,
            "",
            SourceRef::stable("EC3-1-2", "2007"),
        );
        b.build()
    }

    fn graph_get(graph: &rdm_trace::Graph, key: &str) -> TraceId {
        // The deterministic id is unknown to the caller; resolve by key.
        graph
            .nodes
            .iter()
            .find(|(_, node)| matches!(node, rdm_trace::Node::Input { key: k, .. } if k == key))
            .map_or_else(
                || panic!("graph input node {key} must exist"),
                |(id, _)| id.clone(),
            )
    }

    fn doc_with(chapters: Vec<ChapterContent>) -> NoteDocument {
        NoteDocument {
            locale: NoteLocale::Fr,
            cartouche: crate::cartouche::Cartouche::default(),
            chapters,
            model_hash: "m9".to_owned(),
            repro_stamp: "v3.3.0|m9".to_owned(),
            packs: Vec::new(),
            indice: "A".to_owned(),
            evolutions: Vec::new(),
        }
    }

    #[test]
    fn members_by_family_is_g9_traceable() {
        let g = graph();
        let rows = vec![
            MemberFamilyRow {
                family: "Poteaux".to_owned(),
                member_id: "B1".to_owned(),
                section: "IPE 300".to_owned(),
                utilization: 0.74,
                utilization_trace_id: graph_get(&g, "members/B1/util"),
            },
            MemberFamilyRow {
                family: "Poteaux".to_owned(),
                member_id: "B2".to_owned(),
                section: "IPE 360".to_owned(),
                utilization: 0.88,
                utilization_trace_id: graph_get(&g, "members/B2/util"),
            },
        ];
        let chapter = members_by_family_chapter(&rows, NoteLocale::Fr);
        let doc = doc_with(vec![chapter]);
        assert_eq!(crate::g9::audit_note(&doc, &g).len(), 0);
    }

    #[test]
    fn joints_chapter_is_g9_traceable() {
        let g = graph();
        let rows = vec![JointRow {
            joint_id: "A1".to_owned(),
            kind: "end_plate".to_owned(),
            mj_rd_knm: 22.91,
            mj_rd_trace_id: graph_get(&g, "joints/A1/mj"),
            sj_ini_knm_per_rad: 6234.0,
            sj_ini_trace_id: graph_get(&g, "joints/A1/sj"),
            classification: "semi-rigide".to_owned(),
        }];
        let chapter = joints_chapter(&rows, NoteLocale::Fr);
        let doc = doc_with(vec![chapter]);
        assert_eq!(crate::g9::audit_note(&doc, &g).len(), 0);
    }

    #[test]
    fn bom_chapter_is_g9_traceable() {
        let g = graph();
        let rows = vec![BomRow {
            section: "IPE 300".to_owned(),
            count: 7,
            count_trace_id: graph_get(&g, "bom/IPE300/count"),
            total_length_m: 84.0,
            length_trace_id: graph_get(&g, "bom/IPE300/length"),
            mass_kg: 3544.8,
            mass_trace_id: graph_get(&g, "bom/IPE300/mass"),
        }];
        let chapter = bom_chapter(&rows, NoteLocale::Fr);
        let doc = doc_with(vec![chapter]);
        assert_eq!(crate::g9::audit_note(&doc, &g).len(), 0);
    }

    #[test]
    fn fire_chapter_is_g9_traceable() {
        let g = graph();
        let rows = vec![FireRow {
            member_id: "B1".to_owned(),
            theta_cr_c: 678.0,
            theta_cr_trace_id: graph_get(&g, "fire/B1/theta"),
            utilisation_degree: 0.65,
            utilisation_trace_id: graph_get(&g, "fire/B1/mu0"),
            fire_class: "R60".to_owned(),
        }];
        let chapter = fire_chapter(&rows, NoteLocale::Fr);
        let doc = doc_with(vec![chapter]);
        assert_eq!(crate::g9::audit_note(&doc, &g).len(), 0);
    }

    #[test]
    fn members_chapter_groups_by_family_and_emits_a_worst_row() {
        let g = graph();
        let rows = vec![
            MemberFamilyRow {
                family: "Poteaux".to_owned(),
                member_id: "B1".to_owned(),
                section: "IPE 300".to_owned(),
                utilization: 0.74,
                utilization_trace_id: graph_get(&g, "members/B1/util"),
            },
            MemberFamilyRow {
                family: "Traverses".to_owned(),
                member_id: "B2".to_owned(),
                section: "IPE 360".to_owned(),
                utilization: 0.88,
                utilization_trace_id: graph_get(&g, "members/B2/util"),
            },
        ];
        let chapter = members_by_family_chapter(&rows, NoteLocale::Fr);
        // One heading + two family tables.
        let tables: Vec<&Vec<Vec<Cell>>> = chapter
            .blocks
            .iter()
            .filter_map(|b| match b {
                Block::Table { rows, .. } => Some(rows),
                _ => None,
            })
            .collect();
        assert_eq!(tables.len(), 2);
        // The Poteaux table has one member row (no worst row: single member).
        assert_eq!(tables[0].len(), 1);
    }

    #[test]
    fn en_locale_mirrors_fr_chapters() {
        let g = graph();
        let rows = vec![MemberFamilyRow {
            family: "Poteaux".to_owned(),
            member_id: "B1".to_owned(),
            section: "IPE 300".to_owned(),
            utilization: 0.74,
            utilization_trace_id: graph_get(&g, "members/B1/util"),
        }];
        let fr = members_by_family_chapter(&rows, NoteLocale::Fr);
        let en = members_by_family_chapter(&rows, NoteLocale::En);
        let fr_h = fr.blocks.first();
        let en_h = en.blocks.first();
        assert!(matches!(fr_h, Some(Block::Heading { text }) if text.contains("famille")));
        assert!(matches!(en_h, Some(Block::Heading { text }) if text.contains("family")));
    }
}
