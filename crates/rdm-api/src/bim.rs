//! BIM interchange domain (M18.02): IFC4 / SAF / OpenSees / solver-JSON /
//! glTF exports and the bidirectional IFC / SAF import. Extracted from
//! `bindings/rdm-wasm/src/lib.rs`.

use crate::support::{ApiFault, ApiResult};

/// Hard ceiling (25 MiB) on an untrusted BIM/DXF import payload — a larger
/// payload is rejected before parsing (memory/CPU DoS guard).
pub const MAX_CAD_BYTES: usize = 25 * 1024 * 1024;

/// v1.9.0: BIM export — `format` in
/// `ifc4 | saf | opensees | solver | gltf` (string payload).
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads or unknown formats.
pub fn export_bim(project_json: &str, format: &str) -> ApiResult<String> {
    let project = rdm_model::ProjectFile::load_json(project_json.as_bytes())
        .map_err(|e| ApiFault::invalid_model(format!("invalid .rdm payload: {e}")))?;
    let outcome: Option<String> = match format {
        "ifc4" => Some(rdm_cad::export_ifc4_structural(&project)),
        "saf" => rdm_cad::export_saf_json(&project).ok(),
        "opensees" => Some(rdm_cad::export_opensees_tcl(&project)),
        "solver" => rdm_cad::export_solver_json(&project).ok(),
        "gltf" => rdm_cad::export_gltf(&project).ok(),
        _ => None,
    };
    outcome.ok_or_else(|| ApiFault::invalid_model(format!("unknown BIM format {format}")))
}

/// M12.5: bidirectional BIM import — `.ifc` (IFC4 structural STEP
/// text) or `.saf.json` (SAF structural analysis format) text parsed
/// into a fresh `.rdm` project JSON string. Inverse of [`export_bim`].
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn import_bim(text: &str, format: &str, name: &str) -> ApiResult<String> {
    if text.len() > MAX_CAD_BYTES {
        return Err(ApiFault::invalid_model(format!(
            "BIM payload exceeds {MAX_CAD_BYTES} byte import ceiling"
        )));
    }
    let structure = match format {
        "ifc" => Ok(rdm_cad::import_ifc4_structural(text)),
        "saf" | "saf_json" => rdm_cad::import_saf_json(text)
            .map_err(|e| ApiFault::invalid_model(format!("invalid SAF payload: {e}"))),
        _ => Err(ApiFault::invalid_model(format!(
            "unknown BIM format {format}"
        ))),
    }?;
    let project = rdm_model::ProjectFile::new(name, structure);
    project
        .to_canonical_json()
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .map_err(|e| ApiFault::invalid_model(format!("canonical write failed: {e}")))
}

#[cfg(test)]
mod bim_tests {
    /// M13.0: the exact E2E flow — export_bim("ifc4") then import_bim("ifc").
    #[test]
    fn ifc4_export_then_import_bim_roundtrips() {
        let mut s = rdm_model::Structure::default();
        for k in 0..4u32 {
            s.nodes.push(rdm_model::Node::new(
                k + 1,
                f64::from(k) * 3.0,
                0.0,
                if k >= 2 { 3.0 } else { 0.0 },
            ));
        }
        s.beams
            .push(rdm_model::Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(2, 3, 4, "HEA 200", "S235JR"));
        let project = rdm_model::ProjectFile::new("E2E", s);

        // Export path (same rdm_cad calls the wasm wrappers forward to).
        let exported = rdm_cad::export_ifc4_structural(&project);
        assert!(exported.contains("IFCCARTESIANPOINT"));
        // Import path (same call the CAD dialog makes through import_bim).
        let structure = rdm_cad::import_ifc4_structural(&exported);
        let reproject = rdm_model::ProjectFile::new("Roundtrip", structure);
        let imported = reproject
            .to_canonical_json()
            .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
            .expect("canonical json");
        let parsed: rdm_model::ProjectFile =
            serde_json::from_str(&imported).expect("parse imported project");
        assert_eq!(parsed.structure.nodes.len(), 4);
        assert_eq!(parsed.structure.beams.len(), 2);
        assert_eq!(parsed.structure.beams[0].section_id, "IPE 200");
    }
}
