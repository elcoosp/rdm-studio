//! Climatic loads domain (M18.02): the EN 1991-1-4 wind / EN 1991-1-3
//! snow portal-frame generator (M14.1) and the EN 1991 imposed/snow/wind
//! action builder. Extracted from `bindings/rdm-wasm/src/lib.rs`.

use crate::support::{ApiFault, ApiResult};

/// M14.1 core: EN 1991-1-4 wind & EN 1991-1-3 snow climatic load
/// generator — projects the terrain-adapted peak velocity pressure
/// `qp(z)` and the roof/wall `cpe,10` zones plus the `μi·Ce·Ct·sk` snow
/// loads onto the portal-frame members as tributary line loads
/// (SI N/m, cases `W`/`S`). Returns the full report (summary + preview +
/// canonical `Load` array).
///
/// # Errors
///
/// Returns a fault message on malformed payloads or generator failures.
pub fn generate_climatic_loads_structure(
    project_json: &str,
    params_json: &str,
) -> Result<rdm_climate::ClimateReport, String> {
    let project: rdm_model::ProjectFile =
        serde_json::from_str(project_json).map_err(|e| format!("malformed .rdm payload: {e}"))?;
    let params: rdm_climate::ClimateParams =
        serde_json::from_str(params_json).map_err(|e| format!("malformed climatic params: {e}"))?;
    rdm_climate::generate_climatic_loads(&project, &params).map_err(|e| e.to_string())
}

/// M14.1: the typed climatic report endpoint (the wasm facade serializes
/// the report as a JSON STRING — `Vec<Load>` must never ride
/// `serde_wasm_bindgen` directly, the `#[serde(tag + flatten)]` enum
/// collapses to `{}`).
///
/// # Errors
///
/// Returns an [`ApiFault`] on malformed payloads.
pub fn generate_climatic_loads(
    project_json: &str,
    params_json: &str,
) -> ApiResult<rdm_climate::ClimateReport> {
    generate_climatic_loads_structure(project_json, params_json)
        .map_err(|message| ApiFault::new("invalid_payload", message))
}

/// Canonical JSON of the climatic report (the string payload the worker
/// `JSON.parse`s).
///
/// # Errors
///
/// Propagates the generator fault; serialization faults surface as
/// `internal`.
pub fn generate_climatic_loads_json(project_json: &str, params_json: &str) -> ApiResult<String> {
    let report = generate_climatic_loads(project_json, params_json)?;
    serde_json::to_string(&report).map_err(|e| ApiFault::new("internal", e.to_string()))
}

/// v1.8.0: EN 1991 action builder (`kind`: `imposed|snow|wind`), returning
/// the load DTOs to append to the model.
///
/// # Errors
///
/// Returns an [`ApiFault`] on unknown kinds.
pub fn generate_env_loads(
    kind: &str,
    beam_id: u32,
    value: f64,
    tributary_m: f64,
) -> ApiResult<Vec<rdm_model::Load>> {
    use rdm_eurocode::{ImposedCategory, WindParameters, imposed_load, snow_load, wind_load};
    let load = match kind {
        "imposed" => {
            let category = match value as u32 {
                1 => ImposedCategory::A,
                2 => ImposedCategory::B,
                3 => ImposedCategory::C,
                4 => ImposedCategory::D,
                _ => ImposedCategory::E,
            };
            imposed_load(beam_id, category, tributary_m)
        }
        "snow" => snow_load(beam_id, value * 1000.0, 15.0, tributary_m),
        "wind" => wind_load(
            beam_id,
            &WindParameters {
                vb: value,
                z: 10.0,
                terrain: rdm_climate::wind::TerrainCategory::II,
                c0: 1.0,
                cf: 1.3,
                area_m2: tributary_m,
            },
        ),
        _ => {
            return Err(ApiFault::invalid_model(format!(
                "unknown EN 1991 kind {kind}"
            )));
        }
    };
    Ok(vec![load])
}
#[cfg(test)]
mod climate_tests {
    use super::*;

    /// M14.1: the climatic generator runs through the native helper on a
    /// small portal frame and reports wind + snow line loads.
    #[test]
    fn climatic_generator_produces_wind_and_snow_loads() {
        let mut s = rdm_model::Structure::default();
        for (id, x, z) in [
            (1u32, 0.0, 0.0),
            (2, 0.0, 5.0),
            (3, 6.0, 0.0),
            (4, 6.0, 5.0),
            (5, 3.0, 6.5),
        ] {
            s.nodes.push(rdm_model::Node::new(id, x, 0.0, z));
        }
        s.beams
            .push(rdm_model::Beam::frame(1, 1, 2, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(2, 3, 4, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(3, 2, 5, "IPE 200", "S235JR"));
        s.beams
            .push(rdm_model::Beam::frame(4, 5, 4, "IPE 200", "S235JR"));
        let project =
            serde_json::to_string(&rdm_model::ProjectFile::new("vent", s)).expect("serialize");
        let report = generate_climatic_loads_structure(&project, "{}").expect("generates");
        // 2 wall loads (D + E) + roof wind zones + snow on both slopes.
        assert!(report.loads.len() >= 6, "at least 6 line loads");
        assert!(report.wind.qp > 0.0);
        assert!((report.snow.sk - 650.0).abs() < 1e-9, "zone C1 base");
        assert!((report.snow.s - 520.0).abs() < 1e-9, "s = 0.8·1·1·650");
        assert_eq!(report.n_columns, 2);
        // Malformed payloads fail with a message.
        let err =
            generate_climatic_loads_structure("not json", "{}").expect_err("bad project fails");
        assert!(err.contains("malformed"));
        let err = generate_climatic_loads_structure(&project, "{\"frame_spacing_m\":0}")
            .expect_err("bad spacing fails");
        assert!(err.contains("frame_spacing_m"));
    }
}
