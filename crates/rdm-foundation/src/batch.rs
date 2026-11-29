//! Batch design of many footings (M16.34).
//!
//! [`design_batch`] isolates per-footing failures into the row instead of
//! failing the whole batch, and reports volume, steel mass and the largest
//! utilisation per footing.

use crate::design::{FootingInput, design_footing};
use serde::{Deserialize, Serialize};
use std::time::Instant;

/// One summary row of a batch design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchRow {
    /// Footing name (copied from the input).
    pub name: String,
    /// Kind label (`pad` / `strip`).
    pub kind: String,
    /// Concrete volume [`m³`] (None when the design failed).
    pub volume_m3: Option<f64>,
    /// Estimated reinforcement mass [`kg`] (None when the design failed).
    pub steel_kg: Option<f64>,
    /// Largest utilisation ratio across the pills (None when it failed).
    pub max_utilisation: Option<f64>,
    /// True when the design completed without error.
    pub ok: bool,
    /// Error message when the design failed.
    pub error: Option<String>,
}

/// Designs a list of footings, isolating per-row failures.
///
/// Rows keep the input order; a failing footing produces `ok = false` with
/// the error text and no volumes, without aborting the batch.
#[must_use]
pub fn design_batch(inputs: &[FootingInput]) -> Vec<BatchRow> {
    inputs.iter().map(batch_row_of).collect()
}

/// Timing guard helper: runs `f` and returns `(result, elapsed)` so callers
/// can assert batch durations (M16.34 test).
#[must_use]
pub fn timed_batch<T>(f: impl FnOnce() -> T) -> (T, std::time::Duration) {
    let start = Instant::now();
    let out = f();
    (out, start.elapsed())
}

fn batch_row_of(input: &FootingInput) -> BatchRow {
    match design_footing(input) {
        Ok(design) => BatchRow {
            name: design.name.clone(),
            kind: design.kind.clone(),
            volume_m3: Some(design.volume_m3),
            steel_kg: Some(design.steel_mass_kg),
            max_utilisation: Some(design.max_utilisation()),
            ok: true,
            error: None,
        },
        Err(err) => BatchRow {
            name: input.name.clone(),
            kind: String::new(),
            volume_m3: None,
            steel_kg: None,
            max_utilisation: None,
            ok: false,
            error: Some(err.to_string()),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combinations::LoadKind;
    use crate::design::FootingLoad;
    use crate::ec2::{ConcreteGrade, Exposure};
    use crate::geometry::FootingKind;
    use crate::soil::{SoilLayer, SoilProfile};
    use approx::assert_abs_diff_eq;
    use std::time::Duration;

    fn soil() -> SoilProfile {
        SoilProfile {
            layers: vec![SoilLayer {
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
        }
    }

    fn footing(name: &str) -> FootingInput {
        FootingInput {
            name: name.to_owned(),
            kind: FootingKind::Pad { b: 2.5, l: 2.5 },
            footing_height_m: 0.55,
            column_b_m: 0.4,
            column_l_m: 0.4,
            concrete: ConcreteGrade::C30_37,
            fyk_mpa: 500.0,
            exposure: Exposure::Xc2,
            soil: soil(),
            foundation_depth_m: 2.0,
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
            psi2: 0.3,
        }
    }

    /// 20 supports design in well under one second (M16.34).
    #[test]
    fn batch_of_20_supports_completes_under_one_second() {
        let inputs: Vec<FootingInput> = (0..20).map(|i| footing(&format!("S{i}"))).collect();
        let (rows, elapsed) = timed_batch(|| design_batch(&inputs));
        assert_eq!(rows.len(), 20);
        assert!(rows.iter().all(|r| r.ok));
        assert!(elapsed < Duration::from_secs(1), "batch took {elapsed:?}");
        // Every row carries the same volume and a positive steel mass.
        for row in &rows {
            assert_abs_diff_eq!(row.volume_m3.expect("ok row"), 3.437_5, epsilon = 1e-9);
            assert!(row.steel_kg.expect("ok row") > 0.0);
            assert!(row.max_utilisation.expect("ok row") > 0.0);
        }
    }

    /// A failing footing is isolated: the batch continues and reports the
    /// error on its row.
    #[test]
    fn failing_footing_is_isolated_in_its_row() {
        let mut bad = footing("bad");
        bad.kind = FootingKind::Pad { b: 0.5, l: 2.5 };
        bad.column_b_m = 0.4;
        // Column (0.4) strictly inside b = 0.5 -> allowed, but the
        // cantilever is 0.05 m: still valid. Use a column wider than the
        // footing instead.
        bad.column_b_m = 0.6;
        let inputs = vec![footing("good"), bad, footing("good2")];
        let rows = design_batch(&inputs);
        assert_eq!(rows.len(), 3);
        assert!(rows[0].ok);
        assert!(!rows[1].ok);
        assert!(
            rows[1]
                .error
                .as_deref()
                .unwrap_or("")
                .contains("invalid geometry")
        );
        assert!(rows[2].ok);
    }
}
