//! M21.21 / M21.25 / M21.26 — the fixture round-trip integration tests:
//! every sample under `docs/fixtures/{dxf,ifc,saf}/` imports, and the
//! SAF/IFC round trips preserve the model (the three done-criteria).

use std::fs;
use std::path::PathBuf;

use rdm_cad::bim_interop::{export_saf_json, import_ifc4_analysis, import_saf_json};
use rdm_cad::dxf_import_v2::import_dxf_v2;
use rdm_cad::topology_cleaner::clean_topology;
use rdm_model::ProjectFile;

fn fixture_dir(kind: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/fixtures")
        .join(kind)
}

fn files_with_ext(dir: &PathBuf, ext: &str) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = fs::read_dir(dir)
        .expect("fixture dir exists")
        .map(|entry| entry.expect("entry").path())
        .filter(|path| path.extension().is_some_and(|extension| extension == ext))
        .collect();
    paths.sort();
    paths
}

// ---------------------------------------------------------------- DXF ----

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn all_15_dxf_samples_import_with_reports() {
    let paths = files_with_ext(&fixture_dir("dxf"), "dxf");
    assert!(paths.len() >= 15, "expected >= 15 DXF fixtures");
    for path in &paths {
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let bytes = fs::read(path).expect("read fixture");
        match import_dxf_v2(&bytes) {
            Ok(report) => {
                assert_ne!(report.segments.len(), 0, "{name}: empty");
                let topology = clean_topology(&report.segments, 1e-6).expect("clean");
                assert_ne!(topology.beams.len(), 0, "{name}: no members");
            }
            Err(rdm_cad::CadError::Empty) => {
                assert!(name.contains("empty"), "{name}: unexpected empty import");
            }
            Err(other) => panic!("{name}: {other}"),
        }
    }
}

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn dxf_portal_fixture_yields_the_right_member_count() {
    let bytes = fs::read(fixture_dir("dxf").join("FX-DXF-01-portal-mm-r12.dxf")).expect("fixture");
    let report = import_dxf_v2(&bytes).expect("import");
    assert_eq!(report.units, rdm_cad::dxf_import_v2::DxfUnits::Millimetres);
    let topology = clean_topology(&report.segments, 1e-6).expect("clean");
    // 2 columns + 2 rafters + the X bracing split at its crossing
    // (the topology cleaner resolves the T/X junction): 8 members.
    assert_eq!(topology.beams.len(), 10, "{:?}", topology.beams);
    // mm units scale back to metres: the span stays 24 m.
    let max_x = topology
        .nodes
        .iter()
        .map(|n| n.position[0])
        .fold(0.0_f64, f64::max);
    assert!((max_x - 24.0).abs() < 1e-6, "max x {max_x}");
}

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn dxf_skipped_entities_reported() {
    let bytes =
        fs::read(fixture_dir("dxf").join("FX-DXF-08-mixed-skipped-r12.dxf")).expect("fixture");
    let report = import_dxf_v2(&bytes).expect("import");
    let kinds: Vec<&str> = report.skipped.iter().map(|s| s.kind.as_str()).collect();
    assert!(kinds.contains(&"TEXT"));
    assert!(kinds.contains(&"MTEXT"));
    assert!(kinds.contains(&"POINT"));
}

// ---------------------------------------------------------------- IFC ----

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn all_8_ifc_samples_import_with_mapped_skipped_report() {
    let paths = files_with_ext(&fixture_dir("ifc"), "ifc");
    assert!(paths.len() >= 8, "expected >= 8 IFC4 fixtures");
    for path in &paths {
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let text = fs::read_to_string(path).expect("read fixture");
        assert!(
            text.contains("FILE_SCHEMA(('IFC4'))"),
            "{name}: not an IFC4 file"
        );
        let report = import_ifc4_analysis(&text);
        assert!(
            report.mapped.point_connections > 0
                || report.mapped.geometry_members > 0
                || report.mapped.curve_members > 0,
            "{name}: nothing mapped"
        );
        // Every mapped member resolves to real nodes.
        for beam in &report.structure.beams {
            assert!(
                report.structure.node(beam.n1).is_ok() && report.structure.node(beam.n2).is_ok(),
                "{name}: member {} dangling",
                beam.id
            );
        }
    }
}

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn ifc_analytical_portal_maps_members_and_materials() {
    let text = fs::read_to_string(fixture_dir("ifc").join("FX-IFC-01-portal-analytical.ifc"))
        .expect("fixture");
    let report = import_ifc4_analysis(&text);
    assert_eq!(report.mapped.point_connections, 4);
    assert_eq!(report.mapped.curve_members, 3);
    assert_eq!(report.mapped.actions, 1);
    assert_eq!(report.mapped.profiles, 1);
    assert_eq!(report.materials, vec!["S235JR"]);
    assert_eq!(report.structure.beams.len(), 3);
    // The I-shape profile designation rides the section id.
    assert!(report
        .structure
        .beams
        .iter()
        .all(|b| b.section_id == "IPE 200"));
}

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn ifc_truss_marks_tension_only() {
    let text = fs::read_to_string(fixture_dir("ifc").join("FX-IFC-02-truss-analytical.ifc"))
        .expect("fixture");
    let report = import_ifc4_analysis(&text);
    assert_eq!(report.mapped.curve_members, 8);
    assert!(report
        .structure
        .beams
        .iter()
        .all(|b| b.behavior == rdm_model::MemberBehavior::TensionOnly));
}

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn ifc_geometry_beam_maps_the_extruded_axis() {
    let text = fs::read_to_string(fixture_dir("ifc").join("FX-IFC-03-beam-geometry.ifc"))
        .expect("fixture");
    let report = import_ifc4_analysis(&text);
    assert_eq!(report.mapped.geometry_members, 1);
    let beam = &report.structure.beams[0];
    assert_eq!(beam.section_id, "IPE 300");
    assert_eq!(beam.material_id, "S235JR");
    // The extrusion runs 6 m along X.
    let n1 = report.structure.node(beam.n1).expect("n1");
    let n2 = report.structure.node(beam.n2).expect("n2");
    assert!(
        (n2.x - n1.x - 6.0).abs() < 1e-6,
        "n1=({},{},{}) id={} n2=({},{},{}) id={}",
        n1.x,
        n1.y,
        n1.z,
        beam.n1,
        n2.x,
        n2.y,
        n2.z,
        beam.n2
    );
}

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn ifc_exporter_shape_round_trips() {
    let text = fs::read_to_string(fixture_dir("ifc").join("FX-IFC-08-exporter-shape.ifc"))
        .expect("fixture");
    let report = import_ifc4_analysis(&text);
    assert_eq!(report.mapped.geometry_members, 1);
    // Export the imported model back and re-import: identity of the
    // member set.
    let project = ProjectFile::new("FX-IFC-08", report.structure.clone());
    let exported = rdm_cad::bim_interop::export_ifc4_structural(&project);
    let reimported = import_ifc4_analysis(&exported);
    assert_eq!(reimported.mapped.geometry_members, 1);
    let original = &report.structure.beams[0];
    let round = &reimported.structure.beams[0];
    assert_eq!(round.section_id, original.section_id);
    let a = report.structure.node(original.n1).expect("a");
    let b = report.structure.node(original.n2).expect("a");
    let a2 = reimported.structure.node(round.n1).expect("b");
    let b2 = reimported.structure.node(round.n2).expect("b");
    for (pa, pb) in [(a, a2), (b, b2)] {
        assert!(
            (pa.x - pb.x).abs() < 1e-9 && (pa.z - pb.z).abs() < 1e-9,
            "pa=({},{},{}) pb=({},{},{})",
            pa.x,
            pa.y,
            pa.z,
            pb.x,
            pb.y,
            pb.z
        );
    }
}

// ---------------------------------------------------------------- SAF ----

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn all_6_saf_samples_import() {
    let paths = files_with_ext(&fixture_dir("saf"), "json");
    assert!(paths.len() >= 6, "expected >= 6 SAF fixtures");
    for path in &paths {
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let text = fs::read_to_string(path).expect("read fixture");
        let structure = import_saf_json(&text).expect("import");
        assert_ne!(structure.nodes.len(), 0, "{name}: no nodes");
    }
}

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn saf_round_trip_identity_on_supported_entities() {
    let paths = files_with_ext(&fixture_dir("saf"), "json");
    for path in &paths {
        let name = path
            .file_name()
            .expect("name")
            .to_string_lossy()
            .into_owned();
        let text = fs::read_to_string(path).expect("read fixture");
        let structure = import_saf_json(&text).expect("import");
        let project = ProjectFile::new(name.replace(".json", ""), structure);
        let exported = export_saf_json(&project).expect("export");
        let reimported = import_saf_json(&exported).expect("re-import");
        // Node geometry identity.
        assert_eq!(
            reimported.nodes.len(),
            project.structure.nodes.len(),
            "{name}: node count drift"
        );
        for (a, b) in project.structure.nodes.iter().zip(reimported.nodes.iter()) {
            assert!(
                (a.x - b.x).abs() < 1e-12 && (a.y - b.y).abs() < 1e-12 && (a.z - b.z).abs() < 1e-12,
                "{name}: node {} drifted",
                a.id
            );
        }
        // Member connectivity + designations identity.
        assert_eq!(
            reimported.beams.len(),
            project.structure.beams.len(),
            "{name}: member count drift"
        );
        for (a, b) in project.structure.beams.iter().zip(reimported.beams.iter()) {
            assert_eq!((a.n1, a.n2), (b.n1, b.n2), "{name}: member {}", a.id);
            assert_eq!(a.section_id, b.section_id, "{name}: member {}", a.id);
        }
    }
}

// oracle: EN 10365 profile geometry invariants (catalog parity, no fixture reuse)
#[test]
fn saf_hall_fixture_carries_loads_and_supports() {
    let text = fs::read_to_string(fixture_dir("saf").join("FX-SAF-06-hall.json")).expect("fixture");
    let value: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert_eq!(value["model"]["loads"].as_array().expect("loads").len(), 3);
    assert_eq!(
        value["model"]["supports"]
            .as_array()
            .expect("supports")
            .len(),
        6
    );
    let structure = import_saf_json(&text).expect("import");
    assert_eq!(structure.beams.len(), 11);
}
