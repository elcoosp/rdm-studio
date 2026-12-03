//! M17.19 — cross-boundary exhaustiveness: the committed
//! `data/error_kinds.json` must list exactly the kinds in the Rust
//! catalogue, and every catalogue row must be bilingual with a
//! "what to do" line on both languages.

use std::fs;

use rdm_solver::error_catalogue::{CATALOGUE, guide, kinds};

const JSON_PATH: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/data/error_kinds.json");

// oracle: typed-error catalogue schema invariant (internal contract, no external fixture)
#[test]
fn committed_json_matches_the_rust_catalogue() {
    let raw = fs::read_to_string(JSON_PATH).expect("read error_kinds.json");
    let parsed: serde_json::Value = serde_json::from_str(&raw).expect("parse error_kinds.json");
    let json_kinds: Vec<String> = parsed["kinds"]
        .as_array()
        .expect("`kinds` array")
        .iter()
        .map(|v| v.as_str().expect("string kind").to_owned())
        .collect();
    let rust_kinds: Vec<&str> = kinds().collect();
    assert_eq!(
        json_kinds, rust_kinds,
        "drift between data/error_kinds.json and error_catalogue::CATALOGUE — \
         regenerate the JSON from the catalogue"
    );
}

// oracle: typed-error catalogue schema invariant (internal contract, no external fixture)
#[test]
fn every_catalogue_row_is_complete() {
    for entry in CATALOGUE {
        assert!(guide(entry.kind).is_some());
        assert!(
            !entry.title_fr.is_empty(),
            "kind {} missing FR title",
            entry.kind
        );
        assert!(
            !entry.title_en.is_empty(),
            "kind {} missing EN title",
            entry.kind
        );
        assert!(
            entry.action_fr.contains(' '),
            "kind {} FR action too terse",
            entry.kind
        );
        assert!(
            entry.action_en.contains(' '),
            "kind {} EN action too terse",
            entry.kind
        );
    }
}
