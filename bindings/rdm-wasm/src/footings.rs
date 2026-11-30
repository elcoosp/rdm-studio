//! Footing design endpoint (M16.19–M16.20 glue): maps a support-reactions
//! table — one row per combination with `N, Vx, Vy, My, Mz` — onto the
//! `rdm-foundation` footing load table and runs the end-to-end EC2/EC7
//! pad/strip design (`rdm_foundation::design_footing`).
//!
//! Column mapping (3D model → footing base axes):
//!
//! * `N` → `v_kn` (positive downward, negative = uplift),
//! * `Vx` → `hx_kn` (shear along the `B` axis),
//! * `Vy` → `hy_kn` (shear along the `L` axis),
//! * `My` → `mx_knm` (moment about the `B` axis, drives `e_L`),
//! * `Mz` → `my_knm` (moment about the `L` axis, drives `e_B`).
//!
//! The pure helper [`design_footing_from_reactions`] is native-testable;
//! the `design_footing` facade only serializes.

use serde::{Deserialize, Serialize};
use wasm_bindgen::prelude::*;

use rdm_foundation::combinations::LoadKind;
use rdm_foundation::design::{FootingDesign, FootingInput, FootingLoad};
use rdm_foundation::ec2::{ConcreteGrade, Exposure};
use rdm_foundation::geometry::FootingKind;
use rdm_foundation::soil::SoilProfile;

/// One reactions-table row (M16.19): base actions of one combination.
#[derive(Debug, Clone, Deserialize)]
pub struct ReactionsRow {
    /// Load-table name of the row (`G`, `Q`, ...).
    pub name: String,
    /// Action nature (defaults to permanent).
    #[serde(default)]
    pub kind: Option<LoadKind>,
    /// Vertical action `N` [`kN`] (positive downward, negative = uplift).
    pub n_kn: f64,
    /// Horizontal shear `Vx` along the footing `B` axis [`kN`].
    pub vx_kn: f64,
    /// Horizontal shear `Vy` along the footing `L` axis [`kN`].
    pub vy_kn: f64,
    /// Moment `My` about the first horizontal axis [`kN·m`] (drives `e_L`).
    pub my_knm: f64,
    /// Moment `Mz` about the second horizontal axis [`kN·m`] (drives `e_B`).
    pub mz_knm: f64,
}

/// Footing design options: the [`FootingInput`] minus the load table,
/// which comes from the reactions rows.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FootingOptions {
    /// Footing name used in reports and batch rows.
    pub name: String,
    /// Pad or strip kind (dimensions along `B` and `L`).
    pub kind: FootingKind,
    /// Footing slab thickness `h` [`m`].
    pub footing_height_m: f64,
    /// Column dimension along `B` [`m`].
    pub column_b_m: f64,
    /// Column dimension along `L` [`m`].
    pub column_l_m: f64,
    /// Concrete grade C20/25 .. C50/60.
    pub concrete: ConcreteGrade,
    /// Reinforcement yield strength `fyk` [`MPa`].
    pub fyk_mpa: f64,
    /// Exposure class driving the nominal cover.
    pub exposure: Exposure,
    /// Layered soil profile with ground water.
    pub soil: SoilProfile,
    /// Foundation depth (base level below the profile surface) [`m`].
    pub foundation_depth_m: f64,
    /// `psi2` for the SLS quasi-permanent combination.
    pub psi2: f64,
}

/// Designs one footing from a reactions table + options (pure helper).
///
/// # Errors
///
/// Returns a message on malformed JSON, an empty reactions table, or any
/// native `DesignError` (geometry, uplift outside the kern, no bearing
/// capacity, unreinforceable section...).
pub fn design_footing_from_reactions(
    reactions_json: &str,
    options_json: &str,
) -> Result<FootingDesign, String> {
    let rows: Vec<ReactionsRow> =
        serde_json::from_str(reactions_json).map_err(|e| format!("reactions table JSON: {e}"))?;
    let options: FootingOptions =
        serde_json::from_str(options_json).map_err(|e| format!("footing options JSON: {e}"))?;
    design_footing_parts(&rows, &options)
}

/// Struct-level core of [`design_footing_from_reactions`] (test seam).
fn design_footing_parts(
    rows: &[ReactionsRow],
    options: &FootingOptions,
) -> Result<FootingDesign, String> {
    if rows.is_empty() {
        return Err("the reactions table is empty".to_owned());
    }
    let loads: Vec<FootingLoad> = rows
        .iter()
        .map(|row| FootingLoad {
            name: row.name.clone(),
            kind: row.kind.unwrap_or(LoadKind::Permanent),
            v_kn: row.n_kn,
            hx_kn: row.vx_kn,
            hy_kn: row.vy_kn,
            mx_knm: row.my_knm,
            my_knm: row.mz_knm,
        })
        .collect();
    let input = FootingInput {
        name: options.name.clone(),
        kind: options.kind,
        footing_height_m: options.footing_height_m,
        column_b_m: options.column_b_m,
        column_l_m: options.column_l_m,
        concrete: options.concrete,
        fyk_mpa: options.fyk_mpa,
        exposure: options.exposure,
        soil: options.soil.clone(),
        foundation_depth_m: options.foundation_depth_m,
        loads,
        psi2: options.psi2,
    };
    rdm_foundation::design_footing(&input).map_err(|e| e.to_string())
}

/// Designs one footing from a reactions table (M16.19–M16.20 facade).
///
/// # Errors
///
/// Returns a `JsError` carrying the mapping / design error message.
#[wasm_bindgen]
pub fn design_footing(reactions_json: &str, options_json: &str) -> Result<JsValue, JsError> {
    let design = design_footing_from_reactions(reactions_json, options_json)
        .map_err(|m| JsError::new(&m))?;
    serde_wasm_bindgen::to_value(&design).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    use super::*;
    use approx::assert_abs_diff_eq;
    use serde_json::json;

    fn options() -> FootingOptions {
        FootingOptions {
            name: "S1".to_owned(),
            kind: FootingKind::Pad { b: 2.5, l: 2.5 },
            footing_height_m: 0.55,
            column_b_m: 0.4,
            column_l_m: 0.4,
            concrete: ConcreteGrade::C30_37,
            fyk_mpa: 500.0,
            exposure: Exposure::Xc2,
            soil: SoilProfile {
                layers: vec![rdm_foundation::soil::SoilLayer {
                    name: "sable".to_owned(),
                    thickness_m: 6.0,
                    gamma_kn_m3: 18.0,
                    gamma_sat_kn_m3: Some(20.0),
                    phi_prime_deg: Some(25.0),
                    c_prime_kpa: Some(1.0),
                    cu_kpa: None,
                }],
                ground_water_depth_m: Some(4.0),
                es_mpa: Some(20.0),
                nu: Some(0.3),
            },
            foundation_depth_m: 2.0,
            psi2: 0.3,
        }
    }

    /// One permanent row round-trips to the exact native utilisation.
    #[test]
    fn one_row_round_trips_to_native_utilisation() {
        let options = options();
        let load = FootingLoad {
            name: "G".to_owned(),
            kind: LoadKind::Permanent,
            v_kn: 1000.0,
            hx_kn: 0.0,
            hy_kn: 0.0,
            mx_knm: 0.0,
            my_knm: 50.0,
        };
        // Native path: full FootingInput built directly.
        let native_input = FootingInput {
            name: options.name.clone(),
            kind: options.kind,
            footing_height_m: options.footing_height_m,
            column_b_m: options.column_b_m,
            column_l_m: options.column_l_m,
            concrete: options.concrete,
            fyk_mpa: options.fyk_mpa,
            exposure: options.exposure,
            soil: options.soil.clone(),
            foundation_depth_m: options.foundation_depth_m,
            loads: vec![load.clone()],
            psi2: options.psi2,
        };
        let native = rdm_foundation::design_footing(&native_input).expect("native design");
        // Wrapper path: the same single row expressed as a reactions row.
        let rows = json!([{
            "name": "G",
            "kind": "Permanent",
            "n_kn": 1000.0,
            "vx_kn": 0.0,
            "vy_kn": 0.0,
            "my_knm": 0.0,
            "mz_knm": 50.0
        }]);
        let options_json = serde_json::to_string(&options).expect("options json");
        let wrapper = design_footing_from_reactions(
            serde_json::to_string(&rows).expect("rows").as_str(),
            &options_json,
        )
        .expect("wrapper design");
        assert_abs_diff_eq!(
            wrapper.max_utilisation(),
            native.max_utilisation(),
            epsilon = 1e-12
        );
        assert_eq!(wrapper.utilisations.len(), native.utilisations.len());
        for (w, n) in wrapper.utilisations.iter().zip(&native.utilisations) {
            assert_eq!(w.check, n.check);
            assert_abs_diff_eq!(w.ratio, n.ratio, epsilon = 1e-12);
            assert_eq!(w.clause, n.clause);
        }
        assert!(wrapper.max_utilisation() > 0.0);
    }

    /// Two-row table (G + Q) matches the native two-load design exactly.
    #[test]
    fn two_row_table_matches_native_design() {
        let options = options();
        let native_input = FootingInput {
            name: options.name.clone(),
            kind: options.kind,
            footing_height_m: options.footing_height_m,
            column_b_m: options.column_b_m,
            column_l_m: options.column_l_m,
            concrete: options.concrete,
            fyk_mpa: options.fyk_mpa,
            exposure: options.exposure,
            soil: options.soil.clone(),
            foundation_depth_m: options.foundation_depth_m,
            loads: vec![
                FootingLoad {
                    name: "G".to_owned(),
                    kind: LoadKind::Permanent,
                    v_kn: 1000.0,
                    hx_kn: 0.0,
                    hy_kn: 0.0,
                    mx_knm: 0.0,
                    my_knm: 50.0,
                },
                FootingLoad {
                    name: "Q".to_owned(),
                    kind: LoadKind::Variable,
                    v_kn: 300.0,
                    hx_kn: 25.0,
                    hy_kn: 0.0,
                    mx_knm: 0.0,
                    my_knm: 0.0,
                },
            ],
            psi2: options.psi2,
        };
        let native = rdm_foundation::design_footing(&native_input).expect("native design");
        let rows = json!([
            {"name": "G", "n_kn": 1000.0, "vx_kn": 0.0, "vy_kn": 0.0, "my_knm": 0.0, "mz_knm": 50.0},
            {"name": "Q", "kind": "Variable", "n_kn": 300.0, "vx_kn": 25.0, "vy_kn": 0.0, "my_knm": 0.0, "mz_knm": 0.0}
        ]);
        let options_json = serde_json::to_string(&options).expect("options json");
        let wrapper = design_footing_from_reactions(
            serde_json::to_string(&rows).expect("rows").as_str(),
            &options_json,
        )
        .expect("wrapper design");
        // The default (missing) kind on the first row maps to Permanent.
        assert_abs_diff_eq!(
            wrapper.max_utilisation(),
            native.max_utilisation(),
            epsilon = 1e-12
        );
        assert_abs_diff_eq!(wrapper.volume_m3, native.volume_m3, epsilon = 1e-12);
    }

    /// Malformed payloads and empty tables fail with messages.
    #[test]
    fn invalid_reactions_fail_with_messages() {
        let options_json = serde_json::to_string(&options()).expect("options json");
        assert!(design_footing_from_reactions("not json", &options_json).is_err());
        assert!(
            design_footing_from_reactions("[]", &options_json)
                .expect_err("empty table")
                .contains("empty")
        );
        assert!(design_footing_from_reactions("[]", "not json").is_err());
    }
}
