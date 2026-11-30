//! Export / import domain (M18.02): legacy `.rdm` migration, the canonical
//! SHA-256 fingerprint, the parametric structure generator, CAD (DXF /
//! STEP / IGES) wireframe import and the in-engine closed-form validation
//! suite runner. Extracted from `bindings/rdm-wasm/src/lib.rs`.

use std::collections::BTreeMap;

use crate::support::{ApiFault, ApiResult, MAX_CAD_BYTES};

/// v2.0.2: migrates a legacy `.rdm` payload to the canonical v2 JSON
/// (`migrate_to_v2` + catalog resolution round-trip through the worker).
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads or canonicalization
/// failures.
pub fn migrate_project_json(project_json: &str) -> ApiResult<String> {
    let project = rdm_model::ProjectFile::load_json(project_json.as_bytes())
        .map_err(|e| ApiFault::invalid_model(format!("invalid .rdm payload: {e}")))?;
    project
        .to_canonical_json()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|e| ApiFault::invalid_model(format!("canonical write failed: {e}")))
}

/// Pure fingerprint helper behind the fingerprint endpoint
/// (native-testable): deterministic SHA-256 of the canonical `.rdm`
/// serialization (v1.4.0) — surfaces on the Step 5 A4 sheet and the
/// Takumi PDF so every printed note carries a verifiable model hash.
///
/// # Errors
///
/// Returns a message string on malformed payloads or canonicalization
/// failures.
pub fn project_fingerprint_structure(project_json: &str) -> Result<String, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    project.fingerprint().map_err(|e| e.to_string())
}

/// Typed fingerprint endpoint.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn project_fingerprint(project_json: &str) -> ApiResult<String> {
    project_fingerprint_structure(project_json).map_err(ApiFault::invalid_model)
}

/// Pure parametric generation (native-testable): builds the `.rdm`
/// project JSON from typed parameters.
///
/// # Errors
///
/// Returns a message string on malformed parameters or serialization
/// failure.
pub fn generate_parametric_json(params_json: &str, project_name: &str) -> Result<String, String> {
    let params: rdm_cad::ParametricParams =
        serde_json::from_str(params_json).map_err(|e| format!("parametric payload: {e}"))?;
    let structure = rdm_cad::generate_structure(&params).map_err(|e| e.to_string())?;
    let project = rdm_model::ProjectFile::new(project_name, structure);
    serde_json::to_string(&project).map_err(|e| e.to_string())
}

/// Parametric structure generator (v1.6.0 Step 1 configurator): builds a
/// complete `.rdm` project from one of the four templates
/// (`WarrenTruss`, `PortalFrame`, `Cantilever`, `ContinuousBeam`) with
/// configurable `span_m` / `height_m` / `bays` and section designations.
///
/// `params_json` shape:
/// `{ "template": "WarrenTruss", "span_m": 24, "height_m": 3, "bays": 4,
///    "primary_section": "IPE 200", "secondary_section": "IPE 140",
///    "material_id": "S235JR" }`.
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed parameters.
pub fn generate_parametric_structure(params_json: &str, project_name: &str) -> ApiResult<String> {
    generate_parametric_json(params_json, project_name)
        .map_err(|message| ApiFault::new("Parametric", message))
}

/// Pure CAD -> `.rdm` import (testable off-wasm): dispatches on the
/// filename extension; `LINE` / polyline entities become members,
/// coincident nodes merge within a 1 mm tolerance and T/X intersections
/// split. Every member gets the default `IPE 200` / `S235JR` designation.
///
/// # Errors
///
/// Returns a message string on oversized payloads, parse or topology
/// failure.
pub fn import_cad_structure(
    bytes: &[u8],
    filename: &str,
    project_name: &str,
) -> Result<String, String> {
    if bytes.len() > MAX_CAD_BYTES {
        return Err(format!(
            "Fichier CAO trop volumineux : {:.1} Mo (maximum 25 Mo).",
            bytes.len() as f64 / (1024.0 * 1024.0)
        ));
    }
    let segments = rdm_cad::import_cad(bytes, filename).map_err(|e| e.to_string())?;
    let topology = rdm_cad::clean_topology(&segments, 1e-3).map_err(|e| e.to_string())?;
    let nodes: Vec<rdm_model::Node> = topology
        .nodes
        .iter()
        .map(|n| rdm_model::Node::new(n.id, n.position[0], n.position[1], n.position[2]))
        .collect();
    // v1.1.0 bug 1: dense sequential 1-based member ids (the previous
    // `n1.max(n2)` colliding id scheme silently dropped members).
    let beams: Vec<rdm_model::Beam> = topology
        .beams
        .iter()
        .enumerate()
        .map(|(idx, b)| rdm_model::Beam::frame((idx + 1) as u32, b.n1, b.n2, "IPE 200", "S235JR"))
        .collect();
    let structure = rdm_model::Structure {
        nodes,
        beams,
        supports: Vec::new(),
        loads: Vec::new(),
        sections: BTreeMap::new(),
        materials: BTreeMap::new(),
        settings: rdm_model::ModelSettings::default(),
        load_cases: Vec::new(),
        groups: Vec::new(),
        levels: Vec::new(),
        custom_sections: Vec::new(),
        surfaces: Vec::new(),
        surface_loads: Vec::new(),
        line_supports: Vec::new(),
        next_ids: rdm_model::project::NextIds::default(),
        hinges: Vec::new(),
        stages: Vec::new(),
        self_weight_enabled: true,
    };
    let project = rdm_model::ProjectFile {
        version: 1,
        name: project_name.to_owned(),
        structure,
    };
    serde_json::to_string(&project).map_err(|e| e.to_string())
}

/// v1.8.0: the 41 closed-form benchmarks, executed live by the engine —
/// the in-app Validation modal renders this list.
#[must_use]
pub fn run_validation_suite() -> Vec<rdm_solver::BenchResult> {
    rdm_solver::run_validation_suite()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rdm_model::{Beam, Node, Structure, Support};

    fn demo_project() -> String {
        let mut s = Structure::default();
        s.nodes.push(Node::new(1, 0.0, 0.0, 0.0));
        s.nodes.push(Node::new(2, 4.0, 0.0, 0.0));
        s.beams.push(Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.supports.push(Support {
            node_id: 1,
            locked_dofs: [true, true, true, true, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        s.supports.push(Support {
            node_id: 2,
            locked_dofs: [false, true, true, false, false, false],
            spring_stiffness: [0.0; 6],
            incline: None,
            settlement: [0.0; 6],
        });
        serde_json::to_string(&rdm_model::ProjectFile::new("demo", s)).unwrap()
    }

    /// v1.4.0: the canonical SHA-256 fingerprint is a 64-char hex string.
    #[test]
    fn project_fingerprint_returns_64_char_hex() {
        let text = project_fingerprint_structure(&demo_project()).expect("fingerprint");
        assert_eq!(text.len(), 64, "sha-256 hex length, got {text}");
        assert!(
            text.chars().all(|c| c.is_ascii_hexdigit()),
            "hex alphabet only: {text}"
        );
    }

    /// v1.6.0: the parametric generator emits a complete `.rdm` project
    /// whose model passes pre-solve validation once properties resolve.
    #[test]
    fn generate_parametric_produces_valid_project() {
        let params = r#"
            { "template": "WarrenTruss", "span_m": 24.0, "height_m": 3.0,
              "bays": 4, "primary_section": "IPE 200",
              "secondary_section": "IPE 140", "material_id": "S235JR" }
        "#;
        let json =
            generate_parametric_json(params, "Treillis param").expect("parametric generation");
        let mut project: rdm_model::ProjectFile = serde_json::from_str(&json).expect("parse");
        assert_eq!(project.name, "Treillis param");
        assert_eq!(project.structure.nodes.len(), 9);
        assert_eq!(project.structure.beams.len(), 15);
        crate::support::resolve_properties(&mut project.structure);
        assert!(
            rdm_model::validate_model(&project.structure).is_ok(),
            "generated model must validate once properties resolve"
        );
    }

    #[test]
    fn generate_parametric_rejects_bad_params() {
        let err = generate_parametric_json(
            r#"{ "template": "WarrenTruss", "span_m": -4.0, "height_m": 3.0,
                 "bays": 4, "primary_section": "IPE 200",
                 "secondary_section": "IPE 140", "material_id": "S235JR" }"#,
            "x",
        )
        .expect_err("negative span rejected");
        assert!(err.contains("span_m"));
    }

    const TWO_BEAM_DXF: &str = "0\nSECTION\n2\nENTITIES\n0\nLINE\n8\nRDM\n10\n0.0\n11\n4.0\n20\n0.0\n21\n0.0\n30\n0.0\n31\n0.0\n0\nLINE\n8\nRDM\n10\n4.0\n11\n4.0\n20\n0.0\n21\n0.0\n30\n0.0\n31\n3.0\n0\nENDSEC\n0\nEOF\n";

    #[test]
    fn import_dxf_assigns_sequential_distinct_beam_ids() {
        let json =
            import_cad_structure(TWO_BEAM_DXF.as_bytes(), "plan.dxf", "plan").expect("import");
        let project: rdm_model::ProjectFile = serde_json::from_str(&json).expect("parse");
        let ids: Vec<u32> = project.structure.beams.iter().map(|b| b.id).collect();
        assert_eq!(project.structure.beams.len(), 2);
        assert_eq!(ids, vec![1, 2], "ids must be dense 1..n, got {ids:?}");
    }

    #[test]
    fn import_dxf_rejects_garbage() {
        assert!(import_cad_structure(b"junk", "junk.dxf", "x").is_err());
    }

    /// v1.6.0: CAD buffers above 25 MiB are rejected before any parse.
    #[test]
    fn import_cad_rejects_oversized_buffers() {
        let oversized = vec![0u8; MAX_CAD_BYTES + 1];
        let err =
            import_cad_structure(&oversized, "huge.dxf", "huge").expect_err("must reject > 25 MiB");
        assert!(err.contains("trop volumineux"), "got {err}");
        // Exactly at the limit the guard passes (parse then fails on
        // content, but the size message is absent).
        let at_limit = vec![0u8; MAX_CAD_BYTES];
        let err_at_limit = import_cad_structure(&at_limit, "max.dxf", "max")
            .expect_err("garbage content still fails");
        assert!(!err_at_limit.contains("trop volumineux"));
    }
}
