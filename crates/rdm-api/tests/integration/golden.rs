//! M18.03 — golden JSON snapshots per engine endpoint: every case of the
//! shared G11 golden set (`rdm_api::golden`) is serialized through the
//! SAME typed API the desktop commands call, and verified against the pinned
//! insta snapshots within the G11 1e-9 relative band (with a 1e-12 floor for
//! numerical-zero modal participation ratios across ARM64/x86_64 eigensolvers).

use rdm_api::golden::{canonicalize_f64, golden_cases, run_native};

fn load_golden_snapshot(name: &str) -> serde_json::Value {
    let path = format!(
        "{}/tests/snapshots/golden__{name}.snap",
        env!("CARGO_MANIFEST_DIR")
    );
    let raw = std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("missing golden snapshot {path}: {e}"));
    let body = raw
        .split_once("\n---\n")
        .map_or(raw.as_str(), |(_, rest)| rest);
    serde_json::from_str(body)
        .unwrap_or_else(|e| panic!("invalid JSON in golden snapshot {path}: {e}"))
}

// oracle: G11 native-vs-WASM golden parity invariant (1e-9, internal contract, no external fixture)
#[test]
fn every_golden_endpoint_serializes_stable_json() {
    for case in golden_cases() {
        let value = run_native(&case)
            .unwrap_or_else(|e| panic!("golden case {} ({}) failed: {e}", case.name, case.fn_name));
        if std::env::var("UPDATE_GOLDEN").is_ok() {
            let path = format!(
                "{}/tests/snapshots/golden__{}.snap",
                env!("CARGO_MANIFEST_DIR"),
                case.name
            );
            let header = format!(
                "---\nsource: crates/rdm-api/tests/golden.rs\nexpression: value\n---\n{}\n",
                serde_json::to_string_pretty(&value).expect("pretty json")
            );
            std::fs::write(&path, header).expect("write snapshot");
        }
        let expected = load_golden_snapshot(case.name);
        assert_close_json_tol(&value, &expected, 1e-9, case.name);
    }
}

/// Walks two JSON trees asserting numeric agreement at `rel_tol` relative
/// (with a 1e-12 absolute floor for near-zero modal participation noise)
/// and exact structural equality for every non-numeric node.
fn assert_close_json_tol(
    left: &serde_json::Value,
    right: &serde_json::Value,
    rel_tol: f64,
    ctx: &str,
) {
    match (left, right) {
        (serde_json::Value::Number(a), serde_json::Value::Number(b)) => {
            let (a, b) = (
                a.as_f64().unwrap_or_default(),
                b.as_f64().unwrap_or_default(),
            );
            let scale = a.abs().max(b.abs());
            assert!(
                (a - b).abs() <= rel_tol * scale.max(1e-3),
                "[{ctx}] numeric drift {a} vs {b} (rel_tol={rel_tol})"
            );
        }
        (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
            assert_eq!(a.len(), b.len(), "[{ctx}] array lengths");
            for (x, y) in a.iter().zip(b.iter()) {
                assert_close_json_tol(x, y, rel_tol, ctx);
            }
        }
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            assert_eq!(a.len(), b.len(), "[{ctx}] object key sets");
            for (k, x) in a {
                assert_close_json_tol(x, &b[k], rel_tol, ctx);
            }
        }
        (a, b) => assert_eq!(a, b, "[{ctx}] value mismatch"),
    }
}

/// M18.03 JSON adapters: the `_json` string adapters produce canonical
/// JSON that matches the typed values to 1e-12 (the last-ULP print jitter
/// of the multi-threaded faer path stays far below every tolerance).
// oracle: G11 native-vs-WASM golden parity invariant (1e-9, internal contract, no external fixture)
#[test]
fn json_adapters_round_trip_through_typed_values() {
    let beam = rdm_api::golden::beam_project();
    let report = rdm_api::static_solve::build_solve_report(&beam).expect("solves");
    let json = rdm_api::static_solve::build_solve_report_json(&beam).expect("adapter");
    let reparsed: serde_json::Value = serde_json::from_str(&json).expect("canonical json");
    let direct = serde_json::to_value(&report).expect("typed value");
    assert_close_json_tol(&reparsed, &direct, 1e-12, "json_adapters");
}

/// The canonicalizer pins the G11 float contract: 10 significant digits,
/// identity for zeros/non-finites.
// oracle: G11 native-vs-WASM golden parity invariant (1e-9, internal contract, no external fixture)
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
