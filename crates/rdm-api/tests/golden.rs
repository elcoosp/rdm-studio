//! M18.03 — golden JSON snapshots per engine endpoint: every case of the
//! shared G11 golden set (`rdm_api::golden`) is serialized through the
//! SAME typed API the desktop commands call, and pinned with insta. The
//! wasm bridge serializes the identical typed values (M18.02 extraction),
//! so a snapshot diff means the wire contract drifted. Floats are
//! canonicalized to 10 significant digits (far above the G11 1e-9 band)
//! so the multi-threaded native path stays snapshot-stable.

use insta::assert_json_snapshot;

use rdm_api::golden::{canonicalize_f64, golden_cases, run_native};

#[test]
fn every_golden_endpoint_serializes_stable_json() {
    for case in golden_cases() {
        let value = run_native(&case)
            .unwrap_or_else(|e| panic!("golden case {} ({}) failed: {e}", case.name, case.fn_name));
        assert_json_snapshot!(case.name, value);
    }
}

/// Walks two JSON trees asserting numeric agreement at 1e-12 relative
/// (exact structure equality for every non-numeric node).
fn assert_close_json(left: &serde_json::Value, right: &serde_json::Value) {
    match (left, right) {
        (serde_json::Value::Number(a), serde_json::Value::Number(b)) => {
            let (a, b) = (
                a.as_f64().unwrap_or_default(),
                b.as_f64().unwrap_or_default(),
            );
            let scale = a.abs().max(b.abs());
            assert!(
                (a - b).abs() <= 1e-12 * scale.max(1.0),
                "numeric drift {a} vs {b}"
            );
        }
        (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "array lengths");
            for (x, y) in a.iter().zip(b.iter()) {
                assert_close_json(x, y);
            }
        }
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "object key sets");
            for (k, x) in a {
                assert_close_json(x, &b[k]);
            }
        }
        (a, b) => assert_eq!(a, b),
    }
}

/// M18.03 JSON adapters: the `_json` string adapters produce canonical
/// JSON that matches the typed values to 1e-12 (the last-ULP print jitter
/// of the multi-threaded faer path stays far below every tolerance).
#[test]
fn json_adapters_round_trip_through_typed_values() {
    let beam = rdm_api::golden::beam_project();
    let report = rdm_api::static_solve::build_solve_report(&beam).expect("solves");
    let json = rdm_api::static_solve::build_solve_report_json(&beam).expect("adapter");
    let reparsed: serde_json::Value = serde_json::from_str(&json).expect("canonical json");
    let direct = serde_json::to_value(&report).expect("typed value");
    assert_close_json(&reparsed, &direct);
}

/// The canonicalizer pins the G11 float contract: 10 significant digits,
/// identity for zeros/non-finites.
#[test]
fn canonicalizer_rounds_to_ten_significant_digits() {
    let x = 438.490_625_440_000_03;
    let rounded = canonicalize_f64(x);
    let relative = ((rounded - x) / x).abs();
    assert!(relative < 1e-9, "10-sig-digit error {relative} within band");
    assert_eq!(canonicalize_f64(0.0), 0.0);
    assert!(canonicalize_f64(f64::INFINITY).is_infinite());
    assert!(canonicalize_f64(f64::NAN).is_nan());
}
