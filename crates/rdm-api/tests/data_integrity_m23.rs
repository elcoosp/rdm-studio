//! M23.11 — Data-integrity property tests (Hardening II).
//!
//! Extends the migration / `.rdmx` round-trip identity property tests and
//! exercises the IFC4 BIM export→import interchange. No new features:
//!
//! * **`.rdmx` round-trip identity** — a `ProjectFile` serialized via
//!   `to_canonical_json` and re-parsed via `load_json` keeps an identical
//!   canonical model hash (the typed-normalization contract of
//!   `canonical_model_hash`).
//! * **Migration identity for v3 payloads** — `migrate_project_json` is the
//!   identity on an already-current v3 payload (the migrating parse path
//!   must not drift a current model).
//! * **IFC4 export→import topology** — `export_bim("ifc4")` followed by
//!   `import_bim("ifc")` preserves the member topology (IFC4 is a lossy
//!   interchange format, so the assertion is structural, not byte-identity).

use proptest::prelude::*;
use rdm_api::bim::{export_bim, import_bim};
use rdm_api::export::migrate_project_json;
use rdm_eurocode::{material_catalog, profile_catalog};
use rdm_model::geometry::{Beam, Node};
use rdm_model::{
    GlobalForces, Load, LoadCase, LoadKind, ProjectFile, Structure, Support, canonical_model_hash,
};

/// A minimal valid structure (2 nodes, 1 IPE 200 beam, fixed base, one
/// permanent tip load) parameterised by the tip position — the round-trip
/// and migration invariants must hold for every position.
const TIP_LOAD_N: f64 = 1_000.0;

fn sample_structure(tip: [f64; 3]) -> Structure {
    let mut s = Structure::default();
    s.sections.insert(
        "IPE 200".to_owned(),
        profile_catalog().properties("IPE 200").expect("IPE 200"),
    );
    s.materials.insert(
        "S235JR".to_owned(),
        material_catalog().properties("S235JR").expect("S235JR"),
    );
    s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
    s.nodes.push(Node::new(2, tip[0], tip[1], tip[2]));
    s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
    s.supports.push(Support {
        node_id: 1,
        locked_dofs: [true; 6],
        spring_stiffness: [0.0; 6],
        incline: None,
        settlement: [0.0; 6],
    });
    s.loads.push(Load {
        case: LoadCase::Permanent,
        kind: LoadKind::Nodal {
            node_id: 2,
            forces: GlobalForces::vertical(-TIP_LOAD_N),
        },
    });
    s
}

proptest! {
    /// `.rdmx` round-trip: the migrating parse (`load_json`) settles after
    /// one pass — re-parsing the re-serialized payload keeps an identical
    /// canonical hash (migration is idempotent: default load cases, auto
    /// groups and `next_ids` are filled once, never drift on a second pass).
    #[test]
    fn rdmx_round_trip_migration_is_idempotent(
        x in -10.0f64..10.0,
        y in -10.0f64..10.0,
        z in 0.1f64..10.0,
    ) {
        let project = ProjectFile::new("round-trip", sample_structure([x, y, z]));
        let json1 = project.to_canonical_json().expect("serialize");
        let back1 = ProjectFile::load_json(&json1).expect("first parse (migrates)");
        let h1 = canonical_model_hash(&back1.structure).expect("hash after first migration");
        // Re-serialize + re-parse — the second migration must be a no-op.
        let json2 = back1.to_canonical_json().expect("re-serialize");
        let back2 = ProjectFile::load_json(&json2).expect("second parse (idempotent)");
        let h2 = canonical_model_hash(&back2.structure).expect("hash after second migration");
        prop_assert_eq!(h1, h2, "migration is idempotent (canonical hash stable)");
        // And the canonical JSON is byte-stable once migration has settled.
        let json3 = back2.to_canonical_json().expect("third serialize");
        prop_assert_eq!(json2, json3, "canonical JSON byte-stable after migration settles");
    }

    /// Migration is the identity on a current v3 payload.
    // oracle: M23.11 data-integrity invariants — .rdmx round-trip & IFC import/export topology (internal contract, no external fixture)
    #[test]
    fn migration_is_identity_for_v3_payloads(
        x in -10.0f64..10.0,
        y in -10.0f64..10.0,
        z in 0.1f64..10.0,
    ) {
        let project = ProjectFile::new("migrate", sample_structure([x, y, z]));
        let json = String::from_utf8(project.to_canonical_json().expect("serialize"))
            .expect("utf8");
        let migrated = migrate_project_json(&json).expect("migrate");
        let orig = ProjectFile::load_json(json.as_bytes()).expect("parse original");
        let back = ProjectFile::load_json(migrated.as_bytes()).expect("parse migrated");
        let h_orig = canonical_model_hash(&orig.structure).expect("hash original");
        let h_back = canonical_model_hash(&back.structure).expect("hash migrated");
        prop_assert_eq!(h_orig, h_back);
    }
}

// oracle: M23.11 data-integrity invariants — .rdmx round-trip & IFC import/export topology (internal contract, no external fixture)
#[test]
fn ifc4_export_import_preserves_topology() {
    let project = ProjectFile::new("ifc4", sample_structure([4.0, 0.0, 3.0]));
    let json = String::from_utf8(project.to_canonical_json().expect("serialize")).expect("utf8");
    let exported = export_bim(&json, "ifc4").expect("ifc4 export");
    assert!(
        !exported.is_empty(),
        "IFC4 export yields a non-empty payload"
    );
    let imported = import_bim(&exported, "ifc", "ifc4-roundtrip").expect("ifc import");
    let back = ProjectFile::load_json(imported.as_bytes()).expect("parse imported");
    // IFC4 is a lossy interchange format: assert structural preservation
    // (≥ the original node / beam count), not byte identity.
    assert!(
        back.structure.nodes.len() >= 2,
        "IFC4 import preserves the node topology (got {})",
        back.structure.nodes.len()
    );
    assert!(
        !back.structure.beams.is_empty(),
        "IFC4 import preserves the beam topology (got {})",
        back.structure.beams.len()
    );
}
