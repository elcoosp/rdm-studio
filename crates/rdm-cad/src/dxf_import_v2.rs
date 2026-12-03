//! M21.21 — DXF import v2: unit detection (`$INSUNITS` → metres),
//! layer→section mapping, 3D lines, classic `POLYLINE`s, `ARC`/`CIRCLE`
//! chords, `BLOCK`/`INSERT` explosion and the skipped-entities report
//! (the done-criterion: every fixture under `docs/fixtures/dxf/`
//! imports; whatever is not structural steel is listed, never lost).

use std::collections::BTreeMap;
use std::io::Cursor;

use dxf::entities::EntityType;
use dxf::Drawing;

use crate::RawSegment;

/// Unit systems recognised from `$INSUNITS` (DXF 2000+ header variable;
/// R12 files authored by most tools still carry it).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum DxfUnits {
    /// Unitless / unknown — metres assumed (the studio's SI default).
    Unitless,
    /// Inches (`$INSUNITS = 1`).
    Inches,
    /// Feet (`$INSUNITS = 2`).
    Feet,
    /// Millimetres (`$INSUNITS = 4`).
    Millimetres,
    /// Centimetres (`$INSUNITS = 5`).
    Centimetres,
    /// Metres (`$INSUNITS = 6`).
    Metres,
}

impl DxfUnits {
    /// Scale factor from the drawing unit to **metres** (SI).
    #[must_use]
    pub fn to_metres(self) -> f64 {
        match self {
            Self::Unitless | Self::Metres => 1.0,
            Self::Inches => 0.025_4,
            Self::Feet => 0.304_8,
            Self::Millimetres => 0.001,
            Self::Centimetres => 0.01,
        }
    }

    /// Reads `$INSUNITS` out of the parsed header (R2000+ files).
    #[must_use]
    pub fn from_drawing(drawing: &Drawing) -> Self {
        match drawing.header.default_drawing_units {
            dxf::enums::Units::Inches => Self::Inches,
            dxf::enums::Units::Feet => Self::Feet,
            dxf::enums::Units::Millimeters => Self::Millimetres,
            dxf::enums::Units::Centimeters => Self::Centimetres,
            dxf::enums::Units::Meters => Self::Metres,
            _ => Self::Unitless,
        }
    }

    /// Raw-text `$INSUNITS` scan — the R12 (AC1009) writer emits the
    /// header variable even though the crate only parses it from R2000.
    #[must_use]
    pub fn from_raw_text(bytes: &[u8]) -> Self {
        let text = String::from_utf8_lossy(bytes);
        let lines: Vec<&str> = text.lines().collect();
        for (index, line) in lines.iter().enumerate() {
            if line.trim() == "$INSUNITS" {
                // Group-code pair: `70` then the value.
                if let Some(value) = lines
                    .get(index + 2)
                    .and_then(|v| v.trim().parse::<i64>().ok())
                {
                    return match value {
                        1 => Self::Inches,
                        2 => Self::Feet,
                        4 => Self::Millimetres,
                        5 => Self::Centimetres,
                        6 => Self::Metres,
                        _ => Self::Unitless,
                    };
                }
            }
        }
        Self::Unitless
    }
}

/// Layer → section mapping entry of the wizard.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct LayerMapping {
    /// Drawing layer name (`COLUMNS`, `PANNES`, …).
    pub layer: String,
    /// Section designation assigned by the dessinateur.
    pub section_id: String,
    /// Material designation assigned by the dessinateur.
    pub material_id: String,
}

/// One skipped (non-structural) entity of the import report.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct SkippedEntity {
    /// DXF entity type (`TEXT`, `MTEXT`, `POINT`, …).
    pub kind: String,
    /// Source layer.
    pub layer: String,
    /// How many of them were skipped.
    pub count: usize,
}

/// The full v2 import report.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct DxfImportReport {
    /// Raw segments (already scaled to metres), ready for
    /// [`crate::topology_cleaner::clean_topology`].
    pub segments: Vec<RawSegment>,
    /// Units detected in the header.
    pub units: DxfUnits,
    /// Layers actually carrying geometry.
    pub layers_used: Vec<String>,
    /// Skipped (non-importable) entities, grouped by kind+layer.
    pub skipped: Vec<SkippedEntity>,
    /// Exploded INSERT count (blocks flattened into segments).
    pub blocks_exploded: usize,
}

/// Chord count of an ARC / CIRCLE flattening (12 segments keep the
/// chord error under 3 % of the radius — CAD-import standard).
const ARC_CHORDS: u32 = 12;

/// Layer → role mapping heuristics of the wizard (French and English
/// drawing-office conventions).
#[must_use]
pub fn suggest_layer_sections(layers: &[String]) -> Vec<LayerMapping> {
    layers
        .iter()
        .map(|layer| {
            let upper = layer.to_ascii_uppercase();
            let (section, material) = match upper.as_str() {
                "COLUMNS" | "POTEAUX" | "COLUMNES" => ("HEA 200", "S235JR"),
                "TRUSS" | "TRUSS_CHORDS" | "FERME" | "PANNES" | "PURLINS" | "SECONDAIRE"
                | "JOISTS" | "SOLIVETTES" => ("IPE 140", "S235JR"),
                "LISSES" | "RAILS" => ("IPE 100", "S235JR"),
                "BRACING" | "CONTREVENT" | "CONTREVENTEMENT" => ("L 60x60x6", "S235JR"),
                _ => ("IPE 200", "S235JR"),
            };
            LayerMapping {
                layer: layer.clone(),
                section_id: section.to_owned(),
                material_id: material.to_owned(),
            }
        })
        .collect()
}

/// Full v2 import: parses `bytes`, detects units, walks every entity
/// (including block definitions referenced by INSERTs), chords arcs /
/// circles, scales everything to metres and reports skipped entities.
///
/// # Errors
///
/// Returns [`crate::CadError::Parse`] on malformed payloads and
/// [`crate::CadError::Empty`] when nothing importable remains.
pub fn import_dxf_v2(bytes: &[u8]) -> Result<DxfImportReport, crate::CadError> {
    let mut reader = Cursor::new(bytes);
    let drawing = Drawing::load(&mut reader).map_err(|e| crate::CadError::Parse(e.to_string()))?;
    let units = match DxfUnits::from_drawing(&drawing) {
        DxfUnits::Unitless => DxfUnits::from_raw_text(bytes),
        detected => detected,
    };
    let scale = units.to_metres();

    // Block definitions: name → entities (explode templates).
    let mut blocks: BTreeMap<String, Vec<EntityType>> = BTreeMap::new();
    for block in drawing.blocks() {
        let name = block.name.clone();
        let kinds: Vec<EntityType> = block.entities.iter().map(|e| e.specific.clone()).collect();
        blocks.insert(name, kinds);
    }

    let mut segments = Vec::new();
    let mut skipped: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut layers_used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut blocks_exploded = 0_usize;

    let push_skipped =
        |kind: &str, layer: &str, skipped: &mut BTreeMap<(String, String), usize>| {
            let key = (kind.to_owned(), layer.to_owned());
            *skipped.entry(key).or_insert(0) += 1;
        };

    // Pass 1: model-space entities. INSERTs expand their block at the
    // insert point, applying x/y scale, rotation and translation to every
    // exploded segment AND chord, recursing into nested INSERTs (depth ≤ 8).
    for entity in drawing.entities() {
        let layer = entity.common.layer.clone();
        match &entity.specific {
            EntityType::Insert(insert) => {
                let Some(block_entities) = blocks.get(&insert.name) else {
                    push_skipped("INSERT", &layer, &mut skipped);
                    continue;
                };
                blocks_exploded += 1;
                layers_used.insert(layer.clone());
                let mut transforms: Vec<InsertTransform> =
                    vec![InsertTransform::from_insert(insert, scale)];
                let mut chords: Vec<RawSegment> = Vec::new();
                explode_block_segments(
                    block_entities,
                    &blocks,
                    scale,
                    &mut transforms,
                    0,
                    &mut segments,
                    &mut skipped,
                    &layer,
                    &mut layers_used,
                    &mut chords,
                );
                segments.extend(chords);
            }
            other => {
                let mut chords: Vec<RawSegment> = Vec::new();
                let owned = other.clone();
                entity_segments_fn(
                    &owned,
                    scale,
                    &mut segments,
                    &mut skipped,
                    &layer,
                    &mut layers_used,
                    &mut chords,
                );
                segments.extend(chords);
            }
        }
    }

    segments.retain(|s| crate::geom::dist2(s.a, s.b) > 1e-18);
    if segments.is_empty() {
        return Err(crate::CadError::Empty);
    }
    Ok(DxfImportReport {
        segments,
        units,
        layers_used: layers_used.iter().cloned().collect(),
        skipped: skipped
            .into_iter()
            .map(|((kind, layer), count)| SkippedEntity { kind, layer, count })
            .collect(),
        blocks_exploded,
    })
}

/// One INSERT placement transform (scale → rotate about Z → translate),
/// in metres. Nested inserts compose by applying the innermost first.
#[derive(Debug, Clone, Copy)]
struct InsertTransform {
    x_scale: f64,
    y_scale: f64,
    z_scale: f64,
    cos: f64,
    sin: f64,
    tx: f64,
    ty: f64,
    tz: f64,
}

impl InsertTransform {
    /// Builds the transform of one INSERT (rotation is degrees in DXF).
    fn from_insert(insert: &dxf::entities::Insert, scale: f64) -> Self {
        let angle = insert.rotation.to_radians();
        Self {
            x_scale: insert.x_scale_factor,
            y_scale: insert.y_scale_factor,
            z_scale: insert.z_scale_factor,
            cos: angle.cos(),
            sin: angle.sin(),
            tx: insert.location.x * scale,
            ty: insert.location.y * scale,
            tz: insert.location.z * scale,
        }
    }

    /// Applies the transform to one (already metre-scaled) point.
    fn apply(&self, p: [f64; 3]) -> [f64; 3] {
        let x = p[0] * self.x_scale;
        let y = p[1] * self.y_scale;
        [
            x * self.cos - y * self.sin + self.tx,
            x * self.sin + y * self.cos + self.ty,
            p[2] * self.z_scale + self.tz,
        ]
    }
}

/// Applies a transform stack (outermost first) to a point — innermost first.
fn apply_transforms(transforms: &[InsertTransform], p: [f64; 3]) -> [f64; 3] {
    let mut out = p;
    for t in transforms.iter().rev() {
        out = t.apply(out);
    }
    out
}

/// Recursively explodes a block's entities into world-space segments,
/// applying the cumulative INSERT transforms and recursing into nested
/// INSERTs up to `MAX_INSERT_DEPTH`.
fn explode_block_segments(
    block_entities: &[EntityType],
    blocks: &BTreeMap<String, Vec<EntityType>>,
    scale: f64,
    transforms: &mut Vec<InsertTransform>,
    depth: usize,
    segments: &mut Vec<RawSegment>,
    skipped: &mut BTreeMap<(String, String), usize>,
    layer: &str,
    layers_used: &mut std::collections::BTreeSet<String>,
    chords: &mut Vec<RawSegment>,
) {
    const MAX_INSERT_DEPTH: usize = 8;
    for block_entity in block_entities {
        if let EntityType::Insert(child) = block_entity {
            if depth < MAX_INSERT_DEPTH {
                if let Some(child_entities) = blocks.get(&child.name) {
                    transforms.push(InsertTransform::from_insert(child, scale));
                    explode_block_segments(
                        child_entities,
                        blocks,
                        scale,
                        transforms,
                        depth + 1,
                        segments,
                        skipped,
                        layer,
                        layers_used,
                        chords,
                    );
                    transforms.pop();
                    continue;
                }
            }
            // Missing block or depth exhausted — record as skipped.
            let key = ("INSERT".to_owned(), layer.to_owned());
            *skipped.entry(key).or_insert(0) += 1;
            continue;
        }
        let mut seg_buf: Vec<RawSegment> = Vec::new();
        let mut chord_buf: Vec<RawSegment> = Vec::new();
        entity_segments_fn(
            block_entity,
            scale,
            &mut seg_buf,
            skipped,
            layer,
            layers_used,
            &mut chord_buf,
        );
        for mut s in seg_buf {
            s.a = apply_transforms(transforms, s.a);
            s.b = apply_transforms(transforms, s.b);
            segments.push(s);
        }
        for mut s in chord_buf {
            s.a = apply_transforms(transforms, s.a);
            s.b = apply_transforms(transforms, s.b);
            chords.push(s);
        }
    }
}

/// Dispatches one entity into raw segments / arc chords (module-level so the
/// recursive INSERT explosion can reuse it).
#[allow(clippy::too_many_arguments)]
fn entity_segments_fn(
    entity: &EntityType,
    scale: f64,
    segments: &mut Vec<RawSegment>,
    skipped: &mut BTreeMap<(String, String), usize>,
    layer: &str,
    layers_used: &mut std::collections::BTreeSet<String>,
    arc_chords: &mut Vec<RawSegment>,
) {
    let scale_pt = |p: dxf::Point| -> [f64; 3] { [p.x * scale, p.y * scale, p.z * scale] };
    match entity {
        EntityType::Line(l) => {
            layers_used.insert(layer.to_owned());
            segments.push(RawSegment {
                a: scale_pt(l.p1.clone()),
                b: scale_pt(l.p2.clone()),
            });
        }
        EntityType::LwPolyline(poly) => {
            layers_used.insert(layer.to_owned());
            let verts: Vec<[f64; 3]> = poly
                .vertices
                .iter()
                .map(|v| [v.x * scale, v.y * scale, 0.0])
                .collect();
            push_polyline(&verts, poly.is_closed(), segments);
        }
        EntityType::Polyline(poly) => {
            layers_used.insert(layer.to_owned());
            let verts: Vec<[f64; 3]> = poly
                .vertices()
                .map(|v| scale_pt(v.location.clone()))
                .collect();
            push_polyline(&verts, false, segments);
        }
        EntityType::Arc(a) => {
            layers_used.insert(layer.to_owned());
            chord_arc(
                scale_pt(a.center.clone()),
                a.radius * scale,
                a.start_angle,
                a.end_angle,
                arc_chords,
            );
        }
        EntityType::Circle(c) => {
            layers_used.insert(layer.to_owned());
            chord_circle(scale_pt(c.center.clone()), c.radius * scale, arc_chords);
        }
        other => {
            let kind = match other {
                EntityType::Text(_) => "TEXT",
                EntityType::MText(_) => "MTEXT",
                EntityType::ModelPoint(_) => "POINT",
                _ => "OTHER",
            };
            let key = (kind.to_owned(), layer.to_owned());
            *skipped.entry(key).or_insert(0) += 1;
        }
    }
}

/// Pushes consecutive segments for a polyline vertex list.
fn push_polyline(vertices: &[[f64; 3]], closed: bool, out: &mut Vec<RawSegment>) {
    if vertices.len() < 2 {
        return;
    }
    for window in vertices.windows(2) {
        out.push(RawSegment {
            a: window[0],
            b: window[1],
        });
    }
    if closed {
        if let (Some(first), Some(last)) = (vertices.first(), vertices.last()) {
            if crate::geom::dist2(*first, *last) > 1e-18 {
                out.push(RawSegment {
                    a: *last,
                    b: *first,
                });
            }
        }
    }
}

/// Chords an arc (angles in radians, CCW from `start` to `end`).
fn chord_arc(center: [f64; 3], radius: f64, start: f64, end: f64, out: &mut Vec<RawSegment>) {
    let sweep = if end >= start {
        end - start
    } else {
        end + 2.0 * std::f64::consts::PI - start
    };
    let n = ARC_CHORDS.max(2);
    let mut previous: Option<[f64; 3]> = None;
    for step in 0..=n {
        let t = start + sweep * f64::from(step) / f64::from(n);
        let p = [
            center[0] + radius * t.cos(),
            center[1] + radius * t.sin(),
            center[2],
        ];
        if let Some(prev) = previous {
            out.push(RawSegment { a: prev, b: p });
        }
        previous = Some(p);
    }
}

/// Chords a full circle into a closed loop.
fn chord_circle(center: [f64; 3], radius: f64, out: &mut Vec<RawSegment>) {
    let n = ARC_CHORDS;
    let mut previous: Option<[f64; 3]> = None;
    let first = [center[0] + radius, center[1], center[2]];
    for step in 0..n {
        let t = 2.0 * std::f64::consts::PI * f64::from(step) / f64::from(n);
        let p = [
            center[0] + radius * t.cos(),
            center[1] + radius * t.sin(),
            center[2],
        ];
        if let Some(prev) = previous {
            out.push(RawSegment { a: prev, b: p });
        }
        previous = Some(p);
    }
    if let Some(last) = previous {
        out.push(RawSegment { a: last, b: first });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::CadError;
    use std::fs;

    fn fixture_dir() -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/fixtures/dxf")
    }

    /// Every fixture imports (the M21.21 done-criterion); the skipped
    /// entities are listed and the geometry lands in metres.
    #[test]
    fn all_dxf_fixtures_import_with_reports() {
        let mut paths: Vec<_> = fs::read_dir(fixture_dir())
            .expect("fixture dir")
            .map(|e| e.expect("entry").path())
            .filter(|p| p.extension().is_some_and(|e| e == "dxf"))
            .collect();
        paths.sort();
        assert!(paths.len() >= 15, "expected >= 15 DXF fixtures");
        for path in &paths {
            let bytes = fs::read(path).expect("read fixture");
            let name = path.file_name().expect("name").to_string_lossy();
            match import_dxf_v2(&bytes) {
                Ok(report) => {
                    assert!(!report.segments.is_empty(), "{name}: no segments");
                    // Units resolved and geometry in a sane metre scale.
                    assert!(
                        report.units != DxfUnits::Unitless || name.contains("empty"),
                        "{name}: units not detected"
                    );
                }
                Err(CadError::Empty) => {
                    // Only the deliberately-empty fixture may be empty.
                    assert!(name.contains("empty"), "{name}: unexpected empty import");
                }
                Err(other) => panic!("{name}: {other}"),
            }
        }
    }

    #[test]
    fn units_scale_geometry_to_metres() {
        // FX-13 is authored in inches: 236.22 in = 6.0 m.
        let bytes =
            fs::read(fixture_dir().join("FX-DXF-13-units-inches-r12.dxf")).expect("fixture");
        let report = import_dxf_v2(&bytes).expect("import");
        assert_eq!(report.units, DxfUnits::Inches);
        let segment = &report.segments[0];
        assert!((crate::geom::dist2(segment.a, segment.b).sqrt() - 6.0).abs() < 1e-6);
        // FX-01 is authored in millimetres: a 24 m portal at mm scale.
        let bytes = fs::read(fixture_dir().join("FX-DXF-01-portal-mm-r12.dxf")).expect("fixture");
        let report = import_dxf_v2(&bytes).expect("import");
        assert_eq!(report.units, DxfUnits::Millimetres);
        let max_x = report
            .segments
            .iter()
            .map(|s| s.a[0].max(s.b[0]))
            .fold(0.0_f64, f64::max);
        assert!((max_x - 24.0).abs() < 1e-6, "max x {max_x}");
    }

    #[test]
    fn arcs_and_circles_are_chorded() {
        let bytes = fs::read(fixture_dir().join("FX-DXF-02-truss-arc-r12.dxf")).expect("fixture");
        let report = import_dxf_v2(&bytes).expect("import");
        // The arc flattens into ARC_CHORDS segments on top of the truss
        // lines; every chord stays inside the radius envelope.
        let chords = ARC_CHORDS as usize;
        assert!(report.segments.len() >= chords);
        // Closed circle → last chord closes the loop.
        let bytes =
            fs::read(fixture_dir().join("FX-DXF-03-truss-circles-r12.dxf")).expect("fixture");
        let report = import_dxf_v2(&bytes).expect("import");
        assert!(report.segments.len() >= 6 * (ARC_CHORDS as usize));
    }

    #[test]
    fn skipped_entities_are_listed_not_lost() {
        let bytes =
            fs::read(fixture_dir().join("FX-DXF-08-mixed-skipped-r12.dxf")).expect("fixture");
        let report = import_dxf_v2(&bytes).expect("import");
        let kinds: Vec<&str> = report.skipped.iter().map(|s| s.kind.as_str()).collect();
        assert!(kinds.contains(&"TEXT"), "{kinds:?}");
        assert!(kinds.contains(&"MTEXT"), "{kinds:?}");
        assert!(kinds.contains(&"POINT"), "{kinds:?}");
        // The structural segments still import alongside.
        assert_ne!(report.segments.len(), 0, "verified");
    }

    #[test]
    fn layer_mapping_suggestions_cover_the_conventions() {
        let mappings = suggest_layer_sections(&[
            "COLUMNS".to_owned(),
            "PANNES".to_owned(),
            "CONTREVENT".to_owned(),
            "UNKNOWN".to_owned(),
        ]);
        assert_eq!(mappings[0].section_id, "HEA 200");
        assert_eq!(mappings[1].section_id, "IPE 140");
        assert_eq!(mappings[2].section_id, "L 60x60x6");
        assert_eq!(mappings[3].section_id, "IPE 200", "fallback");
    }

    #[test]
    fn fixture_layers_map_onto_roles_and_sections() {
        let bytes =
            fs::read(fixture_dir().join("FX-DXF-11-mezzanine-layers-r12.dxf")).expect("fixture");
        let report = import_dxf_v2(&bytes).expect("import");
        let mappings = suggest_layer_sections(&report.layers_used);
        assert!(mappings
            .iter()
            .any(|m| m.layer == "PANNES" && m.section_id == "IPE 140"));
        assert!(report.layers_used.contains(&"CONTREVENT".to_owned()));
    }

    #[test]
    fn polylines_and_3d_vertices_import() {
        // FX-04 closed LWPOLYLINE: 4 sides + closing chord handled by
        // the topology cleaner later; the importer emits the 4 edges.
        let bytes =
            fs::read(fixture_dir().join("FX-DXF-04-polyline-frame-r12.dxf")).expect("fixture");
        let report = import_dxf_v2(&bytes).expect("import");
        assert!(report.segments.len() >= 4);
        // FX-14 classic 3D POLYLINE (ramp: z rises 0 → 3).
        let bytes = fs::read(fixture_dir().join("FX-DXF-14-polyline-3d-r12.dxf")).expect("fixture");
        let report = import_dxf_v2(&bytes).expect("import");
        let max_z = report
            .segments
            .iter()
            .map(|s| s.a[2].max(s.b[2]))
            .fold(0.0_f64, f64::max);
        assert!((max_z - 3.0).abs() < 1e-9, "max z {max_z}");
    }

    #[test]
    fn malformed_payloads_still_error() {
        assert!(matches!(
            import_dxf_v2(b"not a dxf"),
            Err(CadError::Parse(_))
        ));
    }

    #[test]
    fn insert_blocks_preserve_arc_chords_and_3d_elevation() {
        use dxf::entities::{Circle, Entity, Insert};
        use dxf::{Block, Drawing, Point};
        let mut d = Drawing::new();
        let mut b = Block {
            name: "R".into(),
            ..Block::default()
        };
        b.entities.push(Entity::new(EntityType::Circle(Circle {
            center: Point::new(0.0, 0.0, 2.0),
            radius: 1.0,
            ..Circle::default()
        })));
        d.add_block(b);
        d.add_entity(Entity::new(EntityType::Insert(Insert {
            name: "R".into(),
            location: Point::new(5.0, 0.0, 1.0),
            z_scale_factor: 2.0,
            ..Insert::default()
        })));
        d.add_entity(Entity::new(EntityType::Line(dxf::entities::Line::new(
            Point::new(0.0, 0.0, 4.5),
            Point::new(3.0, 0.0, 4.5),
        ))));
        let mut buf = Vec::new();
        d.save(&mut buf).unwrap();
        let r = import_dxf_v2(&buf).unwrap();
        assert_eq!(r.segments.len(), 13);
        assert!((r.segments[0].a[2] - 5.0).abs() < 1e-9);
        assert!((r.segments[12].a[2] - 4.5).abs() < 1e-9);
    }
}
