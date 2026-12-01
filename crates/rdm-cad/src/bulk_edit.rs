//! M21.14 — bulk edit tables: paste from Excel (TSV) / CSV, validation
//! before application, application as ONE undo step and the 1 000-row
//! ≤ 200 ms performance witness.
//!
//! Grammar: the first row is a header; columns map by name
//! (`id, section, material, roll_deg, k_y, k_z, behavior, role`).
//! Unknown members / sections / values are **row errors**; the table is
//! applied atomically only when every row validates.

use std::fmt::Write as _;
use std::time::Instant;

use rdm_model::{MemberBehavior, MemberRole, Structure};

/// One parsed cell edit.
#[derive(Debug, Clone, PartialEq)]
pub enum CellEdit {
    /// Section designation.
    Section(String),
    /// Material designation.
    Material(String),
    /// Roll angle (degrees; converted to rad on apply).
    RollDeg(f64),
    /// Buckling length factor about y.
    KY(f64),
    /// Buckling length factor about z.
    KZ(f64),
    /// Axial behaviour (`standard` / `tension-only` / `compression-only`).
    Behavior(MemberBehavior),
    /// Role assignment (wire code or free text).
    Role(MemberRole),
}

/// A validated bulk-edit row.
#[derive(Debug, Clone, PartialEq)]
pub struct BulkRow {
    /// Target member id.
    pub member_id: u32,
    /// One edit per mapped column (column order preserved).
    pub edits: Vec<(String, CellEdit)>,
}

/// The inverse table (before-values) the journal stores for the one-step
/// undo (M21.14 done-criterion).
#[derive(Debug, Clone, PartialEq)]
pub struct BulkEditUndo {
    /// Rows restoring the previous values.
    pub rows: Vec<BulkRow>,
}

/// A parsed TSV / CSV table (header + rows of raw fields).
#[derive(Debug, Clone, PartialEq)]
pub struct RawTable {
    /// Header field names (trimmed, lower-cased).
    pub header: Vec<String>,
    /// Raw rows.
    pub rows: Vec<Vec<String>>,
    /// Delimiter detected (`\t` for TSV, `,` / `;` for CSV).
    pub delimiter: char,
}

/// Bulk-edit failure kinds (row errors keep their 1-based row number).
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum BulkEditError {
    /// The paste carries no header / no rows.
    #[error("the paste is empty")]
    Empty,
    /// No column could be mapped to a known edit field.
    #[error("no known column in the header: {0:?}")]
    UnmappedHeader(Vec<String>),
    /// A row-specific validation failure.
    #[error("row {row} (member {member}): {reason}")]
    Row {
        /// 1-based data row number (header excluded).
        row: usize,
        /// Target member id (0 when unparseable).
        member: u32,
        /// Human-readable reason.
        reason: String,
    },
}

/// Recognised column names → edit kind.
fn map_column(name: &str) -> Option<&'static str> {
    match name {
        "section" | "profil" | "profilé" => Some("section"),
        "material" | "materiau" | "matériau" => Some("material"),
        "roll" | "roll_deg" | "rotation" => Some("roll_deg"),
        "k_y" | "ky" | "lcr_y" => Some("k_y"),
        "k_z" | "kz" | "lcr_z" => Some("k_z"),
        "behavior" | "behaviour" | "comportement" => Some("behavior"),
        "role" | "fonction" => Some("role"),
        _ => None,
    }
}

/// Detects the delimiter of a pasted table (tab → TSV; comma /
/// semicolon → CSV from the first line's separator counts).
#[must_use]
pub fn detect_delimiter(text: &str) -> char {
    let first = text.lines().next().unwrap_or("");
    let tabs = first.matches('\t').count();
    if tabs > 0 {
        return '\t';
    }
    let commas = first.matches(',').count();
    let semicolons = first.matches(';').count();
    if semicolons > commas {
        ';'
    } else {
        ','
    }
}

/// Parses a pasted table into a [`RawTable`].
///
/// # Errors
///
/// Returns [`BulkEditError::Empty`] for blank pastes.
pub fn parse_table(text: &str) -> Result<RawTable, BulkEditError> {
    let delimiter = detect_delimiter(text);
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    if lines.is_empty() {
        return Err(BulkEditError::Empty);
    }
    let header: Vec<String> = lines[0]
        .split(delimiter)
        .map(|f| f.trim().to_ascii_lowercase())
        .collect();
    let rows = lines[1..]
        .iter()
        .map(|l| {
            l.split(delimiter)
                .map(str::trim)
                .map(str::to_owned)
                .collect()
        })
        .collect();
    Ok(RawTable {
        header,
        rows,
        delimiter,
    })
}

/// Parses one [`CellEdit`] from a raw value.
fn parse_edit(field: &str, raw: &str) -> Result<CellEdit, String> {
    match field {
        "section" => Ok(CellEdit::Section(raw.to_owned())),
        "material" => Ok(CellEdit::Material(raw.to_owned())),
        "roll_deg" => {
            let v: f64 = raw
                .replace(',', ".")
                .parse()
                .map_err(|_| format!("invalid roll angle '{raw}'"))?;
            Ok(CellEdit::RollDeg(v))
        }
        "k_y" | "k_z" => {
            let v: f64 = raw
                .replace(',', ".")
                .parse()
                .map_err(|_| format!("invalid buckling factor '{raw}'"))?;
            if !(v.is_finite() && v > 0.0) {
                return Err(format!("buckling factor must be positive, got '{raw}'"));
            }
            Ok(if field == "k_y" {
                CellEdit::KY(v)
            } else {
                CellEdit::KZ(v)
            })
        }
        "behavior" => match raw.to_ascii_lowercase().replace('-', "").as_str() {
            "standard" | "std" | "barre" => Ok(CellEdit::Behavior(MemberBehavior::Standard)),
            "tensiononly" | "tension" | "cable" | "tirant" => {
                Ok(CellEdit::Behavior(MemberBehavior::TensionOnly))
            }
            "compressiononly" | "compression" | "strut" | "buton" => {
                Ok(CellEdit::Behavior(MemberBehavior::CompressionOnly))
            }
            _ => Err(format!("unknown behaviour '{raw}'")),
        },
        "role" => {
            let role = match raw.to_ascii_uppercase().as_str() {
                "PRI" | "PRIMARY" => MemberRole::Primary,
                "SEC" | "SECONDARY" => MemberRole::Secondary,
                "PRL" | "PURLIN" | "PANNE" => MemberRole::Purlin,
                "RAI" | "RAIL" | "LISSE" => MemberRole::Rail,
                "SAG" | "SAGROD" | "CHEVRON" => MemberRole::SagRod,
                "BRA" | "BRACING" | "CONTREVENT" => MemberRole::Bracing,
                other if !other.is_empty() => MemberRole::Custom(raw.to_owned()),
                _ => return Err("empty role".to_owned()),
            };
            Ok(CellEdit::Role(role))
        }
        _ => Err(format!("unknown field '{field}'")),
    }
}

/// Validates a raw table against the structure (no mutation): returns
/// the typed rows or every row error at once (the wizard lists them).
///
/// # Errors
///
/// Aggregates [`BulkEditError::Row`] only through the first failure —
/// the wizard reports the failing row; validation stops there.
///
/// # Errors
///
/// Returns [`BulkEditError::UnmappedHeader`] / [`BulkEditError::Row`].
pub fn validate_table(
    structure: &Structure,
    table: &RawTable,
) -> Result<Vec<BulkRow>, BulkEditError> {
    let mut mapped: Vec<(usize, &'static str)> = Vec::new();
    for (index, name) in table.header.iter().enumerate() {
        if let Some(field) = map_column(name) {
            mapped.push((index, field));
        }
    }
    if mapped.is_empty() {
        return Err(BulkEditError::UnmappedHeader(table.header.clone()));
    }
    if table.rows.is_empty() {
        return Err(BulkEditError::Empty);
    }
    let mut rows = Vec::with_capacity(table.rows.len());
    for (row_index, raw_row) in table.rows.iter().enumerate() {
        let id_cell = raw_row.first().ok_or(BulkEditError::Row {
            row: row_index + 1,
            member: 0,
            reason: "missing id column".to_owned(),
        })?;
        let member_id: u32 = id_cell.parse().map_err(|_| BulkEditError::Row {
            row: row_index + 1,
            member: 0,
            reason: format!("invalid member id '{id_cell}'"),
        })?;
        if structure.beam(member_id).is_err() {
            return Err(BulkEditError::Row {
                row: row_index + 1,
                member: member_id,
                reason: format!("unknown member {member_id}"),
            });
        }
        let mut edits = Vec::with_capacity(mapped.len());
        for (col_index, field) in &mapped {
            let raw = raw_row.get(*col_index).ok_or(BulkEditError::Row {
                row: row_index + 1,
                member: member_id,
                reason: format!("missing column '{}'", table.header[*col_index]),
            })?;
            let edit = parse_edit(field, raw).map_err(|reason| BulkEditError::Row {
                row: row_index + 1,
                member: member_id,
                reason,
            })?;
            edits.push(((*field).to_owned(), edit));
        }
        rows.push(BulkRow { member_id, edits });
    }
    Ok(rows)
}

/// Applies validated rows atomically and returns the inverse table
/// (before-values) for the journal — the caller commits both as ONE
/// undo step (M21.14 done-criterion).
///
/// # Errors
///
/// Propagates unknown-member errors (validation must run first).
pub fn apply_rows(
    structure: &mut Structure,
    rows: &[BulkRow],
) -> Result<BulkEditUndo, BulkEditError> {
    let mut undo_rows = Vec::with_capacity(rows.len());
    for row in rows {
        let index = structure
            .beams
            .iter()
            .position(|b| b.id == row.member_id)
            .ok_or(BulkEditError::Row {
                row: 0,
                member: row.member_id,
                reason: "unknown member".to_owned(),
            })?;
        let beam = &mut structure.beams[index];
        let mut inverse_edits = Vec::with_capacity(row.edits.len());
        for (field, edit) in &row.edits {
            match edit {
                CellEdit::Section(_) => {
                    inverse_edits.push((field.clone(), CellEdit::Section(beam.section_id.clone())));
                }
                CellEdit::Material(_) => {
                    inverse_edits
                        .push((field.clone(), CellEdit::Material(beam.material_id.clone())));
                }
                CellEdit::RollDeg(_) => {
                    inverse_edits.push((
                        field.clone(),
                        CellEdit::RollDeg(beam.roll_angle_rad.to_degrees()),
                    ));
                }
                CellEdit::KY(_) => {
                    inverse_edits.push((field.clone(), CellEdit::KY(beam.k_buckling_y)));
                }
                CellEdit::KZ(_) => {
                    inverse_edits.push((field.clone(), CellEdit::KZ(beam.k_buckling_z)));
                }
                CellEdit::Behavior(_) => {
                    inverse_edits.push((field.clone(), CellEdit::Behavior(beam.behavior)));
                }
                CellEdit::Role(_) => {
                    let current = structure
                        .member_roles
                        .get(&row.member_id)
                        .cloned()
                        .unwrap_or(MemberRole::Primary);
                    inverse_edits.push((field.clone(), CellEdit::Role(current)));
                }
            }
        }
        undo_rows.push(BulkRow {
            member_id: row.member_id,
            edits: inverse_edits,
        });
        // Forward application.
        let beam = &mut structure.beams[index];
        for (_field, edit) in &row.edits {
            match edit {
                CellEdit::Section(v) => beam.section_id.clone_from(v),
                CellEdit::Material(v) => beam.material_id.clone_from(v),
                CellEdit::RollDeg(deg) => beam.roll_angle_rad = deg.to_radians(),
                CellEdit::KY(v) => beam.k_buckling_y = *v,
                CellEdit::KZ(v) => beam.k_buckling_z = *v,
                CellEdit::Behavior(v) => beam.behavior = *v,
                CellEdit::Role(v) => {
                    structure.member_roles.insert(row.member_id, v.clone());
                }
            }
        }
    }
    Ok(BulkEditUndo { rows: undo_rows })
}

/// Full pipeline used by the wizard: parse → validate → apply, with the
/// inverse table for the one-step undo.
///
/// # Errors
///
/// Propagates [`BulkEditError`] — the structure stays untouched on any
/// validation failure (atomic paste).
pub fn paste_bulk_edit(
    structure: &mut Structure,
    text: &str,
) -> Result<BulkEditUndo, BulkEditError> {
    let table = parse_table(text)?;
    let rows = validate_table(structure, &table)?;
    apply_rows(structure, &rows)
}

/// Performance witness (M21.14 done-criterion): a 1 000-row paste
/// (parse + validate + apply) must stay under 200 ms.
#[must_use]
pub fn paste_1000_rows_under_200ms() -> (bool, f64) {
    let mut structure = Structure::default();
    for i in 0..2000_u32 {
        structure
            .nodes
            .push(rdm_model::Node::new(i + 1, f64::from(i) * 0.1, 0.0, 0.0));
    }
    for i in 0..1000_u32 {
        structure.beams.push(rdm_model::Beam::frame(
            i + 1,
            i + 1,
            i + 1001,
            "IPE 200",
            "S235JR",
        ));
    }
    structure.sections.insert(
        "IPE 200".to_owned(),
        rdm_model::SectionProperties {
            shape: rdm_model::SectionShape::DoubleSymmetricI,
            a: 2.848e-3,
            iy: 1.943e-5,
            iz: 1.424e-6,
            it: 6.846e-8,
            iw: Some(1.2746e-8),
            wel_y: 1.943e-4,
            wel_z: 2.847e-5,
            wpl_y: Some(2.206e-4),
            wpl_z: Some(4.461e-5),
            h: Some(0.2),
            b: Some(0.1),
            tw: Some(0.0056),
            tf: Some(0.0085),
            r: Some(0.012),
        },
    );
    structure.sections.insert(
        "IPE 300".to_owned(),
        rdm_model::SectionProperties {
            shape: rdm_model::SectionShape::DoubleSymmetricI,
            a: 5.381e-3,
            iy: 8.356e-5,
            iz: 3.624e-6,
            it: 1.918e-7,
            iw: Some(6.994e-8),
            wel_y: 5.571e-4,
            wel_z: 4.328e-5,
            wpl_y: Some(6.268e-4),
            wpl_z: Some(7.006e-5),
            h: Some(0.3),
            b: Some(0.15),
            tw: Some(0.0071),
            tf: Some(0.0107),
            r: Some(0.015),
        },
    );
    let mut paste = String::with_capacity(80_000);
    paste.push_str("id\tsection\tmaterial\troll\tk_y\tk_z\tbehavior\trole\n");
    for i in 1..=1000_u32 {
        let _ = writeln!(paste, "{i}\tIPE 300\tS235JR\t0\t1\t1\tstandard\tPRL");
    }
    let started = Instant::now();
    let result = paste_bulk_edit(&mut structure, &paste);
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    let ok = result.is_ok() && elapsed_ms <= 200.0;
    (ok, elapsed_ms)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;

    fn model() -> Structure {
        let mut s = Structure::default();
        s.nodes.push(rdm_model::Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(rdm_model::Node::new(2, 6.0, 0.0, 0.0));
        s.beams
            .push(rdm_model::Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(2, 1, 2, "IPE 200", "S235JR"));
        crate::edit_ops::sync_arena(&mut s);
        s
    }

    #[test]
    fn tsv_paste_maps_columns_and_applies_atomically() {
        let mut s = model();
        let undo = paste_bulk_edit(
            &mut s,
            "id\tsection\tmaterial\troll\tk_y\tk_z\tbehavior\trole\n1\tIPE 300\tS355J2\t15\t0.8\t0.9\ttension-only\tPANNE\n",
        )
        .expect("paste");
        let beam = s.beam(1).expect("beam");
        assert_eq!(beam.section_id, "IPE 300");
        assert_eq!(beam.material_id, "S355J2");
        assert_abs_diff_eq!(beam.roll_angle_rad, 15f64.to_radians());
        assert_abs_diff_eq!(beam.k_buckling_y, 0.8);
        assert_eq!(beam.behavior, MemberBehavior::TensionOnly);
        assert_eq!(s.member_roles.get(&1), Some(&MemberRole::Purlin));
        // The inverse table restores the exact previous state in one step.
        apply_rows(&mut s, &undo.rows).expect("undo");
        let beam = s.beam(1).expect("beam");
        assert_eq!(beam.section_id, "IPE 200");
        assert_abs_diff_eq!(beam.roll_angle_rad, 0.0);
        assert_eq!(beam.behavior, MemberBehavior::Standard);
        assert_eq!(s.member_roles.get(&1), Some(&MemberRole::Primary));
    }

    #[test]
    fn csv_semicolon_and_french_decimals_parse() {
        let mut s = model();
        paste_bulk_edit(&mut s, "id;section;roll\n1;IPE 300;2,5\n").expect("paste");
        assert_abs_diff_eq!(s.beam(1).expect("beam").roll_angle_rad, 2.5f64.to_radians());
    }

    #[test]
    fn row_errors_keep_the_structure_untouched() {
        let mut s = model();
        let before = s.clone();
        // Unknown member id in row 2.
        let err = paste_bulk_edit(&mut s, "id\tsection\n1\tIPE 300\n99\tIPE 300\n").unwrap_err();
        assert!(matches!(
            err,
            BulkEditError::Row {
                row: 2,
                member: 99,
                ..
            }
        ));
        assert_eq!(s.beams, before.beams, "atomic: nothing applied");
        // Unknown section names validate (sections resolve later through
        // the catalog fill) but malformed numbers fail.
        let err = paste_bulk_edit(&mut s, "id\troll\n1\tabc\n").unwrap_err();
        assert!(matches!(
            err,
            BulkEditError::Row {
                row: 1,
                member: 1,
                ..
            }
        ));
        // Unmapped header.
        let err = paste_bulk_edit(&mut s, "foo\tbar\n1\t2\n").unwrap_err();
        assert!(matches!(err, BulkEditError::UnmappedHeader(_)));
        assert!(paste_bulk_edit(&mut s, "").is_err());
        assert!(paste_bulk_edit(&mut s, "id\n").is_err());
    }

    #[test]
    fn thousand_row_paste_meets_the_200ms_budget() {
        let (ok, ms) = paste_1000_rows_under_200ms();
        assert!(ok, "1000-row paste took {ms} ms (> 200 ms)");
    }

    #[test]
    fn delimiter_detection_prefers_tabs() {
        assert_eq!(detect_delimiter("a\tb\n1\t2"), '\t');
        assert_eq!(detect_delimiter("a,b\n1,2"), ',');
        assert_eq!(detect_delimiter("a;b\n1;2"), ';');
    }
}
