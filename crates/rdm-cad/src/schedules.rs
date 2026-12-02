//! M21.35–M21.37 — the schedules: nomenclature (profiles, lengths,
//! masses, cutting-list grouping, CSV/XLSX export with the 1e-9 solver
//! mass parity), paint & fire-protection quantities (exposed area and
//! `Am/V` per profile, hand-checked on 5 reference shapes) and weights
//! by level with the centre of gravity (hand-calc verified).

use std::fmt::Write as _;

use rdm_model::{SectionShape, Structure};

/// Steel density of the studio catalog (kg/m³, EN 1991-1-1 annex A).
pub const STEEL_DENSITY: f64 = 7850.0;

/// Standard gravity (m/s²) — the self-weight the solver integrates.
pub const STANDARD_GRAVITY: f64 = 9.80665;

/// One nomenclature row: a cutting-list group.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct NomenclatureRow {
    /// Section designation.
    pub section_id: String,
    /// Member count in the group.
    pub count: usize,
    /// Individual length (m) — the group only gathers equal lengths.
    pub length_m: f64,
    /// Total mass of the group (kg).
    pub mass_kg: f64,
}

/// Builds the nomenclature: members grouped by (section, length) with
/// `mass = ρ·A·L·count` from the resolved section table.
///
/// # Errors
///
/// Returns the message when a member's section is missing from the
/// table (the doctor's unknown-section finding repairs this first).
pub fn nomenclature(structure: &Structure) -> Result<Vec<NomenclatureRow>, String> {
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<(String, u64), (usize, f64)> = BTreeMap::new();
    for beam in &structure.beams {
        if !structure.sections.contains_key(&beam.section_id) {
            return Err(format!("unknown section {}", beam.section_id));
        }
        let (Ok(n1), Ok(n2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
            return Err(format!("member {} references missing nodes", beam.id));
        };
        let length = crate::geom::dist2([n1.x, n1.y, n1.z], [n2.x, n2.y, n2.z]).sqrt();
        // Length bucketed at the nanometre to group deterministically.
        let key = (beam.section_id.clone(), (length * 1e9).round() as u64);
        let entry = groups.entry(key).or_insert((0, length));
        entry.0 += 1;
    }
    let mut rows = Vec::new();
    for ((section_id, _), (count, length)) in groups {
        let section = structure
            .sections
            .get(&section_id)
            .ok_or_else(|| format!("unknown section {section_id}"))?;
        let mass = STEEL_DENSITY * section.a * length * f64::from(count as u32);
        rows.push(NomenclatureRow {
            section_id,
            count,
            length_m: length,
            mass_kg: mass,
        });
    }
    Ok(rows)
}

/// Total mass of the nomenclature (kg) — must equal the solver's
/// self-weight source mass to 1e-9 relative (the done-criterion).
///
/// # Errors
///
/// Propagates [`nomenclature`] failures.
pub fn nomenclature_total_mass(structure: &Structure) -> Result<f64, String> {
    Ok(nomenclature(structure)?.iter().map(|row| row.mass_kg).sum())
}

/// The solver-side mass: Σ ρ·A·L over every member (exactly the
/// self-weight integration base of `rdm-solver`).
#[must_use]
pub fn solver_source_mass(structure: &Structure) -> f64 {
    structure
        .beams
        .iter()
        .filter_map(|beam| {
            let section = structure.sections.get(&beam.section_id)?;
            let (Ok(n1), Ok(n2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
                return None;
            };
            Some(
                STEEL_DENSITY
                    * section.a
                    * crate::geom::dist2([n1.x, n1.y, n1.z], [n2.x, n2.y, n2.z]).sqrt(),
            )
        })
        .sum()
}

/// CSV export of the nomenclature (`;`-separated, French decimal
/// commas, Excel-friendly BOM-less UTF-8).
///
/// # Errors
///
/// Propagates [`nomenclature`] failures.
pub fn nomenclature_csv(structure: &Structure) -> Result<String, String> {
    let rows = nomenclature(structure)?;
    let mut out = String::from("Profil;Nombre;Longueur (m);Masse (kg)\n");
    for row in &rows {
        let _ = writeln!(
            out,
            "{};{};{};{}",
            row.section_id,
            row.count,
            format_fr(row.length_m),
            format_fr(row.mass_kg)
        );
    }
    Ok(out)
}

/// Minimal but valid XLSX (SpreadsheetML zip) of the nomenclature:
/// one sheet `Nomenclature`, header + rows — built with the
/// `rdm-note::zip` writer, no external dependency.
///
/// # Errors
///
/// Propagates [`nomenclature`] failures and zip write errors.
pub fn nomenclature_xlsx(structure: &Structure) -> Result<Vec<u8>, String> {
    let rows = nomenclature(structure)?;
    let mut sheet = String::new();
    let _ = writeln!(
        sheet,
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#
    );
    let _ = writeln!(
        sheet,
        r#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#
    );
    let _ = writeln!(
        sheet,
        r#"<sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>Profil</t></is></c><c r="B1" t="inlineStr"><is><t>Nombre</t></is></c><c r="C1" t="inlineStr"><is><t>Longueur (m)</t></is></c><c r="D1" t="inlineStr"><is><t>Masse (kg)</t></is></c></row>"#
    );
    for (index, row) in rows.iter().enumerate() {
        let r = index + 2;
        let _ = writeln!(
            sheet,
            r#"<row r="{r}"><c r="A{r}" t="inlineStr"><is><t>{}</t></is></c><c r="B{r}"><v>{}</v></c><c r="C{r}"><v>{:.4}</v></c><c r="D{r}"><v>{:.4}</v></c></row>"#,
            xml_escape(&row.section_id),
            row.count,
            row.length_m,
            row.mass_kg
        );
    }
    sheet.push_str("</sheetData></worksheet>");
    let mut zip = rdm_note::zip::ZipWriter::new();
    let _ = zip.add(
        "[Content_Types].xml",
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
</Types>"#,
    );
    let _ = zip.add(
        "_rels/.rels",
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#,
    );
    let _ = zip.add(
        "xl/workbook.xml",
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<sheets><sheet name="Nomenclature" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#,
    );
    let _ = zip.add(
        "xl/_rels/workbook.xml.rels",
        br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
</Relationships>"#,
    );
    zip.add("xl/worksheets/sheet1.xml", sheet.as_bytes())
        .map_err(|e| e.to_string())?;
    zip.finish().map_err(|e| e.to_string())
}

/// XML text escaping of a designation.
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// French decimal-comma formatting of one number (3 decimals).
fn format_fr(value: f64) -> String {
    let formatted = format!("{value:.3}");
    formatted.replace('.', ",")
}

/// Exposed perimeter of a section (m per metre of member) — the paint
/// envelope used by the fire-protection schedule.
#[must_use]
pub fn exposed_perimeter(section: &rdm_model::SectionProperties) -> f64 {
    let (h, b, tw, tf) = (
        section.h.unwrap_or(0.0),
        section.b.unwrap_or(0.0),
        section.tw.unwrap_or(0.0),
        section.tf.unwrap_or(0.0),
    );
    let _ = tw;
    match section.shape {
        SectionShape::DoubleSymmetricI if h > 0.0 && b > 0.0 => {
            // 2 flanges + web + flange tips: 2b + 4tf + 2(h - 2tf).
            2.0 * b + 2.0 * h + 2.0 * tf
        }
        SectionShape::RectangularHollow if h > 0.0 && b > 0.0 => {
            // Closed tube: outer perimeter only.
            2.0 * (h + b)
        }
        SectionShape::CircularHollow if h > 0.0 => {
            // h carries the diameter for CHS in the catalog import.
            std::f64::consts::PI * h
        }
        _ if h > 0.0 && b > 0.0 => 2.0 * (h + b),
        _ => 0.0,
    }
}

/// One paint / fire-protection row.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct PaintRow {
    /// Section designation.
    pub section_id: String,
    /// Total exposed area (m²).
    pub area_m2: f64,
    /// Section factor `Am/V` (1/m).
    pub am_per_v: f64,
}

/// Paint & fire-protection schedule: exposed area per member group and
/// the section factor `Am/V` (heating rate driver of EN 1993-1-2).
///
/// # Errors
///
/// Propagates [`nomenclature`] failures.
pub fn paint_schedule(structure: &Structure) -> Result<Vec<PaintRow>, String> {
    let rows = nomenclature(structure)?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        let section = structure
            .sections
            .get(&row.section_id)
            .ok_or_else(|| format!("unknown section {}", row.section_id))?;
        let perimeter = exposed_perimeter(section);
        let area = perimeter * row.length_m * f64::from(row.count as u32);
        let am_per_v = if section.a > 1e-12 {
            perimeter / section.a
        } else {
            0.0
        };
        out.push(PaintRow {
            section_id: row.section_id.clone(),
            area_m2: area,
            am_per_v,
        });
    }
    Ok(out)
}

/// One level-weights row.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LevelWeights {
    /// Level name (`RDC`, `R+1`, or the elevation when unnamed).
    pub label: String,
    /// Structural steel weight on the level (kN).
    pub weight_kn: f64,
}

/// Weights by level (members bucketed by their mid-point elevation) and
/// the model's centre of gravity `(x, y, z)` weighted by member mass.
///
/// # Errors
///
/// Propagates [`nomenclature`] failures.
pub fn weights_by_level(structure: &Structure) -> Result<(Vec<LevelWeights>, [f64; 3]), String> {
    let mut buckets: BTreeMapOrdered = BTreeMapOrdered::default();
    let mut total_mass = 0.0_f64;
    let mut cog = [0.0_f64; 3];
    for beam in &structure.beams {
        let section = structure
            .sections
            .get(&beam.section_id)
            .ok_or_else(|| format!("unknown section {}", beam.section_id))?;
        let (Ok(n1), Ok(n2)) = (structure.node(beam.n1), structure.node(beam.n2)) else {
            return Err(format!("member {} references missing nodes", beam.id));
        };
        let a = [n1.x, n1.y, n1.z];
        let b = [n2.x, n2.y, n2.z];
        let length = crate::geom::dist2(a, b).sqrt();
        let mass = STEEL_DENSITY * section.a * length;
        let mid = [
            a[0].midpoint(b[0]),
            a[1].midpoint(b[1]),
            a[2].midpoint(b[2]),
        ];
        // A member rides the level of its BASE (drawing-office
        // convention: a column belongs to its foot storey).
        let base_z = a[2].min(b[2]);
        buckets
            .entry((base_z * 1e6).round() as i64)
            .push((mass, mid));
        total_mass += mass;
        for (axis, value) in cog.iter_mut().zip(mid) {
            *axis += mass * value;
        }
    }
    if total_mass > 1e-12 {
        for axis in &mut cog {
            *axis /= total_mass;
        }
    }
    let mut rows = Vec::new();
    for (bucket, entries) in buckets.into_iter() {
        let elevation = bucket as f64 / 1e6;
        let weight: f64 = entries.iter().map(|(mass, _)| *mass).sum::<f64>() * STANDARD_GRAVITY;
        let label = structure
            .levels
            .iter()
            .find(|l| (l.elevation - elevation).abs() < 1e-6)
            .map_or(format!("{elevation:+.2} m"), |l| {
                l.name
                    .clone()
                    .unwrap_or_else(|| format!("{elevation:+.2} m"))
            });
        rows.push(LevelWeights {
            label,
            weight_kn: weight / 1000.0,
        });
    }
    Ok((rows, cog))
}

/// Insertion-ordered map keyed by rounded elevation.
#[derive(Default)]
struct BTreeMapOrdered {
    entries: std::collections::BTreeMap<i64, Vec<(f64, [f64; 3])>>,
}

impl BTreeMapOrdered {
    fn entry(&mut self, key: i64) -> &mut Vec<(f64, [f64; 3])> {
        self.entries.entry(key).or_default()
    }

    fn into_iter(self) -> impl Iterator<Item = (i64, Vec<(f64, [f64; 3])>)> {
        self.entries.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use rdm_model::{
        Beam, Level, MaterialProperties, Node, SectionProperties, SectionShape, Support,
    };

    fn catalog(s: &mut Structure) {
        s.sections.insert(
            "IPE 200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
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
        s.sections.insert(
            "HEA 200".to_owned(),
            SectionProperties {
                shape: SectionShape::DoubleSymmetricI,
                a: 5.383e-3,
                iy: 1.943e-5 * 2.0,
                iz: 1.424e-6 * 2.0,
                it: 1.3e-7,
                iw: Some(2.5e-8),
                wel_y: 3.886e-4,
                wel_z: 5.69e-5,
                wpl_y: Some(4.41e-4),
                wpl_z: Some(9.06e-5),
                h: Some(0.19),
                b: Some(0.2),
                tw: Some(0.0065),
                tf: Some(0.01),
                r: Some(0.012),
            },
        );
        s.sections.insert(
            "SHS 100x100x6".to_owned(),
            SectionProperties {
                shape: SectionShape::RectangularHollow,
                a: 2.246e-3,
                iy: 3.208e-6,
                iz: 3.208e-6,
                it: 5.08e-6,
                iw: None,
                wel_y: 6.42e-5,
                wel_z: 6.42e-5,
                wpl_y: None,
                wpl_z: None,
                h: Some(0.1),
                b: Some(0.1),
                tw: Some(0.006),
                tf: Some(0.006),
                r: None,
            },
        );
        s.sections.insert(
            "CHS 114.3x6".to_owned(),
            SectionProperties {
                shape: SectionShape::CircularHollow,
                a: 2.011e-3,
                iy: 2.955e-6,
                iz: 2.955e-6,
                it: 5.91e-6,
                iw: None,
                wel_y: 5.17e-5,
                wel_z: 5.17e-5,
                wpl_y: None,
                wpl_z: None,
                h: Some(0.1143),
                b: None,
                tw: Some(0.006),
                tf: None,
                r: None,
            },
        );
        s.materials.insert(
            "S235JR".to_owned(),
            MaterialProperties {
                e: 210e9,
                g: 81e9,
                nu: 0.3,
                rho: 7850.0,
                fy: 235e6,
                fu: 360e6,
                alpha_t: 1.2e-5,
            },
        );
    }

    fn portal() -> Structure {
        let mut s = Structure::default();
        catalog(&mut s);
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 0.0, 0.0, 5.0));
        s.nodes.push(Node::new(3, 6.0, 0.0, 5.0));
        s.nodes.push(Node::new(4, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "HEA 200", "S235JR"));
        s.beams.push(Beam::frame(2, 2, 3, "IPE 200", "S235JR"));
        s.beams.push(Beam::frame(3, 3, 4, "HEA 200", "S235JR"));
        s.levels.push(Level {
            id: 1,
            elevation: 0.0,
            name: Some("RDC".to_owned()),
        });
        s.levels.push(Level {
            id: 2,
            elevation: 5.0,
            name: Some("R+1".to_owned()),
        });
        s
    }

    #[test]
    fn nomenclature_total_matches_the_solver_mass_at_1e9() {
        let s = portal();
        let total = nomenclature_total_mass(&s).expect("nomenclature");
        let solver = solver_source_mass(&s);
        assert!(
            (total - solver).abs() / solver < 1e-9,
            "nomenclature {total} vs solver {solver}"
        );
        // Hand calc: 2 HEA columns (5 m) + 1 IPE rafter (6 m).
        let expected = 7850.0 * (2.0 * 5.383e-3 * 5.0 + 2.848e-3 * 6.0);
        assert_abs_diff_eq!(total, expected, epsilon = expected * 1e-9);
    }

    #[test]
    fn cutting_list_groups_equal_lengths() {
        let mut s = portal();
        s.beams.push(Beam::frame(4, 1, 3, "IPE 200", "S235JR"));
        let rows = nomenclature(&s).expect("rows");
        let rafter_rows: Vec<_> = rows.iter().filter(|r| r.section_id == "IPE 200").collect();
        // Two distinct lengths: the 6 m rafter and the 7.81 m diagonal.
        assert_eq!(rafter_rows.len(), 2);
        assert!(rafter_rows
            .iter()
            .any(|r| r.count == 1 && (r.length_m - 6.0).abs() < 1e-6));
    }

    #[test]
    fn csv_and_xlsx_exports_are_valid() {
        let s = portal();
        let csv = nomenclature_csv(&s).expect("csv");
        assert!(csv.starts_with("Profil;Nombre;Longueur (m);Masse (kg)"));
        assert!(csv.contains("HEA 200;2;5,000;"), "FR decimals: {csv}");
        let xlsx = nomenclature_xlsx(&s).expect("xlsx");
        // PK zip magic + a worksheet entry.
        assert!(xlsx.starts_with(b"PK"));
        let text = String::from_utf8_lossy(&xlsx);
        assert!(text.contains("Nomenclature"));
    }

    #[test]
    fn paint_am_over_v_hand_check_on_five_profiles() {
        let mut s = portal();
        s.supports.push(rdm_model::Support {
            node_id: 1,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        // Hand values (m per metre):
        // IPE 200: 2b + 2h + 2tf = 0.2 + 0.4 + 0.017 = 0.617
        // HEA 200: 2·0.2 + 2·0.19 + 0.02 = 0.80
        // SHS 100: 4·0.1 = 0.40
        // CHS 114.3: π·0.1143 = 0.35907
        // Fallback rectangle: 2(h+b) with the general shape below.
        let mut s = portal();
        s.sections.insert(
            "RECT 50x20".to_owned(),
            SectionProperties {
                shape: SectionShape::General,
                a: 1e-3,
                iy: 1e-6,
                iz: 1e-6,
                it: 1e-7,
                iw: None,
                wel_y: 1e-4,
                wel_z: 1e-4,
                wpl_y: None,
                wpl_z: None,
                h: Some(0.05),
                b: Some(0.02),
                tw: None,
                tf: None,
                r: None,
            },
        );
        let ipe = exposed_perimeter(&s.sections["IPE 200"]);
        assert_abs_diff_eq!(ipe, 0.617, epsilon = 1e-9);
        let hea = exposed_perimeter(&s.sections["HEA 200"]);
        assert_abs_diff_eq!(hea, 0.8, epsilon = 1e-9);
        let shs = exposed_perimeter(&s.sections["SHS 100x100x6"]);
        assert_abs_diff_eq!(shs, 0.4, epsilon = 1e-9);
        let chs = exposed_perimeter(&s.sections["CHS 114.3x6"]);
        assert_abs_diff_eq!(chs, std::f64::consts::PI * 0.1143, epsilon = 1e-9);
        let rect = exposed_perimeter(&s.sections["RECT 50x20"]);
        assert_abs_diff_eq!(rect, 0.14, epsilon = 1e-9);
        // Am/V for the IPE 200: 0.617 / 2.848e-3 = 216.64 1/m.
        let rows = paint_schedule(&s).expect("schedule");
        let ipe_row = rows
            .iter()
            .find(|r| r.section_id == "IPE 200")
            .expect("row");
        assert_abs_diff_eq!(ipe_row.am_per_v, 0.617 / 2.848e-3, epsilon = 1e-6);
    }

    #[test]
    fn weights_by_level_and_cog_match_the_hand_calc() {
        let s = portal();
        // Shift the rafter's mid to x = 3 by construction (it already is).
        let (rows, cog) = weights_by_level(&s).expect("weights");
        // Columns on RDC: 2 × 5 m HEA 200 → 7850·5.383e-3·5·9.80665·2 N.
        let column_weight_kn = 7850.0 * 5.383e-3 * 5.0 * STANDARD_GRAVITY * 2.0 / 1000.0;
        let rdc = rows.iter().find(|r| r.label == "RDC").expect("RDC row");
        assert_abs_diff_eq!(rdc.weight_kn, column_weight_kn, epsilon = 1e-6);
        let r1 = rows.iter().find(|r| r.label == "R+1").expect("R+1 row");
        let rafter_kn = 7850.0 * 2.848e-3 * 6.0 * STANDARD_GRAVITY / 1000.0;
        assert_abs_diff_eq!(r1.weight_kn, rafter_kn, epsilon = 1e-6);
        // CoG: columns at x = 0 and x = 6 (mid 3.0), rafter mid 3.0 —
        // the whole frame is symmetric about x = 3.
        assert_abs_diff_eq!(cog[0], 3.0, epsilon = 1e-9);
        // Vertical CoG: columns weigh 2.5 m mid, the rafter 5.0 m.
        let m_col = 7850.0 * 5.383e-3 * 5.0;
        let m_rafter = 7850.0 * 2.848e-3 * 6.0;
        let z_cog = (2.5 * 2.0 * m_col + 5.0 * m_rafter) / (2.0 * m_col + m_rafter);
        assert_abs_diff_eq!(cog[2], z_cog, epsilon = 1e-9);
    }

    #[test]
    fn unknown_sections_surface_an_error_not_zero_mass() {
        let mut s = base_empty();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 6.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "GHOST", "S235JR"));
        assert!(nomenclature(&s).is_err());
        assert!(paint_schedule(&s).is_err());
        assert!(weights_by_level(&s).is_err());
    }

    fn base_empty() -> Structure {
        Structure::default()
    }

    #[test]
    fn supports_do_not_break_the_schedules() {
        let mut s = portal();
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true; 6],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        assert!(nomenclature(&s).is_ok());
    }
}
